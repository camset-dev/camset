# SPDX-License-Identifier: MIT
"""Deterministic mutation fuzz tests and cross-body write/diff invariants for camkit.camset."""
from __future__ import annotations

import random
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "kit"))

from camkit import camset, definitions  # noqa: E402


def test_camset_parse_adversarial_mutations_never_crash():
    """Feed 500+ deterministic seeded mutations across all 16 shipped .DAT samples into camset.parse; malformed bytes
    must raise ValueError (never struct.error, IndexError, MemoryError, or OverflowError)."""
    defs = definitions.every(evidence=False)
    assert len(defs) >= 16

    rng = random.Random(0x5EED_C4E5_2026)
    samples: list[tuple[str, bytes, camset.Block]] = []
    for path, doc in defs:
        cam = doc.get("camera") or {}
        blk = camset.Block.parse(cam["file"])
        raw = (path.parent / str(cam["sample"])).read_bytes()
        samples.append((path.stem, raw, blk))

    allowed_methods = (
        "parse_ok",
        "truncate",
        "flip_header",
        "corrupt_section_count",
        "corrupt_rec_header",
        "random_noise",
        "trailing_bytes",
    )

    for i in range(520):
        name, raw, blk = samples[i % len(samples)]
        kind = allowed_methods[i % len(allowed_methods)]
        mutated = bytearray(raw)
        if kind == "truncate":
            cut = rng.randint(0, len(mutated) - 1)
            mutated = mutated[:cut]
        elif kind == "flip_header":
            pos = rng.randint(0, min(len(mutated) - 1, max(1, blk.header_length() - 1)))
            mutated[pos] ^= rng.randint(1, 255)
        elif kind == "corrupt_section_count":
            off = blk.sections_start.n
            if off + 4 <= len(mutated):
                mutated[off:off + 4] = rng.choice((0, 0xFFFF_FFFF, 0x8000_0010, 999_999)).to_bytes(4, "little")
        elif kind == "corrupt_rec_header":
            off = blk.sections_start.n + 4 + rng.randint(0, 7)
            if off < len(mutated):
                mutated[off] ^= rng.randint(1, 255)
        elif kind == "random_noise":
            length = rng.choice((0, 1, 15, 64, 512, 4096))
            mutated = bytearray(rng.randbytes(length))
            if i % 2 == 0 and len(mutated) >= len(blk.magic):
                mutated[:len(blk.magic)] = blk.magic
        elif kind == "trailing_bytes":
            mutated.extend(rng.randbytes(rng.randint(1, 37)))

        data = bytes(mutated)
        for check_mode in (True, False):
            try:
                cs = camset.parse(data, check=check_mode, block=blk, name=name)
            except ValueError:
                continue
            # A file that parses cleanly must also allow signature/record reads without raising unexpected types.
            sig = cs.signature()
            assert len(sig) == 16
            if cs.sections:
                for rec in list(cs.sections[0].values())[:10]:
                    _ = rec.value()


def test_camset_with_values_and_diff_across_all_shipped_samples():
    """Every shipped .DAT sample supports deterministic record edits via with_values and round-trip diff()."""
    for path, doc in definitions.every(evidence=False):
        cam = doc.get("camera") or {}
        blk = camset.Block.parse(cam["file"])
        raw = (path.parent / str(cam["sample"])).read_bytes()
        cs = camset.parse(raw, check=True, block=blk, name=path.stem)
        assert cs.checksums_ok and cs.header_ok and cs.trailer_ok

        # Find a deterministic 1-, 2-, or 4-byte global scalar not volatile/personal.
        noisy = camset.volatile(cs)
        target = next(
            r for r in cs.sections[0].values()
            if r.count == 1 and r.size in (1, 2, 4) and (0, r.id) not in noisy and len(r.raw) == r.size
        )
        old_val = int.from_bytes(target.raw, "little", signed=True)
        new_val = (old_val + 1) & ((1 << (target.size * 8)) - 1)
        new_raw = new_val.to_bytes(target.size, "little", signed=False)
        edited_bytes = camset.with_values(cs, {(0, target.id): new_raw})

        edited_cs = camset.parse(edited_bytes, check=True, block=blk, name=f"{path.stem}_edit")
        assert edited_cs.checksums_ok
        assert edited_cs.signature() == cs.signature()
        assert edited_cs.get(0, target.id).raw == new_raw
        diffs = camset.diff(cs, edited_cs)
        assert any(c.section == 0 and c.id == target.id for c in diffs), path.stem
