"""The parts of a definition the kit takes from data/ alone, whatever the runs hold (kit/definition_update.py --from-data):
the format and the camera section, the memory copies named from it, the project's own help, each setting's place on the
camera's menus and its menu list, the Expert marks, the photographer's words, and each note tidy with its evidence apart. On the
committed data it gives the committed definitions byte for byte (kit/tests/test_definitions.py)."""
import json
import re
from pathlib import Path

from camkit import ROOT, datafiles, definitions, grey_rules, help_files, jsonl, menu_rows, models, paths, placement, \
    row_names
from runner import read_json

from . import hand_tables
from .mirror import mirror_names, mirror_of, mirror_place
from .notes import with_evidence_apart, with_tidy_note
from .proofs import without_held, without_observed, without_written_with


def model_refused(run: Path, doc: dict) -> str:
    """Why the run's proofs may not go into this definition, or "": its downloads must be the definition's model
    and firmware (camkit.models)."""
    from proof_report import proof_runs
    target = f"editor/definitions/{definitions.key(doc)}.json"
    run = Path(run)
    parts = proof_runs(run) or [run]
    with_dat = [part for part in parts if any((part / "dat").glob("*.DAT"))]
    for part in with_dat:
        why = models.refused(part, doc["model"], doc["layouts"][0]["firmware"], target)
        if why:
            return why
    if with_dat:
        return ""
    return models.refused(run, doc["model"], doc["layouts"][0]["firmware"], target)


EXPERT_WORDS = ("copy", "flag", "alt numbering", "working", "in use", "toggle", "alternate")
# the words of a record's mapping that a setting off every camera row may still carry in its name ("Drive Mode (third
# record)", "Memory 1: Shutter speed: numerator", the SDK's "Unknown (...)"): such a setting is the kit's, not the
# photographer's, so Expert mode only, whatever its source. A setting on a camera row keeps its place in
# the lists; its name is the kit's to make plain (SETTING_OVERRIDES), and test_definitions' "mapping words" test holds it.
MAPPING_WORDS = re.compile(r"\brecord\b|slot memory|numerator|denominator|raw stop|mirror|kind memory|copy\)|\(inferred|"
                           r"\bthird\b|second record|\bsdk\b|\bunknown\b|\(flag\b", re.I)
NO_ROW = "it stands on no camera row"            # expert_why's words for MAPPING_WORDS' rule, which a refusal tells apart


def expert(s: dict, slots: frozenset = frozenset(), mirror: dict = None, hand: frozenset = frozenset(), tile_keys: frozenset = frozenset()) -> bool:
    """Shown in Expert mode only: a derived working copy, a flag or an alternate numbering, by its name (the rule the
    editor held, decision 20, now the kit's); one of My Menu's places, a live setting of a record
    the camera's My Menu names (`slots`, mymenu_slots), which the editor's My Menu page edits place by place, so the
    raw places are a duplicate there; a field of the memories' live copy (`mirror`, mirror_of: each memory set holds
    its own, which the editor shows); a setting on no camera row whose name holds a mapping word (MAPPING_WORDS), a row
    given by hand (`hand`: the HAND_PLACES keys) counting as none, since a hand place never changes whether a record is
    shown (it shows under its row in Expert mode only); or a copy named so ("JPEG/HEIF Quality (Slot 1, copy)", which
    the camera writes with Slot 1's on every choice): the main one is the photographer's, the copy a duplicate."""
    return expert_why(s, slots, mirror, hand, tile_keys) is not None


def expert_why(s: dict, slots: frozenset = frozenset(), mirror: dict = None, hand: frozenset = frozenset(), tile_keys: frozenset = frozenset()) -> str | None:
    """Why expert() shows the setting in Expert mode only, in words a refusal can give, or None where it does not."""
    if s.get("area") == "global" and s.get("id") in slots:
        return "one of My Menu's places, which the editor's My Menu page edits place by place"
    if re.search(r"\bcopy\)$", s["name"]):
        return "a copy by its name, which the camera writes with its main setting"
    if mirror_place(s["key"], mirror or {})[0] is not None:
        return "a field of the memories' live copy, which each memory set holds on its own"
    unproved = (s.get("proved") or {}).get("unproved_reason")
    if isinstance(unproved, dict) and unproved.get("kind") == "state":
        return "an internal camera state record rather than a menu option"
    name = s["name"]
    if name == "Remote-control exposure mode":
        return "a remote-control protocol exposure mode mirror, not a camera menu row"
    lower_name = name.lower()
    if (("when " in lower_name and "was last left" in lower_name)
            or re.match(r"^(?:focus|custom) area remembered\b", lower_name)
            or name == "Focus Area (Contrast-detect AF)"):
        return "a remembered per-orientation or contrast-AF working position rather than a menu row"
    if name in ("Preset Focus Zoom Enable", "Preset Lens Zoom Support", "Preset Zoom Status") or re.search(r"\bslot flag [AB]\b", name):
        return "an internal Preset Focus/Zoom status or slot flag"
    if name == "Recall Custom hold: Exposure step":
        return "an internal exposure-step companion record"
    if "(remembered)" in lower_name:
        return "a remembered companion state record"
    if name in ("Shooting family (stills / movie / time-lapse)", "S&Q Motion or Time-lapse active"):
        return "a duplicate 3-way shooting family or S&Q active flag"
    word = MAPPING_WORDS.search(s["name"]) if "row" not in s or s.get("key") in hand else None
    if word:
        return (f"{NO_ROW}{' but one given by hand' if 'row' in s else ''}, and its name holds {word.group(0)!r}, a word "
                "of how the kit found the record")
    # how the record's meaning was found ("source") is evidence (camkit.definitions): a definition read without its
    # evidence keeps the mark it has for this last rule
    if ("row" not in s and s.get("key") not in tile_keys and bool(s.get("expert"))
            and (s.get("proved") or {}).get("evidence_tier") == "unverified"):
        return "marked Expert-only by an unverified draft definition with no camera row"
    derived = s["source"] == "Derived" if "source" in s else bool(s.get("expert"))
    stripped = re.sub(r"^copy:\s*", "", lower_name)
    if derived and any(w in stripped for w in EXPERT_WORDS):
        return "a derived working copy, flag or alternate numbering, by its name"
    return None


def mymenu_slots(doc: dict) -> frozenset:
    """The records of My Menu's pages, from the camera section (camera.my_menu.records); none without My Menu."""
    return frozenset(((doc.get("camera") or {}).get("my_menu") or {}).get("records") or ())


def with_scalar(s: dict) -> dict:
    """Whether setting `s` reads and writes one integer value (`scalar`): every 16-bit field (`@offset`) and every
    indexed element (`[i]`) of an integer array record holds one integer, as its record readers and writers read it; text
    records and view-only single-byte state records keep their flag as mapped."""
    if s.get("text") or s.get("scalar"):
        return s
    key = s.get("key") or ""
    if "@" in key or ("[" in key and s.get("size") in (1, 2, 4, 8)):
        return dict(s, scalar=True)
    return s


def with_expert(s: dict, slots: frozenset = frozenset(), mirror: dict = None, hand: frozenset = frozenset(), tile_keys: frozenset = frozenset()) -> dict:
    """The setting with "expert": true after "in_sets" when expert() says so, and without the key otherwise."""
    flag = expert(s, slots, mirror, hand, tile_keys)
    out = {}
    for k, v in s.items():
        if k == "expert":
            continue
        out[k] = v
        if k == "in_sets" and flag:
            out["expert"] = True
    if flag and "expert" not in out:
        out["expert"] = True
    return out


# the camera file's keys never copied into the definition: words for whoever edits it, its schema, and what only the kit
# reads (save_load_excluded and not_by_file)
CAMERA_FILE_ONLY = ("_comment", "$schema", "save_load_excluded", "not_by_file")


def strip_camera_only(camera: dict) -> dict:
    """Drop kit-only keys (`CAMERA_FILE_ONLY` and `memory_sets.screen`) before copying a camera file into a definition."""
    out = {k: v for k, v in camera.items() if k not in CAMERA_FILE_ONLY}
    if isinstance(out.get("memory_sets"), dict) and "screen" in out["memory_sets"]:
        out["memory_sets"] = {k: v for k, v in out["memory_sets"].items() if k != "screen"}
    return out


def with_camera(doc: dict) -> dict:
    """"$schema" and "definition_format" first, and the camera section copied from the camera file in data/ (when
    there is one, kit-only fields left out): the camera's own facts are edited there only."""
    cam = definitions.camera_file(definitions.key(doc))
    if cam.exists():
        camera = strip_camera_only(read_json(cam))
        doc = dict(doc, camera=camera)
    # the file names its JSON Schema (schemas/), so editors and check-jsonschema validate it
    return {"$schema": definitions.SCHEMA_REF, "definition_format": definitions.FORMAT,
            **{k: v for k, v in doc.items() if k not in ("$schema", "definition_format")}}


def own_help(doc: dict) -> int:
    """The project's own help (data/<model>_fw<fw>/help_<model>_fw<fw>.json) in place of whatever help the settings
    held; how many got some. A file there that says it is for another camera (another model, or another firmware of
    this one) or names none is refused (help_files.read says why), and the definition gets no help: it only ever
    carries its own camera's."""
    help_files.taken(doc)
    return help_files.put(doc, help_files.read(help_files.own_path(doc), doc))


# the groups the first kit named by where it found them, under plain names: "Other settings", not the
# editor's own "Other" (the Menu's entry for tabs no list names); the memories' live copy, all Expert mode only (expert),
# beside the exposure each memory set stores, "Memory exposure (stored per memory)"
SETTING_GROUPS = {"Other (from SDK)": "Other settings",
                  "Memory exposure (mirror of all 12 memories)": "Memory exposure (live copy)"}
BUTTON_WORD = re.compile(r"\s*•\s*(OK|Cancel)\s*$")        # a dialog's button, read with its notice
RECORD_REF = re.compile(r"\s*\((?:global:|set:)?0x[0-9a-f]{4}\)", re.I)  # "the manual level (0x0052)"


def plain_reason(why: str) -> str:
    """A refused option's reason without the dialog's button word read after it ("... Gamma HLG2 • OK")."""
    return BUTTON_WORD.sub("", why)


# the camera's refusal names what blocks the option: "... not available as follows <setting> <value>", a setting and
# the value it stood on when the row was walked
AS_FOLLOWS = re.compile(r"\s+as follows:?\s+(\S.*)$", re.I | re.S)


def blocked_reason(why: str, row: str, names: list) -> str:
    """A refused option's reason as a definition publishes it (plain_reason): up to the blocking setting's name, without
    the value that setting stood on ("... not available as follows <setting>"), for unless a run set that state itself
    it was the camera's own, a contributor's setting (docs/decisions/0016). The value stays where the row's proof
    context names the blocking setting (the run set it). The setting
    is the longest of the definition's setting names (`names`, longest first) the words after "as follows" start with,
    a word ending there; where none fits, everything from "as follows" goes."""
    why = plain_reason(why)
    m = AS_FOLLOWS.search(why)
    if not m:
        return why
    rest = m[1]
    name = next((n for n in names if rest.lower().startswith(n.lower()) and rest[len(n):len(n) + 1] in ("", " ")), None)
    ctx = re.search(r"\[([^\]]*)\]\s*$", row or "")
    if name and ctx and name.lower() in ctx[1].lower():
        return why
    return why[:m.start(1)] + rest[:len(name)] if name else why[:m.start()]


def with_plain_words(s: dict, names: list = ()) -> dict:
    """What a photographer reads of a setting, in their words: its group by SETTING_GROUPS, each refused option's
    reason without the button word nor the value the blocking setting stood on (blocked_reason, `names` the definition's
    setting names, longest first), and its display rule without record numbers (those stay in the note, which the
    editor shows in Expert mode)."""
    s = dict(s)
    head, sep, rest = (s.get("group") or "").partition(" › ")
    if head in SETTING_GROUPS:
        s["group"] = SETTING_GROUPS[head] + sep + rest
    if s.get("menu_blocked"):
        s["menu_blocked"] = [dict(b, reason=blocked_reason(b["reason"], b.get("menu"), names)) if b.get("reason")
                             else b for b in s["menu_blocked"]]
    if s.get("display_rule"):
        s["display_rule"] = RECORD_REF.sub("", s["display_rule"])
    return s


PLACE_KEYS = ("row", "row_at", "under_option", "row_tab", "row_group", "row_mode", "row_menus", "row_places", "row_icons")
# what a definition written without the camera's menu tree keeps (places, menu_list), said once (a fresh clone, CI)
NO_TREE = "the definition's menu list and each setting's place on the camera stay as the definition has them"
MENU_FIELDS = ("name", "label", "modes", "main_tiles", "hover")          # a camera menu, as camera.menus holds it


def places_rebuilt(doc: dict) -> bool:
    """Whether a write may rebuild the places of the definition `doc` as it was read, before a pass adds any proof: it
    holds proof paths (proved.menu, evidence: camkit.definitions), or no place at all (a new camera's first pass). A
    definition read without its evidence holds places and no path, and a write from it keeps every place and the
    camera's menus as it has them, whatever proof paths the pass then gives a few settings (from_data's `rebuild`): the
    writer never takes a place from a setting for want of evidence it cannot see (a made-up pass of three
    rows on a computer with the menu tree took the row off 1,676 settings)."""
    settings = doc.get("settings") or []
    return any("menu" in (s.get("proved") or {}) for s in settings) or not any("row" in s for s in settings)


# why a write keeps the places of a definition read without proof paths (places_as_read), then what that keeps
NO_EVIDENCE = "its evidence is not on this computer"
NO_PATHS = "its evidence is here but holds no proof path"
KEPT_PLACES = ("the definition was read without its proof paths ({}), so each setting's place on the camera and the "
               "camera's menus stay as it has them, though this pass proves a few")


def places_as_read(doc: dict) -> bool | str:
    """True where a write may rebuild the places of the definition `doc` as it was read (places_rebuilt), else why it
    keeps them, in words: its evidence is not on this computer (no setting holds any: camkit.definitions.split), or it
    is and holds no proof path (NO_EVIDENCE, NO_PATHS)."""
    if places_rebuilt(doc):
        return True
    return NO_PATHS if definitions.split(doc)[1]["settings"] else NO_EVIDENCE


def _places(doc: dict, menus: list = None, hand: dict = None, rebuild: bool | str = True, icons: dict = None) -> tuple[dict | None, bool]:
    """Internal implementation of places() returning `(found, menus_deferred)` so Draft/Mixed definitions with partial
    menu crawls keep existing `camera.menus` when `menus_refusal` defers menu rebuilding."""
    if not any("menu" in (s.get("proved") or {}) for s in doc["settings"]):
        return None, False
    if rebuild is not True:          # each write that keeps them says so, and why, on the console
        print("places: " + KEPT_PLACES.format(rebuild if isinstance(rebuild, str) else NO_EVIDENCE))
        return None, False
    tree = definitions.menu_tree_file(definitions.key(doc))
    if not tree.exists():
        datafiles.say_no_menu_tree(tree, NO_TREE)
        return None, False
    tree, boxes, hand = datafiles.load_menu_tree(tree), box_orders(definitions.key(doc)), hand or {}
    modes = placement.menu_modes_of(doc)          # from the proofs' evidence, never the runs
    guide = definitions.data_dir(definitions.key(doc)) / f"help_guide_menu_{definitions.key(doc)}.jsonl"
    guide = jsonl.read(guide, bad="skip") if guide.exists() else []
    # the proof viewer places by the same paths (placement.placing_paths): one placement for both
    found = placement.settings(doc, tree, boxes, placement.placing_paths(doc, tree, hand, menus), guide)
    for k in sorted(set(hand) - set(found)):
        print("HAND_PLACES: " + hand_unplaced(doc, k, hand[k]))
    shifted = placement.hand_group_problems(doc, tree, hand)
    if shifted:
        raise hand_tables.Refused(f"{paths.shown(datafiles.hand_tables_file(definitions.key(doc)))}: HAND_PLACES names a "
                                  "row by a group that no longer holds it, so the menu's page order changed: "
                                  + "; ".join(shifted) + ". Nothing was written: name each row as the menu tree holds it "
                                  "now, then run the command again.")
    if not menus:
        icons_refusal(doc, placement.with_icons(doc, tree, found, icons or {}, guide=guide))
        return found, False
    why = placement.menus_refusal(tree, menus)
    if why:
        if definitions.doc_evidence_tier(doc) in ("unverified", "mixed"):
            print(f"menus: keeping existing menus until every mode in MENUS is crawled ({why})")
            icons_refusal(doc, placement.with_icons(doc, tree, found, icons or {}, guide=guide))
            return found, True
        raise hand_tables.Refused(f"{paths.shown(datafiles.hand_tables_file(definitions.key(doc)))}: {why}. Nothing was "
                                  "written: name MENUS' modes as the camera file and the menu tree name them (kit/tools/"
                                  "menu_tree.py --mode), then run the command again.")
    by = placement.by_menu(doc, tree, menus, boxes, hand, found, guide, modes)
    out = {k: {**v, **by.get(k, {})} for k, v in found.items()}
    opened = []
    say_fewer_menus(placement.fewer_menus(doc, tree, menus, out, opened, guide), [m["name"] for m in menus], opened)
    # last: the camera's labels first
    icons_refusal(doc, placement.with_icons(doc, tree, out, icons or {}, menus, guide))
    return out, False


def places(doc: dict, menus: list = None, hand: dict = None, rebuild: bool | str = True, icons: dict = None) -> dict | None:
    """Each setting's place on the camera, from the camera's menu tree (the Stills menu, and the other shooting modes'
    menus it holds: the mapper's own, private whole, camkit.datafiles) and the setting's own proof paths, or its rows
    given by hand (`hand`: HAND_PLACES, {key: [row paths]}, camkit.placement.with_hand) (camkit.placement, the proof
    viewer's placement): {key: {"row", "row_at"[, "under_option"][, "row_tab"][, "row_group"][, "row_mode"]}}; with the
    camera's menus (`menus`, the MENUS table's entries, each menu's Help Guide words with them), each placed setting's
    "row_menus" and, where a menu places it otherwise, "row_places" too (camkit.placement.by_menu, the camera's Help Guide
    menu list telling records that differ by mode apart). None, so the places stay as they are, for a definition read without its
    evidence (no setting holds its proof paths, proved.menu, which are evidence: camkit.definitions; or `rebuild`
    other than True: places_as_read said so of the definition as read, before the pass gave a few settings proof paths,
    False or why) or with no menu tree on this computer (a fresh clone, CI: the places are what is public of the menus).
    Once every place is found and every menu looked up, a row the camera tells from a row of its label beside it by
    its icon alone takes that icon's words in its label (`icons`: ROW_ICONS, camkit.placement.with_icons)."""
    return _places(doc, menus, hand, rebuild, icons)[0]


def icons_refusal(doc: dict, unused: list) -> None:
    """Refused, in plain words, where ROW_ICONS names a row no other row of its label stands beside in the group the
    entry names, in any menu of the tree (camkit.placement.with_icons' `unused`): a page order changed, or the entry
    is mistyped; its words would be written on no row, or on another."""
    if unused:
        raise hand_tables.Refused(f"{paths.shown(datafiles.hand_tables_file(definitions.key(doc)))}: ROW_ICONS names "
                                  f"{', '.join(map(repr, unused))}, but no row of the menu tree stands there beside another "
                                  "row of its label (in that group). Nothing was written: name each row as the menu tree "
                                  "holds it now (its tab, its top row's group, its labels, \"#n\" for the n-th), then run "
                                  "the command again.")


def say_fewer_menus(short: list, order: list = (), opened: list = ()) -> None:
    """On the console only (the tree is the mapper's own): how many settings, below how many top rows, are listed in
    fewer camera menus than their row stands in (camkit.placement.fewer_menus), and each row with the menus it lacks:
    the open work, seen at every pass, never a stop. Then, apart, the settings left out of a menu's count only because a
    row on their way opens nothing there (`opened`), one crawl's reading, so none of them goes unsaid."""
    def rows_of(items):
        rows = {}
        for _, tab, row, lack in items:
            n, missing = rows.get((tab, row), (0, []))
            rows[(tab, row)] = (n + 1, missing + [m for m in lack if m not in missing])
        return {k: (n, sorted(m, key=lambda x: list(order).index(x) if x in order else len(order))) for k, (n, m) in rows.items()}
    if short:
        rows = rows_of(short)
        print(f"menus: {len(short)} settings below {len(rows)} rows are listed in fewer menus than their row stands in: "
              "prove or crawl them there")
        for (tab, row), (n, missing) in sorted(rows.items()):
            print(f"  {tab} > {row}: {n} setting{'s' if n != 1 else ''}, not in {', '.join(missing)}")
    if opened:
        rows = rows_of(opened)
        print(f"menus: {len(opened)} settings below {len(rows)} rows are left out of a menu where a row on their way opens "
              "nothing (by one crawl): look at that row there if in doubt")
        for (tab, row), (n, where) in sorted(rows.items()):
            print(f"  {tab} > {row}: {n} setting{'s' if n != 1 else ''}, opens nothing in {', '.join(where)}, by one crawl")


def hand_unplaced(doc: dict, key: str, rows: list) -> str:
    """Why a HAND_PLACES entry placed nothing, in plain words: a key the definition does not hold (mistyped), a
    family's setting (camera.families: its column follows its record's copies, never a row given by hand), or a row
    the camera's menu tree lacks."""
    s = next((x for x in doc["settings"] if x["key"] == key), None)
    if s is None:
        return f"{key} is no setting of the definition (a mistyped key, or a record it does not hold): not placed"
    fams = [f["prefix"] for f in (doc.get("camera") or {}).get("families", []) if f.get("prefix")]
    fam = next((p for p in fams if (s.get("group") or "").startswith(p)), None)
    if fam:
        return (f"{key} ({s['name']}) is a setting of the family {fam!r} (camera.families), whose column follows its "
                "record's copies, never a row given by hand: not placed; take it out of HAND_PLACES")
    return (f"{key}'s row ({' | '.join(rows)}) is not in the camera's menu tree: not placed (its labels as the camera "
            "draws them, its tab first)")


def camera_menus(doc: dict, table: list) -> list | None:
    """The camera's menus (camera.menus) from its MENUS hand table (`table`, as writer/hand_tables.py reads it), each
    {name, modes[, main_tiles][, hover]} in the table's order; None for no table. Refused in plain words (hand_tables.
    Refused) where a menu's mode is none the camera section names (its memory sets' modes, its live mode's values), a
    mode is in two menus, a mode of the camera's live mode is in none (every position of its switch has its menu), a
    name is there twice, or main_tiles names no tile set of camera.main_tiles."""
    if not table:
        return None
    cam = doc.get("camera") or {}
    modes = set((cam.get("memory_sets") or {}).get("modes") or {}) | set(((cam.get("live_mode") or {}).get("modes") or {}).values())
    tiles = {t.get("name") for t in cam.get("main_tiles") or []}
    where = datafiles.hand_tables_file(definitions.key(doc))
    seen, names = {}, set()
    for menu in table:
        if menu["name"] in names:
            raise hand_tables._refused(where, f"MENUS names the menu {menu['name']!r} twice")
        names.add(menu["name"])
        for m in menu["modes"]:
            if m not in modes:
                raise hand_tables._refused(where, f"MENUS' {menu['name']!r} names the mode {m!r}, which the camera file "
                                                  f"names nowhere (its memory sets' and live mode's modes: {', '.join(sorted(modes)) or 'none'})")
            if m in seen:
                raise hand_tables._refused(where, f"MENUS puts the mode {m!r} in two menus, {seen[m]!r} and {menu['name']!r}")
            seen[m] = menu["name"]
        if "main_tiles" in menu and menu["main_tiles"] not in tiles:
            raise hand_tables._refused(where, f"MENUS' {menu['name']!r} names the tile set {menu['main_tiles']!r}, which "
                                              "camera.main_tiles does not hold")
    live = [m for m in dict.fromkeys(((cam.get("live_mode") or {}).get("modes") or {}).values()) if m not in seen]
    if live:
        raise hand_tables._refused(where, f"MENUS leaves the camera's mode {live[0]!r} without a menu (camera.live_mode "
                                          "names it): give it to the menu the camera shows in it")
    return [{f: menu[f] for f in MENU_FIELDS if f in menu} for menu in table]


def menus_named(doc: dict, menus: list | None) -> list | None:
    """The camera's menus for a definition whose places stay as they are and whose camera section came without its
    menus (rebuilt from the camera file, which never holds them): the MENUS table's (`menus`, camera_menus), public,
    where its settings name menus (row_menus, row_places), so no setting names a menu the definition lists none of;
    None where they name none. Refused in plain words where they name a menu the table does not."""
    named = {m for s in doc["settings"] for m in list(s.get("row_menus") or []) + list(s.get("row_places") or {})}
    if not named:
        return None
    lacking = sorted(named - {m["name"] for m in menus or []})
    if lacking:
        raise hand_tables.Refused(
            f"{definitions.key(doc)}: its settings name the camera menus {', '.join(map(repr, lacking))} (row_menus, "
            f"row_places), which {paths.shown(datafiles.hand_tables_file(definitions.key(doc)))}'s MENUS does not, and "
            "its camera section holds no menus. Nothing was written: name those menus in MENUS, or write where the "
            "menu tree is, then run the command again.")
    return menus


def with_menus(camera: dict, menus: list | None) -> dict:
    """The camera section with "menus" after "main_tiles" (last where it has none), or without it for no menus."""
    out = {k: v for k, v in camera.items() if k != "menus"}
    if not menus:
        return out
    at = list(out).index("main_tiles") + 1 if "main_tiles" in out else len(out)
    items = list(out.items())
    return dict(items[:at] + [("menus", menus)] + items[at:])


# the probe lines of the provers of an option's own row of boxes (kit/provers/optboxes_run.py's PROBES), in any run
# folder of the camera's: the order the camera draws those boxes in (camkit.placement.box_orders)
BOX_PROBES = "option_boxes.jsonl"


def box_orders(camera: str) -> dict:
    """The order the camera draws each option's own boxes in, from the probe lines in the camera's runs on this
    computer (camkit.placement.box_orders; BOX_PROBES): none without them, and the rows stay in the order the
    definition lists their settings."""
    lines = []
    for p in sorted((paths.runs_top() / camera).glob(f"*/{BOX_PROBES}")):
        lines += jsonl.read(p, bad="skip")
    return placement.box_orders(lines)


def menu_list(doc: dict) -> list | None:
    """The definition's "menu" (tab, group, label, order): the camera's top rows tab by tab, in its menu's order, from
    the camera's menu tree's Stills tabs (the mapper's own, private whole, camkit.datafiles), the tabs the definition
    has only (no My Menu); its labels as the tree holds them, the ones each setting's "row" begins with, and each
    group under the definition's name for it where the tree reads its icon as a letter. Nothing of the state the walk
    found the camera in: no row state, option or other mode's row; so two owners of the model get the same list. The
    numbering starts where the list's did (else at 1). None, so the list stays as written, with no menu tree on this
    computer (a fresh clone, CI), as the places do."""
    p = definitions.menu_tree_file(definitions.key(doc))
    if not p.exists():
        datafiles.say_no_menu_tree(p, NO_TREE)
        return None
    tree = datafiles.load_menu_tree(p)
    old = doc.get("menu") or []
    start = min((m["order"] for m in old), default=1)
    groups = {}
    for m in old:
        groups.setdefault(m["tab"], []).append(m["group"])
    out = []
    def _emit_children(node: dict, anc: list[str], tb_tab: str, group_name: str, cam_key: str) -> None:
        if node.get("kind") != "submenu" or node.get("options"):
            return
        if anc and placement.norm(anc[-1]) == "recognitiontarget":
            return
        for ch in node.get("children") or []:
            ch_label = " ".join(row_names.renamed((ch.get("label") or "",), cam_key)[-1].split())
            if not ch_label or ch_label.startswith("(") or ch.get("kind") == "panel":
                continue
            path = [*anc, ch_label]
            out.append({
                "tab": tb_tab,
                "group": group_name,
                "label": ch_label,
                "path": path,
                "order": start + len(out),
            })
            _emit_children(ch, path, tb_tab, group_name, cam_key)

    cam_key = definitions.key(doc)
    for tb in tree.get("tabs") or []:
        if tb["tab"] not in (doc.get("tabs") or []):
            continue
        for pg in tb.get("pages") or []:
            g = pg["group"]
            icon = [x for x in groups.get(tb["tab"], ()) if x != g and placement.norm(g)[1:] == placement.norm(x)]
            g = icon[0] if len(set(icon)) == 1 and g not in groups.get(tb["tab"], ()) else g
            for r in pg.get("rows") or []:
                # a top row's label as the camera draws it where the tree was written with an older one (camkit.row_names),
                # as each setting's "row" begins with it
                label = " ".join(row_names.renamed((r.get("label") or "",), cam_key)[-1].split())
                if label:
                    out.append({"tab": tb["tab"], "group": g, "label": label, "order": start + len(out)})
                    _emit_children(r, [label], tb["tab"], g, cam_key)
    return out or None


def with_menu(doc: dict) -> dict:
    """The definition with its "menu" rebuilt from the camera's menu tree (menu_list), in place; as it was without one."""
    got = menu_list(doc)
    if got is not None:
        doc["menu"] = got
    return doc


def camera_order(doc: dict) -> None:
    """Every setting's `order` derived anew from the camera's layout, and the settings[] array sorted by it (stable),
    so the definition's numbering and the array's own order both read as the camera's menus do, on every face the
    editor orders a list by (the flat list's group keys and its rows, the Search and Compare fallback, the entry for
    what the menus do not hold): the camera rows themselves (`row_at`, camkit.placement) this follows, never reshapes.

    A setting the definition places on a row of a tab it lists takes that row's rank: the distinct (tab, row_at)
    places numbered from 1 in the layout's order (the tab as doc["tabs"] lists the tabs, the row as row_at numbers
    it, the merged all-modes numbering of camkit.placement.merge_tops and the Help Guide's list), so the records of
    one camera row share one rank and a row no menu[] entry numbers (a page's own rows, a Movie-only row like Auto
    Slow Shutter) ranks where the camera has it, never on a fallback after the numbered ones. A family's settings
    (camera.families' prefixes) all take the rank of the row whose page their group is - the family_order rule ("Pic-
    ture Profile PP2" with Color/Tone's Picture Profile row: the top row their proofs went through, placed or not, a
    column the row never offers, PP7-PP9 on the a1 II, a page of it all the same), in the derived numbering - so the
    family's table sits inside that row's block and every column of the family shares one number, the tie
    camkit.placement.settings' columns keep their order by. A setting the layout numbers not (no row, or a row of a
    tab doc["tabs"] does not list, My Menu's) stays after every numbered row, in the relative order its `order` had,
    which the off-menu entry and the memories' own lists read; the writer derives the numbers on every write, from
    the public definition alone, so two runs give the same ones and the numbers mean nothing but their sequence."""
    settings = doc.get("settings") or []
    tabs = {t: i for i, t in enumerate(doc.get("tabs") or [])}

    def cam_key(s: dict) -> tuple | None:
        """A setting's place in the camera's layout: its tab's place, then its row_at; None where the layout numbers
        it not (no row, or a row of a tab the definition does not list)."""
        if menu_rows.placed(s):
            t = tabs.get(menu_rows.camera_tab(s))
            if t is not None:
                return (t, tuple(s["row_at"]))
        return None

    keys = [cam_key(s) for s in settings]
    ranks = {k: n for n, k in enumerate(sorted({k for k in keys if k is not None}), 1)}
    tops = {}                                  # (tab, norm(a row's first label)): that row's rank, the least
    for s, k in zip(settings, keys, strict=True):
        if k is not None:
            at = (menu_rows.camera_tab(s), menu_rows.norm(s["row"][0]))
            tops[at] = min(tops.get(at, ranks[k]), ranks[k])
    fams = [f["prefix"] for f in (doc.get("camera") or {}).get("families", []) if f.get("prefix")]

    menu_by_tab: dict = {}
    for m in doc.get("menu") or []:
        menu_by_tab.setdefault(m.get("tab"), []).append(m)
    fam_cache: dict = {}

    def family_rank(s: dict, p: str) -> int | None:
        """The rank of the row whose page a family setting's group is (the family_order row, in the derived
        numbering); None where the menu list names no row of it, or no placed setting's row bears it."""
        tab = s.get("tab")
        ck = (tab, p)
        if ck in fam_cache:
            return fam_cache[ck]
        row = max((m for m in menu_by_tab.get(tab, ()) if m["label"] != p and p.startswith(m["label"])),
                  key=lambda m: len(m["label"]), default=None)
        res = tops.get((row["tab"], menu_rows.norm(row["label"]))) if row else None
        fam_cache[ck] = res
        return res

    fam = {}                                   # a family setting's index: its family row's rank (None: no row)
    for i, s in enumerate(settings):
        p = next((f for f in fams if (s.get("group") or "").startswith(f)), None)
        if p:
            fam[i] = family_rank(s, p)
    tail = {o: len(ranks) + n for n, o in enumerate(sorted(
        {s.get("order", 0) for i, s in enumerate(settings) if keys[i] is None and fam.get(i) is None}), 1)}
    for i, s in enumerate(settings):
        s["order"] = fam[i] if fam.get(i) is not None else \
            ranks[keys[i]] if keys[i] is not None else tail[s.get("order", 0)]
    disp_order = {
        "Display All Info.": 0,
        "No Disp. Info.": 1,
        "No Disp. Info. exposure display": 2,
        "Histogram": 3,
        "Histogram exposure display": 4,
        "Level": 5,
        "Level exposure display": 6,
        "For viewfinder": 7,
        "Monitor Off": 8,
    }
    has_c6 = any((s.get("name") or "").endswith(": Custom Button 6") for s in settings)
    top_c1_c2 = doc.get("model") in ("ILCE-1M2", "ILCE-9M3", "ILCE-1")
    if has_c6:
        ck_order = {
            "Custom Button 1": 1, "Custom Button 2": 2, "Custom Button 3": 3,
            "Custom Button 4": 4, "Custom Button 5": 5, "Custom Button 6": 6,
            "Custom Button 7": 7,
            "Multi-Slc Center Btn": 10, "Center Button": 11, "Left Button": 12,
            "Right Button": 13, "Down Button": 14,
            "AEL Button": 20, "AF-ON Button": 21, "MOVIE Button": 22, "Fn Button": 23,
            "Focus Hold Button": 30,
        }
        dial_order = [
            "Front dial", "Rear Dial L", "Rear dial", "Rear Dial R",
            "Control Dial", "Control Wheel",
        ]
    elif top_c1_c2:
        ck_order = {
            "AEL Button": 1, "AF-ON Button": 2, "MOVIE Button": 3,
            "Custom Button 3": 4, "Fn Button": 5, "Custom Button 4": 6,
            "Multi-Slc Center Btn": 10, "Center Button": 11, "Left Button": 12,
            "Right Button": 13, "Down Button": 14,
            "Custom Button 1": 20, "Custom Button 2": 21,
            "Custom Button 5": 30,
            "Focus Hold Button": 40,
        }
        dial_order = [
            "Front dial", "Rear Dial L", "Rear dial", "Rear Dial R",
            "Control Dial", "Control Wheel",
        ]
    else:
        ck_order = {
            "AEL Button": 1, "AF-ON Button": 2, "Custom Button 1": 3,
            "Custom Button 3": 4, "Fn Button": 5, "Custom Button 4": 6,
            "Multi-Slc Center Btn": 10, "Center Button": 11, "Left Button": 12,
            "Right Button": 13, "Down Button": 14,
            "MOVIE Button": 20, "Custom Button 2": 21, "Button": 22,
            "Custom Button 5": 30,
            "Focus Hold Button": 40,
        }
        dial_order = [
            "Control Dial", "Front dial", "Rear Dial L", "Rear dial",
            "Rear Dial R", "Control Wheel",
        ]

    def _custom_key_sub_rank(s: dict) -> tuple[int, int]:
        name = s.get("name") or ""
        head, _, tail = name.partition(": ")
        suffix = tail if tail else name
        mode_rank = 1 if ("(Movie)" in head or ", movie)" in suffix) else 0
        if suffix in ck_order:
            return (mode_rank, ck_order[suffix])
        if suffix == "Separate M mode and other modes":
            return (mode_rank, 50)
        for di, dname in enumerate(dial_order):
            if suffix == dname or suffix.startswith(dname + " ("):
                sub = 1 if "other modes" in suffix else 0
                return (mode_rank, 51 + di * 2 + sub)
        return (mode_rank, 999)

    def _order_key(item):
        idx, s = item
        row = s.get("row") or []
        if row and row[0] == "DISP (Screen Disp) Set":
            suffix = (s.get("name") or "").split(": ", 1)[-1]
            return (s["order"], (0, disp_order.get(suffix, 99)), idx)
        if row and row[0] in ("Custom Key Setting", "Custom Key/Dial Set."):
            return (s["order"], _custom_key_sub_rank(s), idx)
        return (s["order"], (0, 0), idx)

    doc["settings"] = [s for _, s in sorted(enumerate(settings), key=_order_key)]   # deterministic camera order


def linked_refusal(doc: dict) -> str | None:
    """Why the camera's menus would show a row twice, in one plain sentence, or None: records of one name in one place
    (row, row_at, row_mode, under_option; no copy among them: the editor's linked records, a setting kept in several
    records that a proof writes together) carry equal row_menus and row_places, or row_menus apart (kept to their own
    modes' menus, camkit.placement.split_by_proofs and split_by_guide). Menus that overlap unequal, or equal menus with
    places that differ, would show the row twice in a menu."""
    rows = {}
    for s in doc.get("settings") or []:
        if s.get("row") and "row_menus" in s and not s.get("copy_of"):
            k = (s.get("name"), tuple(s["row"]), tuple(s.get("row_at") or []), s.get("row_mode"), s.get("under_option"))
            rows.setdefault(k, []).append(s)
    for ss in rows.values():
        for i, a in enumerate(ss):
            for b in ss[i + 1:]:
                ma, mb = a["row_menus"], b["row_menus"]
                if ma != mb and set(ma) & set(mb):
                    return (f"{a['key']} and {b['key']} ({a['name']}) are one row in the editor, but their row_menus "
                            f"overlap unequal ({', '.join(ma)} and {', '.join(mb)}): the row would show twice in "
                            f"{', '.join(m for m in ma if m in mb)}")
                if ma == mb and (a.get("row_places") or {}) != (b.get("row_places") or {}):
                    return (f"{a['key']} and {b['key']} ({a['name']}) are one row in the editor in the same menus, but "
                            "their row_places differ: the row would show twice there")
    return None


def main_tile_expert(doc: dict) -> tuple | None:
    """(page name, tile caption, setting) of the first Main tile whose own key (its keys, its memory_keys) is a setting
    shown in Expert mode only, or None. A fraction tile's two parts (numerator_key, denominator_key) are never one."""
    expert = {s["key"]: s for s in doc.get("settings") or [] if s.get("expert")}
    for page in (doc.get("camera") or {}).get("main_tiles") or []:
        for tile in page.get("tiles") or []:
            for k in list(tile.get("keys") or []) + list(tile.get("memory_keys") or []):
                if k in expert:
                    return page.get("name"), tile.get("caption"), expert[k]
    return None


def main_tile_refusal(doc: dict, why=None) -> str | None:
    """Why the camera's Main tiles cannot stand beside the definition's Expert marks, in one plain sentence, or None: a
    tile's own key (its keys, its memory_keys) is never a setting shown in Expert mode only, for the editor's Compare
    lists Main's settings among those shown outside Expert mode, and the tile would show what Compare lacks. A fraction
    tile's two parts (numerator_key, denominator_key) may be: the tile is the plain way to show them. The sentence says
    why the setting is Expert-only: `why` (a setting -> words), by default expert_why's (no My Menu or memory copy to
    judge by)."""
    hit = main_tile_expert(doc)
    if hit is None:
        return None
    name, caption, s = hit
    because = (why or expert_why)(s)
    return (f"the {name} page's tile {caption!r} shows {s['key']} ({s['name']}), which the definition shows in Expert "
            f"mode only{f' ({because})' if because else ''}, so the editor's Compare would lack it outside Expert mode")


def with_place(s: dict, place: dict, tabs=None) -> dict:
    """The setting with its place on the camera right after "order", and without one when it has none. With `tabs`
    (the definition's): a setting whose tab is none of them (a new camera's, named after its proof's submenu or
    nothing) takes the camera's tab and group from its place, as row_tab and row_group stand only where they differ."""
    if tabs is not None and s.get("tab") not in tabs and place.get("row_tab"):
        s = {**s, "tab": place["row_tab"], "group": place.get("row_group", s.get("group"))}
        place = {k: v for k, v in place.items() if k not in ("row_tab", "row_group")}
    out = {}
    for k, v in s.items():
        if k in PLACE_KEYS:
            continue
        out[k] = v
        if k == "order":
            out.update(place)
    return out if "order" in s else {**out, **place}


def pane_from_paths(s: dict, master: dict, rail: list) -> str | None:
    """The rail entry whose pane shows the setting, from its proof paths' own grammar (never a guess from a name or a
    tree's shape): a path whose row part is the screen's row and whose one choice is a rail entry ("Focus Area /
    Spot"). None unless every such path of the setting goes through one and the same rail entry and none is on the
    bare row (a record proved on the row itself, or through two entries, is no pane's own: the also-kept section
    keeps it)."""
    hits, bare = set(), False
    for p in placement.proof_paths(s):
        st = placement.steps(p)
        if [lab for how, lab in st if how != "/"] != (master.get("row") or []):
            continue
        if len(st) == len(master["row"]) + 1 and st[-1][0] == "/" and st[-1][1] in rail:
            hits.add(st[-1][1])
        else:
            bare = True
    return hits.pop() if len(hits) == 1 and not bare else None


def with_screens(doc: dict, panes: dict) -> None:
    """The definition's two-pane screens (the SCREEN_PANES hand table, {master key: {member key: pane label}}): each
    master takes "screen", each member proved off the rail its pane's label ("pane"), and each member proved through
    a rail entry takes its label from the evidence path's own grammar (pane_from_paths). The rail is the master's own
    option_tree's top level, so a master the definition lacks, one with no option_tree that fits its values, and a
    pane label no rail entry bears are each Refused in plain words; nothing is derived by heuristic: without the
    table's entry there is no screen here. A master the definition as read already marks "screen" whose rail is not
    here to rebuild (a run without the tree's proofs) keeps its fields as read, as a menu keeps the places the
    writer cannot rebuild; a fresh declaration of it is still Refused. A grammar pane needs the proof paths, and
    the paths are evidence: a public file alone (a fresh clone, CI) has none, so the panes such a file holds stay
    as read too, while the table's own entries are applied whatever the file holds."""
    if not panes:
        return
    where = paths.shown(datafiles.hand_tables_file(definitions.key(doc)))
    by_key = {s["key"]: s for s in doc["settings"]}

    def refuse(why: str, what: str):
        raise hand_tables.Refused(f"{where}: SCREEN_PANES {why}. Nothing was written: {what}, then run the command "
                                  "again.")

    def rail_of(master_key: str):
        m = by_key.get(master_key)
        if m is None:
            refuse(f"names {master_key} as a screen's master, which the definition has no setting of",
                   "correct the key")
        tree = menu_rows.option_tree(m)
        if tree is None and not m.get("screen"):
            refuse(f"names {master_key} as a screen's master, which holds no option_tree that fits its values: no "
                   "rail for its panes to name", "give the master its option_tree (writer/options.py)")
        return m, [n["label"] for n in tree] if tree is not None else None

    rails = {k: rail_of(k) for k in panes}
    if all(rail is None for _, rail in rails.values()):
        # no rail could be rebuilt here: every declared screen stays exactly as the definition reads
        for master_key in panes:
            print(f"SCREEN_PANES: {master_key}'s rail is not here to rebuild in this run (no option_tree fits its "
                  "values); its screen and pane fields kept as the definition reads")
        return
    # a master kept as read while another's rail rebuilds: its row's fields remembered before the strip and put back
    kept = [{k: s[k] for k in ("key", "screen", "pane") if k in s}
            for master_key, (_, rail) in rails.items() if rail is None
            for s in doc["settings"]
            if (s is by_key[master_key] or menu_rows.same_row(s, by_key[master_key]))
            and (s.get("screen") or s.get("pane"))]
    # a pane from the path grammar needs the paths, and the paths are evidence (a public file keeps the lean proof,
    # never its menu rows): a public file alone (a fresh clone, CI) can rebuild no grammar pane, so the panes it
    # holds stay exactly as read, as the menus keep the places the writer cannot rebuild; the table's own entries
    # are data and are applied whatever the file holds
    read_panes = {} if any((s.get("proved") or {}).get("menu") for s in doc["settings"]) else \
        {s["key"]: s["pane"] for s in doc["settings"] if s.get("pane")}
    fields = {}                                     # key -> {"screen": True} and/or {"pane": label}
    for master_key, members in panes.items():
        m, rail = rails[master_key]
        if rail is None:
            continue
        fields.setdefault(master_key, {})["screen"] = True
        for k, label in members.items():
            if k not in by_key:
                refuse(f"gives {master_key}'s pane {label!r} to {k}, which the definition has no setting of",
                       "correct the key")
            if label not in rail:
                refuse(f"gives {k} the pane {label!r}, which is no rail entry of {master_key}'s option_tree "
                       f"({', '.join(map(repr, rail))})", "correct the label")
            fields.setdefault(k, {})["pane"] = label
        for s in doc["settings"]:
            if s["key"] == master_key or s["key"] in fields or not menu_rows.same_row(s, m):
                continue
            label = pane_from_paths(s, m, rail)
            if label is not None:
                fields.setdefault(s["key"], {})["pane"] = label
    for old in kept:
        fields.setdefault(old["key"], {}).update({f: old[f] for f in ("screen", "pane") if f in old})
    for k, label in read_panes.items():
        if k in by_key:
            fields.setdefault(k, {}).setdefault("pane", label)
    # the table is validated above before anything is touched: a refusal leaves the doc exactly as it was.
    # the fields are this table's and the grammar's alone: what an earlier write put is rebuilt from them, so a
    # stale field on a record the table no longer names never survives
    for s in doc["settings"]:
        s.pop("screen", None)
        s.pop("pane", None)
    if fields:
        doc["settings"] = [_with_screen_fields(s, fields[s["key"]]) if s["key"] in fields else s
                           for s in doc["settings"]]


def _with_screen_fields(s: dict, add: dict) -> dict:
    """The setting with its screen fields right after its place block (the last of PLACE_KEYS it holds, else
    "order"): "screen" and "pane" are fields of where the camera shows it, and sit with the others."""
    anchor = next((k for k in reversed(PLACE_KEYS) if k in s), "order")
    out, done = {}, False
    for k, v in s.items():
        out[k] = v
        if not done and k == anchor:
            out.update(add)
            done = True
    if not done:
        out.update(add)
    return out


def from_data(doc: dict, rebuild: bool | str = None) -> dict:
    """_from_data, the definition's own camera placed (camkit.placement.placing): its ROW_NAMES rename the records' older
    row names whatever camera the kit works on, so another owner's clone gives the same definition (decision 16)."""
    try:
        camera = definitions.key(doc)
    except (KeyError, IndexError, TypeError, ValueError):
        camera = None
    with placement.placing(camera):
        return _from_data(doc, rebuild)


_MAG_RX = re.compile(r"^Separate Magnification X(\d+) (\d+)$")
_ISO_AUTO_RENAMES = (
    (re.compile(r"^ISO Auto Range Limit Min\b"), "ISO AUTO Minimum"),
    (re.compile(r"^ISO Auto MIN\b"), "ISO AUTO Minimum"),
    (re.compile(r"^ISO AUTO Max\b"), "ISO AUTO Maximum"),
    (re.compile(r"^ISO Auto MAX\b"), "ISO AUTO Maximum"),
)


def _set_place_field(s: dict, field: str, value) -> None:
    """Set `field` in canonical PLACE_KEYS position (right after order / existing place keys) without moving keys after help."""
    if field in s:
        s[field] = value
        return
    place_set = set(PLACE_KEYS)
    anchor = None
    for k in PLACE_KEYS:
        if k == field:
            break
        if k in s:
            anchor = k
    if anchor is None and "order" in s:
        anchor = "order"
    elif anchor is None and "group" in s:
        anchor = "group"
    rebuilt = {}
    inserted = False
    for k, v in s.items():
        if k == field:
            continue
        rebuilt[k] = v
        if k == anchor:
            rebuilt[field] = value
            inserted = True
    if not inserted:
        # fallback before any trailing non-place metadata if anchor absent
        out = {}
        for k, v in s.items():
            if not inserted and k not in place_set and k not in ("key", "area", "id", "name", "tab", "group", "order"):
                out[field] = value
                inserted = True
            out[k] = v
        if not inserted:
            out[field] = value
        rebuilt = out
    s.clear()
    s.update(rebuilt)


def _normalize_iso_and_enlarge(settings: list[dict], menus_rebuilt: bool = True) -> None:
    """Normalize cross-camera ISO AUTO naming/nesting and un-hijack Enlarge Screen submenu folders."""
    for s in settings:
        nm = s.get("name") or ""
        if nm == "Enlarge Screen Setting":
            s["name"] = "Enlarge Menu Scrn"
        elif _MAG_RX.match(nm):
            s["name"] = _MAG_RX.sub(r"Enlarge Screen: Magnification x\1.\2", nm)
        else:
            for rx, rep in _ISO_AUTO_RENAMES:
                if rx.match(nm):
                    s["name"] = rx.sub(rep, nm, count=1)
                    break

    # Link ISO AUTO Min. SS: automatic speed under ISO AUTO Min. SS = "Automatic (Slower to Faster)"
    min_ss_group = [s for s in settings if s.get("row") == ["ISO AUTO Min. SS"]]
    main_ss = next(
        (s for s in min_ss_group
         if any(isinstance(v, list) and len(v) > 1 and v[0] == 0 for v in (s.get("values") or ()))
         and any(isinstance(v, list) and len(v) > 1 and "1/" in str(v[1]) for v in (s.get("values") or ()))),
        None,
    )
    auto_ss = next(
        (s for s in min_ss_group
         if {str(v[1]).lower() for v in (s.get("values") or ()) if isinstance(v, list) and len(v) > 1}
         >= {"slower", "faster"}),
        None,
    )
    if main_ss is not None and auto_ss is not None:
        for pair in main_ss.get("values") or ():
            if isinstance(pair, list) and len(pair) > 1 and pair[0] == 0:
                pair[1] = "Automatic (Slower to Faster)"
        auto_ss["name"] = "ISO AUTO Min. SS: automatic speed"
        _set_place_field(auto_ss, "under_option", "Automatic (Slower to Faster)")
        if menus_rebuilt:
            for rp in (auto_ss.get("row_places") or {}).values():
                if isinstance(rp, dict) and rp.get("row") == ["ISO AUTO Min. SS"]:
                    rp["under_option"] = "Automatic (Slower to Faster)"

    # Un-hijack Enlarge Screen submenu children
    enlarge_host = next(
        (s for s in settings if s.get("row") == ["Enlarge Screen"] and len(s.get("row_at") or ()) == 1),
        None,
    )
    host_at0 = enlarge_host["row_at"][0] if enlarge_host is not None else None
    for s in settings:
        if s.get("row") == ["Enlarge Screen"] and len(s.get("row_at") or ()) == 1:
            at0 = s["row_at"][0]
            child_label, child_idx = ("Enlarge Menu Scrn", 0) if s.get("name") == "Enlarge Menu Scrn" else ("Magnification", 1)
            s["row"] = ["Enlarge Screen", child_label]
            s["row_at"] = [at0, child_idx]
            if menus_rebuilt:
                for rp in (s.get("row_places") or {}).values():
                    if isinstance(rp, dict) and rp.get("row") == ["Enlarge Screen"] and len(rp.get("row_at") or ()) == 1:
                        rp["row"] = ["Enlarge Screen", child_label]
                        rp["row_at"] = [rp["row_at"][0], child_idx]
    if enlarge_host is not None and host_at0 is not None:
        for s in settings:
            if s.get("name") == "Enlarge Menu Scrn" and "row" not in s:
                s["tab"] = enlarge_host.get("row_tab") or enlarge_host.get("tab") or "Setup"
                s["group"] = enlarge_host.get("row_group") or enlarge_host.get("group") or "Accessibility"
                _set_place_field(s, "row", ["Enlarge Screen", "Enlarge Menu Scrn"])
                _set_place_field(s, "row_at", [host_at0, 0])
                if menus_rebuilt and "row_menus" in enlarge_host:
                    _set_place_field(s, "row_menus", list(enlarge_host["row_menus"]))
                s.pop("expert", None)

    # Scope Shoot Mode records to the camera menu(s) they actually govern so Stills doesn't show S&Q/Time-lapse rows.
    if menus_rebuilt:
        for s in settings:
            if s.get("row") != ["Shoot Mode"]:
                continue
            rm = s.get("row_menus")
            if not isinstance(rm, list):
                continue
            nm = s.get("name") or ""
            want_menu = None
            if nm in ("Exposure mode (P/A/S/M)", "Shoot Mode / Stills"):
                want_menu = "Still"
            elif nm == "Exposure mode (Movie)":
                want_menu = "Movie"
            elif nm in (
                "S&Q Shoot Mode: Motion or Time-lapse",
                "Exposure mode (S&Q Motion)",
                "Exposure mode (time-lapse)",
                "Shoot Mode / Time-lapse",
            ):
                want_menu = "S&Q"
            if want_menu and want_menu in rm:
                s["row_menus"] = [want_menu]
                if isinstance(s.get("row_places"), dict):
                    s["row_places"] = {k: v for k, v in s["row_places"].items() if k == want_menu}
                    if not s["row_places"]:
                        s.pop("row_places", None)

    # Nest Reg. Flash Shooting Set sub-parameters under Shutter Speed Range and ISO (matching ILCE-7M5).
    flash_sub = {
        "Reg. Flash Shooting Set: Flash ISO": ("ISO", None, None),
        "Reg. Flash Shooting Set: ISO AUTO Min": ("ISO", 0, "ISO AUTO Minimum"),
        "Reg. Flash Shooting Set: ISO AUTO Max": ("ISO", 0, "ISO AUTO Maximum"),
        "Reg. Flash Shooting Set: Shutter Speed Min": ("Shutter Speed Range", 1, "Minimum Speed"),
        "Reg. Flash Shooting Set: Shutter Speed Max": ("Shutter Speed Range", 1, "Maximum Speed"),
    }
    for s in settings:
        spec = flash_sub.get(s.get("name") or "")
        if spec is None or s.get("row") != ["Reg. Flash Shooting Set"] or len(s.get("row_at") or ()) != 1:
            continue
        at0 = s["row_at"][0]
        head_lbl, head_idx, leaf_lbl = spec
        if head_idx is None:
            new_row = ["Reg. Flash Shooting Set", head_lbl]
            new_at_tail = [0]
        else:
            leaf_idx = 0 if "Min" in (s.get("name") or "") else 1
            new_row = ["Reg. Flash Shooting Set", head_lbl, leaf_lbl]
            new_at_tail = [head_idx, leaf_idx]
        s["row"] = new_row
        s["row_at"] = [at0, *new_at_tail]
        if menus_rebuilt:
            for rp in (s.get("row_places") or {}).values():
                if isinstance(rp, dict) and rp.get("row") == ["Reg. Flash Shooting Set"] and len(rp.get("row_at") or ()) == 1:
                    rp["row"] = list(new_row)
                    rp["row_at"] = [rp["row_at"][0], *new_at_tail]

    # Normalize White Balance fine-tune steps (A-B: 500, G-M: 250) and attach any missing under_option preset links.
    wb_master = next(
        (s for s in settings if s.get("row") == ["White Balance"] and not s.get("under_option") and s.get("values")),
        None,
    )
    wb_opt_labels = {}
    if wb_master is not None:
        for pair in wb_master.get("values") or ():
            if isinstance(pair, list) and len(pair) > 1:
                lab = str(pair[1])
                wb_opt_labels[lab.strip().lower()] = lab
        if "auto" in wb_opt_labels:
            wb_opt_labels.setdefault("awb", wb_opt_labels["auto"])
    wb_re = re.compile(r"^(?:WB fine-tune|(?:Preserved )?White Balance Adjustment)\s+(A-B|G-M)\b", re.I)
    for s in settings:
        nm = s.get("name") or ""
        mw = wb_re.match(nm)
        if not mw:
            continue
        axis = mw.group(1).upper()
        if s.get("range") in ([-7000, 7000], [-14000, 14000]) and s.get("step") in (None, 1):
            want_step = 500 if axis == "A-B" else 250
            if "step" in s:
                s["step"] = want_step
            else:
                rebuilt = {}
                for k, v in s.items():
                    rebuilt[k] = v
                    if k == "range":
                        rebuilt["step"] = want_step
                s.clear()
                s.update(rebuilt)
        if wb_opt_labels and s.get("row") == ["White Balance"]:
            tail = nm[mw.end():].strip()
            if tail.startswith("(") and tail.endswith(")"):
                inner = tail[1:-1].strip()
                cand = re.sub(r",\s*(?:stills|movie)$", "", inner, flags=re.I).strip()
            else:
                cand = re.sub(r"(?:\s+\((?:stills|movie)\)|\s+(?:Still|Movie)\s+Ver\d+)$", "", tail, flags=re.I).strip()
            matched_opt = wb_opt_labels.get(cand.lower())
            if matched_opt and s.get("under_option") != matched_opt:
                _set_place_field(s, "under_option", matched_opt)
            if matched_opt and isinstance(s.get("row_places"), dict):
                for rp in s["row_places"].values():
                    if isinstance(rp, dict) and rp.get("row") == ["White Balance"] and rp.get("under_option") != matched_opt:
                        rp["under_option"] = matched_opt

    # Repair corrupted C.Temp./Filter primary Kelvin labels (14 definitions) and normalize '2500K' -> '2500 K'.
    copies_by_primary: dict[str, list[dict]] = {}
    for s in settings:
        pri = s.get("copy_of")
        if isinstance(pri, str):
            copies_by_primary.setdefault(pri, []).append(s)
    kelvin_rx = re.compile(r"^\d{4}\s*K$", re.I)
    def norm_k(lbl: object) -> str:
        return re.sub(r"^(\d{4})\s*K$", r"\1 K", str(lbl).strip(), flags=re.I)

    for s in settings:
        nm_low = (s.get("name") or "").lower()
        if s.get("under_option") != "C.Temp./Filter" and "color temp" not in nm_low:
            continue
        vals = s.get("values") or []
        if len(vals) < 50:
            continue
        uniq = {str(p[1]) for p in vals if isinstance(p, list) and len(p) > 1}
        if len(uniq) == 1:
            for c in copies_by_primary.get(s["key"], ()):
                c_vals = c.get("values") or []
                if len(c_vals) != len(vals):
                    continue
                c_uniq = {str(p[1]).strip() for p in c_vals if isinstance(p, list) and len(p) > 1}
                if len(c_uniq) >= 50 and all(kelvin_rx.match(u) for u in c_uniq):
                    s["values"] = [[p[0], norm_k(p[1])] for p in c_vals]
                    c["values"] = [[p[0], norm_k(p[1])] for p in c_vals]
                    break
        elif len(uniq) >= 50 and all(kelvin_rx.match(u.strip()) for u in uniq):
            s["values"] = [[p[0], norm_k(p[1])] if isinstance(p, list) and len(p) > 1 else p for p in vals]

    # Re-home Draft Subject Recognition rows mis-placed under Setup > Manage Licenses.
    recog_host = next(
        (s for s in settings if s.get("row") == ["Recognition Target"] and len(s.get("row_at") or ()) == 1),
        None,
    )
    if recog_host is not None:
        recog_at0 = recog_host["row_at"][0]
        subj_map = {
            "human": ("Human", 11),
            "animal bird": ("Animal/Bird", 12),
            "animal/bird": ("Animal/Bird", 12),
            "animal": ("Animal", 13),
            "individual animal": ("Animal", 13),
            "individual": ("Animal/Bird", 12),
            "bird": ("Bird", 14),
            "individual bird": ("Bird", 14),
            "insect": ("Insect", 15),
            "car train": ("Car/Train", 16),
            "car/train": ("Car/Train", 16),
            "plane": ("Airplane", 17),
            "airplane": ("Airplane", 17),
        }
        param_idx_map = {
            "Recognition Priority Set.": 0,
            "Recognition Part": 1,
            "Tracking Shift Range": 2,
            "Tracking Persistence Lvl": 3,
            "Recognition Sensitivity": 4,
        }
        for s in settings:
            row = s.get("row") or []
            if len(row) < 2 or row[0] != "Manage Licenses" or row[1] not in param_idx_map:
                continue
            p_lbl = row[1]
            if p_lbl == "Recognition Priority Set.":
                subj_label, subj_idx = ("Animal/Bird", 12)
            else:
                mq = re.search(r"\(([^)]+)\)\s*$", s.get("name") or "")
                qual = re.sub(r"\s+", " ", mq.group(1).strip().lower()) if mq else ""
                subj_label, subj_idx = subj_map.get(qual, ("Auto", 10))
            new_row = ["Recognition Target", subj_label, p_lbl]
            new_at = [recog_at0, subj_idx, param_idx_map[p_lbl]]
            s["tab"] = recog_host.get("tab") or "Focus"
            s["group"] = recog_host.get("group") or "Subject Recognition"
            s.pop("row_tab", None)
            s.pop("row_group", None)
            s["row"] = new_row
            s["row_at"] = new_at
            if isinstance(s.get("row_places"), dict):
                for rp in s["row_places"].values():
                    if isinstance(rp, dict) and (rp.get("row") or [""])[0] == "Manage Licenses":
                        rp["row"] = list(new_row)
                        rp["row_at"] = list(new_at)
                        rp.pop("row_tab", None)
                        rp.pop("row_group", None)

    # Normalize Picture Profile Knee Point % steps (2.5% = 250) and strip bogus % scale/unit from Knee Slope [-5, 5].
    for s in settings:
        if not (s.get("group") or "").startswith("Picture Profile "):
            continue
        nm = s.get("name") or ""
        rng = s.get("range")
        if nm.startswith("Knee Manual Set Slope") and rng == [-5, 5]:
            s.pop("shown_as", None)
            if s.get("unit") == "%":
                s.pop("unit", None)
        elif (nm.startswith("Knee Manual Set Point") and rng == [7500, 10500]) or (
            nm.startswith("Knee Auto Set Max Point") and rng == [9000, 10000]
        ):
            if "step" in s:
                s["step"] = 250
            elif "range" in s:
                rebuilt = {}
                for k, v in s.items():
                    rebuilt[k] = v
                    if k == "range":
                        rebuilt["step"] = 250
                s.clear()
                s.update(rebuilt)

    # Disambiguate bare Time Code Preset / User Bit Preset part names (ascending record ID: H/M/S/F and byte 1..4).
    tc_parts = sorted(
        (s for s in settings if s.get("area") == "global" and s.get("row") == ["Time Code Preset"]),
        key=lambda x: x.get("id", 0),
    )
    if len(tc_parts) == 4:
        for s, part in zip(tc_parts, ("hours", "minutes", "seconds", "frames"), strict=True):
            if s.get("name") == "Time Code Preset":
                s["name"] = f"Time Code Preset: {part}"
    ub_parts = sorted(
        (s for s in settings if s.get("area") == "global" and s.get("row") == ["User Bit Preset"]),
        key=lambda x: x.get("id", 0),
    )
    if len(ub_parts) == 4:
        for s, idx in zip(ub_parts, (1, 2, 3, 4), strict=True):
            if s.get("name") == "User Bit Preset":
                s["name"] = f"User Bit Preset: byte {idx}"

    # Place unverified Draft Interval Shoot Func. numeric rows (Start Time, Interval, Number of Shots).
    iv_host = next(
        (s for s in settings if s.get("row") == ["Interval Shoot Func.", "Interval Shooting"] and len(s.get("row_at") or ()) == 2),
        None,
    )
    if iv_host is not None:
        iv_targets = (
            (("Interval Rec Shooting Start Time",), "Shooting Start Time", 1, "sec"),
            (("Interval Rec Shooting Interval",), "Shooting Interval", 2, "sec"),
            (("Interval Rec Number OF Shots", "Interval Rec Number Of Shots"), "Number of Shots", 3, "shots"),
        )
        found_iv = []
        for names, leaf, pos, unit in iv_targets:
            cand = next(
                (
                    s for s in settings
                    if "row" not in s
                    and s.get("name") in names
                    and (s.get("proved") or {}).get("evidence_tier") == "unverified"
                ),
                None,
            )
            if cand is not None:
                found_iv.append((cand, leaf, pos, unit))
        if len(found_iv) == 3:
            at0 = iv_host["row_at"][0]
            for s in settings:
                r = s.get("row") or []
                ra = s.get("row_at")
                if r and r[0] == "Interval Shoot Func." and isinstance(ra, list) and len(ra) >= 2 and ra[1] >= 1:
                    ra[1] += 3
                if menus_rebuilt and isinstance(s.get("row_places"), dict):
                    for rp in s["row_places"].values():
                        rr = rp.get("row") or [] if isinstance(rp, dict) else []
                        rpa = rp.get("row_at") if isinstance(rp, dict) else None
                        if rr and rr[0] == "Interval Shoot Func." and isinstance(rpa, list) and len(rpa) >= 2 and rpa[1] >= 1:
                            rpa[1] += 3
            for s, leaf, pos, unit in found_iv:
                s["tab"] = iv_host.get("row_tab") or iv_host.get("tab") or "Shooting"
                s["group"] = iv_host.get("row_group") or iv_host.get("group") or "Drive Mode"
                _set_place_field(s, "row", ["Interval Shoot Func.", leaf])
                _set_place_field(s, "row_at", [at0, pos])
                if menus_rebuilt and "row_menus" in iv_host:
                    _set_place_field(s, "row_menus", list(iv_host["row_menus"]))
                if "unit" not in s:
                    s["unit"] = unit
                s.pop("expert", None)

    # Place unverified Draft BULB Timer Settings > Exposure Time beside BULB Timer where the body has the menu.
    bulb_host = next(
        (s for s in settings if s.get("row") == ["BULB Timer Settings", "BULB Timer"] and len(s.get("row_at") or ()) == 2),
        None,
    )
    if bulb_host is not None and not any(s.get("row") == ["BULB Timer Settings", "Exposure Time"] for s in settings):
        bulb_cand = next(
            (
                s for s in settings
                if "row" not in s
                and s.get("name") in ("Bulb Exposure Time", "Bulb Exposure Time Setting")
                and (s.get("proved") or {}).get("evidence_tier") == "unverified"
            ),
            None,
        )
        if bulb_cand is not None:
            bulb_cand["tab"] = bulb_host.get("row_tab") or bulb_host.get("tab") or "Exposure/Color"
            bulb_cand["group"] = bulb_host.get("row_group") or bulb_host.get("group") or "Exposure"
            _set_place_field(bulb_cand, "row", ["BULB Timer Settings", "Exposure Time"])
            _set_place_field(bulb_cand, "row_at", [bulb_host["row_at"][0], 1])
            if menus_rebuilt and "row_menus" in bulb_host:
                _set_place_field(bulb_cand, "row_menus", list(bulb_host["row_menus"]))
            if "unit" not in bulb_cand:
                bulb_cand["unit"] = "sec"
            bulb_cand.pop("expert", None)

    # Place unverified Draft Cinema Line File Settings > Reel Number right after Camera ID.
    cam_id_host = next(
        (s for s in settings if s.get("row") == ["File Settings", "Camera ID"] and len(s.get("row_at") or ()) == 2),
        None,
    )
    if cam_id_host is not None and not any(s.get("row") == ["File Settings", "Reel Number"] for s in settings):
        reel_cand = next(
            (
                s for s in settings
                if "row" not in s
                and s.get("name") == "Xavcs File Name Reel Number"
                and (s.get("proved") or {}).get("evidence_tier") == "unverified"
            ),
            None,
        )
        if reel_cand is not None:
            at0, at1 = cam_id_host["row_at"][0], cam_id_host["row_at"][1]
            for s in settings:
                r = s.get("row") or []
                ra = s.get("row_at")
                if r and r[0] == "File Settings" and isinstance(ra, list) and len(ra) >= 2 and ra[1] > at1:
                    ra[1] += 1
                if menus_rebuilt and isinstance(s.get("row_places"), dict):
                    for rp in s["row_places"].values():
                        rr = rp.get("row") or [] if isinstance(rp, dict) else []
                        rpa = rp.get("row_at") if isinstance(rp, dict) else None
                        if rr and rr[0] == "File Settings" and isinstance(rpa, list) and len(rpa) >= 2 and rpa[1] > at1:
                            rpa[1] += 1
            reel_cand["name"] = "Reel Number"
            reel_cand["tab"] = cam_id_host.get("row_tab") or cam_id_host.get("tab") or "Shooting"
            reel_cand["group"] = cam_id_host.get("row_group") or cam_id_host.get("group") or "File"
            _set_place_field(reel_cand, "row", ["File Settings", "Reel Number"])
            _set_place_field(reel_cand, "row_at", [at0, at1 + 1])
            if menus_rebuilt and "row_menus" in cam_id_host:
                _set_place_field(reel_cand, "row_menus", list(cam_id_host["row_menus"]))
            reel_cand.pop("expert", None)


def _from_data(doc: dict, rebuild: bool | str = None) -> dict:
    """The parts of a definition the kit takes from data/ alone, whatever the runs hold: the format and the camera
    section, the memory copies named from it, the project's own help, the menu list (with_menu) and each setting's
    place on the camera's menus; and the kit's own rules over it, the Expert marks, the photographer's words (with_plain_words), each note tidy (with_tidy_note) and its evidence apart (shown in
    Expert mode only), no setting's old `observed` (without_observed: it held the owner's own settings), and no mark on
    the values no option was seen to write (without_held), and no list of the records a proof wrote together
    (without_written_with: it told how the camera was set).
    The camera's menus (camera.menus from the MENUS table, each setting's row_menus and row_places) are rebuilt only
    where the places are (places: the menu tree and the proof paths here); elsewhere (a fresh clone, CI) they stay
    exactly as the definition has them, what the writer cannot rebuild left untouched. A grey_in, inactive_if or
    inactive_when out of camkit.grey_rules' shapes (a mode the row's menus do not serve, a rule on the live-mode record)
    stops it, nothing written. `rebuild`: places_as_read of the
    definition as the pass read it, before its proofs (definition_update.main and the plain pass give it), else of `doc`.
    main() ends the same way, so on the committed data this gives the committed definition."""
    rebuild = places_as_read(doc) if rebuild is None else rebuild
    had_row = {s["key"] for s in doc["settings"] if "row" in s}          # the rows the definition holds as read
    was = {"settings": [{k: s[k] for k in ("key", "name", "row_menus") if k in s} for s in doc["settings"]]}
    kept = (doc.get("camera") or {}).get("menus")          # the definition's own, for a write that cannot rebuild them
    doc = with_menu(with_camera(doc))
    tables = hand_tables.load(definitions.key(doc), evidence=False)       # the public tables: MENUS, HAND_PLACES
    menus = camera_menus(doc, tables.MENUS)
    without_observed(doc, say=False)
    without_held(doc)
    without_written_with(doc)
    mirror_names(doc)
    own_help(doc)
    doc["layouts"] = [with_evidence_apart(with_tidy_note(lay)) for lay in doc["layouts"]]
    from . import hand_facts
    found, menus_deferred = _places(doc, menus and tables.MENUS, {k: [e["row"]] for k, e in tables.HAND_PLACES.items()}, rebuild,
                                    tables.ROW_ICONS)
    if (found is None or menus_deferred) and kept is None:
        kept = menus_named(doc, menus)
    if "camera" in doc:
        doc["camera"] = with_menus(doc["camera"], menus if (found is not None and not menus_deferred) else kept)
    slots, mirror = mymenu_slots(doc), mirror_of(doc)
    doc_tier = definitions.doc_evidence_tier(doc)
    if isinstance(doc.get("provenance"), dict) and doc_tier != "unverified":
        doc["provenance"] = {
            k: v for k, v in doc["provenance"].items() if k not in ("bundle_sha256", "bundle_sri")
        }
    overrides = getattr(tables, "SETTING_OVERRIDES", None) or {}
    if overrides:
        for s in doc["settings"]:
            fix = overrides.get(s["key"])
            if isinstance(fix, dict) and definitions.is_camera_proved_setting(s, doc_tier):
                pub_fix = hand_facts.public_fix(fix)
                skip_place_fields = "row" in s and bool(s.get("tab")) and pub_fix.get("tab") == ""
                for field in ("name", "tab", "group", "range", "unit", "modes", "note"):
                    if skip_place_fields and field in ("tab", "group"):
                        continue
                    if field in pub_fix and pub_fix[field] is not None:
                        s[field] = json.loads(json.dumps(pub_fix[field]))
    names = sorted({s["name"] for s in doc["settings"]}, key=len, reverse=True)

    def placed(s):
        if found is None:
            return s
        if s["key"] not in found and "menu" not in (s.get("proved") or {}) and s["key"] not in tables.HAND_PLACES:
            p = s.get("proved")
            tier = (p.get("evidence_tier") if isinstance(p, dict) else None) or doc_tier
            if tier == "unverified":
                return s
        return with_place(s, found.get(s["key"], {}), doc.get("tabs") or ())
    by_hand = frozenset(tables.HAND_PLACES)
    tile_keys = frozenset(
        k
        for page in (doc.get("camera") or {}).get("main_tiles") or []
        for tile in page.get("tiles") or []
        for k in list(tile.get("keys") or []) + list(tile.get("memory_keys") or [])
    )
    pre_expert = [placed(with_plain_words(with_evidence_apart(with_tidy_note(s)), names))
                  for s in doc["settings"]]
    _normalize_iso_and_enlarge(pre_expert, menus_rebuilt=(found is not None and not menus_deferred))
    doc["settings"] = [with_scalar(with_expert(s, slots, mirror, by_hand, tile_keys))
                       for s in pre_expert]
    with_screens(doc, tables.SCREEN_PANES)          # the two-pane screens: "screen" on the master, "pane" on its members
    if getattr(tables, "GROUP_NAMES", None):
        hand_facts.group_names(doc, tables.GROUP_NAMES)
    camera_order(doc)                               # each setting's `order` from the camera's layout, the array sorted by it
    say_lost_menus(lost_menus(was, doc))          # a write refuses it unless told the count (lost_refusal)
    why = linked_refusal(doc)
    if why:
        raise hand_tables.Refused(f"{definitions.key(doc)}: {why}. Nothing was written: prove the row in the mode of each "
                                  "menu the records share, or give them rows by hand (HAND_PLACES), then run the "
                                  "command again.")
    grey = grey_rules.problems(doc) + grey_rules.reference_problems(doc)  # GREY_RULES: modes, menus, blocker refs
    if grey:
        raise hand_tables.Refused(f"{definitions.key(doc)}: {'; '.join(grey[:6])}"
                                  f"{f' (and {len(grey) - 6} more)' if len(grey) > 6 else ''}. Nothing was written: "
                                  "correct those GREY_RULES entries (docs/DATA_CONTRACTS.md, \"When the camera greys a "
                                  "row\"), then run the command again.")
    hit = main_tile_expert(doc)
    if hit is not None:
        s = hit[2]
        word = MAPPING_WORDS.search(s["name"])
        if s["key"] in had_row and "row" not in s and word:
            # the row went in this write: no proof path of it is here, or its paths reach no row of today's menu tree; the
            # camera file is not the cause
            gone = ("its proof paths reach no row of the menu tree here (the tree changed since its place was written)"
                    if placement.proof_paths(s) else "no proof path of it is here to place it")
            why = main_tile_refusal(doc, lambda x: (
                f"it has no row in this write, for {gone}, and on no row its name's {word.group(0)!r} reads as a word of "
                "how the kit found the record"))
            what = ("crawl or prove that row again, so a path of it reaches a row of the tree" if placement.proof_paths(s)
                    else "write where the definition's evidence is (its proof paths place the setting), or prove that row again")
            raise hand_tables.Refused(f"{definitions.key(doc)}: {why}. Nothing was written: {what}, then run the command "
                                      "again.")
        because = expert_why(s, slots, mirror, by_hand)
        why = main_tile_refusal(doc, lambda x: because)
        if (because or "").startswith(NO_ROW):
            what = ("take the key off the tile in the camera file, or prove the setting through its row on the camera or "
                    "give it a plain name (SETTING_OVERRIDES)")
        else:
            what = ("take the key off the tile in the camera file: a tile shows the photographer's own setting, never a "
                    "copy, a place or a working record of it")
        raise hand_tables.Refused(f"{paths.shown(definitions.camera_file(definitions.key(doc)))}: {why}. Nothing was "
                                  f"written: {what}, then run the command again.")
    return doc


def text(doc: dict) -> str:
    """A definition's public file as definitions.write writes it (lean: its evidence apart, camkit.definitions)."""
    return definitions.text(doc)


def reset_refusal(doc: dict) -> str | None:
    """Why the camera's public reset file (data/<model>_fw<fw>/settings_reset_<model>_fw<fw>.json) must not be
    rewritten, in plain words naming the command that makes it lean (camkit.datafiles.not_lean_words), or None: it is
    lean, or there is none."""
    p = datafiles.reset_file(definitions.key(doc))
    if not p.exists():
        return None
    why = datafiles.reset_not_lean(datafiles.read_reset(p))
    return datafiles.not_lean_words(p, why) if why else None


def reset_names(doc: dict, write: bool) -> int:
    """data/<model>_fw<fw>/settings_reset_<model>_fw<fw>.json's setting names and tabs refreshed from the definition by
    key, nothing else in it touched (a setting renamed in SETTING_OVERRIDES reads the same there): the definition is where a
    name or tab is corrected. The public file is the reset file's one source, written and edited by the mapper by hand
    (camkit.datafiles); the kit keeps no private half of it. Written with write, and only when a name or tab differs;
    a file that is not lean is never rewritten: with write that stops (datafiles.Refused, before anything is written:
    reset_refusal), without it is said, both in words that say to make it lean by hand (datafiles.not_lean_words).
    Returns how many names and tabs differ."""
    p = datafiles.reset_file(definitions.key(doc))
    if not p.exists():
        return 0
    why = reset_refusal(doc)
    if why:
        if write:
            raise datafiles.Refused("nothing written: " + why)
        print(f"note: {why}")
        return 0
    reset = datafiles.read_reset(p)
    names = {s["key"]: s for s in doc["settings"]}
    n = 0
    for k, r in (reset.get("records") or {}).items():
        for f in ("name", "tab"):
            if k in names and f in names[k] and r.get(f) != names[k][f]:
                r[f], n = names[k][f], n + 1
    if n and write:
        datafiles.write_reset(p, reset)
        print(f"wrote {paths.shown(p)}: {n} setting names and tabs from the definition")
    elif n:
        print(f"{paths.shown(p)}: {n} setting names and tabs differ from the definition (--write writes them)")
    return n


def lost_menus(old: dict, new: dict) -> list:
    """[(key, name, [the camera menus it no longer lists])] of each setting the definition `old` lists in a camera menu
    (row_menus) that `new` no longer lists it in, in old's order: a menu tree not rebuilt for a change in how the kit
    reads it, a proof gone, a row a later scan names otherwise. A setting `new` lacks is no loss of a menu."""
    now = {s["key"]: set(s.get("row_menus") or ()) for s in new.get("settings") or []}
    return [(s["key"], s.get("name") or "", [m for m in s["row_menus"] if m not in now[s["key"]]])
            for s in old.get("settings") or [] if s.get("row_menus") and s["key"] in now
            and any(m not in now[s["key"]] for m in s["row_menus"])]


def say_lost_menus(lost: list) -> None:
    """On the console: how many settings lose a camera menu they listed, then each with the menus it loses."""
    if lost:
        print(f"menus: {len(lost)} settings no longer listed in a camera menu they listed before (the menus lost):")
        for k, name, menus in lost:
            print(f"  {k} {name[:60]}: {', '.join(menus)}")


ACCEPT_LOST = "--accept-lost-menus"


def lost_refusal(target, doc: dict, accepted=None) -> str | None:
    """Why the definition `doc` must not be written over the one at `target`, in plain words, or None: it would list
    settings in fewer camera menus than the definition there does (lost_menus), unless the run acknowledges exactly
    that many (`accepted`: kit/definition_update.py's --accept-lost-menus N, a number so no steps file passes it by habit).
    The words carry the rows themselves, grouped by row and the menus lost as the fewer-menus print groups them, and
    give the flag only after what must be decided first: most often the menu tree was not rebuilt."""
    if not Path(target).exists():
        return None
    old = definitions.load_public(target)
    lost = lost_menus(old, doc)
    if not lost or accepted == len(lost):
        return None
    by_key = {s["key"]: s for s in old["settings"]}
    rows = {}
    for k, _, menus in lost:
        s = by_key[k]
        at = (s.get("row_tab") or s.get("tab") or "Other", " > ".join(s.get("row") or []) or "(no row)", tuple(menus))
        rows[at] = rows.get(at, 0) + 1
    said = "".join(f"\n  {tab} > {row}: {n} setting{'s' if n != 1 else ''}, no longer in {', '.join(menus)}"
                   for (tab, row, menus), n in sorted(rows.items()))
    return (f"{paths.shown(target)}: {len(lost)} settings would no longer be listed in a camera menu they list now:{said}\n"
            "Nothing was written. Most often this means the camera's menu tree was not rebuilt with this kit: stop here, "
            "rebuild it (kit/tools/menu_tree.py, each mode as the pass's steps say) and run the command again. Only if "
            "you have looked at each row above and mean those settings to leave those menus (a reading of the camera that "
            f"changed on purpose), run it again with {ACCEPT_LOST} {len(lost)}.")


def refuse_before_writing(target, doc: dict, accept_stale: bool = False, taken_out=(), accept_lost=None) -> None:
    """Every refusal of a definition's write, before anything is written: evidence that went stale in this run's
    reading (definitions.stale_refusal; accept_stale writes all the same, the evidence kept aside), a definition
    that lacks the evidence its evidence file holds (definitions.check_write), but what the writer took out on purpose
    and said (`taken_out`), and a definition that would list settings in fewer camera menus than the one there
    (lost_refusal, unless `accept_lost` names their count)."""
    why = None if accept_stale else definitions.stale_refusal(definitions.newly_stale(doc, target), target)
    if why:
        raise definitions.StaleStop(why)
    why = lost_refusal(target, doc, accept_lost)
    if why:
        raise SystemExit(why)
    definitions.check_write(target, doc, taken_out)


def write_definition(target, doc: dict, accept_stale: bool = False, reset: bool = True, taken_out=(), accept_lost=None) -> None:
    """The definition `doc` written to `target`, its refusals first (refuse_before_writing, and with reset the reset
    file's: reset_refusal), then (reset) the reset file's names and tabs from it, then the definition itself: no
    refusal arrives after a file was written. `taken_out`: evidence the writer took out on purpose (check_write);
    `accept_lost`: how many settings may lose a camera menu (lost_refusal)."""
    refuse_before_writing(target, doc, accept_stale, taken_out, accept_lost)
    if reset:
        why = reset_refusal(doc)
        if why:
            raise datafiles.Refused("nothing written: " + why)
        reset_names(doc, True)
    definitions.write(target, doc, taken_out)


def say_stale(target) -> None:
    """The one line about the evidence file's "stale" section after a write, when it has one (stale_summary)."""
    line = definitions.stale_summary(target)
    if line:
        print(line)


def refresh_from_data(write: bool, accept_stale: bool = False, accept_lost=None) -> None:
    """--from-data: every definition's parts from data/, shown, and written with --write: each definition read whole
    (its private evidence put back, where this computer has it), its public file and its evidence written apart. Every
    definition is checked before any is written (its camera's private files still in data/, its stale evidence, its
    evidence guard and its reset file: refuse_before_writing, reset_refusal), so a refusal for one never leaves another
    written."""
    planned = []
    for p, doc in definitions.every():
        if write:                                    # before from_data, which would read past a tree left in data/
            datafiles.stop_if_left(definitions.key(doc), "kit/definition_update.py --from-data --write")
        new = from_data(json.loads(json.dumps(doc)))
        ev = definitions.evidence_path(p)
        pub, evidence = definitions.split(new)
        same_ev = not definitions.has_evidence(evidence) and not ev.exists() or \
            ev.exists() and json.dumps(evidence, indent=1) == ev.read_text(encoding="utf-8")
        same = text(new) == p.read_text(encoding="utf-8") and same_ev
        planned.append((p, new, ev, same))
    if write:
        for p, new, _ev, same in planned:            # every refusal, for every definition, before anything is written
            if not same:
                refuse_before_writing(p, new, accept_stale, accept_lost=accept_lost)
            why = reset_refusal(new)
            if why:
                raise datafiles.Refused("nothing written: " + why)
    for p, new, ev, same in planned:
        reset_names(new, write)
        if same:
            print(f"{p.relative_to(ROOT).as_posix()}: current")
        elif write:
            definitions.write(p, new)
            print(f"wrote {p.relative_to(ROOT).as_posix()} (its evidence in {paths.shown(ev)})")
        else:
            print(f"{p.relative_to(ROOT).as_posix()}: its parts from data/ differ (--write writes them)")
        if write:
            say_stale(p)
