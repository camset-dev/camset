"""Records that no settings file sets back, by model. A memory slot's (NOT_BY_FILE, and SET_EXTRA in some sets): an
upload leaves them as the slot's last registration wrote them; kit/provers/memreg_run.py expects its section's three
to differ after its restore, and kit/tools/upload_check.py and kit/provers/mode_switch.py's --restore leave a slot's
out of a restore's count only where the camera's download shows that slot filled (filled_left_of): a slot that reads
empty tolerates nothing. A user LUT's (USER_LUT): kit/tools/lut_import.py takes them, and only them, as the LUT's own
state when they differ after its restore (docs/decisions/0026); any other record that did not go back fails its
restore."""
from pathlib import Path
import json

from . import camset


def _parse_not_by_file(camera_files=None) -> dict:
    """Load per-model not_by_file metadata from data/*/camera_*_fw*.json."""
    by_slot: dict[str, tuple[int, ...]] = {}
    by_filled: dict[str, tuple[int, tuple[int, ...]]] = {}
    by_sections: dict[str, tuple[int, ...]] = {}
    by_extra: dict[str, dict[int, tuple[int, ...]]] = {}
    by_lut: dict[str, tuple[str, ...]] = {}
    files = camset.CAMERA_FILES if camera_files is None else [Path(p) for p in camera_files]
    for path in files:
        if not Path(path).exists():
            continue
        doc = json.loads(Path(path).read_text(encoding="utf-8"))
        nbf = doc.get("not_by_file")
        if not isinstance(nbf, dict):
            continue
        model = doc.get("model")
        if not model:
            name = Path(path).stem
            if name.startswith("camera_") and "_fw" in name:
                model = name[len("camera_"):name.index("_fw")]
        if not model:
            continue
        if "slot_records" in nbf:
            by_slot[model] = tuple(int(x, 16) for x in nbf.get("slot_records") or ())
        fm = nbf.get("filled_mark")
        if isinstance(fm, dict) and "record" in fm:
            by_filled[model] = (int(fm["record"], 16), tuple(int(v) for v in fm.get("values") or ()))
        if "memory_sections" in nbf:
            by_sections[model] = tuple(int(x) for x in nbf.get("memory_sections") or ())
        if "set_extra" in nbf:
            by_extra[model] = {
                int(sec): tuple(int(x, 16) for x in rids)
                for sec, rids in (nbf.get("set_extra") or {}).items()
            }
        if "user_lut" in nbf:
            by_lut[model] = tuple(str(x) for x in nbf.get("user_lut") or ())
    return {
        "slot_records": by_slot,
        "filled_mark": by_filled,
        "memory_sections": by_sections,
        "set_extra": by_extra,
        "user_lut": by_lut,
    }


_LOADED = _parse_not_by_file()

# the slot's filled mark, its registration family and the exposure mode it was registered in (kit2_small_1109:
# 00159_restored.DAT and 00289_restored.DAT differ from the files before the registrations in these alone)
NOT_BY_FILE = dict(_LOADED["slot_records"])

# a set's filled mark and the codes it holds once the slot is registered (2 empty, 3 registered under PAL and 4
# registered under NTSC on the a1 II)
FILLED_MARK = dict(_LOADED["filled_mark"])

# the file sections of the body's memory slots (data/<camera>/camera_<camera>.json's memory_sets: on the a1 II Stills
# 1-3, Movie 4-6, S&Q 7-9, Time-lapse 10-12). A set section's records share one layout (the definition's set: keys), so
# NOT_BY_FILE's three are the same records in each; seen in section 1 (kit2_small_1109), and in a Movie, S&Q or
# Time-lapse section first by that family's first registration, whose own restore check (memreg_run's) counts every
# other record of the file (2026-11-21, branch memreg-slots)
MEMORY_SECTIONS = dict(_LOADED["memory_sections"])

# what a registration writes besides NOT_BY_FILE in some sections, by model and section: in the S&Q and Time-lapse sets,
# 0x0170 (the maintainer's log of 2026-10-30: "Records only registration writes: 0x023c, 0x11ab ..., 0x11ad and,
# in S&Q and Time-lapse sets, 0x0170"; kit2_memmirror 00316-00325 wrote set7:0x0170 beside set7:0x023c and 0x11ab,
# 00427-00436 the same in set10). Whether a settings file puts it back has never been checked: memreg_run's own restore
# leaves it counted (its section's three alone), so the first S&Q or Time-lapse registration shows it by key
SET_EXTRA = dict(_LOADED["set_extra"])

# the records that hold a user LUT in the camera, as keys ("global:0x0123"), named from a first import's run once its
# downloads have been looked at; none yet, so every record that does not go back after an import fails its restore
USER_LUT = dict(_LOADED["user_lut"])


def slot_records(model: str, camera_files=None) -> tuple[int, ...] | None:
    if camera_files is not None:
        return _parse_not_by_file(camera_files)["slot_records"].get(model)
    return NOT_BY_FILE.get(model)


def filled_mark(model: str, camera_files=None) -> tuple[int | None, tuple[int, ...] | None]:
    if camera_files is not None:
        return _parse_not_by_file(camera_files)["filled_mark"].get(model, (None, None))
    return FILLED_MARK.get(model, (None, None))


def memory_sections(model: str, camera_files=None) -> tuple[int, ...]:
    if camera_files is not None:
        return _parse_not_by_file(camera_files)["memory_sections"].get(model, ())
    return MEMORY_SECTIONS.get(model, ())


def set_extra(model: str, camera_files=None) -> dict[int, tuple[int, ...]]:
    if camera_files is not None:
        return _parse_not_by_file(camera_files)["set_extra"].get(model, {})
    return SET_EXTRA.get(model, {})


def user_lut(model: str, camera_files=None) -> tuple[str, ...]:
    if camera_files is not None:
        return _parse_not_by_file(camera_files)["user_lut"].get(model, ())
    return USER_LUT.get(model, ())


def memory_left(model: str, sections=None, camera_files=None) -> frozenset:
    """The keys ("set7:0x023c") of the records a registration writes and no settings file sets back (NOT_BY_FILE, and
    SET_EXTRA's for the section) in each of `sections` (default: every one of the model's MEMORY_SECTIONS); empty for a
    model they do not name."""
    recs = slot_records(model, camera_files)
    if recs is None:
        return frozenset()
    secs = memory_sections(model, camera_files) if sections is None else sections
    extra = set_extra(model, camera_files)
    return frozenset(f"set{n}:0x{rid:04x}" for n in secs for rid in (*recs, *extra.get(n, ())))


def is_filled(cs, section: int, model: str | None = None, camera_files=None) -> bool:
    """Whether `section` of the settings file `cs` shows filled: its FILLED_MARK record holds one of the filled
    codes (a single int or a collection such as (3, 4))."""
    rid, codes = filled_mark(model or cs.model, camera_files)
    if rid is None:
        return False
    rec = cs.get(section, rid)
    allowed = codes if isinstance(codes, (tuple, list, set, frozenset)) else (codes,)
    return rec is not None and rec.value() in allowed


def filled_sections(cs, camera_files=None) -> tuple:
    """The memory sections the settings file `cs` (camkit.camset) shows filled: its FILLED_MARK record holds a filled
    code there."""
    rid, _ = filled_mark(cs.model, camera_files)
    if rid is None:
        return ()
    return tuple(n for n in memory_sections(cs.model, camera_files) if is_filled(cs, n, camera_files=camera_files))


def filled_left_of(after, camera_files=None) -> frozenset:
    """memory_left for the slots the camera's download `after` (a path) shows filled, nothing for a slot it shows empty:
    the records a restore check leaves out of its count, decided by the download itself (camkit.session takes it as its
    `expected`). Nothing where the file cannot be read."""
    try:
        cs = camset.read(Path(after))
        return memory_left(cs.model, filled_sections(cs, camera_files=camera_files), camera_files=camera_files)
    except Exception:
        return frozenset()
