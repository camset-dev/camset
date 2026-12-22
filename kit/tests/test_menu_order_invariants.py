"""Fleet-wide camera menu order and structure invariants (ADR 0029 & ADR 0030).

Run: .venv/bin/python -m pytest kit/tests/test_menu_order_invariants.py -q
"""
import json
import sys
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "kit"))
sys.path.insert(0, str(ROOT / "kit" / "tools"))

import definition_update as writer
import viewer_public as vp
from camkit import definitions, menu_rows as mr

DEFS = sorted((ROOT / "editor" / "definitions").glob("*.json"))


@pytest.mark.parametrize("path", DEFS, ids=lambda p: p.stem)
def test_definition_menu_order_and_hygiene_invariants(path: Path):
    """Every shipped definition has OCR-clean group names, Stills top rows strictly monotone with doc['menu'],
    no shattered single-level rows, contiguous groups per camera menu, and public-only writer idempotency."""
    raw = path.read_text(encoding="utf-8")
    doc = json.loads(raw)

    # 1. Zero leading OCR punctuation prefixes on menu/settings group names
    for m in doc.get("menu") or []:
        g = m.get("group") or ""
        assert not g.startswith(("* ", "[")), f"{path.name}: menu OCR group {g!r}"
    for s in doc["settings"]:
        for gf in ("group", "row_group"):
            g = s.get(gf) or ""
            assert not g.startswith(("* ", "[")), f"{path.name} {s['key']}: OCR {gf}={g!r}"

    # 2. Stills placed top rows strictly monotone with doc['menu']
    menu_tops: dict[tuple[str, str], list[tuple[int, str]]] = {}
    for m in doc.get("menu") or []:
        if "path" not in m and m.get("tab") and m.get("group") and m.get("label"):
            menu_tops.setdefault((m["tab"], m["group"]), []).append(
                (m["order"], mr.norm(mr.drawn(m["label"])))
            )
    for (t, g), mrows in menu_tops.items():
        if len(mrows) < 2:
            continue
        mrows.sort()
        ml = [lbl for _, lbl in mrows]
        if len(ml) != len(set(ml)):
            continue
        pos = {lbl: i for i, lbl in enumerate(ml)}
        seen: dict[str, int] = {}
        for s in doc["settings"]:
            if not mr.placed(s) or s.get("copy_of") or s.get("row_mode"):
                continue
            rm = s.get("row_menus") or []
            if rm and "Still" not in rm:
                continue
            if mr.camera_tab(s) == t and mr.camera_group(s) == g:
                lbl = mr.norm(mr.drawn(s["row"][0]))
                if lbl in pos:
                    seen[lbl] = min(seen.get(lbl, s["row_at"][0]), s["row_at"][0])
        seq = [lbl for lbl, _ in sorted(seen.items(), key=lambda kv: kv[1])]
        want = [lbl for lbl in ml if lbl in seen]
        assert seq == want, f"{path.name} {t} > {g}: got {seq}, menu {want}"

    # 3. Zero shattered len(row)==1 rows
    shat: dict[tuple, set[int]] = {}
    for s in doc["settings"]:
        if mr.placed(s) and len(s["row"]) == 1:
            g = mr.camera_group(s)
            if g.startswith("Picture Profile "):
                g = "Color/Tone"
            k = (
                mr.camera_tab(s),
                g,
                mr.norm(mr.drawn(s["row"][0])),
                tuple(s.get("row_icons") or ()),
                s.get("row_mode") or "",
            )
            shat.setdefault(k, set()).add(s["row_at"][0])
    bad_shat = {k: sorted(v) for k, v in shat.items() if len(v) > 1}
    assert not bad_shat, f"{path.name}: shattered single-level rows: {bad_shat}"

    # 4. Contiguous groups per camera menu (no A, B, A interleaving or cross-group slot collision)
    menus = [m["name"] for m in (doc.get("camera") or {}).get("menus") or []] or [None]
    for mn in menus:
        for t in doc.get("tabs") or []:
            by_at: dict[int, set[str]] = {}
            for s in doc["settings"]:
                if not mr.placed(s) or s.get("copy_of"):
                    continue
                if mn is not None and mn not in mr.menus_of(doc, s):
                    continue
                ps = mr.place_in(s, mn) if mn else s
                if mr.camera_tab(ps) != t:
                    continue
                g = mr.camera_group(ps)
                if g.startswith("Picture Profile "):
                    g = "Color/Tone"
                by_at.setdefault(ps["row_at"][0], set()).add(g)
            seen_g: set[str] = set()
            last_g: str | None = None
            for at0 in sorted(by_at):
                gs = by_at[at0]
                assert len(gs) == 1, f"{path.name} ({mn}) {t} slot {at0}: multiple groups {sorted(gs)}"
                gc = next(iter(gs))
                if gc != last_g:
                    assert gc not in seen_g, f"{path.name} ({mn}) {t}: non-contiguous group {gc!r} at {at0}"
                    seen_g.add(gc)
                    last_g = gc

    # 5. Public-only writer idempotency
    pub = definitions.load_public(path)
    assert writer.text(writer.from_data(pub)) == raw, f"{path.name}: public-only round-trip drifted"


def test_a1ii_image_quality_rec_and_marker_display_exact_order():
    doc = json.loads((ROOT / "editor" / "definitions" / "ILCE-1M2_fw4.00.json").read_text(encoding="utf-8"))
    iq: list[tuple[int, str]] = []
    for s in doc["settings"]:
        if (
            mr.placed(s)
            and mr.camera_tab(s) == "Shooting"
            and mr.camera_group(s) == "Image Quality/Rec"
            and not s.get("row_mode")
            and "Still" in (s.get("row_menus") or [])
            and s["row"][0] not in [x[1] for x in iq]
        ):
            iq.append((s["row_at"][0], s["row"][0]))
    assert [x[1] for x in sorted(iq)] == [
        "JPEG/HEIF Switch",
        "Image Quality Settings",
        "Aspect Ratio",
        "File Format",
        "Movie Settings",
        "APS-C S35 Shooting",
        "Long Exposure NR",
        "High ISO NR",
        "HLG Still Image",
        "Color Space",
        "Lens Compensation",
    ]
    for mn in ("Movie", "S&Q"):
        md = {
            (ps["row_at"][0], ps["row"][0])
            for s in doc["settings"]
            if mr.placed(s)
            and mr.camera_tab(s) == "Shooting"
            and mr.camera_group(s) == "Marker Display"
            and mn in mr.menus_of(doc, s)
            for ps in [mr.place_in(s, mn)]
        }
        assert [x[1] for x in sorted(md)] == [
            "Marker Display",
            "Center Marker",
            "Aspect Marker",
            "Safety Zone",
            "Guideframe",
        ], (mn, sorted(md))


def test_with_no_record_preserves_menu_order_when_blocks_are_out_of_order():
    """Even if a placed row carries a higher row_at than rows listed after it in menu[], lay_out follows menu[] order."""
    rows = [
        [{"key": "a", "area": "global", "id": 1, "name": "Alpha", "tab": "Shooting", "group": "G", "order": 1, "row": ["Alpha"], "row_at": [0]}],
        [{"key": "c", "area": "global", "id": 2, "name": "Gamma", "tab": "Shooting", "group": "G", "order": 2, "row": ["Gamma"], "row_at": [1]}],
        [{"key": "b", "area": "global", "id": 3, "name": "Beta", "tab": "Shooting", "group": "G", "order": 3, "row": ["Beta"], "row_at": [9]}],
    ]
    menu = [
        {"tab": "Shooting", "group": "G", "label": "Alpha", "order": 1},
        {"tab": "Shooting", "group": "G", "label": "Beta", "order": 2},
        {"tab": "Shooting", "group": "G", "label": "Gamma", "order": 3},
    ]
    lines = mr.lay_out(rows, menu=menu)
    assert [ln[1] for ln in lines if ln[0] == "row"] == [0, 2, 1]


def test_a7m5_public_viewer_keeps_hidden_only_camera_groups_and_rows():
    """ILCE-7M5 Setup > Area/Date (#1) and Focus > Focus Assistant > Focus Magnifier stay flagged cam=1 when hidden."""
    doc = definitions.load_public(ROOT / "editor" / "definitions" / "ILCE-7M5_fw2.00.json")
    still = next(m for m in mr.menu_list(doc) if m["name"] == "Still")
    tabs = vp.public_menu(doc, expert=True, cam_menu=still)
    setup = next(t for t in tabs if t["tab"] == "Setup")
    assert setup["groups"][0]["name"] == "Area/Date", [g["name"] for g in setup["groups"]]
    assert not any(g["name"].startswith("*") for g in setup["groups"])
    focus = next(t for t in tabs if t["tab"] == "Focus")
    fa = next(g for g in focus["groups"] if g["name"] == "Focus Assistant")
    fm = next((x for x in fa["rows"] if x["l"] == "Focus Magnifier"), None)
    assert fm is not None and fm.get("cam") == 1, fa["rows"]
