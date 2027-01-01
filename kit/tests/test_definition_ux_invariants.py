"""Permanent UX, menu placement, and definition integrity invariants across all shipped definitions."""
from pathlib import Path
import sys

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from camkit import ROOT, definitions  # noqa: E402

DEF_DIR = ROOT / "editor" / "definitions"
ALL_DEFS = sorted(DEF_DIR.glob("*.json"))
BIONZ_XR_TABS = ["Shooting", "Exposure/Color", "Focus", "Playback", "Network", "Setup"]
BIONZ_XR_COLORS = {
    "Shooting": [202, 12, 53],
    "Exposure/Color": [214, 34, 158],
    "Focus": [160, 28, 239],
    "Playback": [8, 120, 249],
    "Network": [23, 165, 53],
    "Setup": [186, 150, 8],
}


@pytest.mark.parametrize("def_path", ALL_DEFS, ids=[p.stem for p in ALL_DEFS])
def test_definition_tab_colors_and_menu_structure(def_path: Path):
    """Every shipped definition has valid RGB tab colors (including purple Focus on BIONZ XR bodies),
    valid menu entries with well-formed nested paths, and no unverified internal tile_keys bypass."""
    doc = definitions.load_public(def_path.stem)
    cam = doc.get("camera") or {}
    tab_colors = cam.get("tab_colors") or {}
    assert tab_colors, f"{def_path.stem}: missing tab_colors"
    for tab, color in tab_colors.items():
        assert isinstance(color, list) and len(color) == 3 and all(isinstance(c, int) and 0 <= c <= 255 for c in color), (
            f"{def_path.stem}: invalid tab_color {color!r} for {tab!r}"
        )
    if (doc.get("tabs") or [])[:6] == BIONZ_XR_TABS:
        for tab, want in BIONZ_XR_COLORS.items():
            assert tab_colors.get(tab) == want, (
                f"{def_path.stem}: tab {tab!r} expected {want}, got {tab_colors.get(tab)!r}"
            )

    for entry in doc.get("menu") or []:
        assert isinstance(entry.get("tab"), str) and entry["tab"], f"{def_path.stem}: bad menu tab {entry!r}"
        assert isinstance(entry.get("group"), str) and entry["group"], f"{def_path.stem}: bad menu group {entry!r}"
        assert isinstance(entry.get("label"), str) and entry["label"], f"{def_path.stem}: bad menu label {entry!r}"
        if "path" in entry:
            path = entry["path"]
            assert isinstance(path, list) and len(path) >= 2, f"{def_path.stem}: bad path {entry!r}"

    is_draft = (doc.get("provenance") or {}).get("evidence_tier") == "unverified"
    if is_draft:
        for s in doc.get("settings") or []:
            name = s.get("name", "")
            if name.startswith("Recall Custom hold:") or "remembered" in name or "working copy" in name:
                assert s.get("expert") is True, (
                    f"{def_path.stem}: unverified internal companion {s['key']} ({name!r}) escaped expert mode"
                )


def test_a1_ii_reported_ux_and_mapping_fixes_hold():
    """Verify the specific Sony a1 II (ILCE-1M2 fw 4.00) fixes stay intact across regenerations."""
    doc = definitions.load_public("ILCE-1M2_fw4.00")
    by_key = {s["key"]: s for s in doc["settings"]}

    # Enlarge Menu Scrn: own toggle under Accessibility, never hijacking Enlarge Screen
    enlarge = next(s for s in doc["settings"] if s["name"] == "Enlarge Menu Scrn")
    assert enlarge.get("row") == ["Enlarge Screen", "Enlarge Menu Scrn"]

    # Var. Shutter under Anti-flicker Set. & Target Function Settings submenu children
    assert any(s.get("row") == ["Anti-flicker Set.", "Var. Shutter"] for s in doc["settings"])
    tfs_children = [s for s in doc["settings"] if (s.get("row") or [])[:2] == ["Silent Mode Settings", "Target Function Settings"]]
    assert len(tfs_children) == 3
    assert any("Auto Pixel Mapping" in s["name"] for s in tfs_children)

    # Zoom Range editable setting under Shooting > Zoom
    zoom = next(s for s in doc["settings"] if s["name"] == "Zoom Range")
    assert zoom.get("row") == ["Zoom Range"] and len(zoom.get("values") or []) >= 2

    # ISO AUTO Min canonical naming + ISO 50 in values + ISO 64 marked held=True in not_offered
    iso_min = by_key["global:0x0dfa"]
    assert iso_min["name"] == "ISO AUTO Minimum"
    labels = {v: lbl for v, lbl in iso_min.get("values") or []}
    assert "ISO 50" in labels.values()
    assert any(
        n.get("held") and n.get("label") != "(empty)" and labels.get(n.get("value")) == "ISO 64"
        for n in iso_min.get("not_offered") or []
    )

    # ISO AUTO Min. SS offers exact shutter speeds AND automatic speed sub-choice
    iso_ss = by_key["global:0x0336"]
    ss_labels = [lbl for _, lbl in iso_ss.get("values") or []]
    assert "Automatic (Slower to Faster)" in ss_labels and "1/8000" in ss_labels and len(ss_labels) > 15
    assert by_key["global:0x04d2"].get("under_option") == "Automatic (Slower to Faster)"

    # Preset Focus/Zoom has 6-slot records
    pfz = [s for s in doc["settings"] if (s.get("row") or [])[:1] == ["Preset Focus/Zoom"]]
    assert pfz and all(s.get("count") == 6 for s in pfz)

    # 0-record groups / camera-only menu items present
    menu_entries = {(m["tab"], m["group"], m["label"]): m for m in doc.get("menu") or []}
    assert ("Shooting", "File", "Copyright Info") in menu_entries
    assert ("Setup", "Area/Date", "Language") in menu_entries
    assert ("Setup", "Area/Date", "NTSC/PAL Selector") in menu_entries
    assert ("Network", "FTP Transfer", "FTP Transfer Func.") in menu_entries
    sc = menu_entries.get(("Setup", "Setup Option", "Sensor Cleaning"))
    assert sc and sc.get("path") == ["Anti-dust Function", "Sensor Cleaning"]
    assert ("Setup", "Setup Option", "Version") in menu_entries
    assert ("Setup", "Setup Option", "Display Serial Number") in menu_entries


@pytest.mark.parametrize("def_path", ALL_DEFS, ids=[p.stem for p in ALL_DEFS])
def test_fleet_wide_layout_and_ux_invariants(def_path: Path):
    """Enforce Decision 29 cross-definition invariants:
    - Zero settings stranded under 'Manage Licenses'
    - Dial Customize group always populated across all 16 bodies
    - Zero split submenus (same row[0] appearing non-contiguously under the same tab+group)
    - Verified & partly-verified Focus Area screens carry complete pane annotations."""
    doc = definitions.load_public(def_path.stem)
    settings = doc.get("settings") or []
    doc_tier = definitions.doc_evidence_tier(doc)
    is_partial_no_draft = doc_tier == "mixed" and not any(
        definitions.is_unverified_setting(s, doc_tier) for s in settings
    )
    assert not any(s.get("group") == "Manage Licenses" for s in settings), f"{def_path.stem}: Manage Licenses not rehomed"
    if not is_partial_no_draft:
        assert any(s.get("group") == "Dial Customize" for s in settings), f"{def_path.stem}: empty Dial Customize group"

    by_tg: dict[tuple[str, str], list[str]] = {}
    for s in sorted(settings, key=lambda x: x.get("order", 9999)):
        row = s.get("row") or []
        grp = s.get("group") or ""
        if len(row) >= 2 and grp:
            by_tg.setdefault((s.get("tab") or "", grp), []).append(row[0])
    for tg, heads in by_tg.items():
        seen: set[str] = set()
        prev: str | None = None
        for h in heads:
            assert not (h != prev and h in seen), f"{def_path.stem} {tg}: split submenu {h!r}"
            seen.add(h)
            prev = h

    has_fa_rows = any((s.get("row") or [])[:1] == ["Focus Area"] for s in settings)
    if not is_partial_no_draft or has_fa_rows:
        fa_screens = [s for s in settings if s.get("row") == ["Focus Area"] and s.get("screen")]
        assert len(fa_screens) == 1, f"{def_path.stem}: expected 1 Focus Area screen master, got {len(fa_screens)}"
    if def_path.stem in {"ILCE-1M2_fw4.00", "ILCE-7M5_fw2.00", "ILCE-7RM5_fw4.00"}:
        panes = [s for s in settings if (s.get("row") or [])[:1] == ["Focus Area"] and "pane" in s]
        want_min = 40 if def_path.stem == "ILCE-7RM5_fw4.00" else 36
        assert len(panes) >= want_min, f"{def_path.stem}: expected >= {want_min} Focus Area panes, got {len(panes)}"


@pytest.mark.parametrize("def_path", ALL_DEFS, ids=[p.stem for p in ALL_DEFS])
def test_no_off_menu_or_internal_leaks_outside_expert_mode(def_path: Path):
    """Outside Expert mode, no shipped definition exposes a 'Not in the menus' entry or internal/hex-suffixed companion."""
    import re
    from camkit import menu_rows as mr

    doc = definitions.load_public(def_path.stem)
    menu = mr.Menu(doc, expert=False)
    entries = [e for e, _ in menu.entries(mr.shown(doc, expert=False))]
    assert menu.off not in entries, f"{def_path.stem}: unexpected {menu.off!r} tab outside Expert mode"

    bad = []
    for s in doc.get("settings") or []:
        if s.get("expert"):
            continue
        nm = s.get("name") or ""
        nl = nm.lower()
        if (
            "alt numbering" in nl
            or "(x1000)" in nl
            or nl.endswith((" never set", " not set"))
            or nm.startswith("Extern Timecode ")
            or re.search(r"\(0x[0-9a-f]{4}\)$", nl)
        ):
            bad.append((s.get("key"), nm))
    assert not bad, f"{def_path.stem}: internal settings leaked outside Expert mode: {bad}"


@pytest.mark.parametrize("def_path", ALL_DEFS, ids=[p.stem for p in ALL_DEFS])
def test_every_top_level_submenu_has_declarative_right_pane_panel(def_path: Path):
    """Every multi-item top-level submenu across all 16 definitions must carry a declarative camera.ui panel so items render in the right Detail pane."""
    doc = definitions.load_public(def_path.stem)
    cam = doc.get("camera") or {}
    ui = cam.get("ui") or {}

    covered: set[str] = set()
    ch = ui.get("custom_holds") or {}
    if len(ch.get("heading") or []) == 1:
        covered.add(ch["heading"][0])
    iq = ui.get("image_quality") or {}
    if iq.get("heading"):
        covered.add(iq["heading"])
    if iq.get("rec_media_heading"):
        covered.add(iq["rec_media_heading"])
    for cg in ui.get("codec_groups") or []:
        if len(cg.get("heading") or []) == 1:
            covered.add(cg["heading"][0])
    for p in ui.get("panels") or []:
        if len(p.get("heading") or []) == 1 and p.get("kind") not in ("touch_pad_zones", "bracket_2d"):
            covered.add(p["heading"][0])

    excluded = set(ui.get("memory_menu_rows") or []) | {"Camera Set. Memory", "Add Item", "AF Area Registration"}
    for fam in cam.get("families") or []:
        ow = fam.get("owner_row") or []
        if len(ow) == 1:
            excluded.add(ow[0])
    internal = set(ui.get("internal_mode_keys") or [])

    uncovered: set[str] = set()
    for s in doc.get("settings") or []:
        if s.get("area") != "global" or s.get("expert") or s.get("not_on_camera") or s.get("copy_of") or s["key"] in internal:
            continue
        r = s.get("row") or []
        uopt = s.get("under_option")
        if (
            len(r) >= 2
            and not (len(r) == 2 and uopt and uopt == r[1])
            and r[0] not in covered
            and r[0] not in excluded
        ):
            uncovered.add(r[0])

    assert not uncovered, f"{def_path.stem}: depth-0 submenus missing camera.ui right-pane panel: {sorted(uncovered)}"


@pytest.mark.parametrize("def_path", ALL_DEFS, ids=[p.stem for p in ALL_DEFS])
def test_memories_shoot_mode_and_hud_invariants(def_path: Path):
    """Every camera's Memories Shoot Mode tile and memories_hud items must point at real file-backed memory settings."""
    doc = definitions.load_public(def_path.stem)
    cam = doc.get("camera") or {}
    by_key = {s["key"]: s for s in doc.get("settings") or []}

    data_cam_path = def_path.parents[2] / "data" / def_path.stem / f"camera_{def_path.stem}.json"
    slot_only_recs: set[str] = set()
    if data_cam_path.is_file():
        import json

        raw_cam = json.loads(data_cam_path.read_text(encoding="utf-8"))
        slot_only_recs = {
            str(r).lower()
            for r in ((raw_cam.get("not_by_file") or {}).get("slot_records") or [])
        }

    mem_mode_key = ((cam.get("exposure") or {}).get("memory_mode_key") or "").strip()
    for ts in cam.get("main_tiles") or []:
        for tile in ts.get("tiles") or []:
            mkeys = tile.get("memory_keys") or []
            for mk in mkeys:
                rec_hex = mk.split(":", 1)[-1].split("@", 1)[0].split("[", 1)[0].lower()
                assert rec_hex not in slot_only_recs, (
                    f"{def_path.stem} ({ts.get('name')} > {tile.get('caption')}): "
                    f"memory_keys {mk!r} points to hardware-only not_by_file.slot_records"
                )
            if tile.get("role") == "shoot_mode" and mem_mode_key and mkeys:
                assert mkeys == [mem_mode_key], (
                    f"{def_path.stem} ({ts.get('name')}): shoot_mode memory_keys {mkeys!r} "
                    f"must match exposure.memory_mode_key {mem_mode_key!r}"
                )

    hud = ((cam.get("ui") or {}).get("memories_hud")) or {}
    for list_name, items in [
        ("stills_items", hud.get("stills_items") or []),
        ("video_items", hud.get("video_items") or []),
        *[
            (f"by_mode[{m}]", m_items)
            for m, m_items in ((hud.get("by_mode") or {}).items())
        ],
    ]:
        for item in items:
            for k in item.get("keys") or []:
                s = by_key.get(k)
                assert s is not None, f"{def_path.stem} {list_name} ({item.get('caption')}): missing key {k!r}"
                assert s.get("in_sets") or s.get("area") == "set", (
                    f"{def_path.stem} {list_name} ({item.get('caption')}): "
                    f"key {k!r} ({s.get('name')!r}) is not stored in memory sets"
                )

    by_mode = hud.get("by_mode") or {}
    for mode_name in ((cam.get("memory_sets") or {}).get("modes") or {}):
        assert by_mode.get(mode_name), f"{def_path.stem}: missing memories_hud.by_mode[{mode_name!r}]"
        caps = [it.get("caption") for it in by_mode[mode_name]]
        low = mode_name.lower()
        if low == "movie":
            assert "S&Q FPS" not in caps and "Interval" not in caps, f"{def_path.stem} Movie HUD leaked non-Movie caps: {caps}"
        elif low == "s&q":
            assert "Interval" not in caps, f"{def_path.stem} S&Q HUD leaked Interval: {caps}"
        elif "time-lapse" in low:
            assert "S&Q FPS" not in caps, f"{def_path.stem} Time-lapse HUD leaked S&Q FPS: {caps}"

    # Function-picker categories (`All | Exposure/Color | Focus ...`) belong strictly on assignable
    # controls (Custom Key, Fn Menu, My Dial, C Button, My Menu), never on ordinary value lists like ISO.
    bad_cats = []
    for s in doc.get("settings") or []:
        if not s.get("picker_categories"):
            continue
        row0 = (s.get("row") or [None])[0] or ""
        grp = (s.get("group") or "").lower()
        nm = (s.get("name") or "").lower()
        is_ctrl = (
            row0 in ("Custom Key/Dial Set.", "Custom Key Setting", "Fn Menu Settings", "My Dial Settings", "Add Item")
            or grp == "my menu"
            or any(x in grp for x in ("custom key", "fn menu", "my dial", "dial customize"))
            or any(x in nm for x in ("custom key", "fn menu", "my dial", "c button"))
        )
        if not is_ctrl:
            bad_cats.append((s.get("key"), s.get("group"), s.get("name")))
    assert not bad_cats, f"{def_path.stem}: non-assignable settings carried picker_categories: {bad_cats}"
