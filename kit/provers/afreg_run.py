"""Prove AF Area Registration's records: each Focus Area option chosen in the menu, then Fn held on the shooting screen,
which registers it ("Registered the focus area.") into the Registered AF area records.

    .venv/bin/python -u kit/provers/afreg_run.py --areas missing --list
    .venv/bin/python -u kit/provers/afreg_run.py --allow "Fn hold on the shooting screen" --areas missing [--limit N]
    .venv/bin/python -u kit/provers/afreg_run.py --allow "Fn hold on the shooting screen" --areas "Spot: S,Tracking: Custom 2"
    .venv/bin/python -u kit/provers/afreg_run.py --allow "Fn hold on the shooting screen" --areas missing --grip down
    .venv/bin/python -u kit/provers/afreg_run.py --allow "Fn hold on the shooting screen" --areas missing --grip level
    .venv/bin/python -u kit/provers/afreg_run.py --allow "Fn hold on the shooting screen" --areas "Custom 2,Custom 1" --in-order
    .venv/bin/python -u kit/provers/afreg_run.py --proved                           (the codes the run's lines proved)

--allow "Fn hold on the shooting screen" (FN_HOLD) is the owner's word for the hold: held on the shooting screen with
AF Area Registration On, Fn registers the area, a registration of the kind the playbook's rule 2 names, and the kit
presses no key there but MENU unless a run names it (docs/decisions/0021). A camera run refuses to start without it,
and with any other --allow; every proof line carries it ("allowance", runner.allowed_or_exit). --list and --proved
touch no camera and need none.

The camera (the a1 II, firmware 4.00; runs/<model>_fw<fw>/kit2_afreg, did five of them by hand): with
AF Area Registration On, holding Fn on the shooting screen copies the orientation's live Focus Area memories into the
"Registered AF area" records: its kind, its area (the 24 Focus Area options, numbered as the live memory 0x0f46) and,
for a Tracking option, its start area in two numberings; with Switch V/H AF Area Off one hold writes all three
orientations' copies. The a1 II's hand tables (data/ILCE-1M2_fw4.00/hand_tables_ILCE-1M2_fw4.00.json: their
HAND_PROOFS and NEW_RECORDS entries, and SETTING_OVERRIDES) name them and their values.

--areas: labels as the definition names the area record's values ("Spot: S", "Tracking: Custom 2"), comma-separated;
"missing", the values the area record's proofs have not covered; or "all". --list prints the plan and the codes each
hold must write, and touches no camera. --proved prints the codes the run's applied lines proved, record by record,
for the REG table.

A run is bracketed as every run is (decision 15; runner.prover_session): the start download, then the setup through
the menu, each row set as kit/provers/mode_switch.py's --set sets one (set_row): AF Area Registration = On, Switch V/H
AF Area = Off (grip: AF Point + AF Area), and, when the plan holds a Tracking option (Focus Area offers Tracking under
Continuous AF only: the carousel under Single-shot AF has no Tracking), Mode Dial Control Set's Drive Mode Dial = Set
with Menu, then Drive Mode = Single Shooting (Continuous AF is refused under some drive modes: the camera says so in a
notice when the Focus Mode row is set, so the prover sets Drive Mode to Single Shooting through the menu first and the
restore puts the file's own back; --drive-mode auto|menu|leave), Mode Dial Control Set's Focus Mode Dial = Set with
Menu, then Focus Mode = Continuous AF. A step whose OK is answered by a "not available as follows" notice fails the
setup (the notice left first with MENU, and with its OK where the camera refuses MENU and OK is its only button:
camkit.live.leave_notice); Mode Dial Control Set's note before its table is passed only as --info-ok names it, or as such
a lone OK (proving.screens.pass_note): the console says a notice refused the step and names its frame, and the
notice's words go to the run's events.jsonl only, as a notice can name another setting's value, the camera's own
(decision 16). A download after the setup is kept in setup.jsonl with what it changed. The start file put back at the
end restores the two dials and the drive mode with the rest.
Then per area: MENU, Focus Area by the page scan, the carousel's option (Down/Up, each step read) and its second axis
(Right/Left: the Spot sizes, Custom 1-3, the Tracking areas; kit2_axes/axes.json's values), OK, which closes the menu;
a download (before-<area>), the menu lock's wait, Fn held 1500 ms on the shooting screen (Link.press with Fn allowed:
safety.GUARDED_INPUTS), the message's wait, a download (after-<area>), the diff, and one proof line in the run's
proofs.jsonl, the run marked as one of the camera's proof runs (camkit.runs.PROOF_RUN), which kit/proof_report.py reads
beside the main run:
    {"path": [MENU], "kind": "list", "index": <the area's code>, "label": <the area>, "via", "dat", "base",
     "expected": [{"key", "value"}], "changes": <the registered records' changes>, "side_effects": [keys],
     "applied": <the area record moved to the area's code and every expected record holds its code>, "not_applied"}
tagged with the context ("Switch V/H AF Area Off", and --context). A hold that changed nothing is recorded not applied,
never as a proof. A non-Tracking option's hold also copies the live Tracking start area, the camera's own setting and no
code of that option: those records are side effects, kept by key only (the downloads hold them), named whether the copy
changed them or not, so the report never credits what they held to the area (proof_report.side_named); so is any other
record the hold changed that the plan does not expect. At the end the start
file goes back on and is checked (exit EXIT_UNRESTORED when it did not take), which also puts the setup back.

Nothing the start file holds is printed (decision 16): the plan, each area registered and the codes it wrote (with a
grip the names of the records its hold changed), and the count of records that differ at the end. One trace: when the
registration already holds the plan's first area, that area is registered last (its hold could show no change first),
or, alone, after one other area.

--grip down|up: the owner holds the camera vertically for the whole run (orient_run.py's plumbing): Switch V/H AF Area
= AF Point + AF Area, so a hold writes that orientation's copies alone; Focus Area's dialog, drawn in its portrait
arrangement, is read made upright (orient_run.open_row and step_to; below), the context says the grip, and "missing"
reads that orientation's area record.
Not tried on the camera: whether the setup's lists stay level as the menu pages do (orient_run's note: menus stay
level, dialogs turn); a list read turned fails the setup and the run restores. Each area's line ends "grip down writes:
<names>": every record the hold changed, from the diff of the downloads before and after it, by the
definition's name (one it does not name by its key), the diff whole, never filtered to the records the plan expects:
the copies the plan does not expect are what it is for (the a1 II's "Spot size at AF Area Registration (vertical, grip
down, copy)", the same in the alternate numbering, "Custom area at AF Area Registration (vertical, grip down, copy 1)"
and "(…, copy 2)" were named so from these lines). Nothing is judged of them: they are listed
(names_written).

Held vertically, Vertical Display decides what the screens look like: it is read from the start download
by the record the definition proves its row writes (vertical_display; the a1 II's global:0x18a6), never set, and the
context says what it holds, "Switch V/H AF Area = AF Point + AF Area, camera grip down, Vertical Display Off" or "...,
Vertical Display On" (the hand tables' ORIENTED pattern reads either as grip down), nothing added where it was not
read. Off keeps every screen level: each is read as a level run reads it (no "upright"). On, or not read, the camera
draws Focus Area's dialog and the shooting screen in their portrait arrangement (the menus stay level), and they are
read made upright as 480 x 640 (orient_run.upright; "upright" on the lines): HDMI shows such a screen turned a
quarter, turned back, the SDK's picture (the OSD eyes) unturned but squeezed into its 640 x 480, resized
(kit2_a1fin_framepos_edges_gripdown_vdon's 00048_right.png beside kit2_pass2's 116917_right_upright.png).
The portrait shooting screen the SDK's picture shows is read as it is (camkit.screen.portrait_battery, kit2_hdmi_watch
09511_start.png). A dialog the upright reading cannot read stops the area, saying what the frame read as it is shows,
which eyes the frame came from and how it was made upright (as_it_is).

--grip level: the same setup with the camera standing level, so a hold writes the level copies alone,
proved directly rather than by elimination from the two vertical holds, as kit/provers/framepos_run.py's --grip level
does for the frame positions; every screen is read as a level run reads it (no frame turned upright), and "missing"
and the plan read the horizontal records, as a level run's own area record. Its lines carry the context "Switch V/H AF
Area = AF Point + AF Area, camera level" and "grip": "level" (no "upright"), and each area's line ends "level writes:
<names>". A hold that wrote another orientation's copy instead (the camera held otherwise) is not applied: judge names
the area record that moved.
"""
import argparse
import json
import os
import re
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
sys.path.insert(1, str(Path(__file__).resolve().parent))
from camkit import definitions, jsonl, match, paths, safety  # noqa: E402
from runner import (LATEST_SCAN, add_allow_argument, add_info_ok_argument, add_scan_argument, allowed_or_exit,  # noqa: E402
                    notes_named_or_exit, read_json)

MENU = "AF Area Registration On, Fn held on the shooting screen"   # the proofs' row: the REG table's menu
ROW = "Focus Area"
REG_ROW, VH_ROW, FOCUS_ROW, DIAL_ROW = "AF Area Registration", "Switch V/H AF Area", "Focus Mode", "Mode Dial Control Set"
FOCUS_DIAL, BY_MENU, CONTINUOUS = "Focus Mode Dial", "Set with Menu", "Continuous AF"
DRIVE_ROW, DRIVE_DIAL, SINGLE = "Drive Mode", "Drive Mode Dial", "Single Shooting"
HOLD_MS = 1500
MESSAGE_S = 2.5          # "Registered the focus area." is gone 1.5-3 s after the hold (kit2_afreg 00029-00031)
# --grip: the orientation whose records a hold writes and "missing" reads (no grip, Switch V/H AF Area Off: all three,
# the horizontal area record read); level stands the camera level with each orientation kept apart; down and up hold it
# vertically, where the shooting screen and the dialogs turn (TURNED: read upright, orient_run's plumbing)
ORIENTATIONS = {None: "horizontal", "level": "horizontal", "down": "vertical, grip down", "up": "vertical, grip up"}
GROUPS = tuple(dict.fromkeys(ORIENTATIONS.values()))         # the three orientations, each once
TURNED = ("down", "up")
VH = {None: "Off", "level": "AF Point + AF Area", "down": "AF Point + AF Area", "up": "AF Point + AF Area"}
# Vertical Display: On (the camera's default) turns the shooting screen and some dialogs when the camera is held
# vertically; Off keeps every screen level however it is held (the owner). Its row and options as the
# definition names them; read from the start download (vertical_display), never set by a run
VD_ROW, VD_ON, VD_OFF = "Vertical Display", "On", "Off"
PARTS = ("area", "kind", "Tracking start area", "Tracking start area, alt numbering")
NAME = "Registered AF area: {part} ({orientation})"            # their names in the hand tables (SETTING_OVERRIDES, NEW_RECORDS)
# the owner's word for the hold, given per run as --allow: Fn held on the shooting screen with AF Area Registration On
# registers the area (a registration: the playbook's rule 2), a press the kit makes there only when named (decision 21)
FN_HOLD = "Fn hold on the shooting screen"


# ---------------------------------------------------------------- the plan, from the definition (no camera)

def records(doc: dict, orientation: str) -> dict:
    """{part: the definition's setting} of one orientation's Registered AF area records, by the REG table's names; a
    definition without the area record cannot plan."""
    by_name = {s["name"]: s for s in doc.get("settings") or []}
    out = {p: by_name[n] for p in PARTS if (n := NAME.format(part=p, orientation=orientation)) in by_name}
    if "area" not in out:
        sys.exit(f"afreg_run: the definition has no {NAME.format(part='area', orientation=orientation)!r}")
    return out


def bare(label) -> str:
    """A label compared without case, spaces or colons ("Tracking: Spot S", "tracking spot s" and the axis walk's
    "Tracking: SpotS" alike)."""
    return re.sub(r"[\s:]+", "", match.key(label))


def kind_of(label: str) -> str:
    """The kind record's label for an area: Tracking, Spot, Custom, or the area itself (Wide, Zone, ...)."""
    if label.startswith("Tracking:"):
        return "Tracking"
    if label.startswith("Spot:"):
        return "Spot"
    return "Custom" if re.fullmatch(r"Custom \d", label) else label


def start_of(label: str) -> str | None:
    """A Tracking area's start area as the start records label it ("Tracking: Spot S" -> "Spot: S"); None for any
    other area, whose hold copies the live Tracking start area, no code of its own."""
    if not label.startswith("Tracking:"):
        return None
    sub = label.split(":", 1)[1].strip()
    return f"Spot: {sub[5:]}" if sub.startswith("Spot ") else sub


def code_of(setting: dict, label: str) -> int | None:
    hits = [v for v, lab in setting.get("values") or [] if bare(lab) == bare(label)]
    return hits[0] if len(hits) == 1 else None


def plan(doc: dict, areas: str, grip: str | None = None, in_order: bool = False) -> list:
    """[{"label", "code", "expected": {key: code}, "copied", "own_key", "other_area_keys"}] for the areas asked for, in the area
    record's order, or with `in_order` labels in the order given (--in-order: "Custom 2,Custom 1" moves the Custom area
    copies a hold writes from the area both ways, so Custom 1 is seen written): "missing", its values not in its
    proved.values; "all"; else the labels given. Level (no grip), with
    Switch V/H AF Area Off, a hold writes all three orientations, so each one's records are expected; with a grip, that
    orientation's alone (--grip level: the horizontal ones). copied: a non-Tracking area's Tracking start area records
    of those orientations, which its hold copies from the live start area (the camera's own setting): side effects,
    whatever they hold after. own_key is the area record of the orientation the plan reads ("missing" too);
    other_area_keys the area records of the orientations not expected (judge names one that moved instead)."""
    orientation = ORIENTATIONS[grip]
    own = records(doc, orientation)["area"]
    values = [(v, lab) for v, lab in own.get("values") or []]
    if areas == "all":
        chosen = values
    elif areas == "missing":
        done = set((own.get("proved") or {}).get("values") or ())
        chosen = [x for x in values if x[0] not in done]
    else:
        asked = [x.strip() for x in areas.split(",") if x.strip()]
        unknown = [x for x in asked if not any(bare(lab) == bare(x) for _, lab in values)]
        if unknown or not asked:
            sys.exit(f"afreg_run: --areas {areas!r}: {unknown or 'nothing'} not among {[lab for _, lab in values]}")
        chosen = [x for x in values if any(bare(x[1]) == bare(a) for a in asked)]
        if in_order:
            chosen = [x for a in dict.fromkeys(bare(a) for a in asked) for x in values if bare(x[1]) == a]
    every = {o: records(doc, o) for o in ([orientation] if grip else GROUPS)}
    names = {s["name"]: s["key"] for s in doc.get("settings") or []}
    others = [k for o in GROUPS if o not in every
              and (k := names.get(NAME.format(part="area", orientation=o)))]
    out = []
    for code, label in chosen:
        expected, copied = {}, []
        for recs in every.values():
            for part, s in recs.items():
                lab = {"area": label, "kind": kind_of(label)}.get(part) or start_of(label)
                if lab is None:
                    copied.append(s["key"])     # a non-Tracking area's start: the live one, copied (a side effect)
                    continue
                c = code_of(s, lab)
                if c is None:
                    sys.exit(f"afreg_run: {s['name']} has no value {lab!r} (for {label!r})")
                expected[s["key"]] = c
        out.append({"label": label, "code": code, "expected": expected, "copied": sorted(copied),
                    "own_key": own["key"], "other_area_keys": others})
    return out


def ordered(todo: list, held, every: list, keep: bool = False) -> list:
    """The plan with its first area put last when the registration already holds it (`held`, the area record's value
    after the setup), since its hold could show no change; a plan of that one area alone, or one whose order is to be
    kept (`keep`, --in-order), gets another area first (the first non-Tracking one of `every`, which needs no Focus
    Mode). Nothing is said: the order is the trace."""
    if not todo or todo[0]["code"] != held:
        return list(todo)
    if len(todo) > 1 and not keep:
        return todo[1:] + todo[:1]
    other = next(t for t in every if t["code"] != held and not t["label"].startswith("Tracking"))
    return [other] + list(todo)


def judge(t: dict, changes: list, after: dict) -> tuple:
    """(the changes credited to the area, the side effects (keys only: the other records that changed, and the start
    area copies the plan names, changed or not), applied, why not). Applied: the plan's own area record moved to the
    area's code, and every expected record holds its code after the hold. A hold that changed nothing is never applied.
    `changes`: [{"key", "before", "after"}]; `after`: {key: value} of the expected records in the download after the
    hold."""
    moved = {c["key"]: c for c in changes}
    credited = [c for c in changes if c["key"] in t["expected"]]
    side = sorted({k for k in moved if k not in t["expected"]} | set(t.get("copied") or ()))
    wrong = sorted(k for k, v in t["expected"].items() if after.get(k) != v)
    own = moved.get(t["own_key"])
    why = None
    if not changes:
        why = "nothing changed: the hold registered nothing"
    elif own is None or own["after"] != t["code"]:
        why = f"{t['own_key']} did not move to {t['code']}"
        swapped = [k for k in t.get("other_area_keys") or () if k in moved and moved[k]["after"] == t["code"]]
        if swapped:
            why += f" ({', '.join(swapped)} did: the copy written is not the one the definition names)"
    elif wrong:
        why = f"not on the expected code after the hold: {', '.join(wrong)}"
    return credited, side, why is None, why


def context_of(grip: str | None, extra: str | None, vertical: str | None = None) -> str:
    """The state the holds are made in, which every proof line carries: Switch V/H AF Area Off, or with a grip AF Point
    + AF Area and how the camera stands ("camera grip down"; "camera level", as the hand tables' ORIENTED reads it),
    held vertically with Vertical Display read (`vertical`, from the start download: screens_held) "Vertical Display
    Off" or "Vertical Display On" after it, nothing where it was not read, then --context."""
    base = f"{VH_ROW} = {VH[grip]}, camera {held_words(grip)}" if grip else f"{VH_ROW} {VH[None]}"
    if grip in TURNED and vertical in (VD_ON, VD_OFF):
        base += f", {VD_ROW} {vertical}"
    return f"{base}, {extra}" if extra else base


def turned_of(grip: str | None, vertical: str | None = None) -> str | None:
    """The grip whose screens turn (down, up), as the upright readers take it; None level, with --grip level too, and
    held vertically with Vertical Display Off (`vertical`), which keeps every screen level."""
    return grip if grip in TURNED and vertical != VD_OFF else None


def setting_code(index: dict, path: list, option: str) -> tuple | None:
    """(key, code): the live record a menu row writes, in the definition (`index`: its settings by key), and the code
    its values give `option`; None rather than a guess. The record is the one global setting with a proof of the row
    itself, made in no state the run cannot vouch for: the row's path with no suffix, or with "[by hand]", which says
    how the proof was made, not a state ("Viewfinder Bright. > Brightness Setup [by hand]"); a proof only "[Movie mode]"
    or under any other state names no record here, and neither does a setting's name alone. The option's code: the one
    label written exactly as the option is given; with none, the one label camkit.match.index_of names, the kit's rule
    for naming an option from a reading (match.norm, which keeps a decimal point between digits and compares digits
    exactly: "F1.1" is not "F11", 2.5" not 25"; else the only label match.same takes). None when no label, or more than
    one, is named at the step that decides: never the first of several."""
    hit = row_record(index, path)
    if hit is None:
        return None
    values = [(v, lab) for v, lab in hit.get("values") or []]
    exact = [i for i, (_, lab) in enumerate(values) if str(lab).strip() == str(option).strip()]
    i = (exact[0] if len(exact) == 1 else None) if exact else match.index_of([lab for _, lab in values], option)
    return None if i is None else (hit["key"], values[i][0])


def row_record(index: dict, path: list) -> dict | None:
    """The one global setting of the definition (`index`) with a proof of the menu row `path` itself, made in no state a
    run cannot vouch for (the row's path with no suffix, or "[by hand]"); None when none, or several, has one."""
    row = " > ".join(path)

    def vouched(menu: str) -> bool:
        m = re.fullmatch(r"(.*?)(?: \[([^\]]*)\])?", menu)
        return m.group(1) == row and m.group(2) in (None, "by hand")
    hits = [s for k, s in index.items() if k.startswith("global:")
            and any(vouched(m) for m in (s.get("proved") or {}).get("menu") or [])]
    return hits[0] if len(hits) == 1 else None


# a shooting mode as a definition's "modes" names it ("still image, movie, S&Q")
MODE_WORDS = {"Stills": "still image", "Movie": "movie", "S&Q": "S&Q"}


def row_in_mode(index: dict, path: list, mode: str) -> bool | None:
    """Whether the menu row `path` is offered in shooting mode `mode`, as the definition's record it writes says
    (row_record's "modes": "still image, movie, S&Q"); None where the definition names no such record or its modes say
    nothing."""
    s = row_record(index, path)
    said = [m.strip() for m in str((s or {}).get("modes") or "").split(",") if m.strip()]
    return None if not said else MODE_WORDS.get(mode, mode) in said


# how the screens are read held vertically with Vertical Display On, either eyes: after "are read" or "reads <screens>"
PORTRAIT_WORDS = ("in their portrait arrangement, made upright as 480 x 640 (orient_run.upright): turned a quarter "
                  "over HDMI, which shows it turned, resized through the SDK's picture, which squeezes it unturned into "
                  "640 x 480 (a portrait shooting screen it shows read as it is: camkit.screen.portrait_battery)")
TURNED_WORDS = (f"taken as {VD_ON} (the camera's own default): Focus Area's dialog and the shooting screen are read "
                f"{PORTRAIT_WORDS}")


def vertical_display(index: dict, cs) -> tuple:
    """(state, what to say): Vertical Display as the settings file `cs` (the start download) holds it, "On" or "Off", by
    the record the definition (`index`: its settings by key) proves the row writes and the codes its values give On and
    Off (setting_code); None where the definition names no such record, the file holds none, or it holds a code its
    values name neither, and the run reads its screens as with it On, as it did before it read the row. The state is
    said by its label, which the run's context carries (the owner's wish); a code is never said. What is
    said of On, and of not read, holds for either eyes (PORTRAIT_WORDS)."""
    from prove_run import held_value
    on, off = setting_code(index, [VD_ROW], VD_ON), setting_code(index, [VD_ROW], VD_OFF)
    if on is None or off is None or on[0] != off[0]:
        return None, (f"{VD_ROW} not read: the definition names no record its row writes with codes for {VD_ON} and "
                      f"{VD_OFF}; {TURNED_WORDS}")
    key, held = on[0], held_value(cs, on[0])
    if held is None:
        return None, f"{VD_ROW} not read: the start download holds no {key}; {TURNED_WORDS}"
    if held not in (on[1], off[1]):
        return None, (f"{VD_ROW} not read: the start download's {key} holds a code its values name neither {VD_ON} nor "
                      f"{VD_OFF}; {TURNED_WORDS}")
    if held == off[1]:
        return VD_OFF, f"{VD_ROW} {VD_OFF} in the start download ({key}): every screen stays level, read as it is"
    return VD_ON, (f"{VD_ROW} {VD_ON} in the start download ({key}): Focus Area's dialog and the shooting screen are "
                   f"read {PORTRAIT_WORDS}")


def screens_held(grip: str | None, index: dict, cs) -> tuple:
    """(turned, vertical, what to say): how a run held as `grip` reads its screens. Held vertically (down, up) Vertical
    Display is read from the start download `cs` (vertical_display): Off keeps every screen level (turned None), On or
    not read reads them in their portrait arrangement (turned the grip, as before, whose frames orient_run.upright makes
    upright for either eyes); standing level, or with no grip, nothing is read (None, None, "")."""
    if grip not in TURNED:
        return None, None, ""
    vertical, said = vertical_display(index, cs)
    return turned_of(grip, vertical), vertical, said


def vertical_plan(grip: str | None, index: dict) -> str:
    """What a run held vertically will read of Vertical Display, for --list; "" standing level or with no grip."""
    if grip not in TURNED:
        return ""
    on = setting_code(index, [VD_ROW], VD_ON)
    if on is None:
        return f"held vertically: the definition names no {VD_ROW} record, so the context adds nothing; {TURNED_WORDS}"
    return (f"held vertically: {VD_ROW} read from the start download ({on[0]}), the context adding '{VD_ROW} {VD_ON}' "
            f"or '{VD_ROW} {VD_OFF}': {VD_OFF} keeps every screen level, read as it is; {VD_ON}, or not read, reads "
            f"Focus Area's dialog and the shooting screen {PORTRAIT_WORDS}")


def held_words(grip: str) -> str:
    """How a grip holds the camera, as the context and an area's line say it: "level", "grip down", "grip up"."""
    return "level" if grip == "level" else f"grip {grip}"


def names_written(changes: list, index: dict) -> str:
    """Every record a hold changed (the diff of the download before it and the one after), by the definition's name
    (`index`: its settings by key; a set's record found by its set key, "set1:0x0b10" as "set:0x0b10"), one it does not
    name by its key as the diff gives it; "nothing" when none changed. Nothing is judged of them: they are listed."""
    return "; ".join((index.get(re.sub(r"^set\d+:", "set:", c["key"])) or {}).get("name") or c["key"]
                     for c in changes) or "nothing"


def setup_rows(grip: str | None, focus: bool) -> list:
    """[(path, option)] the run sets through the menu after the Focus Mode Dial (focus), in order."""
    rows = [([FOCUS_ROW], CONTINUOUS)] if focus else []
    return rows + [([REG_ROW], "On"), ([VH_ROW], VH[grip])]


def available_dials() -> set[str] | None:
    """Which dial cells Mode Dial Control Set has in the camera's table walk (`proving.base.TABLES`);
    None when the table file does not exist (legacy test compat), or `set()` when `DIAL_ROW` is absent
    or is a `"list"` row rather than a multi-dial `"table"`."""
    from proving import base
    p = Path(base.TABLES)
    if not p.exists():
        return None
    try:
        tables = read_json(p)
    except (OSError, ValueError):
        return None
    if not isinstance(tables, dict) or not tables:
        return None
    entry = tables.get(DIAL_ROW)
    if not isinstance(entry, dict) or entry.get("screen") == "list":
        return set()
    cells = entry.get("cells")
    if not isinstance(cells, list) or not cells:
        return set()
    return {match.key(c.get("row_label")) for c in cells if c.get("row_label")}


def setup_steps(grip: str | None, focus: bool, drive: bool, dials=None) -> list:
    """[(kind, text)] the whole setup in order: kind "dial" (a Mode Dial Control Set cell put on Set with Menu; text is
    the cell), "drive" (Drive Mode's carousel on Single Shooting) or "row" (a list row, set_row; text is its
    "path = option"). A dial absent from `dials` (available_dials) is omitted."""
    steps = []
    if drive:
        if dials is None or match.key(DRIVE_DIAL) in dials:
            steps.append(("dial", DRIVE_DIAL))
        steps.append(("drive", f"{DRIVE_ROW} = {SINGLE}"))
    if focus and (dials is None or match.key(FOCUS_DIAL) in dials):
        steps.append(("dial", FOCUS_DIAL))
    return steps + [("row", f"{' > '.join(p)} = {o}") for p, o in setup_rows(grip, focus)]


def step_name(kind: str, what: str) -> str:
    return f"{DIAL_ROW} / {what} = {BY_MENU}" if kind == "dial" else what


def proof_line(t: dict, got: dict, hold: dict, base: Path, dat: Path, changes: list, after: dict,
               grip: str | None, setup: list, upright: bool | None = None) -> dict:
    """The area's proof line; "upright" where its screens were read turned (`upright`; by default as the grip turns
    them, turned_of), "grip" with any grip."""
    from proving.screens import settled
    credited, side, applied, why = judge(t, changes, after)
    upright = bool(turned_of(grip)) if upright is None else upright
    return {"path": [MENU], "menu": MENU, "kind": "list", "index": t["code"], "label": t["label"],
            "via": f"Focus Area = {t['label']} chosen in the menu, then Fn held {HOLD_MS} ms on the shooting screen",
            "shown": got["shown"], "vlm": settled(got["vlm"]), **{k: got[k] for k in ("read_by", "cell_readings") if k in got},
            "chosen_frame": got["chosen_frame"], "row_frame": got["row_frame"],
            "hold_frames": hold["frames"], "said": hold["said"], "dat": dat.name, "base": base.name,
            "expected": [{"key": k, "value": v} for k, v in t["expected"].items()], "changes": credited,
            "side_effects": side, "applied": applied, **({"not_applied": why} if why else {}), "setup": setup,
            **({"upright": True} if upright else {}), **({"grip": grip} if grip else {})}


def proved_codes(lines: list) -> dict:
    """{record key: sorted codes} the applied lines proved (their expected codes, never a value from before)."""
    out = {}
    for r in lines:
        if r.get("path") == [MENU] and r.get("applied") is True:
            for e in r.get("expected") or []:
                out.setdefault(e["key"], set()).add(e["value"])
    return {k: sorted(v) for k, v in sorted(out.items())}


def hold_allowed(allow) -> bool:
    """Whether a run's --allow words name the Fn hold (FN_HOLD; compared as safety.named compares a row's name)."""
    return safety.named(FN_HOLD, allow)


def slug(label: str) -> str:
    return re.sub(r"[^A-Za-z0-9]+", "-", label).strip("-").lower()


# ---------------------------------------------------------------- the camera

def route(label: str, labels: list, axes: dict) -> tuple | None:
    """(carousel index, axis option or None, axis value index or None) of an area, by pass 1's map of the carousel
    and the axis walk's values (orient_run.which); None when they do not name it once."""
    from orient_run import axis_of, which
    w = which(label, labels, axes)
    if w is None:
        return None
    i, v = w
    return i, (axis_of(labels[i], axes) if v is not None else None), v


def main_of(reading: str, labels: list, axes: dict) -> int | None:
    """The carousel option a reading of its title names: exactly (orient_run.which), else the one label or axis value
    it starts with (an icon read after it: "Custom 3 7"), else the one label of its name before the colon (a size OCR
    garbled: "Spot: XI", "Tracking: Spot ?"), else the one option whose axis values all begin as the reading does
    (the value's digit lost under the frame's corner: "Customß 7" is the Custom option, whichever of its three)."""
    from orient_run import axis_of, which
    from proving.screens import main_name, option_key
    if not reading:
        return None
    w = which(reading, labels, axes)
    if w is not None:
        return w[0]
    k = option_key(reading)
    names = [axes[o]["values"] if (o := axis_of(lab, axes)) else [lab] for lab in labels]
    hits = {i for i, vals in enumerate(names) if any(k.startswith(option_key(v)) for v in vals)}
    if len(hits) != 1:
        hits = {i for i, lab in enumerate(labels) if ":" in lab and ":" in reading
                and option_key(main_name(lab, "dialog")) == option_key(main_name(reading, "dialog"))}
    if len(hits) != 1:
        # the title overdrawn by the frame's own corner ("Customß 7": the Custom 3 box's corner over the title, with the
        # stand-in reader answering the lit cell alone, "C3"; kit2_framepos 01244_reread.png): the one
        # option whose name, or whose axis values' common lead of three characters or more, the reading starts with
        leads = [os.path.commonprefix([option_key(v) for v in vals]) for vals in names]
        hits = {i for i, lead in enumerate(leads) if len(lead) >= 3 and k.startswith(lead)}
    return next(iter(hits)) if len(hits) == 1 else None


def main_at(cam, labels: list, axes: dict) -> int | None:
    """The carousel option under the cursor: the title read once it has redrawn (it follows the strip), else the
    orange-isolated title (when a white focus-frame corner overlaps it), else the vision reader's reading (the owner's
    rule: ask the reader before failing)."""
    from proving.screens import carousel_text, carousel_text_orange, vlm_option
    time.sleep(0.4)
    cam.refresh("reread")
    for read in (lambda: carousel_text(cam), lambda: carousel_text_orange(cam), lambda: vlm_option(cam)):
        i = main_of(read(), labels, axes)
        if i is not None:
            return i
    return None


def choose_level(cam, cycle, model, labels, axes, i, o, v) -> dict:
    """The camera level: MENU, Focus Area by the scan, Right; the carousel's option i (Down/Up the short way, every
    step read, so a carousel one shorter under Single-shot AF still comes round), then axis value v (Right/Left, each
    step read: prove_run.axis_reading). Returns how the axis value was read at the end ({} from the title, or an
    option without an axis; the strip's lit cell says so: {"read_by": "axis cell", ...})."""
    from camkit import ocr
    from mode_switch import find, open_menu
    from prove_run import Failed, axis_reading
    open_menu(cam)
    find(cam, cycle, model, ROW)
    cam.press("right")
    head = ocr.text_in(ocr.read([cam.frame.path])[cam.frame.path], (0, 0, 640, 50))
    if cam.read().kind != "dialog" or "focus area" not in head.lower():
        raise Failed(f"Right on {ROW} opened {cam.read().kind} ({head!r}, {cam.frame.path.name})")
    n = len(labels)
    for _ in range(2 * n + 1):
        cur = main_at(cam, labels, axes)
        if cur == i:
            break
        if cur is None:
            raise Failed(f"{ROW}: which option the carousel is on could not be read ({cam.frame.path.name})")
        d = (i - cur) % n
        cam.press("down" if d <= n - d else "up")
        if cam.read().kind != "dialog":
            raise Failed(f"{ROW}: the carousel closed ({cam.read().kind}, {cam.frame.path.name})")
    else:
        raise Failed(f"{ROW}: {labels[i]!r} never came under the cursor (Focus Area Limit, or no Tracking under "
                     "Single-shot AF?)")
    if o is None:
        return {}
    vals = axes[o]["values"]
    m = len(vals)
    for _ in range(m + 2):
        cur, how = axis_reading(cam, vals)
        if cur == v:
            return how
        if cur is None:
            raise Failed(f"{ROW} / {o}: the axis value could not be read ({cam.frame.path.name})")
        d = (v - cur) % m
        cam.press("right" if d <= m - d else "left")
        if cam.read().kind != "dialog":
            raise Failed(f"{ROW} / {o}: the carousel closed ({cam.read().kind}, {cam.frame.path.name})")
    raise Failed(f"{ROW} / {o}: {vals[v]!r} never came up (Focus Area Limit?)")


def choose_area(cam, run, cycle, model, labels, axes, r: tuple, grip: str | None) -> dict:
    """The area under the carousel's cursor (level, or in its portrait arrangement made upright with a grip down or up,
    which callers pass by turned_of: orient_run's open_row and step_to), checked for a confirmation, read by the second
    reader, OK. The menu closes on OK (kit2_afreg 00024). The portrait dialog reads as no known kind, whose Enter the
    camera refuses by its shape: its OK carries the camera's consent for that one press on this row's own dialog
    (camkit.live.UprightDialog, judged by the camera as a level dialog's Enter on the frame read upright,
    orient_run.dialog_reading), given only here, after the title, the option and the confirmation check above. A notice
    after OK fails the area, its words kept in the run's events alone; held vertically, so does a screen after OK that
    reads neither as the shooting screen nor as a notice, looked at again a second later (a notice drawn in the portrait
    arrangement reads as no known kind, and the area would else be measured as another), its words read upright."""
    from camkit import ocr
    from camkit.live import UprightDialog
    from prove_run import Failed
    from proving.screens import carousel_text, later, vlm_option
    i, o, v = r
    how = {}                                    # how the axis value was read, when the strip's lit cell read it
    if grip:
        from orient_run import GRIPS, dialog_reading, open_row, reading, step_to, upright
        k, shots = GRIPS[grip], run.dir / "upright"
        try:
            open_row(cam, cycle, model, ROW, k, shots)
        except Failed as e:
            raise Failed(f"{e}{as_it_is(cam)}") from None
        step_to(cam, k, shots, labels, axes, "up", lambda w: w is not None and w[0] == i, len(labels),
                f"{ROW}: {labels[i]!r}")
        if v is not None:
            step_to(cam, k, shots, labels, axes, "right", lambda w: w == (i, v), len(axes[o]["values"]),
                    f"{ROW}: {axes[o]['values'][v]!r}")
        shown = reading(cam, k, shots)[1]
        full = ocr.text_in(upright(cam, k, shots), (0, 0, 480, 640))
    else:
        how = choose_level(cam, cycle, model, labels, axes, i, o, v)
        shown = carousel_text(cam)
        full = ocr.text_in(ocr.read([cam.frame.path])[cam.frame.path], (0, 0, 640, 480))
    if safety.confirmation(full):
        raise Failed(f"{ROW}: the dialog reads like a confirmation ({safety.confirmation(full)}): no OK")
    chosen, seen_vlm = cam.frame.path.name, later(vlm_option, cam)
    for attempt in range(3):
        if grip:
            cam.answer_once = UprightDialog(f"{ROW}'s own dialog, read upright, held vertically (grip {grip})", ROW,
                                            lambda c: dialog_reading(c, k, shots))
        try:
            cam.press("enter")
            break
        except safety.ScreenChanged as e:
            if attempt == 2:
                raise
            fresh = (ocr.text_in(upright(cam, k, shots), (0, 0, 480, 640))
                     if grip else ocr.text_in(ocr.read([cam.frame.path])[cam.frame.path], (0, 0, 640, 480)))
            if safety.confirmation(fresh):
                raise Failed(f"{ROW}: the dialog reads like a confirmation ({safety.confirmation(fresh)}): no OK") from e
            if not grip:
                from proving.screens import carousel_text_orange
                if cam.read().kind != "dialog":
                    raise
                if main_of(carousel_text(cam), labels, axes) != i and main_of(carousel_text_orange(cam), labels, axes) != i:
                    raise
            chosen = cam.frame.path.name
    step = f"{ROW} = {axes[o]['values'][v] if v is not None else labels[i]}"
    if grip and cam.read().kind not in ("shooting", "notice"):
        time.sleep(1.0)
        cam.refresh("after-ok")
        kind = cam.read().kind
        if kind not in ("shooting", "notice"):
            name = kept_notice(cam, step, ocr.text_in(upright(cam, k, shots), (0, 0, 480, 640)), "area_notice")
            cam.press("menu")
            raise Failed(f"after OK on {step} the screen ({kind}, {name}) is not the shooting screen: taken for a notice "
                         "drawn held vertically (its words are in the run's events.jsonl)")
    if cam.read().kind == "notice":
        from camkit.live import leave_notice
        said = ocr.text_in(ocr.read([cam.frame.path])[cam.frame.path], (0, 0, 640, 480))
        name = kept_notice(cam, step, said, "area_notice")
        leave_notice(cam)
        raise Failed(f"a notice refused {step} ({name}; its words are in the run's events.jsonl)")
    return {"shown": shown, "vlm": seen_vlm, "chosen_frame": chosen, "row_frame": cam.frame.path.name, **how}


def as_it_is(cam) -> str:
    """What a failed upright reading of Focus Area's dialog adds: whether the frame read as it is, level, shows the
    row's title, and which eyes the frame came from with how it was made upright (orient_run.upright: HDMI's turned a
    quarter back, the SDK's picture, which squeezes the portrait dialog unturned into its 640 x 480, resized to 480 x
    640). Held vertically with Vertical Display On the camera draws the dialog in its portrait arrangement whatever the
    eyes (over HDMI through the SDK's picture); no other way is guessed: the camera's own screen
    is to be looked at."""
    from camkit import ocr
    from orient_run import squeezed
    head = ocr.text_in(ocr.read([cam.frame.path])[cam.frame.path], (0, 0, 640, 50))
    shows = f"shows {ROW}'s title" if bare(ROW) in bare(head) else f"shows no {ROW} title either"
    made = ("the SDK's picture, resized to 480 x 640 (it squeezes the portrait dialog unturned into 640 x 480)"
            if squeezed(cam.frame) else "HDMI's picture, turned a quarter back upright")
    return (f"; read as it is, the frame {shows} ({cam.read().kind}, {cam.frame.path.name}): held vertically with "
            f"{VD_ROW} {VD_ON} the dialog is read in its portrait arrangement, the frame made upright from {made}, and "
            f"no other way is guessed: look at the camera's own screen with {ROW} open")


def dial_cell(name: str = FOCUS_DIAL) -> list:
    """The `name` cell (Focus Mode Dial, Drive Mode Dial) of Mode Dial Control Set's table, as the table walk found it
    (kit2_tables; proving.tables.dial_cell, which mode_switch shares)."""
    from proving import tables
    return tables.dial_cell(name)


def focus_dial_by_menu(cam, cycle, model, dial: str = FOCUS_DIAL):
    """Mode Dial Control Set's `dial` cell = Set with Menu, so Focus Mode (or Drive Mode) is the menu's (the a1 II's
    focus mode and drive mode are dials). Right on the row (a note about the setting first, its OK leading on, as
    mode_switch.dial_by_menu takes it, and a first-time note without its tick box: proving.screens.pass_note, only as the
    run's --info-ok names the note, or where the camera refuses MENU on it and OK is its only button), the table, the
    Focus Mode Dial cell (proving.tables.to_dial_cell, its name read under the picture), Enter, Set with Menu, OK: the
    table takes it at once (table_walk: commit "menu"). The Set All buttons are never pressed. The table's recognition
    and the cell's check are proving.tables', which mode_switch.dial_by_menu shares."""
    from camkit.live import lit_text
    from mode_switch import find, text
    from prove_run import Failed
    from proving.screens import bar_text, option_key, pass_note
    from proving.tables import dial_table, to_dial_cell
    cell = dial_cell(dial)
    find(cam, cycle, model, DIAL_ROW)
    lit = lit_text(cam.frame.image, cam.frame.path)     # the lit bar before Right: --info-ok's judgement reads it
    cam.press("right")
    for _ in range(3):
        t = text(cam)
        if dial_table(cam.read().kind, t):
            break
        if cam.read().kind == "list" or not re.search(r"mode dial|show this again", t, re.I) or safety.confirmation(t):
            name = kept_notice(cam, f"Right on {DIAL_ROW}", t, "dial_screen")
            raise Failed(f"Right on {DIAL_ROW!r} opened {cam.read().kind} ({name}; what it showed is in the run's "
                         "events.jsonl)")
        # the note's OK: --info-ok, or a lone OK where MENU is refused; its words to events.jsonl alone (words=False)
        got = pass_note(cam, DIAL_ROW, lit, words=False)
        if "refused" in got:
            name = kept_notice(cam, f"Right on {DIAL_ROW}", t, "dial_note")
            raise Failed(f"Right on {DIAL_ROW!r} showed a note not passed: {got['refused']} ({name})")
    else:
        raise Failed(f"{DIAL_ROW}: its table did not come ({cam.read().kind}, {cam.frame.path.name})")
    to_dial_cell(cam, cell, dial)
    if safety.confirmation(text(cam)):
        raise Failed(f"{DIAL_ROW}: the table reads like a confirmation ({cam.frame.path.name})")
    cam.press("enter")
    if cam.read().kind != "list":
        raise Failed(f"{DIAL_ROW} / {dial}: Enter opened {cam.read().kind}, not its list ({cam.frame.path.name})")
    for _ in range(4):
        if option_key(match.clean(bar_text(cam))) == option_key(BY_MENU):
            break
        cam.press("down")
    else:
        raise Failed(f"{DIAL_ROW} / {dial}: {BY_MENU!r} is not in its list ({cam.frame.path.name})")
    print(f"{DIAL_ROW} / {dial}: choosing {BY_MENU!r}", flush=True)
    cam.press("enter")
    if cam.read().kind != "table":
        raise Failed(f"{DIAL_ROW}: after OK the screen is {cam.read().kind}, not the table ({cam.frame.path.name})")


def scrub(msg: str) -> str:
    """A failure as printed: without the list's lit option (set_row's "(on '...')"), which can be the held one."""
    return re.sub(r"\s*\(on '.*?'\)", "", msg)


def kept_notice(cam, step: str, words: str | None = None, kind: str = "setup_notice") -> str:
    """The notice (or screen) on the camera kept in the run's events.jsonl (`kind`: the step, the frame, its words, read
    from the screen unless given), never printed nor put in a failure's message, which a run's jsonl stores: a notice
    can name another setting's value, the camera's own (decision 16). Returns the frame's name."""
    from mode_switch import text
    name = cam.frame.path.name
    cam.run.log(kind, step=step, frame=name, notice=" ".join((text(cam) if words is None else words).split()))
    return name


def refused_by_notice(cam, say, step: str):
    """A `say` for set_row (it calls it with "   notice after OK (...)" before closing the notice with MENU): the notice's
    words are kept (kept_notice) and never said; when it is "not available as follows", it is left with MENU, and with its
    OK where the camera refuses MENU and OK is its only button (camkit.live.leave_notice), and the step fails, the
    message naming the step and the notice's frame only."""
    from camkit.live import leave_notice
    from mode_switch import text
    from prove_run import Failed

    def watch(msg: str):
        if "notice after OK" not in msg:
            say(msg)
            return
        t = text(cam)
        refused = re.search(r"not\s+available\s+as\s+follows", t, re.I)
        name = kept_notice(cam, step, t)
        if refused:
            if safety.confirmation(t):          # never Enter on a confirmation (camkit.safety)
                raise Failed(f"a notice after {step} reads like a confirmation ({name}): no Enter; the setup stops "
                             "here and the start file goes back")
            leave_notice(cam)
            raise Failed(f"a notice refused {step} ({name}; its words are in the run's events.jsonl): the setup stops "
                         "here and the start file goes back")
        say(f"   a notice after OK ({name}), closed with MENU; its words are in the run's events.jsonl")
    return watch


def set_setup_row(cam, cycle, model, path: list, option: str, mode: str = "Stills", allowed=(), *,
                  connection: str | None = None, usb: bool = False, allow_audio: bool = False):
    """A setup row put on its option (mode_switch.set_row, on the menu of `mode`) with refused_by_notice watching; a
    failure said without the list's lit option (scrub)."""
    from mode_switch import set_row
    from prove_run import Failed
    step = f"{' > '.join(path)} = {option}"
    try:
        say = refused_by_notice(cam, lambda m: print(m, flush=True), step)
        # set_row's own default is Stills: the mode is passed only where it is another menu's
        set_row(cam, cycle, model, path, option, say,
                **({} if mode == "Stills" else {"mode": mode}),
                **({"allowed": allowed} if allowed else {}),
                **({"connection": connection} if connection is not None else {}),
                **({"usb": True} if usb else {}),
                **({"allow_audio": True} if allow_audio else {}))
    except Failed as e:
        raise Failed(scrub(str(e))) from None


def drive_single(cam, cycle, model):
    """Drive Mode = Single Shooting: the row's carousel (Enter, as bracket_run opens it), Up/Down the short way to
    the option, every step read (carousel_text, the vision reader when it is blank), OK. A notice after OK is left with
    MENU (its OK only where the camera refuses MENU and OK is its only button: camkit.live.leave_notice) and fails the
    step, its words kept in the run's events.jsonl (kept_notice), never printed."""
    from camkit import ocr
    from mode_switch import find, text
    from unblock_run import labels_of
    from prove_run import Failed
    from proving.screens import carousel_text, main_name, option_key, vlm_option
    labels, kind = labels_of([DRIVE_ROW])
    names = [main_name(lab, "dialog") for lab in labels]
    if kind != "dialog" or option_key(SINGLE) not in map(option_key, names):
        raise Failed(f"{DRIVE_ROW}: pass 1's map has no {SINGLE!r} carousel option ({kind})")
    want, n = [option_key(x) for x in names].index(option_key(SINGLE)), len(names)
    find(cam, cycle, model, DRIVE_ROW)
    cam.press("enter")
    head = ocr.text_in(ocr.read([cam.frame.path])[cam.frame.path], (0, 0, 640, 60)).lower()
    if cam.read().kind != "dialog" or "drive mode" not in head:
        raise Failed(f"Enter on {DRIVE_ROW} opened {cam.read().kind} ({cam.frame.path.name}): {head[:60]!r}")
    for _ in range(n + 2):
        time.sleep(0.4)
        cam.refresh("reread")
        hit = []
        for read in (lambda: carousel_text(cam), lambda: vlm_option(cam)):
            k = option_key(main_name(read(), "dialog"))
            hit = [i for i, x in enumerate(names) if k and option_key(x) == k]
            if len(hit) == 1:
                break
        else:
            raise Failed(f"{DRIVE_ROW}: which option the carousel is on could not be read ({cam.frame.path.name})")
        if hit[0] == want:
            break
        d = (want - hit[0]) % n
        cam.press("down" if d <= n - d else "up")
        if cam.read().kind != "dialog":
            raise Failed(f"{DRIVE_ROW}: the carousel closed ({cam.read().kind}, {cam.frame.path.name})")
    else:
        raise Failed(f"{DRIVE_ROW}: {SINGLE!r} never came under the cursor ({cam.frame.path.name})")
    if safety.confirmation(text(cam)):
        raise Failed(f"{DRIVE_ROW}: the dialog reads like a confirmation: no OK ({cam.frame.path.name})")
    print(f"{DRIVE_ROW}: choosing {SINGLE!r}", flush=True)
    cam.press("enter")
    if cam.read().kind == "notice":
        from camkit.live import leave_notice
        t = text(cam)
        name = kept_notice(cam, f"{DRIVE_ROW} = {SINGLE}", t)
        if safety.confirmation(t):              # never Enter on a confirmation (camkit.safety)
            raise Failed(f"a notice after {DRIVE_ROW} = {SINGLE} reads like a confirmation ({name}): no Enter; the "
                         "setup stops here and the start file goes back")
        leave_notice(cam)                       # MENU; the notice's OK only where MENU is refused and OK is alone
        raise Failed(f"a notice refused {DRIVE_ROW} = {SINGLE} ({name}; its words are in the run's events.jsonl): the "
                     "setup stops here and the start file goes back")


def prepare(cam, link, hdmi, run, cycle, model, grip, focus: bool, drive: bool, start: Path) -> tuple:
    """The setup through the menu (setup_steps: the Drive Mode Dial and Drive Mode when `drive`, then the Focus Mode
    Dial when `focus`, then the rows), then a download kept in setup.jsonl with the keys it changed; returns (that
    download, the steps). The count only is printed."""
    from camkit import camset
    from mode_switch import open_menu
    from prove_run import to_shooting
    from proving.base import wait_lock
    from runner import close_screen
    steps = []
    rows = {f"{' > '.join(p)} = {o}": (p, o) for p, o in setup_rows(grip, focus)}
    for kind, what in setup_steps(grip, focus, drive, dials=available_dials()):
        open_menu(cam)
        if kind == "dial":
            focus_dial_by_menu(cam, cycle, model, what)
        elif kind == "drive":
            drive_single(cam, cycle, model)
        else:
            path, option = rows[what]
            set_setup_row(cam, cycle, model, path, option)
        close_screen(cam, link)
        time.sleep(1.0)     # a pause on the shooting screen before the next step's MENU (no download: not the lock)
        steps.append(step_name(kind, what))
    to_shooting(link, hdmi, "the download after the setup")
    ref = link.download("after-setup")                  # camlink waits up to 5 s for the camera to allow it
    done = time.monotonic()
    changed = [c.key for c in camset.diff(camset.read(start), camset.read(ref))]
    jsonl.append(run.dir / "setup.jsonl", {"t": round(time.time(), 3), "steps": steps, "start": start.name,
                                           "after": ref.name, "changed": changed})
    print(f"setup: {'; '.join(steps)}; {len(changed)} records now differ from the start file (the restore puts them "
          "back)", flush=True)
    wait_lock(done, hdmi, clock=time)       # the menu's lock after the download (camkit.session.wait_lock)
    return ref, steps


def shooting_words(cam, run, grip: str | None) -> str:
    """The words on the shooting screen: as it is, level; held vertically (grip), read on the frame made upright
    (orient_run.upright: HDMI's turned back a quarter, the SDK's picture resized; saved in the run's upright folder),
    except where the SDK's picture shows the portrait shooting screen (camkit.screen.portrait_battery: Vertical Display
    On), its portrait arrangement squeezed unturned into 640 x 480, which is read as it is."""
    from camkit import ocr, screen
    from camkit.live import text_of
    if not grip or screen.portrait_battery(cam.frame.image):
        return text_of(cam)
    from orient_run import GRIPS, upright
    return ocr.text_in(upright(cam, GRIPS[grip], run.dir / "upright"), (0, 0, 480, 640))


def ready_to_hold(cam, done_at: float, run=None, grip: str | None = None):
    """After a download the camera says "Saving to the connected device..." and locks the menu a moment (proving.nav
    .after_download waits so before a MENU): the wait before the hold, or framepos_run's multi-selector moves, by the one
    rule every wait after a download goes by (camkit.session.lock_over on what the looks see, from the download's reply
    at `done_at`), with LOCK_S for its floor whatever the eyes: the watched lock was measured for MENU alone, and a key
    the camera drops here is counted all the same (a put-back one move too many) or writes a false "NOT applied"
    proof; then the shooting screen with no message's words read on it. Held
    vertically (grip, which kit/provers/framepos_run.py's --grip passes) the message is looked for on the frame made
    upright too (shooting_words), and a portrait shooting screen whose upright reading holds no text cannot show it
    gone: it is waited on, and after 25 s the run stops saying so."""
    from camkit.live import text_of
    from prove_run import Failed
    from proving.base import LOCK_S, LockSeen, lock_log, lock_measured, lock_over
    eyes = getattr(cam, "hdmi", None)
    measured = lock_measured(eyes)
    time.sleep(1.0)
    seen = LockSeen()
    while True:
        s = cam.refresh("before-hold")
        waited = time.monotonic() - done_at
        seen.see(s.kind)
        unread = False
        why = lock_over(waited, seen, eyes, floor=LOCK_S) if s.kind == "shooting" else ""   # a key, not MENU
        if why:
            up = shooting_words(cam, run, grip) if grip else ""
            unread = bool(grip) and not up.strip()
            if not unread and not re.search(r"saving", f"{text_of(cam)} {up}", re.I):
                lock_log(eyes, why, waited)
                return
        if waited > 25:
            if unread:
                raise Failed(f"held vertically (grip {grip}), the shooting screen made upright reads no text "
                             f"({cam.frame.path.name}): whether the download's message (\"Saving to the connected "
                             f"device...\") has gone cannot be judged on it, so no press goes out; is the camera held "
                             f"grip {grip}?")
            raise Failed(f"before the hold the camera stayed on a {s.kind} screen ({cam.frame.path.name})")
        time.sleep(0.1 if measured else 0.4)


def hold_fn(cam, run, grip: str | None, allowed: bool = False) -> dict:
    """Fn held HOLD_MS on the shooting screen, allowed by name (safety.GUARDED_INPUTS; Link.press marks it so for
    camlink) and named for the shooting screen (on_shooting, decision 21), only when the run was given the owner's word
    for it (allowed: --allow FN_HOLD); the frame after it and the camera's message, read upright with a grip
    (shooting_words)."""
    from prove_run import Failed
    if not allowed:
        raise Failed(f"Fn is held on the shooting screen only with the owner's word: --allow {FN_HOLD!r}")
    if cam.read().kind != "shooting":
        raise Failed(f"not on the shooting screen before the hold ({cam.read().kind}, {cam.frame.path.name})")
    first = cam.frame.path.name
    cam.press("fn", allow=frozenset({"fn"}), hold_ms=HOLD_MS, on_shooting=frozenset({"fn"}))
    said = shooting_words(cam, run, grip)
    m = re.search(r"registered[^.\n]*\.?", said, re.I)
    return {"frames": [first, cam.frame.path.name], "said": m.group(0).strip() if m else "", "screen": cam.read().kind}


class PutOff(Exception):
    """The registration holds the area already before its hold: no change could show."""


AS_GRIP = "as the grip turns them"          # register's default `turned`: turned_of(grip)


def register(cam, link, hdmi, run, cycle, model, labels, axes, t: dict, r: tuple, grip, setup: list, out,
             allowed: bool = False, index: dict | None = None, turned: str | None = AS_GRIP) -> dict:
    """One area: chosen, a download, Fn held (allowed: the owner's word for the hold, hold_fn), a download, the diff,
    one proof line. Held vertically (grip down or up) the dialog and the hold's message are read upright, unless
    `turned` (screens_held) says the screens stay level (Vertical Display Off); --grip level reads them as level. With
    any grip the area's line ends "<grip> writes:" and every record the diff holds, by the definition's names (`index`:
    its settings by key; names_written). Returns the line."""
    from camkit import camset
    from prove_run import held_value, to_shooting
    from proving.base import wait_lock
    from runner import changes_of
    turned = turned_of(grip) if turned == AS_GRIP else turned
    got = choose_area(cam, run, cycle, model, labels, axes, r, turned)
    to_shooting(link, hdmi, "the download before the hold")    # camlink waits for the camera to allow the download
    base = link.download(f"before-{slug(t['label'])}")
    based = time.monotonic()
    if held_value(camset.read(base), t["own_key"]) == t["code"]:
        wait_lock(based, hdmi, clock=time)      # the menu lock after a download, before the next area's MENU
        raise PutOff(t["label"])
    ready_to_hold(cam, based)       # the lock after the download from its reply, as every wait after one is
    hold = hold_fn(cam, run, turned, allowed)
    time.sleep(MESSAGE_S)           # the hold's own message ("Registered the focus area.") going: not the lock
    to_shooting(link, hdmi, "the download after the hold")     # camlink waits for the camera to allow the download
    dat = link.download(f"after-{slug(t['label'])}")
    done = time.monotonic()
    after_cs = camset.read(dat)
    changes = changes_of(camset.diff(camset.read(base), after_cs))
    after = {k: held_value(after_cs, k) for k in t["expected"]}
    line = proof_line(t, got, hold, base, dat, changes, after, grip, setup, upright=bool(turned))
    out.write(json.dumps(line) + "\n")
    out.flush()
    wrote = ", ".join(f"{c['key']} -> {c['after']}" for c in line["changes"]) or "nothing"
    other = f"; {len(line['side_effects'])} side effects, no code of the area ({', '.join(line['side_effects'])})" \
        if line["side_effects"] else ""
    verdict = "registered" if line["applied"] else f"NOT applied ({line['not_applied']})"
    held = f"; {held_words(grip)} writes: {names_written(changes, index or {})}" if grip else ""
    print(f"  {t['label']} (code {t['code']}): {verdict}; wrote {wrote}{other}"
          f"{'' if hold['said'] else '; no message read'}{held}", flush=True)
    wait_lock(done, hdmi, clock=time)       # the menu lock after the download, before the next area's MENU
    return line


def prove(a, doc: dict, todo: list, focus: bool, drive: bool, context: str, allowance: str = "") -> int:
    from camkit.frames import eyes_from_config
    from camkit.runs import Run, mark_proof_run
    from camkit import camset
    from mode_switch import MAY_OPEN
    from unblock_run import labels_of
    from prove_run import AXES, Failed, held_value
    from runner import close_screen, load_scan, proofs_file, prover_session
    labels, kind = labels_of([ROW])
    if kind != "dialog":
        sys.exit(f"{ROW} is a {kind} in pass 1's map, not a carousel")
    axes = {o: info for o, info in read_json(AXES).get(ROW, {}).items() if len(info["values"]) > 1}
    routes = {t["label"]: route(t["label"], labels, axes) for t in todo}
    lost = [lab for lab, r in routes.items() if r is None]
    if lost:
        sys.exit(f"pass 1's map and the axis walk ({AXES}) do not name {lost} once: walk the axes first "
                 "(kit/axis_walk.py --rows 'Focus Area')")
    every = plan(doc, "all", a.grip)
    routes.update({t["label"]: route(t["label"], labels, axes) for t in every if t["label"] not in routes})
    cycle, model = load_scan(a.scan)
    run = Run(a.run)
    mark_proof_run(run.dir, "kit/provers/afreg_run.py")       # the report reads its proofs beside the main run's
    if turned_of(a.grip):
        (run.dir / "upright").mkdir(exist_ok=True)          # the turned frames read upright (orient_run.upright)
    hdmi = eyes_from_config(run)
    index = {s["key"]: s for s in doc.get("settings") or []}
    lines = []
    has_dial = any(k == "dial" for k, _ in setup_steps(a.grip, focus, drive, dials=available_dials()))
    with proofs_file(run, context, {"allowance": allowance} if allowance else None) as out, \
            prover_session(run, hdmi, may_open=MAY_OPEN if has_dial else (), show=0,
                           end_why="the settings download after the registrations") as s:
        cam, link = s.cam, s.link
        # held vertically, Vertical Display in the start download says whether the screens turn (screens_held)
        turned, vertical, said = screens_held(a.grip, index, camset.read(s.start))
        if said:
            print(f"  {said}", flush=True)
        if vertical:                                        # On or Off, as the start download holds it
            out.context = context_of(a.grip, a.context, vertical)
        ref, setup = prepare(cam, link, hdmi, run, cycle, model, a.grip, focus, drive, s.start)
        queue = ordered(todo, held_value(camset.read(ref), todo[0]["own_key"]), every,
                        getattr(a, "in_order", False))
        retried, in_a_row = set(), 0
        while queue:
            t = queue.pop(0)
            if routes.get(t["label"]) is None:
                continue
            try:
                lines.append(register(cam, link, hdmi, run, cycle, model, labels, axes, t, routes[t["label"]],
                                      a.grip, setup, out, hold_allowed(a.allow), index, turned))
                in_a_row = 0
            except PutOff:
                if t["label"] not in retried:
                    retried.add(t["label"])
                    queue.append(t)
                    print(f"  {t['label']}: the registration holds it before the hold; tried again at the end",
                          flush=True)
                else:
                    print(f"  {t['label']}: the registration still holds it: left for another run", flush=True)
            except Failed as e:
                print(f"  {t['label']}: {e}", flush=True)
                close_screen(cam, link)
                in_a_row += 1
                if in_a_row == 3:
                    print("three areas in a row failed: stopping", flush=True)
                    break
    done = {ln["label"] for ln in lines if ln["applied"]}
    missed = [t["label"] for t in todo if t["label"] not in done]     # a setup that stopped the run leaves them all
    print(f"registered and proved: {len(todo) - len(missed)} of {len(todo)}"
          + (f"; not proved: {missed}" if missed else ""), flush=True)
    return 0 if not missed else 1


def discover_probes(grip: str | None) -> list:
    """Fixed probe sequence to locate AF Area Registration records on a new body (--discover)."""
    if grip == "level":
        return ["Zone", "Wide", "Spot: S", "Tracking: Spot M", "Tracking: Zone", "Zone"]
    return ["Zone", "Wide", "Spot: S", "Custom 1", "Tracking: Spot M", "Zone"]


def discover(a, focus: bool, drive: bool, allowance: str, probes: list | None = None) -> int:
    """Discover AF Area Registration record IDs by holding Fn across representative Focus Area options."""
    from camkit import camset
    from camkit.frames import eyes_from_config
    from camkit.runs import Run
    from mode_switch import MAY_OPEN
    from unblock_run import labels_of
    from prove_run import AXES, to_shooting
    from proving.base import wait_lock
    from runner import changes_of, load_scan, prover_session
    probes = probes or discover_probes(a.grip)
    labels, kind = labels_of([ROW])
    if kind != "dialog":
        sys.exit(f"{ROW} is a {kind} in pass 1's map, not a carousel")
    axes = {o: info for o, info in read_json(AXES).get(ROW, {}).items() if len(info["values"]) > 1}
    routes = {lab: route(lab, labels, axes) for lab in dict.fromkeys(probes)}
    lost = [lab for lab, r in routes.items() if r is None]
    if lost:
        sys.exit(f"pass 1's map and the axis walk ({AXES}) do not name {lost} once: walk the axes first "
                 "(kit/axis_walk.py --rows 'Focus Area')")
    cycle, model = load_scan(a.scan)
    run = Run(a.run)
    hdmi = eyes_from_config(run)
    has_dial = any(k == "dial" for k, _ in setup_steps(a.grip, focus, drive, dials=available_dials()))
    ok = False
    with prover_session(run, hdmi, may_open=MAY_OPEN if has_dial else (), show=0,
                        end_why="the settings download after discovery") as s:
        cam, link = s.cam, s.link
        prepare(cam, link, hdmi, run, cycle, model, a.grip, focus, drive, s.start)
        allowed = hold_allowed(a.allow)
        for idx, label in enumerate(probes):
            choose_area(cam, run, cycle, model, labels, axes, routes[label], None)
            to_shooting(link, hdmi, f"the download before discovery step {idx} ({label})")
            base = link.download(f"before-{idx:02d}-{slug(label)}")
            based = time.monotonic()
            ready_to_hold(cam, based)
            hold = hold_fn(cam, run, None, allowed)
            time.sleep(MESSAGE_S)
            to_shooting(link, hdmi, f"the download after discovery step {idx} ({label})")
            dat = link.download(f"after-{idx:02d}-{slug(label)}")
            done = time.monotonic()
            changes = changes_of(camset.diff(camset.read(base), camset.read(dat)))
            jsonl.append(run.dir / "discover.jsonl", {
                "step": idx, "label": label, "grip": a.grip, "base": base.name, "dat": dat.name,
                "said": hold["said"], "changes": changes,
            })
            print(f"  [{idx}] {label}: {hold['said'] or 'no message'}; keys={[c['key'] for c in changes]}",
                  flush=True)
            wait_lock(done, hdmi, clock=time)
        ok = True
    return 0 if ok and s.restored else 1


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--areas", default="missing",
                    help="missing (default), all, or the definition's labels, comma-separated ('Spot: S,Tracking: Custom 2')")
    ap.add_argument("--grip", choices=[g for g in ORIENTATIONS if g], default=None,
                    help="down or up: the owner holds the camera vertically: Switch V/H AF Area = AF Point + AF Area, "
                         "that orientation's copies, the turned dialog read upright; level: the same setting with the "
                         "camera standing level, the level copies, every screen read level")
    ap.add_argument("--focus-mode", choices=("auto", "menu", "leave"), default="auto",
                    help="auto: set Focus Mode = Continuous AF through the menu (its dial set with the menu) when the "
                         "plan holds a Tracking area; menu: always; leave: as the camera has it")
    ap.add_argument("--drive-mode", choices=("auto", "menu", "leave"), default="auto",
                    help="auto: set Drive Mode Dial = Set with Menu and Drive Mode = Single Shooting through the menu "
                         "when the plan holds a Tracking area (the camera refuses Continuous AF under some drive "
                         "modes); menu: always; leave: as the camera has it")
    add_scan_argument(ap, default=LATEST_SCAN, mode="Stills")
    ap.add_argument("--run", default="kit2_afreg2")
    ap.add_argument("--context", default=None, help="more of the state these proofs are made in")
    ap.add_argument("--limit", type=int, default=0, help="the first N areas of the plan only")
    ap.add_argument("--in-order", action="store_true",
                    help="register the --areas labels in the order given, not the area record's ('Custom 2,Custom 1': "
                         "the copies a hold writes from the area move both ways)")
    ap.add_argument("--list", action="store_true", help="print the plan only; no camera")
    ap.add_argument("--proved", action="store_true", help="print the codes the run's applied lines proved; no camera")
    ap.add_argument("--discover", action="store_true",
                    help="discover Registered AF area record IDs on a new camera without requiring them in the definition")
    add_allow_argument(ap)
    add_info_ok_argument(ap)    # Mode Dial Control Set's note before its table (focus_dial_by_menu: pass_note)
    a = ap.parse_args(argv)
    notes_named_or_exit(a.info_ok, [DIAL_ROW])
    if a.proved:
        got = proved_codes(jsonl.read(paths.run_root() / a.run / "proofs.jsonl"))
        for k, codes in got.items():
            print(f"{k}: {codes}")
        if not got:
            print("no applied proof in the run")
        return 0
    if a.discover:
        if a.grip not in (None, "level"):
            sys.exit(f"afreg_run: --discover runs level or with --grip level, not --grip {a.grip}")
        probes = discover_probes(a.grip)
        tracking = any(p.startswith("Tracking") for p in probes)
        focus = a.focus_mode == "menu" or (a.focus_mode == "auto" and tracking)
        drive = a.drive_mode == "menu" or (a.drive_mode == "auto" and tracking)
        context = context_of(a.grip, a.context)
        sets = [step_name(k, w) for k, w in setup_steps(a.grip, focus, drive, dials=available_dials())]
        print(f"discover {len(probes)} areas ({ORIENTATIONS[a.grip]}; context {context!r}; run {a.run}): {probes}",
              flush=True)
        print(f"set through the menu first: {'; '.join(sets)}; the start file put back at the end puts them back",
              flush=True)
        if a.list:
            return 0
        if not hold_allowed(a.allow):
            sys.exit(f"afreg_run: Fn held on the shooting screen registers an area (a registration; docs/decisions/0021): "
                     f"a run holds it only with the owner's word, --allow {FN_HOLD!r}")
        others = [x for x in a.allow if not hold_allowed([x])]
        if others:
            sys.exit(f"afreg_run: --allow names {others}: this run is allowed nothing but {FN_HOLD!r}")
        return discover(a, focus, drive, allowed_or_exit(a.allow), probes=probes)
    doc = definitions.with_evidence(read_json(definitions.active()), definitions.active())
    # --in-order, passed only where given (a plan stand-in that knows no such argument still serves the rest)
    todo = plan(doc, a.areas, a.grip, in_order=True) if a.in_order else plan(doc, a.areas, a.grip)
    if a.limit:
        todo = todo[:a.limit]
    tracking = any(t["label"].startswith("Tracking") for t in todo)
    focus = a.focus_mode == "menu" or (a.focus_mode == "auto" and tracking)
    drive = a.drive_mode == "menu" or (a.drive_mode == "auto" and tracking)
    context = context_of(a.grip, a.context)
    sets = [step_name(k, w) for k, w in setup_steps(a.grip, focus, drive, dials=available_dials())]
    print(f"{len(todo)} areas to register ({ORIENTATIONS[a.grip]}; context {context!r}; run {a.run}):", flush=True)
    try:
        from unblock_run import labels_of
        from prove_run import AXES
        labels, _ = labels_of([ROW])
        axes = {o: info for o, info in read_json(AXES).get(ROW, {}).items() if len(info["values"]) > 1}
    except (SystemExit, OSError, ValueError):
        labels, axes = None, None
    for t in todo:
        r = route(t["label"], labels, axes) if labels else None
        way = (f"carousel {labels[r[0]]!r}" + (f", axis {axes[r[1]]['values'][r[2]]!r}" if r[1] else "")) if r \
            else "no route in pass 1's map and the axis walk"
        print(f"  {t['label']} (code {t['code']}): {way}; expects "
              + ", ".join(f"{k}={v}" for k, v in t["expected"].items()), flush=True)
    print(f"set through the menu first: {'; '.join(sets)}; the start file put back at the end puts them back",
          flush=True)
    if vertical_plan(a.grip, {s["key"]: s for s in doc.get("settings") or []}):
        print(vertical_plan(a.grip, {s["key"]: s for s in doc.get("settings") or []}), flush=True)
    if a.list or not todo:
        return 0
    if not hold_allowed(a.allow):
        sys.exit(f"afreg_run: Fn held on the shooting screen registers an area (a registration; docs/decisions/0021): a "
                 f"run holds it only with the owner's word, --allow {FN_HOLD!r}")
    others = [x for x in a.allow if not hold_allowed([x])]
    if others:
        sys.exit(f"afreg_run: --allow names {others}: this run is allowed nothing but {FN_HOLD!r}")
    return prove(a, doc, todo, focus, drive, context, allowed_or_exit(a.allow))


if __name__ == "__main__":
    sys.exit(main())
