"""The parts of a definition the kit takes from data/ alone, whatever the runs hold (kit/definition_update.py --from-data):
the format and the camera section, the memory copies named from it, the project's own help, each setting's place on the
camera's menus and its menu list, the Expert marks, the photographer's words, and each note tidy with its evidence apart. On the
committed data it gives the committed definitions byte for byte (kit/tests/test_definitions.py)."""
import contextlib
import contextvars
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
    if re.search(r"\bcopy(?:\s+\d+)?\)$", s["name"]):
        return "a copy by its name, which the camera writes with its main setting"
    if mirror_place(s["key"], mirror or {})[0] is not None:
        return "a field of the memories' live copy, which each memory set holds on its own"
    unproved = (s.get("proved") or {}).get("unproved_reason")
    if isinstance(unproved, dict) and unproved.get("kind") == "state":
        return "an internal camera state record rather than a menu option"
    if isinstance(unproved, dict) and unproved.get("kind") == "not_on_camera" and "row" not in s:
        return "a firmware record for an option or parameter this camera's menu does not offer"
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
    if "(remembered)" in lower_name and not s.get("under_option"):
        return "a remembered companion state record"
    if "(menu choice)" in lower_name:
        return "an internal menu-choice companion mirror record"
    if name in (
        "Shooting family (stills / movie / S&Q / time-lapse)",
        "Shooting family (stills / movie / time-lapse)",
        "S&Q Motion or Time-lapse active",
    ):
        return "a duplicate shooting family or S&Q active flag"
    if "alt numbering" in lower_name:
        return "an internal alternate-numbering duplicate record"
    if "(x1000)" in lower_name:
        return "a duplicate focus-box size record in thousandths"
    if lower_name.endswith((" never set", " not set")):
        return "an internal playback-filter never-set flag"
    if name.startswith("Extern Timecode ") or ("holds a " in lower_name and " flag)" in lower_name):
        return "an internal firmware validity, external-timecode mirror, or composite flag record"
    if s.get("key") not in tile_keys:
        if "Recall Custom hold 4" in (s.get("row") or ()) or (
            (s.get("row") or [""])[0] == "Reg. Custom Shoot Set"
            and s.get("count") == 4
            and s.get("index") == 3
        ):
            return "an internal 4th Recall Custom hold working-copy slot not offered on the 3-slot camera menu"
        if "is valid rating" in lower_name and "selecting" in lower_name:
            return "an internal playback-filter validity mirror record"
        if re.search(r"\bver5\d\d\b", lower_name) and not lower_name.startswith("shooting touch function "):
            return "an internal firmware-version migration copy record"
        if (
            lower_name.startswith("autofocus area contrast detect af")
            or lower_name.startswith("contrast-detect af")
        ) and not s.get("copy_of"):
            return "a contrast-detect AF working-area companion record"
        if lower_name == "drive mode cont. shooting limited":
            return "an internal continuous-shooting limit state flag"
        if name in ("Shoot Mode Switch Position", "Shoot Mode (Option)"):
            return "an internal switch-position or duplicate Shoot Mode companion record"
        if name == "Shoot Mode Dial Position" and "row" not in s:
            return "an unused mode-dial position record on a camera without a physical mode dial"
        if (
            name in ("Shoot Mode", "Shoot Mode (Menu)")
            and len(s.get("values") or ()) == 25
            and (s.get("proved") or {}).get("evidence_tier") == "unverified"
            and "Movie" not in (s.get("row_menus") or ())
            and "S&Q" not in (s.get("row_menus") or ())
        ):
            return "a 25-code combined multi-mode Shoot Mode mirror superseded by per-mode Shoot Mode rows"
    if s.get("key") not in tile_keys and re.search(r"\(0x[0-9a-f]{4}\)$", lower_name):
        return "a duplicate companion record disambiguated by its raw hex record address"
    if "row" not in s and "row_places" not in s and s.get("key") not in tile_keys:
        if name in ("DISP Mode", "Finder DISP Mode", "Playback DISP Mode", "Lock Operation Parts: locked now"):
            return "a live button-toggled display or lock state record with no camera menu row"
        if name == "AF Area Registration On, Fn held on the shooting screen" or (
            s.get("group") == "Focus Area"
            and ("focus box" in lower_name or "focus point" in lower_name or "(af area reg.):" in lower_name)
        ):
            return "an unplaced Focus Area or AF Area Registration coordinate/box working record"
        if (
            (s.get("proved") or {}).get("evidence_tier") == "unverified"
            and s.get("tab") != "My Menu"
            and not (s.get("group") or "").startswith(("Picture Profile ", "Creative Look "))
        ):
            return "an unplaced dormant record on an unverified draft definition"
    word = MAPPING_WORDS.search(s["name"]) if "row" not in s or s.get("key") in hand else None
    if word:
        return (f"{NO_ROW}{' but one given by hand' if 'row' in s else ''}, and its name holds {word.group(0)!r}, a word "
                "of how the kit found the record")
    # how the record's meaning was found ("source") is evidence (camkit.definitions): a definition read without its
    # evidence keeps the mark it has for this last rule
    if ("row" not in s and s.get("key") not in tile_keys and bool(s.get("expert"))
            and (s.get("proved") or {}).get("evidence_tier") == "unverified"):
        return "marked Expert-only by an unverified draft definition with no camera row"
    if name.startswith("IS Valid Copy Target Image Rating "):
        return None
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
CAMERA_FILE_ONLY = ("_comment", "$schema", "save_load_excluded", "not_by_file", "proving", "blockers", "partial")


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
        raw_cam = read_json(cam)
        camera = strip_camera_only(raw_cam)
        doc = dict(doc, camera=camera)
        if raw_cam.get("partial") is True:
            prov = dict(doc.get("provenance") or {})
            prov["evidence_tier"] = "mixed"
            prov.pop("bundle_sha256", None)
            prov.pop("bundle_sri", None)
            doc["provenance"] = prov
    # the file names its JSON Schema (schemas/), so editors and check-jsonschema validate it
    return {"$schema": definitions.SCHEMA_REF, "definition_format": definitions.FORMAT,
            **{k: v for k, v in doc.items() if k not in ("$schema", "definition_format")}}


def own_help(doc: dict) -> int:
    """The project's own help (data/<model>_fw<fw>/help_<model>_fw<fw>.json) in place of whatever help the settings
    held; how many got some. A file there that says it is for another camera (another model, or another firmware of
    this one) or names none is refused (help_files.read says why), and the definition gets no help: it only ever
    carries its own camera's."""
    help_files.taken(doc)
    help_files.take_menu_guides(doc)
    hp = help_files.own_path(doc)
    n = help_files.put(doc, help_files.read(hp, doc))
    help_files.put_menu_guides(doc, help_files.read_menu_guides(hp, doc))
    return n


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


PLACE_KEYS = ("row", "row_at", "under_option", "row_tab", "row_group", "row_mode", "row_menus", "row_places", "also_rows", "row_icons")
# what a definition written without the camera's menu tree keeps (places, menu_list), said once (a fresh clone, CI)
NO_TREE = "the definition's menu list and each setting's place on the camera stay as the definition has them"
MENU_FIELDS = ("name", "label", "modes", "main_tiles", "hover")          # a camera menu, as camera.menus holds it


def places_rebuilt(doc: dict) -> bool:
    """Whether a write may rebuild the places of the definition `doc` as it was read, before a pass adds any proof: it
    holds proof paths (proved.menu, evidence: camkit.definitions), or no place at all (a new camera's first pass),
    and is not a firmware-seeded draft/mixed definition whose unverified settings still sit on the draft's menu list.
    A definition read without its evidence holds places and no path, and a write from it keeps every place and the
    camera's menus as it has them, whatever proof paths the pass then gives a few settings (from_data's `rebuild`): the
    writer never takes a place from a setting for want of evidence it cannot see (a made-up pass of three
    rows on a computer with the menu tree took the row off 1,676 settings)."""
    settings = doc.get("settings") or []
    if not any("row" in s for s in settings):
        return True
    if definitions.doc_evidence_tier(doc) in ("unverified", "mixed") and doc.get("menu"):
        return False
    return any("menu" in (s.get("proved") or {}) for s in settings)


# why a write keeps the places of a definition read without proof paths (places_as_read), then what that keeps
NO_EVIDENCE = "its evidence is not on this computer"
NO_PATHS = "its evidence is here but holds no proof path"
DRAFT_MENU = "unverified settings still use the draft's menu layout"
KEPT_PLACES = ("the definition was read without its proof paths ({}), so each setting's place on the camera and the "
               "camera's menus stay as it has them, though this pass proves a few")


def places_as_read(doc: dict) -> bool | str:
    """True where a write may rebuild the places of the definition `doc` as it was read (places_rebuilt), else why it
    keeps them, in words: unverified settings still use the draft's menu layout (DRAFT_MENU), its evidence is not on
    this computer (no setting holds any: camkit.definitions.split), or it is and holds no proof path (NO_EVIDENCE,
    NO_PATHS)."""
    if places_rebuilt(doc):
        return True
    if definitions.doc_evidence_tier(doc) in ("unverified", "mixed") and doc.get("menu"):
        return DRAFT_MENU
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
            g = placement._clean_group_label(pg["group"])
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


def with_menu(doc: dict, rebuild: bool | str = True) -> dict:
    """The definition with its "menu" rebuilt from the camera's menu tree (menu_list), in place; kept as it was when no
    tree is here or when `doc` already holds a menu list that this write preserves (`rebuild` other than True, or an
    unverified/mixed definition whose unverified settings still use the draft's menu layout)."""
    if doc.get("menu") and (rebuild is not True or definitions.doc_evidence_tier(doc) in ("unverified", "mixed")):
        return doc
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

    def _iq_sub_rank(s: dict) -> tuple[int, int]:
        nm = (s.get("name") or "").lower()
        slot_r = 1 if "slot 2" in nm else 0
        if "file format" in nm:
            pr = 0
        elif "raw file type" in nm:
            pr = 1
        elif "quality" in nm:
            pr = 2
        elif "image size" in nm:
            pr = 3
        else:
            pr = 9
        return (slot_r, pr)

    _fal_order = {
        "wide": 0, "zone": 1, "center": 2, "center fix": 2,
        "spot: xs": 3, "flexible spot xs": 3, "spot xs": 3,
        "spot: s": 4, "flexible spot s": 4, "spot s": 4,
        "spot: m": 5, "flexible spot m": 5, "spot m": 5,
        "spot: l": 6, "flexible spot l": 6, "spot l": 6,
        "spot: xl": 7, "flexible spot xl": 7, "spot xl": 7,
        "flexible spot": 7,
        "expand spot": 8, "expand flexible spot": 8, "expanded flexible spot": 8,
        "custom 1": 9, "custom 2": 10, "custom 3": 11, "custom": 12,
    }
    _dml_order = {
        "single shooting": 0, "1 image shooting": 0,
        "continuous shooting: hi+": 1, "cont. shooting hi plus": 1, "cont. shooting: hi+": 1,
        "continuous shooting: hi": 2, "cont. shooting hi": 2, "cont. shooting: hi": 2,
        "continuous shooting: mid": 3, "cont. shooting mid": 3, "cont. shooting: mid": 3,
        "continuous shooting: lo": 4, "cont. shooting lo": 4, "cont. shooting: lo": 4,
        "continuous shooting": 5, "cont. shooting": 5,
        "speed priority continuous": 6, "spd priority cont.": 6, "speed priority cont.": 6,
        "self-timer": 7, "self timer": 7,
        "self-timer(single)": 8, "self-timer (single)": 8,
        "self-timer(cont)": 9, "self-timer (cont)": 9, "cont. self timer": 9, "self-timer (cont.)": 9,
        "cont. bracket": 10,
        "single bracket": 11, "bracket single": 11,
        "focus bracket": 12,
        "wb bracket": 13, "white balance bracket": 13,
        "dro bracket": 14, "dro adv bracket": 14,
    }
    _pp_order = {
        "black level": 0, "gamma": 1, "black gamma range": 2, "black gamma level": 3,
        "knee mode": 4, "knee auto set max point": 5, "knee auto set sensitivity": 6,
        "knee manual set point": 7, "knee manual set slope": 8,
        "color mode": 9, "saturation": 10, "color phase": 11,
        "color depth red": 12, "color depth green": 13, "color depth blue": 14,
        "color depth cyan": 15, "color depth magenta": 16, "color depth yellow": 17,
        "detail level": 18, "detail adjust mode": 19,
        "detail adjust vh balance": 20, "detail adjust v/h balance": 20,
        "detail adjust bw balance": 21, "detail adjust b/w balance": 21,
        "detail adjust limit": 22, "detail adjust crispening": 23,
        "detail adjust hi light detail": 24, "detail adjust hi-light detail": 24,
    }
    _recog_sel_order = {
        "auto": 0, "human": 1, "animal/bird": 2, "animal": 3, "bird": 4, "insect": 5, "car/train": 6, "airplane": 7,
    }
    _cl_order = {
        "base look": 0, "look": 0,
        "contrast": 1, "highlights": 2, "shadows": 3, "fade": 4,
        "saturation": 5, "sharpness": 6, "sharpness range": 7, "clarity": 8,
    }

    def _order_key(item):
        idx, s = item
        row = s.get("row") or []
        if (s.get("group") or "").startswith("Picture Profile "):
            raw_nm = (s.get("name") or "").strip().lower()
            base_nm = re.sub(r"\s*\((?:stills|movie)\)$", "", raw_nm)
            copy_r = 1 if "(stills)" in raw_nm else (2 if "(movie)" in raw_nm else 0)
            return (s["order"], (s.get("index") if s.get("index") is not None else 99, _pp_order.get(base_nm, 99), copy_r), idx)
        if (s.get("group") or "").startswith("Creative Look "):
            raw_nm = (s.get("name") or "").strip().lower()
            base_nm = re.sub(r"\s*\((?:stills|movie)\)$", "", raw_nm)
            copy_r = 1 if "(stills)" in raw_nm else (2 if "(movie)" in raw_nm else 0)
            return (s["order"], (s.get("index") if s.get("index") is not None else 99, _cl_order.get(base_nm, 99), copy_r), idx)
        if row and row[0] == "DISP (Screen Disp) Set":
            suffix = (s.get("name") or "").split(": ", 1)[-1]
            return (s["order"], (0, disp_order.get(suffix, 99)), idx)
        if row and row[0] in ("Custom Key Setting", "Custom Key/Dial Set."):
            return (s["order"], _custom_key_sub_rank(s), idx)
        if row and row[0] == "Image Quality Settings":
            return (s["order"], _iq_sub_rank(s), idx)
        if row and row[0] == "Focus Area Limit":
            suffix = re.sub(r"^focus area limit[:\s]+", "", (s.get("name") or "").strip(), flags=re.IGNORECASE).strip().lower()
            is_trk = 1 if suffix.startswith("tracking") else 0
            base = re.sub(r"^tracking(?:\s+af)?[:\s]+", "", suffix).strip()
            return (s["order"], (is_trk, _fal_order.get(base, 99)), idx)
        if row and row[0] == "Drive Mode Limit":
            suffix = re.sub(r"^drive mode limit[:\s]+", "", (s.get("name") or "").strip(), flags=re.IGNORECASE).strip().lower()
            return (s["order"], (0, _dml_order.get(suffix, 99)), idx)
        if row and row[0] == "Recog Trgt Select Set":
            suffix = (s.get("name") or "").split(": ", 1)[-1].strip().lower()
            return (s["order"], (0, _recog_sel_order.get(suffix, 99)), idx)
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


_SCREEN_PANES_OVERRIDE: contextvars.ContextVar[dict | None] = contextvars.ContextVar(
    "screen_panes_override", default=None
)


@contextlib.contextmanager
def screen_panes_scope(panes: dict | None):
    token = _SCREEN_PANES_OVERRIDE.set(panes)
    try:
        yield
    finally:
        _SCREEN_PANES_OVERRIDE.reset(token)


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


def _ensure_dial_customize_menu(doc: dict) -> None:
    """Insert Dial Customize > Custom Key/Dial Set. menu placeholders before My Dial Settings when absent on Draft/mixed docs."""
    menu = doc.get("menu")
    if not isinstance(menu, list):
        return
    idx = next((i for i, m in enumerate(menu) if m.get("tab") == "Setup" and m.get("group") == "Dial Customize"), None)
    if idx is None or any(
        m.get("tab") == "Setup" and m.get("group") == "Dial Customize" and m.get("label") == "Custom Key/Dial Set."
        for m in menu
    ):
        return
    settings = doc.get("settings") or ()
    has_still = any(s.get("tab") == "Setup" and s.get("row") == ["Custom Key/Dial Set."] and _is_dial_control(s) and (s.get("row_icons") or [])[:1] == ["Still"] for s in settings)
    has_movie = any(s.get("tab") == "Setup" and s.get("row") == ["Custom Key/Dial Set."] and _is_dial_control(s) and (s.get("row_icons") or [])[:1] == ["Movie"] for s in settings)
    count = (1 if has_still else 0) + (1 if has_movie else 0)
    if not count:
        return
    start = min((m.get("order", 0) for m in menu), default=1)
    entries = [{"tab": "Setup", "group": "Dial Customize", "label": "Custom Key/Dial Set.", "order": 0} for _ in range(count)]
    menu[idx:idx] = entries
    for off, m in enumerate(menu):
        m["order"] = start + off


_DIAL_CONTROL_SUFFIX_RX = re.compile(
    r"^(?:Front dial|Rear [Dd]ial(?:\s+[LR])?|Control Dial|Control Wheel|Dial\s*/\s*Wheel|Separate M mode)\b"
)


def _is_dial_control(s: dict) -> bool:
    nm = (s.get("name") or "").strip()
    low = nm.lower()
    if "button" in low or "multi-slc" in low or "multi-slct" in low:
        return False
    tail = nm.split(": ", 1)[1].strip() if ": " in nm else nm
    return bool(_DIAL_CONTROL_SUFFIX_RX.match(tail))


def _update_row_places(s: dict, *, row=None, at0: int | None = None, row_at=None, group: str | None = None, row_group: str | None = None, row_menus=None) -> None:
    rps = s.get("row_places")
    if not isinstance(rps, dict):
        return
    for rp in rps.values():
        if not isinstance(rp, dict):
            continue
        if row is not None:
            rp["row"] = list(row)
        if row_at is not None:
            rp["row_at"] = list(row_at)
        elif at0 is not None and isinstance(rp.get("row_at"), list) and rp["row_at"]:
            rp["row_at"] = [at0, *rp["row_at"][1:]]
        if group is not None and "row_group" in rp:
            rp["row_group"] = group
        if row_group is not None:
            rp["row_group"] = row_group
    if row_menus is not None:
        keep = set(row_menus)
        s["row_places"] = {k: v for k, v in rps.items() if k in keep}
        if not s["row_places"]:
            s.pop("row_places", None)


def _find_menu_slot_at0(settings: list[dict], menu: list[dict], tab: str, label: str) -> int | None:
    """Find the existing or interpolated top-level row_at[0] for `(tab, label)` from `doc['menu']` neighbors."""
    want = menu_rows.norm(menu_rows.drawn(label))
    existing = [
        s["row_at"][0]
        for s in settings
        if s.get("row") and s.get("row_at")
        and (s.get("row_tab") or s.get("tab")) == tab
        and s["row"][0] != "Manage Licenses"
        and menu_rows.norm(menu_rows.drawn(s["row"][0])) == want
    ]
    if existing:
        return min(existing)
    tab_menu = [m for m in menu if m.get("tab") == tab and "path" not in m]
    idx = next((i for i, m in enumerate(tab_menu) if menu_rows.norm(menu_rows.drawn(m.get("label") or "")) == want), None)
    if idx is None:
        return None
    at0_by_label: dict[str, int] = {}
    for s in settings:
        if s.get("row") and s.get("row_at") and (s.get("row_tab") or s.get("tab")) == tab and s["row"][0] != "Manage Licenses":
            lk = menu_rows.norm(menu_rows.drawn(s["row"][0]))
            at0 = s["row_at"][0]
            at0_by_label[lk] = min(at0_by_label.get(lk, at0), at0)
    prev_at0 = next((at0_by_label[menu_rows.norm(menu_rows.drawn(m["label"]))]
                     for m in reversed(tab_menu[:idx]) if menu_rows.norm(menu_rows.drawn(m.get("label") or "")) in at0_by_label), None)
    nxt_at0 = next((at0_by_label[menu_rows.norm(menu_rows.drawn(m["label"]))]
                    for m in tab_menu[idx + 1:] if menu_rows.norm(menu_rows.drawn(m.get("label") or "")) in at0_by_label), None)
    if prev_at0 is not None:
        return prev_at0 + 1
    if nxt_at0 is not None and nxt_at0 > 0:
        return nxt_at0 - 1
    return None


def _clear_place_fields(s: dict) -> None:
    for f in PLACE_KEYS:
        s.pop(f, None)


def _rehome_manage_licenses(settings: list[dict], menu: list[dict], doc_tier: str | None) -> None:
    """Move settings still mis-homed under Setup > Manage Licenses to their true Sony camera menu row or unplaced group."""
    ftp_items = ("Target Group", "Still Images/Movies", "Target Movie", "Target Img (Protect)", "Transfer Status")
    ftp_menu = next((m for m in menu if m.get("tab") == "Network" and m.get("label") == "FTP Transfer Func." and "path" not in m), None)
    ftp_at0 = _find_menu_slot_at0(settings, menu, "Network", "FTP Transfer Func.") if ftp_menu else None
    cine_menu = next((m for m in menu if m.get("tab") == "Shooting" and m.get("label") == "Cinematic Vlog Set." and "path" not in m), None)
    cine_host = next((s for s in settings if (s.get("row") or [""])[0] == "Cinematic Vlog Set." and s.get("row_at")), None)
    cine_at0 = cine_host["row_at"][0] if cine_host is not None else (_find_menu_slot_at0(settings, menu, "Shooting", "Cinematic Vlog Set.") if cine_menu else None)
    fm_at0 = _find_menu_slot_at0(settings, menu, "Focus", "Focus Map")
    ct_menu = next((m for m in menu if m.get("label") == "Change Title" and "path" not in m), None)
    ct_at0 = _find_menu_slot_at0(settings, menu, ct_menu["tab"], "Change Title") if ct_menu else None
    title_host = next((s for s in settings if s.get("row") == ["File Settings", "Title Name Settings"] and s.get("row_at")), None)

    for s in settings:
        row = s.get("row") or []
        if len(row) < 2 or row[0] != "Manage Licenses":
            continue
        leaf = row[1]
        is_unv = (s.get("proved") or {}).get("evidence_tier") == "unverified" or doc_tier == "unverified"
        if leaf in ftp_items and ftp_menu and ftp_at0 is not None:
            new_row = ["FTP Transfer Func.", "FTP Transfer", leaf]
            new_at = [ftp_at0, 0, ftp_items.index(leaf)]
            s["tab"] = "Network"
            s["group"] = ftp_menu["group"]
            s.pop("row_tab", None)
            s.pop("row_group", None)
            _set_place_field(s, "row", new_row)
            _set_place_field(s, "row_at", new_at)
            _update_row_places(s, row=new_row, row_at=new_at)
        elif leaf == "Shoot Mode":
            s["tab"] = "Shooting"
            s["group"] = "Shooting Mode"
            _clear_place_fields(s)
            if is_unv and (s.get("name") or "") == "Shoot Mode":
                s["name"] = "Shoot Mode (combined mirror)"
        elif leaf in ("Cinematic Vlog Set.", "Look", "Mood", "AF Transition Speed"):
            s["tab"] = "Shooting"
            s["group"] = (cine_host.get("row_group") or cine_host.get("group") if cine_host else None) or (cine_menu.get("group") if cine_menu else None) or "Shooting Option"
            s.pop("row_tab", None)
            s.pop("row_group", None)
            if cine_at0 is not None:
                if leaf == "Cinematic Vlog Set.":
                    new_row, new_at = ["Cinematic Vlog Set."], [cine_at0]
                else:
                    idx = ("Look", "Mood", "AF Transition Speed").index(leaf) + 1
                    new_row, new_at = ["Cinematic Vlog Set.", leaf], [cine_at0, idx]
                _set_place_field(s, "row", new_row)
                _set_place_field(s, "row_at", new_at)
                rm = [m for m in (s.get("row_menus") or ["Movie", "S&Q"]) if m in ("Movie", "S&Q")]
                if rm:
                    _set_place_field(s, "row_menus", rm)
                s.pop("expert", None)
            else:
                _clear_place_fields(s)
        elif leaf == "Focus Map Display Sel." and fm_at0 is not None:
            s["tab"] = "Focus"
            s["group"] = "Focus Assistant"
            s.pop("row_tab", None)
            s.pop("row_group", None)
            _set_place_field(s, "row", ["Focus Map"])
            _set_place_field(s, "row_at", [fm_at0])
            rm = [m for m in (s.get("row_menus") or ["Movie", "S&Q"]) if m in ("Movie", "S&Q")]
            if rm:
                _set_place_field(s, "row_menus", rm)
            if is_unv:
                s["name"] = "Focus Map"
            s.pop("expert", None)
        elif leaf == "Change Title":
            if ct_menu and ct_at0 is not None:
                s["tab"] = ct_menu["tab"]
                s["group"] = ct_menu["group"]
                s.pop("row_tab", None)
                s.pop("row_group", None)
                _set_place_field(s, "row", ["Change Title"])
                _set_place_field(s, "row_at", [ct_at0])
            elif title_host is not None:
                s["tab"] = title_host.get("row_tab") or title_host.get("tab") or "Shooting"
                s["group"] = title_host.get("row_group") or title_host.get("group") or "File"
                _set_place_field(s, "row", ["File Settings", "Title Name Settings", "Change Title"])
                _set_place_field(s, "row_at", [title_host["row_at"][0], 3, 0])
            else:
                s["tab"] = "Shooting"
                s["group"] = "File"
                _clear_place_fields(s)
        elif leaf in ("Live View Brightness", "AF Range"):
            s["tab"] = "Shooting"
            s["group"] = "Shooting Display"
            _clear_place_fields(s)


def _normalize_dial_customize(settings: list[dict], menu: list[dict], doc_tier: str | None) -> None:
    """Move Still/Movie dial assignment records to Setup > Dial Customize > Custom Key/Dial Set. and place Separate M mode toggles."""
    has_dc_menu = any(m.get("tab") == "Setup" and m.get("group") == "Dial Customize" for m in menu)
    if not has_dc_menu:
        return
    # Already placed Dial Customize dial rows take precedence for idempotency.
    already_still = next(
        (s["row_at"][0] for s in settings
         if s.get("tab") == "Setup" and s.get("row_group") == "Dial Customize"
         and s.get("row") == ["Custom Key/Dial Set."] and (s.get("row_icons") or [])[:1] == ["Still"] and s.get("row_at")),
        None,
    )
    already_movie = next(
        (s["row_at"][0] for s in settings
         if s.get("tab") == "Setup" and s.get("row_group") == "Dial Customize"
         and s.get("row") == ["Custom Key/Dial Set."] and (s.get("row_icons") or [])[:1] == ["Movie"] and s.get("row_at")),
        None,
    )
    my_dial_at0 = next(
        (s["row_at"][0] for s in settings
         if s.get("tab") == "Setup" and s.get("row") == ["My Dial Settings"] and s.get("row_at")),
        None,
    )
    still_at0 = already_still if already_still is not None else (my_dial_at0 - 2 if my_dial_at0 is not None and my_dial_at0 >= 2 else None)
    movie_at0 = already_movie if already_movie is not None else (my_dial_at0 - 1 if my_dial_at0 is not None and my_dial_at0 >= 1 else None)
    if still_at0 is None and movie_at0 is None:
        return

    still_menus = next(
        (list(s["row_menus"]) for s in settings
         if s.get("tab") == "Setup" and s.get("row") == ["Custom Key/Dial Set."]
         and (s.get("row_icons") or [])[:1] == ["Still"] and s.get("row_menus")),
        None,
    )
    movie_menus = next(
        (list(s["row_menus"]) for s in settings
         if s.get("tab") == "Setup" and s.get("row") == ["Custom Key/Dial Set."]
         and (s.get("row_icons") or [])[:1] == ["Movie"] and s.get("row_menus")),
        None,
    )
    for s in settings:
        if s.get("tab") == "Setup" and s.get("row") == ["Custom Key/Dial Set."] and _is_dial_control(s):
            ic = (s.get("row_icons") or [])[:1]
            at0 = still_at0 if ic == ["Still"] else (movie_at0 if ic == ["Movie"] else None)
            if at0 is None:
                continue
            _set_place_field(s, "row_group", "Dial Customize")
            _set_place_field(s, "row_at", [at0])
            _update_row_places(s, at0=at0, row_group="Dial Customize")
            continue
        is_unv = (s.get("proved") or {}).get("evidence_tier") == "unverified" or doc_tier == "unverified"
        if not is_unv or "row" in s:
            continue
        nm = s.get("name") or ""
        if nm == "IS Dial Custom Separated FOR Still" and still_at0 is not None:
            s["name"] = "Dial/Wheel: Separate M mode and other modes"
            s["tab"] = "Setup"
            s["group"] = "Operation Customize"
            _set_place_field(s, "row", ["Custom Key/Dial Set."])
            _set_place_field(s, "row_at", [still_at0])
            _set_place_field(s, "row_group", "Dial Customize")
            if still_menus:
                _set_place_field(s, "row_menus", list(still_menus))
            _set_place_field(s, "row_icons", ["Still"])
            s.pop("expert", None)
        elif nm == "IS Dial Custom Separated FOR Movie" and movie_at0 is not None:
            s["name"] = "Dial/Wheel (Movie): Separate M mode and other modes"
            s["tab"] = "Setup"
            s["group"] = "Operation Customize"
            _set_place_field(s, "row", ["Custom Key/Dial Set."])
            _set_place_field(s, "row_at", [movie_at0])
            _set_place_field(s, "row_group", "Dial Customize")
            if movie_menus:
                _set_place_field(s, "row_menus", list(movie_menus))
            _set_place_field(s, "row_icons", ["Movie"])
            s.pop("expert", None)


def _move_group_block(menu: list[dict], tab: str, group: str, move_label: str, *, before: str | None = None, after: tuple[str, ...] = ()) -> None:
    """Move a top-level row block (and its `path` children) within `(tab, group)` of `doc['menu']`."""
    idxs = [i for i, m in enumerate(menu) if m.get("tab") == tab and m.get("group") == group]
    if not idxs:
        return
    blocks: list[list[dict]] = []
    for i in idxs:
        m = menu[i]
        if "path" in m and len(m.get("path") or ()) >= 2 and blocks:
            blocks[-1].append(m)
        else:
            blocks.append([m])
    moving = [b for b in blocks if b[0].get("label") == move_label]
    if not moving:
        return
    rest = [b for b in blocks if b[0].get("label") != move_label]
    if before is not None:
        pos = next((k for k, b in enumerate(rest) if b[0].get("label") == before), None)
        orig_pos = next((k for k, b in enumerate(blocks) if b[0].get("label") == move_label), 0)
        bef_pos = next((k for k, b in enumerate(blocks) if b[0].get("label") == before), None)
        if pos is None or bef_pos is None or orig_pos < bef_pos:
            return
        new_blocks = rest[:pos] + moving + rest[pos:]
    elif after:
        last_aft = max((k for k, b in enumerate(rest) if b[0].get("label") in after), default=None)
        if last_aft is None:
            return
        orig_pos = next((k for k, b in enumerate(blocks) if b[0].get("label") == move_label), len(blocks))
        last_orig_aft = max((k for k, b in enumerate(blocks) if b[0].get("label") in after), default=-1)
        if orig_pos == last_orig_aft + 1:
            return
        new_blocks = rest[:last_aft + 1] + moving + rest[last_aft + 1:]
    else:
        return
    flat = [m for b in new_blocks for m in b]
    if len(flat) == len(idxs) and idxs == list(range(idxs[0], idxs[0] + len(idxs))):
        menu[idxs[0]:idxs[0] + len(idxs)] = flat


def _normalize_seed_menu_and_groups(doc: dict, settings: list[dict], doc_tier: str | None) -> None:
    """Clean OCR group prefixes on all definitions and repair known external-seed menu/group defects on mixed/unverified definitions."""
    menu = doc.get("menu") or []
    for m in menu:
        if m.get("group"):
            m["group"] = placement._clean_group_label(m["group"])
    if doc_tier not in ("unverified", "mixed") or not menu:
        return

    def _rename_group(tab: str, old: str, new: str) -> None:
        for m in menu:
            if m.get("tab") == tab and m.get("group") == old:
                m["group"] = new
        for s in settings:
            if s.get("tab") == tab and s.get("group") == old:
                s["group"] = new
            if (s.get("row_tab") or s.get("tab")) == tab and s.get("row_group") == old:
                s["row_group"] = new
            if isinstance(s.get("row_places"), dict):
                for rp in s["row_places"].values():
                    if isinstance(rp, dict) and (rp.get("row_tab") or s.get("row_tab") or s.get("tab")) == tab and rp.get("row_group") == old:
                        rp["row_group"] = new

    # 1. Network group normalization ("USB LAN/Tethering" -> "USB-LAN/Tethering", ILCE-6700 "Other").
    _rename_group("Network", "USB LAN/Tethering", "USB-LAN/Tethering")
    tether_labels = {"USB-LAN", "USB-LAN Connection", "USB Tethering", "Wired LAN", "Tethering Connection"}
    for m in menu:
        if m.get("tab") == "Network" and m.get("group") == "Other":
            lbl = m.get("label") or ""
            top_lbl = (m.get("path") or [lbl])[0]
            if lbl == "FTP Transfer Func." or top_lbl == "FTP Transfer Func.":
                m["group"] = "FTP Transfer"
            elif lbl in tether_labels or top_lbl in tether_labels:
                m["group"] = "USB-LAN/Tethering"
    for s in settings:
        if (s.get("row_tab") or s.get("tab")) == "Network" and (s.get("row_group") or s.get("group")) == "Other":
            top_lbl = (s.get("row") or [""])[0]
            if top_lbl == "FTP Transfer Func." or (s.get("name") or "").startswith("FTP "):
                if s.get("group") == "Other":
                    s["group"] = "FTP Transfer"
                if s.get("row_group") == "Other":
                    s["row_group"] = "FTP Transfer"
            elif top_lbl in tether_labels:
                if s.get("group") == "Other":
                    s["group"] = "USB-LAN/Tethering"
                if s.get("row_group") == "Other":
                    s["row_group"] = "USB-LAN/Tethering"

    # 2. EVF-less bodies: unify Setup > Finder/Monitor into Setup > Monitor.
    has_evf_row = any(
        m.get("tab") == "Setup" and (
            (m.get("label") or "") in ("Finder/Monitor", "Select Finder/Monitor")
            or ("finder" in (m.get("label") or "").lower() and (m.get("label") or "") != "Finder/Monitor")
        )
        for m in menu
    )
    if not has_evf_row and any(m.get("tab") == "Setup" and m.get("group") == "Finder/Monitor" for m in menu):
        _rename_group("Setup", "Finder/Monitor", "Monitor")

    # 3. Shooting > Shooting Mode cleanup (remove mis-homed Change Title; physical-dial row order).
    menu[:] = [m for m in menu if not (m.get("tab") == "Shooting" and m.get("group") == "Shooting Mode" and (m.get("label") == "Change Title" or (m.get("path") or [""])[0] == "Change Title"))]
    for s in settings:
        if (
            (s.get("proved") or {}).get("evidence_tier") == "unverified"
            and s.get("tab") == "Shooting"
            and s.get("group") == "Shooting Mode"
            and (s.get("name") == "Change Title" or s.get("row") == ["Change Title"])
        ):
            s["group"] = "File"
            if s.get("row_group") == "Shooting Mode":
                s["row_group"] = "File"
    if (doc.get("camera") or {}).get("dial"):
        sm_idxs = [i for i, m in enumerate(menu) if m.get("tab") == "Shooting" and m.get("group") == "Shooting Mode"]
        if sm_idxs and sm_idxs == list(range(sm_idxs[0], sm_idxs[0] + len(sm_idxs))):
            sm_rank = {
                "Recall Camera Setting": 0, "Camera Set. Memory": 1, "Memory/Recall Media": 2,
                "Reg. Custom Shoot Set": 3, "Shoot Mode": 10, "Exposure Ctrl Type": 11,
                "Auto Mode": 12, "Scene Selection": 13,
            }
            blocks: list[list[dict]] = []
            for i in sm_idxs:
                m = menu[i]
                if "path" in m and len(m.get("path") or ()) >= 2 and blocks:
                    blocks[-1].append(m)
                else:
                    blocks.append([m])
            blocks = [b for _, b in sorted(enumerate(blocks), key=lambda ib: (sm_rank.get(ib[1][0].get("label"), 5), ib[0]))]
            menu[sm_idxs[0]:sm_idxs[0] + len(sm_idxs)] = [m for b in blocks for m in b]

    # 4. Setup > Operation Customize: Custom Key/Dial Set. before Custom Key Setting.
    _move_group_block(menu, "Setup", "Operation Customize", "Custom Key/Dial Set.", before="Custom Key Setting")

    # 5. Shooting > Image Quality/Rec (dual-slot bodies with Image Quality Settings).
    if any(m.get("tab") == "Shooting" and m.get("group") == "Image Quality/Rec" and m.get("label") == "Image Quality Settings" for m in menu):
        menu[:] = [
            m for m in menu
            if not (
                m.get("tab") == "Shooting"
                and m.get("group") == "Image Quality/Rec"
                and (m.get("label") in ("Frame Rate Settings", "Log Shooting Setting")
                     or (m.get("path") or [""])[0] in ("Frame Rate Settings", "Log Shooting Setting"))
            )
        ]
        _move_group_block(menu, "Shooting", "Image Quality/Rec", "Aspect Ratio", after=("Image Quality Settings",))

    # 6. Setup > Touch Operation: Touch Sensitivity after Touch Panel/Pad / Panel / Pad Settings.
    _move_group_block(menu, "Setup", "Touch Operation", "Touch Sensitivity", after=("Touch Panel/Pad", "Touch Panel Settings", "Touch Pad Settings"))

    if doc_tier in ("unverified", "mixed"):
        cam_menu_names = [m["name"] for m in ((doc.get("camera") or {}).get("menus") or ()) if m.get("name")]
        has_mode_dial = bool(((doc.get("camera") or {}).get("memory_sets") or {}).get("dial"))
        sm_tile_menus: dict[str, list[str]] = {}
        page_to_menu = {
            "Stills": "Still",
            "Movie": "Movie",
            "S&Q": "S&Q",
            "Time-lapse": "S&Q" if "S&Q" in cam_menu_names else "Movie",
        }
        for pg in (doc.get("camera") or {}).get("main_tiles") or ():
            want_m = page_to_menu.get(pg.get("name") or "")
            if not want_m or want_m not in cam_menu_names:
                continue
            for tile in pg.get("tiles") or ():
                if tile.get("caption") in ("Shoot Mode", "S&Q Shoot Mode"):
                    for tk in tile.get("keys") or ():
                        lst = sm_tile_menus.setdefault(tk, [])
                        if want_m not in lst:
                            lst.append(want_m)

        if not has_mode_dial:
            for s in settings:
                if s.get("name") == "Shoot Mode Dial Position":
                    for pf in ("row", "row_at", "row_menus", "row_places", "row_tab", "row_group"):
                        s.pop(pf, None)

        # Place live_mode, physical-dial Shoot Mode Dial Position, and unplaced Main-tile Shoot Mode records
        # on Shoot Mode row, and ensure the primary Shoot Mode record covers any camera menu lacking its own.
        lm_key = ((doc.get("camera") or {}).get("live_mode") or {}).get("key")
        sm_host = next((s for s in settings if s.get("row") == ["Shoot Mode"] and s.get("row_at")), None)
        if sm_host is not None:
            for s in settings:
                is_dial = has_mode_dial and s.get("name") == "Shoot Mode Dial Position"
                is_tile_sm = s.get("key") in sm_tile_menus
                if "row" not in s and (s.get("key") == lm_key or is_dial or is_tile_sm):
                    s["tab"] = sm_host.get("row_tab") or sm_host.get("tab") or "Shooting"
                    s["group"] = sm_host.get("row_group") or sm_host.get("group") or "Shooting Mode"
                    _set_place_field(s, "row", ["Shoot Mode"])
                    _set_place_field(s, "row_at", [sm_host["row_at"][0]])
                    if is_dial:
                        if "Still" in cam_menu_names:
                            _set_place_field(s, "row_menus", ["Still"])
                        elif cam_menu_names:
                            _set_place_field(s, "row_menus", list(cam_menu_names))
                        elif sm_host.get("row_menus"):
                            _set_place_field(s, "row_menus", list(sm_host["row_menus"]))
                    elif is_tile_sm:
                        target_menus = sm_tile_menus[s["key"]]
                        _set_place_field(s, "row_menus", list(target_menus))
                        if target_menus == ["Movie"] and s.get("name") == "Shoot Mode":
                            s["name"] = "Shoot Mode (Movie)"
                    elif cam_menu_names:
                        _set_place_field(s, "row_menus", list(cam_menu_names))
                    elif sm_host.get("row_menus"):
                        _set_place_field(s, "row_menus", list(sm_host["row_menus"]))
            primary_sm = next(
                (
                    s for s in settings
                    if s.get("row") == ["Shoot Mode"]
                    and not s.get("expert")
                    and s.get("name") in ("Shoot Mode", "Shoot Mode (Menu)")
                ),
                None,
            )
            if primary_sm is not None and cam_menu_names:
                covered_sm_menus = {
                    m
                    for s in settings
                    if s.get("row") == ["Shoot Mode"]
                    and not s.get("expert")
                    and s is not primary_sm
                    and not (s.get("key") == lm_key and s.get("name") != "Shoot Mode")
                    and s.get("name") != "Shoot Mode Dial Position"
                    for m in (s.get("row_menus") or ())
                }
                cur_menus = list(primary_sm.get("row_menus") or ())
                want_menus = [m for m in cam_menu_names if m in cur_menus or m not in covered_sm_menus]
                if want_menus and want_menus != cur_menus:
                    _set_place_field(primary_sm, "row_menus", want_menus)

        # Place stored per-memory Aperture (F-number) on Camera Set. Memory (matching ILCE-1M2 and ILCE-7M5).
        mem_host = next((s for s in settings if s.get("row") == ["Camera Set. Memory"] and s.get("row_at")), None)
        if mem_host is not None:
            for s in settings:
                if (
                    "row" not in s
                    and s.get("area") == "set"
                    and s.get("group") == "Memory exposure (stored per memory)"
                    and s.get("name") == "Aperture (F-number)"
                ):
                    _set_place_field(s, "row", ["Camera Set. Memory"])
                    _set_place_field(s, "row_at", [mem_host["row_at"][0]])
                    _set_place_field(s, "row_tab", mem_host.get("row_tab") or mem_host.get("tab") or "Shooting")
                    _set_place_field(s, "row_group", mem_host.get("row_group") or mem_host.get("group") or "Shooting Mode")
                    if cam_menu_names:
                        _set_place_field(s, "row_menus", list(cam_menu_names))
                    elif mem_host.get("row_menus"):
                        _set_place_field(s, "row_menus", list(mem_host["row_menus"]))

        # Place FX30 RAW File Type (0x01df) under Image Quality Settings > RAW File Type.
        iq_ff = next(
            (s for s in settings if s.get("row") == ["Image Quality Settings", "File Format"] and len(s.get("row_at") or ()) == 2),
            None,
        )
        raw_cand = next((s for s in settings if "row" not in s and s.get("name") == "RAW File Type (0x01df)"), None)
        if (
            iq_ff is not None
            and raw_cand is not None
            and not any(s.get("row") == ["Image Quality Settings", "RAW File Type"] for s in settings)
        ):
            for s in settings:
                r = s.get("row") or []
                ra = s.get("row_at")
                if r and r[0] == "Image Quality Settings" and isinstance(ra, list) and len(ra) >= 2 and ra[1] >= 1:
                    ra[1] += 1
                if isinstance(s.get("row_places"), dict):
                    for rp in s["row_places"].values():
                        rr = rp.get("row") or [] if isinstance(rp, dict) else []
                        rpa = rp.get("row_at") if isinstance(rp, dict) else None
                        if rr and rr[0] == "Image Quality Settings" and isinstance(rpa, list) and len(rpa) >= 2 and rpa[1] >= 1:
                            rpa[1] += 1
            raw_cand["name"] = "RAW File Type (Slot 1 Stills)"
            raw_cand["tab"] = "Shooting"
            raw_cand["group"] = "Image Quality/Rec"
            _set_place_field(raw_cand, "row", ["Image Quality Settings", "RAW File Type"])
            _set_place_field(raw_cand, "row_at", [iq_ff["row_at"][0], 1])
            _set_place_field(raw_cand, "row_menus", ["Still"])
            raw_cand.pop("expert", None)

    if menu:
        start = menu[0].get("order", 1)
        if not isinstance(start, int) or start < 0:
            start = 1
        for i, m in enumerate(menu):
            m["order"] = start + i


def _normalize_setting_metadata(settings: list[dict], menu: list[dict], camera_menus: list[dict] | None) -> None:
    """Apply universal metadata hygiene across all definitions: strip leaked proof `[context]` tags from names,
    normalize OCR-prefixed or table-path group names, fill empty `tab` values, and enforce `row_menus` on placed
    non-copy settings when the definition defines multiple `camera.menus`."""
    _snap_mixed_groups(settings, menu)
    for s in settings:
        nm = s.get("name") or ""
        if "[" in nm:
            cleaned = re.sub(r"\s+\[[^\]]+\](?=:|\s*$)", "", nm)
            if cleaned != nm:
                s["name"] = cleaned
        for gf in ("group", "row_group"):
            g = s.get(gf) or ""
            cleaned_g = placement._clean_group_label(g)
            if cleaned_g != g:
                s[gf] = cleaned_g
        if isinstance(s.get("row_places"), dict):
            for rp in s["row_places"].values():
                if isinstance(rp, dict) and rp.get("row_group"):
                    rp["row_group"] = placement._clean_group_label(rp["row_group"])
        grp = s.get("group") or ""
        rgrp = s.get("row_group") or ""
        if " / " in grp and rgrp:
            s["group"] = rgrp

    tab_by_group: dict[str, str] = {}
    for s in settings:
        t = s.get("tab") or ""
        g = s.get("group") or ""
        if t and g and (s.get("row") or g not in tab_by_group):
            tab_by_group.setdefault(g, t)
    for s in settings:
        if not s.get("tab"):
            g = s.get("group") or ""
            inferred = s.get("row_tab") or tab_by_group.get(g)
            if not inferred and ("focus" in g.lower() or "af " in g.lower() or "spot focus" in (s.get("name") or "").lower()):
                inferred = tab_by_group.get("Focus Area") or "Focus"
            if inferred:
                s["tab"] = inferred

    if camera_menus and len(camera_menus) >= 2:
        menu_names = [m["name"] for m in camera_menus if m.get("name")]
        still_menus = [m["name"] for m in camera_menus if "Stills" in (m.get("modes") or ()) or m.get("name") == "Still"]
        non_still_menus = [m["name"] for m in camera_menus if m.get("name") not in still_menus]
        row_hosts: dict[tuple[str, ...], list[str]] = {}
        for s in settings:
            r = s.get("row")
            rm = s.get("row_menus")
            if r and rm and not s.get("copy_of"):
                row_hosts.setdefault(tuple(r), list(rm))
        for s in settings:
            if not s.get("row") or s.get("copy_of") or s.get("row_menus"):
                continue
            nm_low = (s.get("name") or "").lower()
            rm_mode = s.get("row_mode")
            if ("(movie)" in nm_low or rm_mode == "Movie") and non_still_menus:
                chosen = non_still_menus
            elif ("(stills)" in nm_low or rm_mode == "Stills") and still_menus:
                chosen = still_menus
            elif tuple(s["row"]) in row_hosts:
                chosen = list(row_hosts[tuple(s["row"])])
            else:
                chosen = [menu_names[0]]
            _set_place_field(s, "row_menus", chosen)


def _snap_mixed_groups(settings: list[dict], menu: list[dict]) -> None:
    """Snap OCR-corrupted group/row_group labels on placed settings to canonical `doc['menu']` group names."""
    by_norm = {
        (m["tab"], menu_rows.norm(m["group"])): m["group"]
        for m in menu
        if m.get("tab") and m.get("group") and not m["group"].startswith("Picture Profile ")
    }
    for s in settings:
        if not s.get("row"):
            continue
        tab = s.get("row_tab") or s.get("tab")
        g = s.get("group") or ""
        if g and (tab, menu_rows.norm(g)) in by_norm:
            want = by_norm[(tab, menu_rows.norm(g))]
            if want != g:
                s["group"] = want
        rg = s.get("row_group") or ""
        if rg and (tab, menu_rows.norm(rg)) in by_norm:
            want_rg = by_norm[(tab, menu_rows.norm(rg))]
            if want_rg != rg:
                s["row_group"] = want_rg


def _unify_movie_row_modes(settings: list[dict]) -> None:
    """Unify row_mode='Movie' across Movie-only rows and Movie-only groups without tagging copy_of rows."""
    movie_rows: set[tuple] = set()
    group_modes: dict[tuple, set] = {}
    for s in settings:
        if not s.get("row"):
            continue
        tab = s.get("row_tab") or s.get("tab")
        top = menu_rows.norm(menu_rows.drawn(s["row"][0]))
        icons = tuple(s.get("row_icons") or ())
        if s.get("row_mode") == "Movie":
            movie_rows.add((tab, top, icons))
        if (s.get("proved") or {}).get("evidence_tier") != "unverified":
            gk = (tab, s.get("row_group") or s.get("group"))
            group_modes.setdefault(gk, set()).add(s.get("row_mode"))
    movie_groups = {gk for gk, ms in group_modes.items() if ms == {"Movie"}}
    for s in settings:
        if not s.get("row") or s.get("copy_of") or s.get("row_mode") == "Movie":
            continue
        tab = s.get("row_tab") or s.get("tab")
        top = menu_rows.norm(menu_rows.drawn(s["row"][0]))
        icons = tuple(s.get("row_icons") or ())
        gk = (tab, s.get("row_group") or s.get("group"))
        if "Still" not in (s.get("row_menus") or ()) and ((tab, top, icons) in movie_rows or gk in movie_groups):
            _set_place_field(s, "row_mode", "Movie")


def _fix_mixed_submenu_collisions(settings: list[dict]) -> None:
    """Resolve known submenu row_at[1] collisions on mixed definitions."""
    pb_order = {
        "Still Images/Movies": 0,
        "Rating": 1,
        "Protect": 2,
        "Shot Mark": 3,
        "FTP Transfer Status": 4,
        "Smartphone Trans State": 5,
        "File Format": 6,
        "Voice Memo": 7,
    }
    iv_has_3 = any(s.get("row") == ["Interval Shoot Func.", "Number of Shots"] and (s.get("row_at") or [None, None])[1] == 3 for s in settings)
    ff_has_0 = any(s.get("row") == ["File/Folder Settings", "File Number"] and (s.get("row_at") or [None, None])[1] == 0 for s in settings)
    fs_has_0 = any(s.get("row") == ["File Settings", "File Number"] and (s.get("row_at") or [None, None])[1] == 0 for s in settings)
    pb_collides = (
        any(s.get("row") == ["Playback Filter Condition", "Rating"] and (s.get("row_at") or [None, None])[1] == 0 for s in settings)
        and any(s.get("row") == ["Playback Filter Condition", "Still Images/Movies"] and (s.get("row_at") or [None, None])[1] == 0 for s in settings)
    )
    for s in settings:
        r = s.get("row") or []
        ra = s.get("row_at")
        if not (len(r) >= 2 and isinstance(ra, list) and len(ra) >= 2):
            continue
        if iv_has_3 and r[:2] == ["Interval Shoot Func.", "Shoot Interval Priority"] and ra[1] == 3:
            ra[1] = 6
        elif ff_has_0 and r[:2] == ["File/Folder Settings", "Set File Name"] and ra[1] == 0:
            ra[1] = 2
        elif fs_has_0 and r[:2] == ["File Settings", "Title Name Settings"] and ra[1] == 0:
            ra[1] = 3
        elif pb_collides and r[0] == "Playback Filter Condition" and r[1] in pb_order:
            ra[1] = pb_order[r[1]]


def _reorder_submenu_children(settings: list[dict], top_label: str, order_map: dict[str, int], *, compact: bool = False) -> None:
    """Order level-2 children of `top_label` by `order_map` in both `row_at` and `row_places`, preserving any child subtrees."""
    kids = []
    for s in settings:
        r = s.get("row") or []
        ra = s.get("row_at")
        if len(r) >= 2 and r[0] == top_label and isinstance(ra, list) and len(ra) >= 2:
            kids.append(r[1])
    if not kids:
        return
    uniq = sorted(dict.fromkeys(kids), key=lambda lbl: (order_map.get(lbl, 99), lbl))
    if sum(1 for lbl in uniq if lbl in order_map) < 2:
        return
    idx_of = {lbl: i for i, lbl in enumerate(uniq)} if compact else {lbl: order_map.get(lbl, 99) for lbl in uniq}
    if not compact:
        # Compact any unknown items after known entries without colliding with known indices.
        next_free = max((order_map[lbl] for lbl in uniq if lbl in order_map), default=-1) + 1
        for lbl in uniq:
            if lbl not in order_map:
                idx_of[lbl] = next_free
                next_free += 1
        # Keep 0..k-1 contiguous if all matched keys are dense.
        vals = sorted(set(idx_of.values()))
        remap = {v: i for i, v in enumerate(vals)}
        idx_of = {lbl: remap[v] for lbl, v in idx_of.items()}
    for s in settings:
        r = s.get("row") or []
        ra = s.get("row_at")
        if len(r) >= 2 and r[0] == top_label and isinstance(ra, list) and len(ra) >= 2 and r[1] in idx_of:
            want = idx_of[r[1]]
            if ra[1] != want:
                ra[1] = want
        if isinstance(s.get("row_places"), dict):
            for rp in s["row_places"].values():
                if not isinstance(rp, dict):
                    continue
                rr = rp.get("row") or []
                rpa = rp.get("row_at")
                if len(rr) >= 2 and rr[0] == top_label and isinstance(rpa, list) and len(rpa) >= 2 and rr[1] in idx_of:
                    rpa[1] = idx_of[rr[1]]


def _normalize_canonical_submenus(settings: list[dict], doc_tier: str | None) -> None:
    """Enforce camera child order on known submenus and per-mode Marker Display row_places (idempotent on all definitions)."""
    # Universal (all tiers, matching walked camera checklists / safety-blocked canonical orders)
    _reorder_submenu_children(settings, "Reg. Flash Shooting Set", {"Shutter Speed Range": 0, "ISO": 1}, compact=True)
    _reorder_submenu_children(settings, "Playback Filter Condition", {
        "Still Images/Movies": 0, "Rating": 1, "Protect": 2, "Shot Mark": 3,
        "FTP Transfer Status": 4, "Smartphone Trans State": 5, "File Format": 6, "Voice Memo": 7,
    }, compact=True)
    _reorder_submenu_children(settings, "Screen Reader", {
        "Screen Reader": 0, "Speed": 1, "Volume": 2, "Long Press to Switch": 3,
    }, compact=True)
    _reorder_submenu_children(settings, "Slide Show", {"Repeat": 0, "Interval": 1}, compact=True)
    for s in settings:
        r = s.get("row") or []
        ra = s.get("row_at")
        if len(r) == 3 and r[:2] == ["S&Q Settings", "Frame Rate Settings"] and isinstance(ra, list) and len(ra) == 3:
            if r[2] == "Rec Frame Rate":
                ra[2] = 0
            elif r[2] == "Frame Rate":
                ra[2] = 1
        if isinstance(s.get("row_places"), dict):
            for rp in s["row_places"].values():
                if not isinstance(rp, dict):
                    continue
                rr = rp.get("row") or []
                rpa = rp.get("row_at")
                if len(rr) == 3 and rr[:2] == ["S&Q Settings", "Frame Rate Settings"] and isinstance(rpa, list) and len(rpa) == 3:
                    if rr[2] == "Rec Frame Rate":
                        rpa[2] = 0
                    elif rr[2] == "Frame Rate":
                        rpa[2] = 1

    # Universal Recognition Target normalization: canonical primary paths + shared also_rows (Auto & Animal/Bird)
    rt_host = next((s for s in settings if s.get("row") == ["Recognition Target"] and isinstance(s.get("row_at"), list) and len(s["row_at"]) == 1), None)
    if rt_host is not None:
        rt_at0 = rt_host["row_at"][0]
        has_auto = any(isinstance(v, list) and len(v) >= 2 and v[0] == 0 and str(v[1]).strip() == "Auto" for v in (rt_host.get("values") or ()))
        rt_subj_order = (
            {"Auto": 0, "Human": 1, "Animal/Bird": 2, "Animal": 3, "Bird": 4, "Insect": 5, "Car/Train": 6, "Airplane": 7}
            if has_auto
            else {"Human": 0, "Animal/Bird": 1, "Animal": 2, "Bird": 3, "Insect": 4, "Car/Train": 5, "Airplane": 6}
        )
        auto_subj_order = {"Human": 0, "Animal": 1, "Bird": 2, "Insect": 3, "Car/Train": 4, "Airplane": 5}
        subj_param_order = {
            "Tracking Shift Range": 0,
            "Tracking Persistence Lvl": 1,
            "Recognition Sensitivity": 2,
            "Recognition Part": 3,
            "Recog. Part Sel. Settings": 4,
        }
        ab_param_order = {
            "Recognition Priority Set.": 0,
            "Recognition Part": 1,
            "Recog. Part Sel. Settings": 2,
            "Animal: Detailed Setting": 3,
            "Bird: Detailed Settings": 4,
        }
        rt_kids = [
            s for s in settings
            if len(s.get("row") or ()) >= 2 and s["row"][0] == "Recognition Target" and isinstance(s.get("row_at"), list) and len(s["row_at"]) >= 2
        ]
        has_ab = any(s["row"][1] == "Animal/Bird" for s in rt_kids)
        ab_idx = rt_subj_order.get("Animal/Bird")
        for s in rt_kids:
            r = s["row"]
            ra = s["row_at"]
            # Check if this is an individual subject parameter placed via Auto or Animal/Bird
            subj = None
            param = None
            if len(r) == 4 and r[1] == "Auto" and r[2] in auto_subj_order and r[3] in subj_param_order:
                subj, param = r[2], r[3]
            elif len(r) == 4 and r[1] == "Animal/Bird" and r[2].startswith("Animal: Detailed") and r[3] in subj_param_order:
                subj, param = "Animal", r[3]
            elif len(r) == 4 and r[1] == "Animal/Bird" and r[2].startswith("Bird: Detailed") and r[3] in subj_param_order:
                subj, param = "Bird", r[3]
            elif len(r) == 3 and r[1] in auto_subj_order and r[2] in subj_param_order:
                subj, param = r[1], r[2]
            if subj is not None and param is not None and subj in rt_subj_order:
                p_idx = subj_param_order[param]
                s["row"] = ["Recognition Target", subj, param]
                s["row_at"] = [rt_at0, rt_subj_order[subj], p_idx]
                also = []
                if has_auto:
                    also.append({
                        "row": ["Recognition Target", "Auto", subj, param],
                        "row_at": [rt_at0, 0, auto_subj_order[subj], p_idx],
                    })
                if has_ab and ab_idx is not None and subj == "Animal":
                    also.append({
                        "row": ["Recognition Target", "Animal/Bird", "Animal: Detailed Setting", param],
                        "row_at": [rt_at0, ab_idx, 3, p_idx],
                    })
                if has_ab and ab_idx is not None and subj == "Bird":
                    also.append({
                        "row": ["Recognition Target", "Animal/Bird", "Bird: Detailed Settings", param],
                        "row_at": [rt_at0, ab_idx, 4, p_idx],
                    })
                if also:
                    _set_place_field(s, "also_rows", also)
                if isinstance(s.get("row_places"), dict):
                    for rp in s["row_places"].values():
                        if isinstance(rp, dict) and len(rp.get("row") or ()) >= 2 and rp["row"][0] == "Recognition Target":
                            rp_at0 = (rp.get("row_at") or [rt_at0])[0]
                            rp["row"] = list(s["row"])
                            rp["row_at"] = [rp_at0, rt_subj_order[subj], p_idx]
                            if also:
                                rp["also_rows"] = [
                                    {"row": list(a["row"]), "row_at": [rp_at0, *a["row_at"][1:]]}
                                    for a in also
                                ]
            elif len(r) == 3 and r[1] == "Animal/Bird" and r[2] in ab_param_order:
                s["row_at"] = [rt_at0, ab_idx, ab_param_order[r[2]]]
                if isinstance(s.get("row_places"), dict):
                    for rp in s["row_places"].values():
                        if isinstance(rp, dict) and len(rp.get("row") or ()) == 3 and rp["row"][:2] == ["Recognition Target", "Animal/Bird"] and rp["row"][2] in ab_param_order:
                            rp_at0 = (rp.get("row_at") or [rt_at0])[0]
                            rp["row_at"] = [rp_at0, ab_idx, ab_param_order[rp["row"][2]]]
            elif len(r) == 2 and r[1] in rt_subj_order and len(ra) == 2:
                s["row_at"][1] = rt_subj_order[r[1]]
                if isinstance(s.get("row_places"), dict):
                    for rp in s["row_places"].values():
                        if isinstance(rp, dict) and len(rp.get("row") or ()) == 2 and rp["row"][0] == "Recognition Target" and rp["row"][1] in rt_subj_order:
                            rp_at0 = (rp.get("row_at") or [rt_at0])[0]
                            rp["row_at"] = [rp_at0, rt_subj_order[rp["row"][1]]]

    # Universal Playback > Edit > Copy 5-row camera form normalization (for 10-record Copy groups)
    copy_recs = [s for s in settings if (s.get("row") or [""])[0] == "Copy" and isinstance(s.get("row_at"), list) and s["row_at"]]
    if len(copy_recs) >= 8:
        copy_at0 = copy_recs[0]["row_at"][0]
        for s in copy_recs:
            nm = (s.get("name") or "").lower()
            target_sub = None
            if "target group" in nm:
                target_sub = ("Target Group", 0)
            elif "still images/movies" in nm:
                target_sub = ("Still Images/Movies", 1)
            elif "rating" in nm:
                target_sub = ("Target Img (Rating)", 2)
            elif "target movie" in nm:
                target_sub = ("Target Movie (S)", 3)
            elif "protect" in nm:
                target_sub = ("Target Img (Protect)", 4)
            if target_sub is not None:
                sub_lbl, sub_idx = target_sub
                s["row"] = ["Copy", sub_lbl]
                s["row_at"] = [copy_at0, sub_idx]
                if isinstance(s.get("row_places"), dict):
                    for rp in s["row_places"].values():
                        if isinstance(rp, dict) and (rp.get("row") or [""])[0] == "Copy":
                            rp_at0 = (rp.get("row_at") or [copy_at0])[0]
                            rp["row"] = ["Copy", sub_lbl]
                            rp["row_at"] = [rp_at0, sub_idx]

    # Universal Touch Func. in Shooting companion AE under_option normalization
    touch_host = next(
        (s for s in settings if s.get("name") == "Touch Func. in Shooting" and isinstance(s.get("row"), list) and s["row"] and s.get("row_at")),
        None,
    )
    if touch_host is not None:
        host_vals = {str(v[1]).strip() for v in (touch_host.get("values") or ()) if isinstance(v, list) and len(v) >= 2}
        for s in settings:
            if s is touch_host or s.get("copy_of"):
                continue
            nm = s.get("name") or ""
            uo = None
            new_nm = None
            if s.get("row") == touch_host["row"]:
                if nm == "Touch Focus: AE":
                    uo = "Touch Focus"
                elif nm == "Touch Tracking: AE":
                    uo = "Touch Tracking"
                elif nm == "Touch Shutter: AE":
                    uo = "Touch Shutter"
                elif nm == "Touch Func. in Shooting":
                    lbls = " ".join(str(v[1]) for v in (s.get("values") or ()) if isinstance(v, list) and len(v) >= 2).lower()
                    if "focus" in lbls:
                        uo, new_nm = "Touch Focus", "Touch Focus: AE"
                    elif "tracking" in lbls:
                        uo, new_nm = "Touch Tracking", "Touch Tracking: AE"
                    elif "shutter" in lbls:
                        uo, new_nm = "Touch Shutter", "Touch Shutter: AE"
            elif s.get("row") == ["Touch Panel Settings"]:
                if nm == "Shooting Touch Function Touch Focus":
                    uo = "Touch Focus"
                elif nm == "Shooting Touch Function Touch Tracking":
                    uo = "Touch Tracking"
                elif nm == "Shooting Touch Function Touch Shutter":
                    uo = "Touch Shutter"
            if uo is not None and uo in host_vals:
                if new_nm:
                    s["name"] = new_nm
                _set_place_field(s, "row", list(touch_host["row"]))
                _set_place_field(s, "row_at", list(touch_host["row_at"]))
                _set_place_field(s, "under_option", uo)
                if "row_menus" in touch_host and "row_menus" not in s:
                    _set_place_field(s, "row_menus", list(touch_host["row_menus"]))
                if isinstance(s.get("row_places"), dict):
                    for rp in s["row_places"].values():
                        if isinstance(rp, dict):
                            rp["row"] = list(touch_host["row"])
                            rp["row_at"] = list(touch_host["row_at"])
                            rp["under_option"] = uo

    if doc_tier not in ("unverified", "mixed"):
        return

    # Dual-slot Rec. Media Settings: Still Recording Media=0, Movie Recording Media=1, Auto Switch Media*=2.
    rec_media_rows = [
        s for s in settings
        if len(s.get("row") or ()) >= 2 and s["row"][0] == "Rec. Media Settings" and isinstance(s.get("row_at"), list) and len(s["row_at"]) >= 2
    ]
    has_still_rm = any(s["row"][1] == "Recording Media" and "Movie" not in (s.get("name") or "") for s in rec_media_rows)
    has_movie_rm = any(s["row"][1] in ("Recording Media#1", "Recording Media (Movie)") or (s["row"][1] == "Recording Media" and "Movie" in (s.get("name") or "")) for s in rec_media_rows)
    if has_still_rm and has_movie_rm:
        for s in rec_media_rows:
            r1 = s["row"][1]
            nm = s.get("name") or ""
            want = None
            if r1 == "Recording Media" and "Movie" not in nm:
                want = 0
            elif r1 in ("Recording Media#1", "Recording Media (Movie)") or (r1 == "Recording Media" and "Movie" in nm):
                want = 1
            elif r1 in ("Auto Switch Media", "Auto Switch Media Card"):
                want = 2
            elif s["row_at"][1] <= 2:
                want = s["row_at"][1] + 2
            if want is not None:
                s["row_at"][1] = want
                if isinstance(s.get("row_places"), dict):
                    for rp in s["row_places"].values():
                        if isinstance(rp, dict) and len(rp.get("row") or ()) >= 2 and rp["row"][0] == "Rec. Media Settings" and isinstance(rp.get("row_at"), list) and len(rp["row_at"]) >= 2:
                            rp["row_at"][1] = want

    _reorder_submenu_children(settings, "File/Folder Settings", {
        "File Number": 0, "Forced File Number Reset": 1, "Set File Name": 2,
        "Folder Name": 3, "Create New Folder": 4, "IPTC Information": 5,
        "Copyright Info": 6, "Write Serial Number": 7,
    }, compact=True)
    _reorder_submenu_children(settings, "Remote Shoot Setting", {
        "Still Img. Save Dest.": 0, "Save Image Size": 1, "Save JPEG Size": 2,
        "RAW+J Save Image": 3, "RAW+H Save Image": 4,
    }, compact=True)
    _reorder_submenu_children(settings, "Log Shooting Setting", {
        "Log Shooting": 0, "Color Gamut": 1, "Embed LUT File": 2,
    }, compact=True)

    # Recognition Target children: canonical subject order & collision-free parameter order.
    subj_order = {"Auto": 0, "Human": 1, "Animal/Bird": 2, "Animal": 3, "Bird": 4, "Insect": 5, "Car/Train": 6, "Airplane": 7}
    param_order = {
        "Recognition Priority Set.": 0, "Tracking Shift Range": 1, "Tracking Persistence Lvl": 2,
        "Recognition Sensitivity": 3, "Recognition Part": 4, "Recog. Part Sel. Settings": 5,
        "Animal: Detailed Setting": 6, "Bird: Detailed Settings": 7,
    }
    recog_kids = [
        s for s in settings
        if len(s.get("row") or ()) >= 2 and s["row"][0] == "Recognition Target" and isinstance(s.get("row_at"), list) and len(s["row_at"]) >= 2
    ]
    if recog_kids:
        subjs = sorted(dict.fromkeys(s["row"][1] for s in recog_kids), key=lambda x: (subj_order.get(x, 99), x))
        s_idx = {lbl: i for i, lbl in enumerate(subjs)}
        for s in recog_kids:
            s["row_at"][1] = s_idx[s["row"][1]]
            if len(s["row"]) >= 3 and len(s["row_at"]) >= 3 and s["row"][2] in param_order:
                s["row_at"][2] = param_order[s["row"][2]]
            if isinstance(s.get("row_places"), dict):
                for rp in s["row_places"].values():
                    if isinstance(rp, dict) and len(rp.get("row") or ()) >= 2 and rp["row"][0] == "Recognition Target" and isinstance(rp.get("row_at"), list) and len(rp["row_at"]) >= 2:
                        if rp["row"][1] in s_idx:
                            rp["row_at"][1] = s_idx[rp["row"][1]]
                        if len(rp["row"]) >= 3 and len(rp["row_at"]) >= 3 and rp["row"][2] in param_order:
                            rp["row_at"][2] = param_order[rp["row"][2]]

    # Per-mode Marker Display row_places (Movie & S&Q): Marker Display, Center Marker, Aspect Marker, Safety Zone, Guideframe.
    md_order = {"Marker Display": 0, "Center Marker": 1, "Aspect Marker": 2, "Safety Zone": 3, "Guideframe": 4}
    md_settings = [
        s for s in settings
        if (s.get("row_tab") or s.get("tab")) == "Shooting"
        and (s.get("row_group") or s.get("group")) == "Marker Display"
        and s.get("row") and isinstance(s.get("row_at"), list) and s["row_at"]
        and s["row"][0] in md_order
    ]
    if md_settings:
        distinct_tops = sorted(dict.fromkeys(s["row"][0] for s in md_settings), key=lambda x: md_order[x])
        slots = sorted({s["row_at"][0] for s in md_settings})
        if len(slots) == len(distinct_tops):
            asp_at = min((s["row_at"][0] for s in md_settings if s["row"][0] == "Aspect Marker"), default=None)
            md_at = min((s["row_at"][0] for s in md_settings if s["row"][0] in ("Marker Display", "Center Marker")), default=None)
            if asp_at is not None and md_at is not None and asp_at < md_at:
                want_slot = {lbl: sl for lbl, sl in zip(distinct_tops, slots, strict=True)}
                for s in md_settings:
                    for m_name in ("Movie", "S&Q"):
                        if m_name not in (s.get("row_menus") or ()):
                            continue
                        new_at0 = want_slot[s["row"][0]]
                        new_ra = [new_at0, *s["row_at"][1:]]
                        rps = s.get("row_places") if isinstance(s.get("row_places"), dict) else {}
                        if new_ra != s["row_at"]:
                            rp = dict(rps.get(m_name) or {})
                            rp["row"] = list(s["row"])
                            rp["row_at"] = new_ra
                            rps[m_name] = rp
                            _set_place_field(s, "row_places", rps)
                        elif m_name in rps:
                            rps.pop(m_name, None)
                            if rps:
                                _set_place_field(s, "row_places", rps)
                            else:
                                s.pop("row_places", None)


def _monotone_interp(anchors: list[tuple[float, float]], x: float) -> float:
    if not anchors:
        return float(x)
    if len(anchors) == 1:
        return anchors[0][1] + (x - anchors[0][0])
    if x <= anchors[0][0]:
        (x0, y0), (x1, y1) = anchors[0], anchors[1]
        slope = (y1 - y0) / (x1 - x0) if x1 != x0 else 1.0
        return y0 + slope * (x - x0)
    if x >= anchors[-1][0]:
        (x0, y0), (x1, y1) = anchors[-2], anchors[-1]
        slope = (y1 - y0) / (x1 - x0) if x1 != x0 else 1.0
        return y1 + slope * (x - x1)
    for (x0, y0), (x1, y1) in zip(anchors, anchors[1:], strict=True):
        if x0 <= x <= x1:
            t = (x - x0) / (x1 - x0) if x1 != x0 else 0.0
            return y0 + t * (y1 - y0)
    return float(x)


def _strict_monotone(pairs: list[tuple[float, float]]) -> list[tuple[float, float]]:
    if len(pairs) <= 1:
        return list(pairs)
    pairs = sorted(pairs)
    # Longest strictly increasing subsequence in y so outlier anchors don't invert slopes.
    n = len(pairs)
    best_len = [1] * n
    prev = [-1] * n
    for i in range(n):
        for j in range(i):
            if pairs[j][0] < pairs[i][0] and pairs[j][1] < pairs[i][1] and best_len[j] + 1 > best_len[i]:
                best_len[i] = best_len[j] + 1
                prev[i] = j
    end = max(range(n), key=lambda i: best_len[i])
    seq = []
    while end != -1:
        seq.append(pairs[end])
        end = prev[end]
    return list(reversed(seq))


_SHOOTING_GROUP_ORDER = (
    "Image Quality/Rec", "Media", "File", "Shooting Mode", "Drive Mode",
    "Shutter/Silent", "Audio Recording", "TC/UB", "Image Stabilization",
    "Zoom", "Shooting Display", "Marker Display", "Shooting Option",
)

_SEED_ROW_TIE_ORDER = {
    ("Shooting", "Image Quality/Rec"): {
        "JPEG/HEIF Switch": 0, "Image Quality Settings": 1, "Aspect Ratio": 2,
        "File Format": 3, "Movie Settings": 4, "S&Q Settings": 5, "S&Q/Time-lapse": 5,
        "Proxy Settings": 6, "APS-C S35 Shooting": 7, "Long Exposure NR": 8,
        "High ISO NR": 9, "HLG Still Image": 10, "Color Space": 11, "Lens Compensation": 12,
    },
    ("Shooting", "File"): {
        "File Settings": 0, "File/Folder Settings": 0, "Write Serial Number": 1,
    },
    ("Shooting", "Audio Recording"): {
        "Audio Recording": 0, "Audio Rec Level": 1,
    },
    ("Shooting", "TC/UB"): {
        "Time Code Preset": 0, "User Bit Preset": 1, "Time Code Format": 2,
        "Time Code Run": 3, "Time Code Make": 4, "User Bit Time Rec": 5,
    },
    ("Shooting", "Shooting Option"): {
        "AutoCreateStillImage": 0, "Self-timer": 1,
    },
}


def _reconcile_mixed_places(settings: list[dict], menu: list[dict], doc_tier: str | None) -> None:
    """Reconcile split/colliding top-level row_at[0], OCR group typos, and Movie row_modes on mixed/unverified definitions."""
    if doc_tier not in ("mixed", "unverified"):
        return
    _snap_mixed_groups(settings, menu)
    _unify_movie_row_modes(settings)
    _fix_mixed_submenu_collisions(settings)

    # Disambiguate Initial Focus Mag. Movie record when it shares a row with proved Stills+Movie record.
    has_still_ifm = any(
        s.get("row") == ["Initial Focus Mag."] and "Still" in (s.get("row_menus") or ())
        for s in settings
    )
    if has_still_ifm:
        for s in settings:
            if (
                s.get("row") == ["Initial Focus Mag."]
                and s.get("name") == "Initial Focus Mag."
                and (s.get("proved") or {}).get("evidence_tier") == "unverified"
                and "Still" not in (s.get("row_menus") or ())
            ):
                s["name"] = "Initial Focus Mag. (Movie)"

    # Disambiguate Movie vs S&Q Exposure Mode records sharing one row so they are not flagged as twin_of collisions.
    em_movie = [s for s in settings if s.get("row") == ["Exposure Mode"] and s.get("name") == "Exposure Mode" and s.get("row_menus") == ["Movie"]]
    em_sq = [s for s in settings if s.get("row") == ["Exposure Mode"] and s.get("name") == "Exposure Mode" and s.get("row_menus") == ["S&Q"]]
    if em_movie and em_sq:
        for s in em_movie:
            s["name"] = "Exposure Mode (Movie)"
        for s in em_sq:
            s["name"] = "Exposure Mode (S&Q)"
    for s in settings:
        nm = s.get("name") or ""
        if re.match(r"^(Exposure Mode|Shoot Mode)\s+\(0x[0-9a-fA-F]{4}\)$", nm) and s.get("group") == "Shooting Mode":
            s["name"] = "Exposure Mode (S&Q)"

    # Disambiguate unverified duplicate 'after still img crt' sharing a row with a proved record.
    has_proved_crt = any(
        s.get("row") == ["after still img crt"]
        and s.get("name") == "after still img crt"
        and (s.get("proved") or {}).get("evidence_tier") != "unverified"
        for s in settings
    )
    if has_proved_crt:
        for s in settings:
            if (
                s.get("row") == ["after still img crt"]
                and s.get("name") == "after still img crt"
                and (s.get("proved") or {}).get("evidence_tier") == "unverified"
            ):
                s["name"] = "after still img crt (secondary)"

    menu_top_by_tab: dict[str, list[dict]] = {}
    for m in menu:
        if "path" not in m and m.get("tab") and m.get("label"):
            menu_top_by_tab.setdefault(m["tab"], []).append(m)

    tabs = []
    for s in settings:
        t = s.get("row_tab") or s.get("tab")
        if s.get("row") and t and t not in tabs:
            tabs.append(t)

    # Group-level clustering keeps each group contiguous on the sidebar; Picture Profile PP* stays under Color/Tone.
    def eff_group(s: dict) -> str:
        g = s.get("row_group") or s.get("group") or ""
        return "Color/Tone" if g.startswith("Picture Profile ") else g

    for tab in tabs:
        tab_settings = [s for s in settings if (s.get("row_tab") or s.get("tab")) == tab and s.get("row") and isinstance(s.get("row_at"), list) and s["row_at"]]
        tab_menu = menu_top_by_tab.get(tab, [])
        menu_occ_by_key: dict[tuple[str, str], list[int]] = {}
        label_groups: dict[str, set[str]] = {}
        for idx, m in enumerate(tab_menu):
            gk = menu_rows.norm(m["group"])
            lk = menu_rows.norm(menu_rows.drawn(m["label"]))
            menu_occ_by_key.setdefault((gk, lk), []).append(idx)
            label_groups.setdefault(lk, set()).add(gk)

        groups_map: dict[tuple, list[dict]] = {}
        for s in tab_settings:
            gk = menu_rows.norm(eff_group(s))
            k: tuple = (gk, menu_rows.norm(menu_rows.drawn(s["row"][0])), tuple(s.get("row_icons") or ()), s.get("row_mode") or "")
            groups_map.setdefault(k, []).append(s)

        def _occs_for(kk: tuple, menu_occ_by_key=menu_occ_by_key, label_groups=label_groups) -> list[int] | None:
            exact = menu_occ_by_key.get((kk[0], kk[1]))
            if exact:
                return exact
            grps = label_groups.get(kk[1])
            if grps and len(grps) == 1:
                only_g = next(iter(grps))
                return menu_occ_by_key.get((only_g, kk[1]))
            return None

        # Check whether this tab already has zero splits, zero distinct-row collisions, contiguous groups, and zero menu-order inversions.
        has_split = any(len({s["row_at"][0] for s in ss}) > 1 for ss in groups_map.values())
        by_at0_label: dict[int, set[tuple[str, str, tuple]]] = {}
        by_at0_grp: dict[int, set[str]] = {}
        for k, ss in groups_map.items():
            for s in ss:
                by_at0_label.setdefault(s["row_at"][0], set()).add((k[0], k[1], k[2]))
                by_at0_grp.setdefault(s["row_at"][0], set()).add(eff_group(s))
        has_collision = any(len(lbls) > 1 for lbls in by_at0_label.values())
        seen_grps: set[str] = set()
        last_grp: str | None = None
        has_non_contiguous = False
        for at0 in sorted(by_at0_grp):
            gs = by_at0_grp[at0]
            if len(gs) > 1:
                has_non_contiguous = True
                break
            g_cur = next(iter(gs))
            if g_cur != last_grp:
                if g_cur in seen_grps:
                    has_non_contiguous = True
                    break
                seen_grps.add(g_cur)
                last_grp = g_cur
        menu_rank_by_grp: dict[tuple, tuple[int, str]] = {}
        occ_used: dict[tuple[str, str], int] = {}
        for k in sorted(groups_map, key=lambda kk: (min(s["row_at"][0] for s in groups_map[kk]), tuple(kk[2]))):
            occs = _occs_for(k)
            if occs:
                mk = (tab_menu[occs[0]]["group"], k[1])
                u = occ_used.get(mk, 0)
                pos = occs[min(u, len(occs) - 1)]
                occ_used[mk] = u + 1
                grp_name = tab_menu[pos]["group"]
                menu_rank_by_grp[k] = (pos, grp_name)
        has_inversion = False
        seen_by_grp: dict[str, list[tuple[int, int]]] = {}
        for k, (mpos, gname) in menu_rank_by_grp.items():
            at0 = min(s["row_at"][0] for s in groups_map[k])
            seen_by_grp.setdefault(gname, []).append((mpos, at0))
        for items in seen_by_grp.values():
            items.sort()
            if any(items[i][1] > items[i + 1][1] for i in range(len(items) - 1)):
                has_inversion = True
                break
        if tab == "Shooting" and doc_tier == "mixed":
            grp_first_at = {}
            for ss in groups_map.values():
                gn = eff_group(ss[0])
                at0 = min(s["row_at"][0] for s in ss)
                grp_first_at[gn] = min(grp_first_at.get(gn, at0), at0)
            present_sg = [g for g in _SHOOTING_GROUP_ORDER if g in grp_first_at]
            if any(grp_first_at[present_sg[i]] > grp_first_at[present_sg[i + 1]] for i in range(len(present_sg) - 1)):
                has_inversion = True
            for gname, want_map in _SEED_ROW_TIE_ORDER.items():
                if gname[0] != tab:
                    continue
                pairs = sorted(
                    (want_map[ss[0]["row"][0]], min(s["row_at"][0] for s in ss))
                    for ss in groups_map.values()
                    if eff_group(ss[0]) == gname[1] and ss[0]["row"][0] in want_map
                )
                if any(pairs[i][1] > pairs[i + 1][1] for i in range(len(pairs) - 1)):
                    has_inversion = True
        if not has_split and not has_collision and not has_non_contiguous and not has_inversion:
            continue

        # Re-match menu indices stably in menu_idx order when Still/Movie rows were inverted before sorting.
        occ_used.clear()
        menu_idx_for_k: dict[tuple, int] = {}
        for k in sorted(
            groups_map,
            key=lambda kk: (
                0 if kk[2][:1] == ("Still",) else (1 if kk[2][:1] == ("Movie",) else 2),
                min(s["row_at"][0] for s in groups_map[kk]),
            ),
        ):
            occs = _occs_for(k)
            if occs:
                mk = (tab_menu[occs[0]]["group"], k[1])
                u = occ_used.get(mk, 0)
                menu_idx_for_k[k] = occs[min(u, len(occs) - 1)]
                occ_used[mk] = u + 1

        # Build monotone mapping from seed base_at -> menu_idx (using unverified seed positions on menu rows),
        # and from proved ov_at -> pos for non-menu Movie/S&Q rows.
        base_anchors: list[tuple[float, float]] = []
        base_at_map: dict[tuple, int] = {}
        ov_at_map: dict[tuple, int] = {}
        for k, ss in groups_map.items():
            unvs = [s["row_at"][0] for s in ss if (s.get("proved") or {}).get("evidence_tier") == "unverified"]
            prvs = [s["row_at"][0] for s in ss if (s.get("proved") or {}).get("evidence_tier") != "unverified"]
            if unvs:
                base_at_map[k] = min(unvs)
            if prvs:
                ov_at_map[k] = min(prvs)
            if k in menu_idx_for_k and unvs:
                base_anchors.append((float(min(unvs)), float(menu_idx_for_k[k])))
        base_anchors = _strict_monotone(base_anchors)

        pos_of: dict[tuple, float] = {}
        for k, midx in menu_idx_for_k.items():
            pos_of[k] = float(midx)
        for k, bat in base_at_map.items():
            pos_of.setdefault(k, _monotone_interp(base_anchors, float(bat)))

        ov_anchors = _strict_monotone([
            (float(ov_at_map[k]), pos_of[k])
            for k in groups_map
            if k in ov_at_map and k in pos_of
        ])
        for k, ovm in ov_at_map.items():
            pos_of.setdefault(k, _monotone_interp(ov_anchors, float(ovm)))

        group_pos: dict[str, float] = {}
        group_has_menu: set[str] = set()
        for k, ss in groups_map.items():
            gname = eff_group(ss[0])
            p = pos_of[k]
            if k in menu_idx_for_k:
                group_has_menu.add(gname)
                group_pos[gname] = min(group_pos.get(gname, p), p)
            elif gname not in group_pos:
                group_pos[gname] = p

        if tab == "Shooting" and doc_tier == "mixed":
            sg_idx = {g: i for i, g in enumerate(_SHOOTING_GROUP_ORDER)}
            for gname in list(group_pos):
                if gname not in group_has_menu and gname in sg_idx:
                    gi = sg_idx[gname]
                    lo_g = max((g for g in _SHOOTING_GROUP_ORDER[:gi] if g in group_has_menu), key=lambda g: sg_idx[g], default=None)
                    hi_g = min((g for g in _SHOOTING_GROUP_ORDER[gi + 1:] if g in group_has_menu), key=lambda g: sg_idx[g], default=None)
                    if lo_g is not None and hi_g is not None:
                        span = sg_idx[hi_g] - sg_idx[lo_g]
                        group_pos[gname] = group_pos[lo_g] + ((gi - sg_idx[lo_g]) / span) * max(group_pos[hi_g] - group_pos[lo_g], 0.1)
                    elif lo_g is not None:
                        group_pos[gname] = group_pos[lo_g] + 0.05 * (gi - sg_idx[lo_g])
                    elif hi_g is not None:
                        group_pos[gname] = group_pos[hi_g] - 0.05 * (sg_idx[hi_g] - gi)

        def _tie_rank(k: tuple, ss: list[dict], tab=tab, pos_of=pos_of) -> tuple[int, float]:
            gn = eff_group(ss[0])
            wmap = _SEED_ROW_TIE_ORDER.get((tab, gn)) if doc_tier == "mixed" else None
            if wmap and ss[0]["row"][0] in wmap:
                return (0, float(wmap[ss[0]["row"][0]]))
            return (1, pos_of[k])

        sorted_ks = [
            k for _, k in sorted(
                (
                    (
                        group_pos.get(eff_group(ss[0]), pos_of[k]),
                        1 if (ss[0].get("row_group") or ss[0].get("group") or "").startswith("Picture Profile ") else 0,
                        _tie_rank(k, ss),
                        pos_of[k],
                        menu_idx_for_k.get(k, 10**6),
                        0 if not k[3] else 1,
                        k,
                    ),
                    k,
                )
                for k, ss in groups_map.items()
            )
        ]
        assigned: dict[tuple, int] = {}
        slot_by_base_key: dict[tuple[str, str, tuple], int] = {}
        next_at0 = 0
        for k in sorted_ks:
            base_k = (k[0], k[1], k[2])
            if base_k in slot_by_base_key and k[3] != "":
                at0 = slot_by_base_key[base_k]
            else:
                at0 = next_at0
                next_at0 += 1
                slot_by_base_key[base_k] = at0
            assigned[k] = at0

        for k, at0 in assigned.items():
            for s in groups_map[k]:
                s["row_at"] = [at0, *s["row_at"][1:]]
                _update_row_places(s, at0=at0)


_DEGREE_TO_ORIENT = {
    "": "current",
    "0 Degrees": "horizontal",
    "90 Degrees": "vertical, grip down",
    "270 Degrees": "vertical, grip up",
}
_AF_POS_SPOT_RX = re.compile(r"^Autofocus Area Spot Position (X|Y)(?:\s+(0 Degrees|90 Degrees|270 Degrees))?$")
_AF_POS_CUST_RX = re.compile(r"^Autofocus Area Custom Position (X|Y)$")
_AF_POS_CUST_N_RX = re.compile(r"^Autofocus Area Custom ([123]) Position (X|Y)(?:\s+(0 Degrees|90 Degrees|270 Degrees))?$")
_REG_KIND_RX = re.compile(r"^Registration Autofocus Area Contrast Detect AF (0 Degrees|90 Degrees|270 Degrees)( SET)?$")
_REG_TRK_RX = re.compile(r"^Registration Autofocus Area Contrast Detect AF Tracking AF (0 Degrees|90 Degrees|270 Degrees)( SET)?$")
_REG_SPOT_RX = re.compile(r"^Registration Autofocus Area Contrast Detect AF Flexible Spot (0 Degrees|90 Degrees|270 Degrees)( SET)?$")
_REG_CUST_RX = re.compile(r"^Registration Autofocus Area Contrast Detect AF Custom (0 Degrees|90 Degrees|270 Degrees)( SET)?$")
_REG_ZONE_RX = re.compile(r"^Registration Autofocus Area Zone (0 Degrees|90 Degrees|270 Degrees)$")
_REG_POS_SPOT_RX = re.compile(r"^Registration Autofocus Area Spot Position (X|Y) (0 Degrees|90 Degrees|270 Degrees)$")
_REG_POS_CUST_N_RX = re.compile(r"^Registration Autofocus Area Custom ([123]) Position (X|Y) (0 Degrees|90 Degrees|270 Degrees)$")
_REG_OSD_RX = re.compile(r"^Registration Autofocus Area Custom ([123]) (FOR Restore )?OSD (Height|Width)$")
_AF_ZONE_RX = re.compile(r"^Autofocus Area Zone(?: (0 Degrees|90 Degrees|270 Degrees))?(?: \((stills|movie)\))?$")
_AF_XY_AXIS_RX = re.compile(r"(?:Position|position)[: ]+(X|Y)\b|:\s*(X|Y)\s*\(")


_AF_CD_AREA_RX = re.compile(
    r"^Autofocus Area Contrast Detect AF(?: (Flexible Spot|Tracking AF|Custom))?(?: (0 Degrees|90 Degrees|270 Degrees))?( SET)?(?: \((stills|movie)\))?$"
)
_WB_CTEMP_RENAMES = {
    "White Balance Color Temperature Color Temp Color Filter": "WB Color Temp. (C.Temp./Filter)",
    "White Balance Color Temperature Color Temp Color Filter (stills)": "WB Color Temp. (C.Temp./Filter, stills)",
    "White Balance Color Temperature Color Temp Color Filter (movie)": "WB Color Temp. (C.Temp./Filter, movie)",
    "White Balance Color Temperature Color Temp Color Filter Fine": "WB fine-tune (C.Temp./Filter)",
    "White Balance Color Temperature Color Temp Color Filter Fine (stills)": "WB fine-tune (C.Temp./Filter, stills)",
    "White Balance Color Temperature Color Temp Color Filter Fine (movie)": "WB fine-tune (C.Temp./Filter, movie)",
}
_UNV_EXACT_RENAMES = {
    "JPEG or HEIF (1st record)": "JPEG/HEIF Switch",
    "JPEG or HEIF (2nd record)": "JPEG/HEIF Switch (secondary)",
    "Recording Media#0": "Recording Media (Stills)",
    "Recording Media#1": "Recording Media (Movie)",
}


def _normalize_af_and_reg(settings: list[dict], doc_tier: str | None) -> None:
    """Populate 640x480 ranges on unframed 4-byte AF Position X/Y records and normalize unverified AF/Registration names."""
    rows_with_screen_master = {
        (s.get("row_tab") or s.get("tab"), tuple(s.get("row") or ()), tuple(s.get("row_at") or ()))
        for s in settings
        if s.get("name") == "Focus Area memory (horizontal)" and s.get("row") == ["Focus Area"]
    }
    for s in settings:
        is_unv = (s.get("proved") or {}).get("evidence_tier") == "unverified" or doc_tier == "unverified"
        if not is_unv:
            continue
        nm = s.get("name") or ""
        if nm in _WB_CTEMP_RENAMES:
            s["name"] = _WB_CTEMP_RENAMES[nm]
            continue
        if nm in _UNV_EXACT_RENAMES:
            s["name"] = _UNV_EXACT_RENAMES[nm]
            continue
        if (m_cd := _AF_CD_AREA_RX.match(nm)):
            sub_kind, deg, is_set, mode = m_cd.group(1), m_cd.group(2), m_cd.group(3), m_cd.group(4)
            label = {
                None: "Contrast-detect AF Area",
                "Flexible Spot": "Contrast-detect AF Flexible Spot",
                "Tracking AF": "Contrast-detect AF Tracking",
                "Custom": "Contrast-detect AF Custom",
            }[sub_kind]
            parts = []
            if deg:
                parts.append(_DEGREE_TO_ORIENT[deg])
            if is_set:
                parts.append("set")
            if mode:
                parts.append(mode)
            s["name"] = f"{label} ({', '.join(parts)})" if parts else label
            continue
        if nm == "Focus Area" and s.get("row") == ["Focus Area"] and len(s.get("values") or ()) <= 10:
            rk = (s.get("row_tab") or s.get("tab"), tuple(s["row"]), tuple(s.get("row_at") or ()))
            if rk in rows_with_screen_master:
                s["name"] = "Focus Area (Contrast-detect AF)"
                continue
        if s.get("size") == 4 and s.get("range") is None and not s.get("values") and not s.get("frame"):
            m_xy = _AF_XY_AXIS_RX.search(nm)
            if m_xy and any(k in nm for k in ("Position", "position", "Spot", "Custom")):
                axis = (m_xy.group(1) or m_xy.group(2)).upper()
                rng = [0, 639] if axis == "X" else [0, 479]
                rebuilt = {}
                inserted = False
                for k, v in s.items():
                    rebuilt[k] = v
                    if k == "values":
                        rebuilt["range"] = rng
                        inserted = True
                if not inserted:
                    rebuilt["range"] = rng
                s.clear()
                s.update(rebuilt)
        new_nm = None
        if (m := _AF_POS_SPOT_RX.match(nm)):
            orient = _DEGREE_TO_ORIENT[m.group(2) or ""]
            new_nm = f"AF point position {m.group(1)} ({orient})"
        elif (m := _AF_POS_CUST_RX.match(nm)):
            new_nm = f"Custom box in use position: {m.group(1)}"
        elif (m := _AF_POS_CUST_N_RX.match(nm)):
            orient = _DEGREE_TO_ORIENT[m.group(3) or ""]
            new_nm = f"Custom {m.group(1)} box position: {m.group(2)} ({orient})"
        elif (m := _REG_KIND_RX.match(nm)):
            orient = _DEGREE_TO_ORIENT[m.group(1)]
            new_nm = f"Registered AF area: {'area' if m.group(2) else 'kind'} ({orient})"
        elif (m := _REG_TRK_RX.match(nm)):
            orient = _DEGREE_TO_ORIENT[m.group(1)]
            extra = ", alt numbering" if m.group(2) else ""
            new_nm = f"Registered AF area: Tracking start area{extra} ({orient})"
        elif (m := _REG_SPOT_RX.match(nm)):
            orient = _DEGREE_TO_ORIENT[m.group(1)]
            extra = ", alt numbering" if m.group(2) else ""
            new_nm = f"Spot size at AF Area Registration ({orient}{extra}, copy)"
        elif (m := _REG_CUST_RX.match(nm)):
            orient = _DEGREE_TO_ORIENT[m.group(1)]
            cnum = "2" if m.group(2) else "1"
            new_nm = f"Custom area at AF Area Registration ({orient}, copy {cnum})"
        elif (m := _REG_ZONE_RX.match(nm)):
            orient = _DEGREE_TO_ORIENT[m.group(1)]
            new_nm = f"Registered AF area: Zone position ({orient})"
        elif (m := _REG_POS_SPOT_RX.match(nm)):
            orient = _DEGREE_TO_ORIENT[m.group(2)]
            new_nm = f"AF point position {m.group(1)} (AF Area Reg., {orient})"
        elif (m := _REG_POS_CUST_N_RX.match(nm)):
            orient = _DEGREE_TO_ORIENT[m.group(3)]
            new_nm = f"Custom {m.group(1)} box (AF Area Reg.): {m.group(2)} ({orient})"
        elif (m := _REG_OSD_RX.match(nm)):
            dim = m.group(3).lower()
            new_nm = (
                f"Custom {m.group(1)} box: {dim} x 1000 (AF Area Reg., 3:2 copy)"
                if m.group(2) else f"Custom {m.group(1)} box (AF Area Reg.): {dim}"
            )
        elif (m := _AF_ZONE_RX.match(nm)):
            deg, mode = m.group(1), m.group(2)
            if deg:
                orient = _DEGREE_TO_ORIENT[deg]
                if not mode:
                    new_nm = f"Zone position memory ({orient})"
                elif s.get("copy_of"):
                    new_nm = f"Zone position memory ({orient}, {mode})"
                else:
                    new_nm = f"Zone position memory ({orient}, {mode} copy)"
            else:
                if not mode:
                    new_nm = "Zone position (current)"
                elif s.get("copy_of"):
                    new_nm = f"Zone position ({mode})"
                else:
                    new_nm = f"Zone position ({mode} copy)"
        if new_nm is not None:
            s["name"] = new_nm


def _normalize_iso_and_enlarge(settings: list[dict], menus_rebuilt: bool = True, doc_tier: str | None = None) -> None:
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

    # Un-hijack Monitor Brightness and Viewfinder Bright. manual (-2..+2) children and attach inactive_when
    for host_lbl, inactive_label in (("Monitor Brightness", "Sunny Weather"), ("Viewfinder Bright.", "Auto")):
        setup_s = next(
            (s for s in settings if s.get("row") == [host_lbl, "Brightness Setup"] and len(s.get("row_at") or ()) == 2),
            None,
        )
        manual_s = next(
            (s for s in settings if s.get("row") == [host_lbl] and len(s.get("row_at") or ()) == 1),
            None,
        )
        if manual_s is not None and setup_s is not None:
            at0 = manual_s["row_at"][0]
            manual_s["row"] = [host_lbl, "Manual Brightness"]
            manual_s["row_at"] = [at0, 1]
            if isinstance(manual_s.get("row_places"), dict):
                for rp in manual_s["row_places"].values():
                    if isinstance(rp, dict) and rp.get("row") == [host_lbl] and len(rp.get("row_at") or ()) == 1:
                        rp["row"] = [host_lbl, "Manual Brightness"]
                        rp["row_at"] = [rp["row_at"][0], 1]
            if not manual_s.get("inactive_when"):
                off_vals = [int(v[0]) for v in (setup_s.get("values") or ()) if isinstance(v, list) and len(v) >= 2 and str(v[1]).strip().lower() == inactive_label.lower()]
                man_val = next((int(v[0]) for v in (setup_s.get("values") or ()) if isinstance(v, list) and len(v) >= 2 and str(v[1]).strip().lower() == "manual"), None)
                if off_vals and man_val is not None:
                    manual_s["inactive_when"] = {
                        "record": setup_s["id"],
                        "name": setup_s["name"],
                        "values": off_vals,
                        "unlock": man_val,
                        "unlock_label": "Manual",
                    }

    # Scope Shoot Mode records to the camera menu(s) they actually govern so Stills doesn't show S&Q/Time-lapse rows.
    has_movie_shoot_mode = any(
        s.get("row") in (["Exposure Mode"], ["Shoot Mode"])
        and (
            s.get("name") in ("Shoot Mode (Movie)", "Shoot Mode / Movie", "Exposure mode (Movie)", "Exposure Ctrl Type")
            or (s.get("row") in (["Exposure Mode"], ["Shoot Mode"]) and (s.get("row_menus") or ()) == ["Movie"])
        )
        for s in settings
    )
    if menus_rebuilt or doc_tier in ("unverified", "mixed"):
        for s in settings:
            if s.get("row") != ["Shoot Mode"]:
                continue
            rm = s.get("row_menus")
            if not isinstance(rm, list):
                continue
            nm = s.get("name") or ""
            is_unv_or_mixed = doc_tier in ("unverified", "mixed")
            want_menu = None
            if nm in ("Exposure mode (P/A/S/M)", "Shoot Mode / Stills"):
                want_menu = "Still"
            elif nm in ("Exposure mode (Movie)", "Shoot Mode / Movie", "Shoot Mode (Movie)"):
                want_menu = "Movie"
            elif nm in (
                "S&Q Shoot Mode: Motion or Time-lapse",
                "Exposure mode (S&Q Motion)",
                "Exposure mode (time-lapse)",
                "Shoot Mode / S&Q Motion",
                "Shoot Mode / Time-lapse",
            ):
                want_menu = "S&Q" if "S&Q" in rm else "Movie"
            elif is_unv_or_mixed and has_movie_shoot_mode and len(s.get("values") or ()) != 25 and (
                nm in ("Shoot Mode (Stills)", "Shoot Mode (Menu)")
                or any(str(pair[1]) in ("Superior Auto", "Auto Mode", "Scene Selection")
                       for pair in (s.get("values") or ()) if isinstance(pair, list) and len(pair) > 1)
            ):
                want_menu = "Still"
            if want_menu and want_menu in rm and rm != [want_menu]:
                s["row_menus"] = [want_menu]
                if isinstance(s.get("row_places"), dict):
                    s["row_places"] = {k: v for k, v in s["row_places"].items() if k == want_menu}
                    if not s["row_places"]:
                        s.pop("row_places", None)

    # Nest Reg. Flash Shooting Set sub-parameters under Shutter Speed Range and ISO (matching ILCE-7M5).
    flash_sub = {
        "Reg. Flash Shooting Set: Flash ISO": ("ISO", None, None),
        "Reg. Flash Shooting Set: ISO": ("ISO", None, None),
        "Reg. Flash Shooting Set: ISO AUTO Min": ("ISO", 1, "ISO AUTO Minimum"),
        "Reg. Flash Shooting Set: ISO AUTO Max": ("ISO", 1, "ISO AUTO Maximum"),
        "Reg. Flash Shooting Set: Shutter Speed Min": ("Shutter Speed Range", 0, "Minimum Speed"),
        "Reg. Flash Shooting Set: Shutter Speed Max": ("Shutter Speed Range", 0, "Maximum Speed"),
        "SS Range Flash Shooting MIN": ("Shutter Speed Range", 0, "Minimum Speed"),
        "SS Range Flash Shooting MAX": ("Shutter Speed Range", 0, "Maximum Speed"),
    }
    for s in settings:
        nm = s.get("name") or ""
        spec = flash_sub.get(nm)
        if spec is None or s.get("row") != ["Reg. Flash Shooting Set"] or len(s.get("row_at") or ()) != 1:
            continue
        if nm == "Reg. Flash Shooting Set: ISO" and len(s.get("values") or ()) <= 2:
            continue
        at0 = s["row_at"][0]
        head_lbl, head_idx, leaf_lbl = spec
        if head_idx is None:
            new_row = ["Reg. Flash Shooting Set", head_lbl]
            new_at_tail = [1]
        else:
            leaf_idx = 0 if ("Min" in nm or "MIN" in nm) else 1
            new_row = ["Reg. Flash Shooting Set", head_lbl, leaf_lbl]
            new_at_tail = [head_idx, leaf_idx]
        s["row"] = new_row
        s["row_at"] = [at0, *new_at_tail]
        if isinstance(s.get("row_places"), dict):
            for rp in s["row_places"].values():
                if isinstance(rp, dict) and rp.get("row") == ["Reg. Flash Shooting Set"] and len(rp.get("row_at") or ()) == 1:
                    rp["row"] = list(new_row)
                    rp["row_at"] = [rp["row_at"][0], *new_at_tail]

    if doc_tier in ("unverified", "mixed"):
        rf_iso_min = next(
            (s for s in settings
             if s.get("row") == ["Reg. Flash Shooting Set", "ISO", "ISO AUTO Minimum"] and s.get("row_at")),
            None,
        )
        has_flash_iso_row = any(
            s.get("row") == ["Reg. Flash Shooting Set", "ISO"] for s in settings
        )
        if rf_iso_min is not None and not has_flash_iso_row:
            iso_cands = [
                s for s in settings
                if "row" not in s and s.get("tab") == "Exposure/Color" and s.get("group") == "Exposure"
                and s.get("name") == "ISO" and len(s.get("values") or ()) > 10
                and (s.get("proved") or {}).get("evidence_tier") == "unverified"
            ]
            if len(iso_cands) == 1:
                fc = iso_cands[0]
                fc["name"] = "Reg. Flash Shooting Set: ISO"
                fc["group"] = rf_iso_min.get("row_group") or rf_iso_min.get("group") or "Flash"
                _set_place_field(fc, "row", ["Reg. Flash Shooting Set", "ISO"])
                _set_place_field(fc, "row_at", [rf_iso_min["row_at"][0], 1])
                if rf_iso_min.get("row_menus"):
                    _set_place_field(fc, "row_menus", list(rf_iso_min["row_menus"]))
                fc.pop("expert", None)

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
        host_labels = {str(v[1]).strip() for v in (recog_host.get("values") or ()) if isinstance(v, list) and len(v) > 1}
        has_combined_ab = "Animal/Bird" in host_labels and "Animal" not in host_labels
        subj_map = {
            "human": "Human",
            "animal bird": "Animal/Bird",
            "animal/bird": "Animal/Bird",
            "animal": "Animal/Bird" if has_combined_ab else "Animal",
            "individual animal": "Animal/Bird" if has_combined_ab else "Animal",
            "individual": "Animal/Bird",
            "bird": "Animal/Bird" if has_combined_ab else "Bird",
            "individual bird": "Animal/Bird" if has_combined_ab else "Bird",
            "insect": "Insect",
            "car train": "Car/Train",
            "car/train": "Car/Train",
            "plane": "Airplane",
            "airplane": "Airplane",
        }
        param_idx_map = {
            "Recognition Priority Set.": 0,
            "Tracking Shift Range": 1,
            "Tracking Persistence Lvl": 2,
            "Recognition Sensitivity": 3,
            "Recognition Part": 4,
            "Recog. Part Sel. Settings": 5,
            "Animal: Detailed Setting": 6,
            "Bird: Detailed Settings": 7,
        }
        existing_subj_at: dict[str, int] = {}
        for s in settings:
            r = s.get("row") or []
            ra = s.get("row_at") or []
            if len(r) == 2 and r[0] == "Recognition Target" and len(ra) >= 2:
                existing_subj_at.setdefault(r[1], ra[1])
        fallback_subj_idx = {"Auto": 0, "Human": 1, "Animal/Bird": 2, "Animal": 3, "Bird": 4, "Insect": 5, "Car/Train": 6, "Airplane": 7}
        for s in settings:
            row = s.get("row") or []
            if len(row) < 2 or row[0] != "Manage Licenses" or row[1] not in param_idx_map:
                continue
            p_lbl = row[1]
            if p_lbl == "Recognition Priority Set.":
                subj_label = "Animal/Bird"
            else:
                mq = re.search(r"\(([^)]+)\)\s*$", s.get("name") or "")
                qual = re.sub(r"\s+", " ", mq.group(1).strip().lower()) if mq else ""
                subj_label = subj_map.get(qual, "Auto")
            subj_idx = existing_subj_at.get(subj_label, fallback_subj_idx.get(subj_label, 10))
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
                if "row_menus" in iv_host:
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
            if "row_menus" in bulb_host:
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
            if "row_menus" in cam_id_host:
                _set_place_field(reel_cand, "row_menus", list(cam_id_host["row_menus"]))
            reel_cand.pop("expert", None)


def _normalize_cross_body_fidelity(
    doc: dict,
    settings: list[dict],
    doc_tier: str | None,
    tile_keys: frozenset = frozenset(),
) -> None:
    """Apply cross-camera fidelity hygiene before Expert marking: unplace internal/non-camera unverified rows,
    strip bogus Aperture ranges, link Drive Mode companions via under_option, hide unverified Creative Look preset
    non-camera records, disambiguate duplicate Draft labels, and mark unverified '-' sentinels in not_offered."""
    model = (doc.get("camera") or {}).get("model") or ""
    cam_menu_names = [m["name"] for m in ((doc.get("camera") or {}).get("menus") or ()) if m.get("name")]
    lm_key = ((doc.get("camera") or {}).get("live_mode") or {}).get("key")

    def _is_unverified(s: dict) -> bool:
        p = s.get("proved") or {}
        return p.get("evidence_tier") == "unverified"

    dedicated_sm_menus = {
        m
        for s2 in settings
        if s2.get("row") == ["Shoot Mode"]
        and not (
            s2.get("name") in ("Shoot Mode", "Shoot Mode (Menu)")
            and len(s2.get("values") or ()) == 25
            and _is_unverified(s2)
        )
        and s2.get("name") not in ("Shoot Mode Switch Position", "Shoot Mode (Option)")
        and not (s2.get("key") == lm_key and s2.get("name") not in ("Shoot Mode", "Shoot Mode (Menu)"))
        for m in (s2.get("row_menus") or ())
    }

    def _unplace(s: dict) -> None:
        for pf in ("row", "row_at", "row_menus", "row_places", "row_tab", "row_group", "under_option"):
            s.pop(pf, None)

    def _mark_not_on_camera(s: dict, why: str) -> None:
        s.setdefault("proved", {})["unproved_reason"] = {"kind": "not_on_camera", "why": why}

    # Check whether this body's primary Focus Area list lacks Spot: XS.
    fa_lists = [s for s in settings if s.get("values") and s.get("name") == "Focus Area memory (horizontal)"]
    if not fa_lists:
        fa_lists = [
            s for s in settings
            if s.get("values")
            and s.get("row") == ["Focus Area"]
            and not s.get("expert")
            and "contrast detect" not in (s.get("name") or "").lower()
            and len(s.get("values") or ()) >= 15
        ]
    fa_labels = {
        str(v[1])
        for s in fa_lists
        for v in (s.get("values") or ())
        if isinstance(v, list) and len(v) > 1
    }
    has_spot_family = any("Spot: S" in lab or "Flexible Spot S" in lab for lab in fa_labels)
    lacks_spot_xs = has_spot_family and not any("XS" in lab for lab in fa_labels)

    has_proved_recog_airplane = any(
        s.get("row") == ["Recog Trgt Select Set"]
        and (s.get("name") or "").endswith(": Airplane")
        and not _is_unverified(s)
        for s in settings
    )

    dm_primary = next(
        (s for s in settings if s.get("row") == ["Drive Mode"] and s.get("name") == "Drive Mode" and s.get("values")),
        None,
    )
    dm_opts = [
        str(v[1])
        for v in (dm_primary.get("values") or ())
        if isinstance(v, list) and len(v) > 1
    ] if dm_primary is not None else []
    dm_opt_low = {opt.strip().lower(): opt for opt in dm_opts}

    dm_companion_map = {
        "Drive Mode Cont. Shooting": (("continuous shooting", "cont. shooting", "cont. shooting hi+", "continuous shooting: hi+"), False),
        "Drive Mode Single Burst Shooting": (("single burst shooting", "single burst"), True),
        "Drive Mode Self Timer": (("self-timer(single)", "self-timer", "self timer"), False),
        "Drive Mode Self Portrait": (("self-portrait", "self portrait"), True),
        "Drive Mode Cont. Self Timer": (("self-timer(cont.)", "self-timer(cont)", "cont. self timer"), False),
        "Drive Mode Cont. Bracket": (("cont. bracket",), False),
        "Drive Mode Bracket Single": (("single bracket", "bracket single"), False),
        "Drive Mode White Balance Bracket": (("white balance bracket", "wb bracket"), False),
        "Drive Mode DRO ADV Bracket": (("dro bracket", "dro adv bracket"), False),
    }

    ck_code_fixes = {
        222: ("Fixed Speed", "Custom Key Zoom: Fixed Speed STBY"),
        223: ("Fixed Speed", "Custom Key Zoom: Fixed Speed REC"),
        227: ("Fixed Speed", "Remote Zoom: Fixed Speed STBY"),
        228: ("Fixed Speed", "Remote Zoom: Fixed Speed REC"),
        767: ("Record Setting", "S&Q Record Setting"),
        779: ("Add Rating", "Add Rating (1 star)"),
        780: ("Add Rating", "Add Rating (2 stars)"),
        781: ("Add Rating", "Add Rating (3 stars)"),
        782: ("Add Rating", "Add Rating (4 stars)"),
        783: ("Add Rating", "Add Rating (5 stars)"),
        840: ("Move AF Frame : Std", "Move AF Frame ↔: Std"),
        841: ("Move AF Frame : L", "Move AF Frame ↔: L"),
        842: ("Move AF Frame : Std", "Move AF Frame ↕: Std"),
        843: ("Move AF Frame : L", "Move AF Frame ↕: L"),
        1174: ("Record Setting", "Time-lapse Record Setting"),
    }

    # Link ISO AUTO Minimum / Maximum under ISO's AUTO / ISO AUTO option so ISO stays a single middle-pane row.
    iso_owners = [
        s for s in settings
        if s.get("area") == "global" and s.get("row") == ["ISO"] and (s.get("name") or "") == "ISO" and s.get("values")
    ]
    iso_auto_opt = next(
        (
            str(v[1])
            for o in iso_owners
            for v in (o.get("values") or ())
            if isinstance(v, list) and len(v) > 1 and str(v[1]).strip().lower() in ("auto", "iso auto")
        ),
        None,
    )
    if iso_auto_opt is not None:
        for s in settings:
            if (
                s.get("area") == "global"
                and s.get("row") == ["ISO"]
                and not s.get("under_option")
                and (s.get("name") or "").lower().startswith(("iso auto minimum", "iso auto maximum"))
            ):
                _set_place_field(s, "under_option", iso_auto_opt)
                if isinstance(s.get("row_places"), dict):
                    for rp in s["row_places"].values():
                        if isinstance(rp, dict) and rp.get("row") == ["ISO"]:
                            rp["under_option"] = iso_auto_opt

    # Attach Zebra Level Custom 1 / Custom 2 under_option on Draft / mixed bodies where missing.
    zebra_opts = {
        str(v[1])
        for o in settings
        if o.get("area") == "global" and o.get("row") == ["Zebra Level"] and (o.get("name") or "") == "Zebra Level"
        for v in (o.get("values") or ())
        if isinstance(v, list) and len(v) > 1
    }

    for s in settings:
        nm = s.get("name") or ""
        unv = _is_unverified(s)
        vals = s.get("values") or []

        if (
            doc_tier in ("unverified", "mixed")
            and unv
            and (s.get("row") or [])[:2] in (["Zebra Level", "Custom 1"], ["Zebra Level", "Custom 2"])
            and not s.get("under_option")
            and s["row"][1] in zebra_opts
        ):
            z_opt = s["row"][1]
            _set_place_field(s, "under_option", z_opt)
            if isinstance(s.get("row_places"), dict):
                for rp in s["row_places"].values():
                    if isinstance(rp, dict) and (rp.get("row") or [])[:2] == ["Zebra Level", z_opt]:
                        rp["under_option"] = z_opt

        # Strip bogus [0, 32767] range + step on Aperture (F-number) dropdowns.
        if nm == "Aperture (F-number)" and len(vals) >= 15 and s.get("range"):
            s.pop("range", None)
            s.pop("step", None)

        # Unplace internal Drive Mode limit / switch / option duplicates when unverified and not a tile key.
        if unv and s.get("key") not in tile_keys and nm in (
            "Drive Mode Cont. Shooting Limited",
            "Shoot Mode Switch Position",
            "Shoot Mode (Option)",
        ):
            _unplace(s)

        # Keep 25-value unverified Shoot Mode covering only menus lacking a dedicated Shoot Mode row
        # (all menus when it is itself a tile key, e.g. FX3/FX3A/FX30; Movie/S&Q on ILCE-1/7SM3; Still elsewhere -> expert).
        if unv and s.get("row") == ["Shoot Mode"] and nm in ("Shoot Mode", "Shoot Mode (Menu)") and len(vals) == 25 and cam_menu_names:
            if s.get("key") in tile_keys:
                want_rm = list(cam_menu_names)
            else:
                uncovered = [m for m in cam_menu_names if m not in dedicated_sm_menus]
                want_rm = uncovered if uncovered else (["Still"] if "Still" in cam_menu_names else [cam_menu_names[0]])
            if s.get("row_menus") != want_rm:
                s["row_menus"] = want_rm
                if isinstance(s.get("row_places"), dict):
                    s["row_places"] = {k: v for k, v in s["row_places"].items() if k in want_rm}
                    if not s["row_places"]:
                        s.pop("row_places", None)

        # Hide Spot XS Focus Area Limit rows on bodies whose Focus Area lacks Spot: XS (e.g. ILCE-7RM5).
        if unv and lacks_spot_xs and s.get("row") == ["Focus Area Limit"] and nm.endswith("Spot XS"):
            _unplace(s)
            _mark_not_on_camera(s, "This camera body has no Spot: XS focus area.")

        # Hide unverified duplicate Recog Trgt Select: Airplane when a proved record already owns it.
        if unv and has_proved_recog_airplane and s.get("row") == ["Recog Trgt Select Set"] and nm == "Recog Trgt Select: Airplane":
            _unplace(s)
            _mark_not_on_camera(s, "Duplicate unverified Airplane recognition record.")

        # Attach Drive Mode companions via under_option (and hide absent Single Burst / Self-portrait rows).
        if doc_tier in ("unverified", "mixed") and unv and s.get("row") == ["Drive Mode"] and not s.get("under_option") and nm in dm_companion_map:
            cands, hide_if_missing = dm_companion_map[nm]
            matched_opt = next((dm_opt_low[c] for c in cands if c in dm_opt_low), None)
            if matched_opt is not None:
                _set_place_field(s, "under_option", matched_opt)
                if isinstance(s.get("row_places"), dict):
                    for rp in s["row_places"].values():
                        if isinstance(rp, dict) and rp.get("row") == ["Drive Mode"]:
                            rp["under_option"] = matched_opt
            elif hide_if_missing and dm_opts:
                _unplace(s)
                _mark_not_on_camera(s, f"This camera body's Drive Mode does not offer {nm.removeprefix('Drive Mode ')}.")

        # Hide unverified Creative Look BW Saturation and built-in preset Base Look / Look rows.
        grp = s.get("group") or ""
        if unv and grp.startswith("Creative Look "):
            if nm == "Saturation" and (grp == "Creative Look BW" or s.get("index") == 8):
                _unplace(s)
                _mark_not_on_camera(s, "Creative Look BW has no Saturation adjustment on the camera.")
            elif nm in ("Base Look", "Look") and (s.get("index") in range(10) or grp in ("Creative Look FL2", "Creative Look FL3")):
                _unplace(s)
                _mark_not_on_camera(s, "Built-in Creative Look presets have no Base Look selector on the camera.")

        if not unv:
            continue

        # Vlog top-plate Product Showcase key lost its icon in OCR and read as bare "Button".
        if model in ("ZV-E1", "ZV-E10M2") and nm in ("Custom Key (Still): Button", "Custom Key (Movie): Button"):
            nm = nm.replace(": Button", ": Product Showcase Button")
            s["name"] = nm

        if not vals:
            continue

        # Universal single-value string cleanups on unverified settings.
        for pair in vals:
            if not (isinstance(pair, list) and len(pair) == 2):
                continue
            code, lbl = pair[0], pair[1]
            if code == 2090 and lbl == "Function 2090":
                pair[1] = "Play Set of Multi. Media"
            elif lbl == "/Full Frame":
                pair[1] = "APS-C S35/Full Frame"
            elif lbl == "Follow Custom ( / )":
                pair[1] = "Follow Custom (Still/Movie)"
            elif code == 2499 and lbl == "Tracking On +":
                pair[1] = "Tracking On + AF On"

        # Disambiguate contiguous [code, "Tracking:"] runs in Focus Area lists.
        if "Focus Area" in nm:
            by_code = {p[0]: str(p[1]) for p in vals if isinstance(p, list) and len(p) == 2}
            trk_idxs = [i for i, p in enumerate(vals) if isinstance(p, list) and len(p) == 2 and p[1] == "Tracking:"]
            if trk_idxs:
                runs: list[list[int]] = []
                for idx in trk_idxs:
                    if runs and vals[idx][0] == vals[runs[-1][-1]][0] + 1:
                        runs[-1].append(idx)
                    else:
                        runs.append([idx])
                for run in runs:
                    k = len(run)
                    for idx in run:
                        base = by_code.get(vals[idx][0] - k)
                        if base and not base.startswith("Tracking") and base != "Regist Focus Area":
                            vals[idx][1] = f"Tracking: {base.replace('Spot: ', 'Spot ')}"

        # Disambiguate Custom Key / Fn Menu / Button / My Menu duplicate labels.
        if any(w in nm for w in ("Custom Key", "Fn Menu", "Button", "My Menu")):
            codes_present = {p[0]: str(p[1]) for p in vals if isinstance(p, list) and len(p) == 2}
            for pair in vals:
                if not (isinstance(pair, list) and len(pair) == 2):
                    continue
                c, lab = pair[0], pair[1]
                fix = ck_code_fixes.get(c)
                if fix and lab == fix[0]:
                    pair[1] = fix[1]
                elif c == 765 and lab == "Record Setting" and (codes_present.get(767) or codes_present.get(1174)):
                    pair[1] = "Movie Record Setting"
                elif c == 810 and lab == "AEL hold" and 808 in codes_present:
                    pair[1] = "Spot AEL hold"
                elif c == 811 and lab == "AEL toggle" and 809 in codes_present:
                    pair[1] = "Spot AEL toggle"
                elif c == 1171 and lab == "Frame Rate Settings" and 1172 in codes_present:
                    pair[1] = "S&Q Frame Rate Settings"
                elif c == 1172 and lab == "Frame Rate Settings" and 1171 in codes_present:
                    pair[1] = "Time-lapse Frame Rate Settings"
                elif c == 2577 and lab == "FTP Trans. (This Img.)" and 881 in codes_present:
                    pair[1] = "FTP (protect) Trans. (This Img.)"

        # Disambiguate Playback Dial Rating Only (handles both 13..18 and 14..19 offsets).
        if (s.get("row") or [""])[0] == "Image Jump Setting":
            ro_idxs = [i for i, p in enumerate(vals) if isinstance(p, list) and len(p) == 2 and p[1] == "Rating Only"]
            if len(ro_idxs) == 6:
                for st, idx in enumerate(ro_idxs[1:], start=1):
                    vals[idx][1] = f"Rating Only ({'★' * st})"

        # Disambiguate Top Image Rating codes regardless of whether Divider Frame is 1 or 6.
        if "Top Image" in nm:
            rt_idxs = [i for i, p in enumerate(vals) if isinstance(p, list) and len(p) == 2 and p[1] == "Rating"]
            if len(rt_idxs) == 5:
                for st, idx in enumerate(rt_idxs, start=1):
                    vals[idx][1] = f"Rating ({'★' * st})"

        # Disambiguate Dial Setup duplicate Tv Av / Av Tv labels.
        if nm == "Dial Setup" and vals == [[0, "Tv Av"], [1, "Av Tv"], [2, "Tv Av"], [3, "Av Tv"]]:
            vals[2][1] = "Tv Av (2)"
            vals[3][1] = "Av Tv (2)"

        # Disambiguate 25-value Shoot Mode Movie / S&Q duplicate labels.
        if len(vals) == 25 and [p[0] for p in vals[:9] if isinstance(p, list) and len(p) == 2] == list(range(9)) and vals[8][1] == "Movie":
            for i in range(9, 14):
                lab = str(vals[i][1])
                if not lab.startswith("Movie: "):
                    vals[i][1] = f"Movie: {lab}"
            if vals[14][1] == "S&Q Motion" and vals[16][1] == "S&Q Motion":
                vals[16][1] = "S&Q Time-lapse"
            for i in range(19, 24):
                lab = str(vals[i][1])
                if not lab.startswith("S&Q: "):
                    vals[i][1] = f"S&Q: {lab}"

        # Mark unverified [code, "-"] sentinel entries in not_offered.
        dash_codes = [int(p[0]) for p in vals if isinstance(p, list) and len(p) == 2 and p[1] == "-"]
        if dash_codes:
            existing_no = list(s.get("not_offered") or [])
            seen_no = {int(e["value"]) for e in existing_no if isinstance(e, dict) and "value" in e}
            added = False
            for dc in dash_codes:
                if dc not in seen_no:
                    existing_no.append({"value": dc, "label": "-", "why": "Unused firmware placeholder code."})
                    seen_no.add(dc)
                    added = True
            if added:
                if "not_offered" in s:
                    s["not_offered"] = existing_no
                else:
                    rebuilt = {}
                    for k, v in s.items():
                        if k in ("help", "guide", "affects", "option_help") and "not_offered" not in rebuilt:
                            rebuilt["not_offered"] = existing_no
                        rebuilt[k] = v
                    if "not_offered" not in rebuilt:
                        rebuilt["not_offered"] = existing_no
                    s.clear()
                    s.update(rebuilt)

    if doc_tier in ("unverified", "mixed"):
        unv_vsv = [s for s in settings if definitions.is_unverified_setting(s, doc_tier) and s.get("video_system_values")]
        if unv_vsv:
            sample_cs = None
            sample_path = None
            cam_key = definitions.key(doc) if doc.get("model") else ""
            if cam_key:
                try:
                    sample_path = definitions.sample(doc, definitions.path(cam_key))
                except (OSError, ValueError):
                    sample_path = None
            if sample_path and sample_path.exists():
                from camkit import camset
                from . import copies as _copies
                try:
                    sample_cs = camset.read(sample_path)
                except (OSError, ValueError):
                    sample_cs = None
            for s in unv_vsv:
                if menu_rows.norm(s.get("name") or "") == "4koutputsethdmionly":
                    s.pop("video_system_values", None)
                elif (
                    sample_cs is not None
                    and sample_cs.video_system in ("NTSC", "PAL")
                    and str(s.get("key") or "").startswith("global:")
                ):
                    other = [
                        v
                        for vs, vals in s["video_system_values"].items()
                        if vs != sample_cs.video_system
                        for v in vals
                    ]
                    val = _copies.value_of(sample_cs, s["key"], 0)
                    if val is not None and val in other:
                        s.pop("video_system_values", None)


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
    doc = with_menu(with_camera(doc), rebuild)
    for _s in doc.get("settings") or ():
        if _s.get("group"):
            _s["group"] = placement._clean_group_label(_s["group"])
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
    menus_rebuilt_flag = found is not None and not menus_deferred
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
    if doc_tier in ("unverified", "mixed"):
        _ensure_dial_customize_menu(doc)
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
    if doc_tier in ("unverified", "mixed"):
        _rehome_manage_licenses(pre_expert, doc.get("menu") or [], doc_tier)
        _normalize_dial_customize(pre_expert, doc.get("menu") or [], doc_tier)
    _normalize_iso_and_enlarge(pre_expert, menus_rebuilt=menus_rebuilt_flag, doc_tier=doc_tier)
    _normalize_seed_menu_and_groups(doc, pre_expert, doc_tier)
    if doc_tier in ("mixed", "unverified") and not menus_rebuilt_flag:
        _reconcile_mixed_places(pre_expert, doc.get("menu") or [], doc_tier)
    if doc_tier in ("unverified", "mixed"):
        _normalize_af_and_reg(pre_expert, doc_tier)
    _normalize_canonical_submenus(pre_expert, doc_tier)
    _normalize_setting_metadata(pre_expert, doc.get("menu") or [], (doc.get("camera") or {}).get("menus"))
    _normalize_cross_body_fidelity(doc, pre_expert, doc_tier, tile_keys)
    doc["settings"] = [with_scalar(with_expert(s, slots, mirror, by_hand, tile_keys))
                       for s in pre_expert]
    sp_override = _SCREEN_PANES_OVERRIDE.get()
    with_screens(doc, tables.SCREEN_PANES if sp_override is None else sp_override)          # the two-pane screens: "screen" on the master, "pane" on its members
    if getattr(tables, "GROUP_NAMES", None):
        hand_facts.group_names(doc, tables.GROUP_NAMES)
    camera_order(doc)                               # each setting's `order` from the camera's layout, the array sorted by it
    from . import ui_facts
    ui_facts.attach_ui_facts(doc)                   # declarative camera.ui and per-setting UI metadata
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
