"""Why a menu row is drawn grey, asked of the camera: Help first, then one Right for its notice (proving.greyrow; the
owner).

    .venv/bin/python -u kit/provers/greyrow_run.py --in Movie --row "Framing Stabilizer"
    .venv/bin/python -u kit/provers/greyrow_run.py --in Stills --context "Stills mode, M" \\
        --row "ISO AUTO Min. SS" --row "Aspect Marker Level"
    .venv/bin/python -u kit/provers/greyrow_run.py --in Movie --look --context "Touch Operation On" \\
        --row "Framing Stabilizer"

--look only looks: each row is reached as below and read, on a frame grabbed afresh, as drawn grey, white or unsure
(proving.greyrow.look), nothing pressed on it, no Help, no Right, its line of the kind "look" spending none. A chain sets
a blocker's value with kit/provers/mode_switch.py --set and looks, value by value: the runs a hand table's
inactive_when takes its values from.

Each --row (its path, ' > ' between submenus, as the other provers take it) is gone to through the page scan as the
other runners go (MENU, the scan's Down cycle to its top-level row, each submenu's row by its label) and asked why it
is grey (proving.greyrow.ask_why): drawn grey now, on a frame grabbed afresh; the camera's Help where the footer offers
it (guarded, decision 7); one Right only where the guide gives no reason and the kit may open the row as it would if it
were white, never twice on a row in the run; after it, a notice left with MENU (its OK only where the camera refuses
MENU and OK is plainly its only button), a question or any other screen MENU alone, no other Enter. A row the kit may not
open or reach (never-open, a row whose opening acts, a format, delete or reset, a row above it this body has not been
seen to open) is passed over before anything is pressed; a row not seen opened itself gets its Help alone (its first
open is the crawl's procedure, camkit.first_open). Then MENU back to the shooting screen, and the next row.

One session (runner.prover_session, decision 15): the start file downloaded first; a STOP file (<run>/STOP) or one
Ctrl-C stops the run at its next press, the camera closed with MENU; at the end the start file goes back and is
checked (the run chooses nothing, so nothing should differ). Lines: <run>/greyrows.jsonl in the camera's
runs/<model>_fw<fw>/ (the run kit2_greyrow unless --run names another), one a row: the mode and --context, the start
file, the outcome, whether the row's one Right is spent ("spent") and went out ("right"), the guide's and the notice's
words and frames (Sony's text and the camera's state: they stay in runs/, decision 13), and the blocker the notice names
(camkit.coverage.blocker_of: the row label, never its value). That blocker is a lead, the setting to try, never the
values that grey the row: the value the start file holds is the owner's (decision 16), so a hand table's inactive_when
takes its values and the value that un-greys the row only from runs where the kit set each value of that setting
itself from a known start file and saw the row grey or white, every value classified before the entry is written
(docs/REMAPPING_PLAYBOOK.md, Phase 3). A row is the row the kit
finds (row_keys: its labels folded as camkit.first_open folds them, and the row the page scan leads to), so a row named
twice, spelled or read otherwise, is asked once; a row whose Right is spent in this run folder, mode and context (each
compared folded) gets none again: another --context (another state) or --run asks again.
"""
import argparse
import json
import re
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from camkit import camset, cli, first_open, grey_rules, jsonl, match, paths, safety, slow_states  # noqa: E402
from camkit.frames import eyes_from_config  # noqa: E402
from camkit.link import configured_connection  # noqa: E402
from camkit.runs import Run  # noqa: E402
from crawl_run import go_to, target_of  # noqa: E402
from proving import greyrow, prereq  # noqa: E402
from proving.base import Failed, NavFailed  # noqa: E402
from proving.nav import enter_any, step_option  # noqa: E402
from runner import (LATEST_SCAN, add_allow_argument, add_audio_argument, add_in_argument, allowed_or_exit, blocker_labels,  # noqa: E402
                    close_screen, current_eyes, definition, in_mode, load_scan, menu_from_shooting, prover_session,
                    read_json, scan_arg, scan_position, write_json)

LINES = "greyrows.jsonl"
NOT_REACHED, STOPPED = "not reached", "stopped"


def _say(message: str) -> None:
    print(message, flush=True)


def row_paths(rows) -> list:
    """Each --row as its path, the labels ' > ' parts it into, spacing round each left out; a row naming nothing is
    left out."""
    out = []
    for r in rows:
        path = [x.strip() for x in str(r).split(" > ") if x.strip()]
        if path:
            out.append(path)
    return out


def row_keys(cycle, model, path) -> tuple:
    """The keys a row's one Right is spent under, as the kit finds the row: its labels folded as camkit.first_open.Seen
    folds them (proving.greyrow.label_key), and, where the page scan leads to it, the row crawl_run.target_of goes to
    (its page's key and its slot) with the submenu labels folded, so two spellings or two readings of one row are one
    row."""
    keys = [greyrow.label_key(path)]
    j = target_of(cycle, model, path[0])[0] if cycle else None
    if j is not None:
        keys.append(("row", cycle[j]["page"], cycle[j]["row"], *first_open.key(path)[1:]))     # renamed whole
    return tuple(keys)


def same_words(a, b) -> bool:
    """Two modes or two contexts compared folded (safety.plain): "Touch Off" is "touch  off"."""
    return safety.plain(str(a or "")) == safety.plain(str(b or ""))


def spent_rows(path: Path, mode: str, context: str) -> set:
    """The keys of the rows whose one Right is spent in the run's lines file for this mode and context, each compared
    folded (same_words): each line's "keys" as written, and its path's label_key computed now, under the camera's
    ROW_NAMES as it stands (first_open.key renames it), so a table added since an earlier run leaves no row a second
    Right under its camera's name."""
    out = set()
    for x in jsonl.read(path, bad="skip"):
        if x.get("spent") and x.get("kind") != greyrow.LOOK and same_words(x.get("mode"), mode) \
                and same_words(x.get("context"), context):
            out |= {tuple(k) for k in x.get("keys") or () if isinstance(k, list | tuple)}
            if isinstance(x.get("path"), list) and x["path"]:
                out.add(greyrow.label_key(x["path"]))
    return out


def distinct_rows(cycle, model, rows, say=_say) -> list:
    """[(path, its row_keys)] for each row named, in the order given, a row whose keys meet an earlier row's (the same
    row spelled or read otherwise) left out and said."""
    out, had = [], set()
    for path in rows:
        keys = row_keys(cycle, model, path)
        if any(k in had for k in keys):
            say(f"{' > '.join(path)}: the same row as one named before it, asked once")
            continue
        had.update(keys)
        out.append((path, keys))
    return out


def stored_reason(cycle, model, path) -> str | None:
    """The page model's stored never-open reason of the row's top-level row (the one go_to steps to), or None."""
    j = target_of(cycle, model, path[0])[0]
    if j is None:
        return None
    rows = model[cycle[j]["page"]]["rows"]
    return rows[cycle[j]["row"]].get("never_open") if cycle[j]["row"] < len(rows) else None


def this_body_first(camera: str):
    """The session's way to the shooting screen for its start download (runner.prover_session's reach), once the camera
    connected is known to be the one whose records say which rows are seen opened (camkit.first_open.other_body, as
    kit/crawl_run.py and kit/drive.py ask it): another body, or one that cannot say, stops the run with nothing sent."""
    def reach(link, eyes, why: str) -> None:
        other = first_open.other_body(link, camera)
        if other:
            raise SystemExit(f"{other}: nothing was sent to the camera")
        from proving.nav import to_shooting
        to_shooting(link, eyes, why)
    return reach


def reach(cam, cycle, model, path) -> None:
    """From the shooting screen to the row: MENU, the scan's cycle to its top-level row (crawl_run.go_to, every screen
    checked against the scan), then Right into each submenu and Down to the next label (proving.nav.enter_any), each
    Right judged by the camera's never-open check as every opening press is. Failed where the scan does not lead there."""
    menu_from_shooting(cam)
    j = scan_position(cam, cycle)
    if j is None or go_to(cam, cycle, model, j, path[0]) is None:
        raise Failed(f"{' > '.join(path)}: the page scan does not lead to {path[0]!r} from here ({cam.frame.path.name})")
    enter_any(cam, path, 0)


def _option_code_for(path: list[str], opt_label: str, doc: dict | None) -> int | None:
    """Resolve integer option code for `opt_label` on setting `path` from active definition."""
    if not doc or not opt_label:
        return None
    want = [match.key(x) for x in path]
    want_opt = match.norm(opt_label) or match.key(opt_label)
    for st in (doc.get("settings") or ()):
        if [match.key(str(x)) for x in (st.get("row") or ())] != want:
            continue
        for code, lab in (st.get("values") or ()):
            if (match.norm(str(lab)) or match.key(str(lab))) == want_opt:
                return int(code)
    return None


def _option_labels_for(path: list[str], doc: dict | None, run_root: Path | None = None) -> list[str]:
    """Return known option labels for `path` (crawl map first, then active definition)."""
    try:
        return sweep_options_for(list(path), run_root=run_root)
    except SystemExit:
        pass
    want = [match.key(x) for x in path]
    labels: list[str] = []
    seen_l: set[str] = set()
    for st in (doc or {}).get("settings") or ():
        if [match.key(str(x)) for x in (st.get("row") or ())] != want:
            continue
        for _, lab in st.get("values") or ():
            s = str(lab).strip()
            k = match.norm(s) or match.key(s)
            if s and k not in seen_l:
                seen_l.add(k)
                labels.append(s)
    return labels


def _drawn_from_drawing(d) -> bool | None:
    if d.grey_by():
        return True
    if d.pixels is False or (d.pixels is None and d.reader is False):
        return False
    return None


def look_options(
    cam,
    cycle,
    model,
    path,
    seen,
    stored=None,
    say=_say,
    option_labels: list[str] | None = None,
) -> list[dict]:
    """Open a list/sidelist row once and read each option's drawn grey/white state with Down only (never Enter)."""
    from mode_switch import _option_text, option_drawn
    from proving import greyed

    path = [str(x) for x in path]
    name = " > ".join(path)
    why = greyrow.closed(path, seen, stored)
    if why:
        say(f"{name}: passed over, nothing pressed: {why}")
        return [{"kind": greyrow.LOOK, "path": path, "outcome": greyrow.PASSED, "why": why}]
    try:
        reach(cam, cycle, model, path)
    except Failed as e:
        say(f"{name}: not reached: {e}")
        return [{"kind": greyrow.LOOK, "path": path, "outcome": NOT_REACHED, "why": str(e)}]

    try:
        row_line = greyrow.look(cam, path, seen=seen, stored=stored, say=say)
    except greyrow.RowFailed as e:
        say(f"{name}: failed: {e}")
        return [e.line]

    if row_line.get("outcome") in (greyrow.DRAWN_GREY, greyrow.PASSED, greyrow.FAILED, STOPPED):
        return [row_line]

    why_open = greyrow.open_refused(path, greyrow.lit_of(cam), seen, stored=stored)
    if why_open:
        say(f"{name}: passed over before Right: {why_open}")
        return [{"kind": greyrow.LOOK, "path": path, "outcome": greyrow.PASSED, "why": why_open,
                 "row_frame": row_line.get("row_frame")}]

    cam.press("right")
    opened = cam.read().kind
    if opened not in ("list", "sidelist"):
        frame = getattr(getattr(cam, "frame", None), "path", None)
        fname = frame.name if frame is not None else ""
        if opened in ("notice", "question"):
            greyed.leave(cam, name)
        elif hasattr(cam, "cancel_to_menu"):
            cam.cancel_to_menu()
        return [{
            "kind": greyrow.LOOK,
            "path": path,
            "outcome": greyrow.FAILED,
            "why": f"Right opened {opened}, not a list or sidelist",
            "row_frame": fname,
        }]

    flags = greyed.Flags(option_labels) if (opened == "sidelist" and option_labels) else None
    results: list[dict] = []
    seen_keys: list[str] = []
    try:
        for step in range(40):
            if cam.read().kind != opened:
                break
            raw_lbl = _option_text(cam, opened)
            lbl = match.clean(raw_lbl)
            lbl_key = match.norm(lbl) or match.key(raw_lbl)
            if step > 0 and (
                (seen_keys and lbl_key == seen_keys[-1])
                or (len(set(seen_keys)) > 1 and lbl_key == seen_keys[0])
            ):
                break
            seen_keys.append(lbl_key)
            if flags is not None:
                k_idx = match.index_of(flags.labels, lbl)
                if k_idx is not None:
                    d = greyed.drawing(cam, k=k_idx, flags=flags)
                    drawn = _drawn_from_drawing(d)
                else:
                    drawn, d = option_drawn(cam)
            else:
                drawn, d = option_drawn(cam)
            outcome = greyrow.DRAWN_GREY if drawn is True else (greyrow.NOT_GREY if drawn is False else greyrow.UNSURE)
            frame = getattr(getattr(cam, "frame", None), "path", None)
            fname = frame.name if frame is not None else ""
            rec = {
                "kind": greyrow.LOOK,
                "path": path,
                "option_looks": True,
                "screen_kind": opened,
                "option_label": lbl or raw_lbl,
                "drawn_grey": drawn,
                "grey": None if getattr(d, "level", None) is None else round(d.level, 1),
                "outcome": outcome,
                "row_frame": fname,
            }
            say(f"  {name} [{rec['option_label']}]: {outcome}")
            results.append(rec)
            step_option(
                cam,
                "down",
                expected_kinds=(opened,),
                retries=1,
                label_fn=lambda c: match.norm(match.clean(_option_text(c, opened))) or match.key(_option_text(c, opened)),
            )
    finally:
        if flags is not None:
            flags.close()
        if cam.read().kind in ("list", "sidelist"):
            cam.press("menu")
    return results or [{
        "kind": greyrow.LOOK,
        "path": path,
        "outcome": greyrow.FAILED,
        "why": f"no options read on {opened}",
        "row_frame": row_line.get("row_frame"),
    }]


def one_row(cam, cycle, model, path, seen, tried: set, keys, labels, say=_say, look=False) -> dict:
    """The row's line: passed over before anything is pressed where the kit may not open or reach it (proving.greyrow.
    closed), else reached and asked (proving.greyrow.ask_why); a row that fails, or is not reached, says why. A row that
    leaves the camera on its playback view ends the run (greyrow.StopsRun, raised on with its line)."""
    name = " > ".join(path)
    stored = stored_reason(cycle, model, path)
    why = greyrow.closed(path, seen, stored)
    if why:
        say(f"{name}: passed over, nothing pressed: {why}")
        return {**({"kind": greyrow.LOOK} if look else {"right": False}), "path": path, "outcome": greyrow.PASSED,
                "why": why}
    try:
        reach(cam, cycle, model, path)
    except Failed as e:
        say(f"{name}: not reached: {e}")
        return {**({"kind": greyrow.LOOK} if look else {"right": False}), "path": path, "outcome": NOT_REACHED,
                "why": str(e)}
    try:
        if look:
            return greyrow.look(cam, path, seen=seen, stored=stored, say=say)
        return greyrow.ask_why(cam, path, seen=seen, tried=tried, keys=keys, stored=stored, labels=labels, say=say)
    except greyrow.StopsRun:
        raise                                   # the playback view: main writes its line, the session closes
    except greyrow.RowFailed as e:
        say(f"{name}: failed: {e}")
        return e.line


GREY_OUTCOMES = frozenset({
    greyrow.DRAWN_GREY, greyrow.NO_HELP, greyrow.REASON, greyrow.HELP_ONLY,
    greyrow.TRIED, greyrow.REFUSED, greyrow.NOTICE, greyrow.QUESTION,
    greyrow.OPENED, greyrow.NO_RESPONSE, greyrow.MENU_CLOSED, greyrow.PLAYBACK,
})


def classify_sweep(looks: list[dict]) -> dict:
    """Classify a target row's white/grey state across the options of a blocker sweep."""
    grey = [x for x in looks if x.get("drawn_grey") is True]
    white = [x for x in looks if x.get("drawn_grey") is False]
    unsure = [x for x in looks if x.get("drawn_grey") is None]
    if grey and white:
        status = "varies"
    elif unsure or not (grey or white):
        status = "unsure"
    elif grey:
        status = "always_grey"
    else:
        status = "always_white"
    return {
        "status": status,
        "grey_options": [x["option"] for x in grey],
        "white_options": [x["option"] for x in white],
        "unsure_options": [x["option"] for x in unsure],
        "notices": [x["notice"] for x in grey if x.get("notice")],
        "help_reasons": [x["help_text"] for x in grey if x.get("help_text")],
        "looks": looks,
    }


def _active_definition_or_none() -> dict | None:
    try:
        return definition()
    except (SystemExit, OSError, ValueError):
        return None


def _extract_map_options(row_obj: dict) -> list[str]:
    labels: list[str] = []
    seen: set[str] = set()
    for opt in row_obj.get("options") or ():
        raw = opt.get("label") if isinstance(opt, dict) else opt
        lab = str(raw or "").strip()
        k = match.key(lab)
        if k and k not in seen:
            seen.add(k)
            labels.append(lab)
    return labels


def sweep_options_for(blocker_path: list[str], explicit: str | None = None, run_root: Path | None = None) -> list[str]:
    """Return blocker option labels from --options, crawl maps (for list/dialog rows), definition values, or submenu children."""
    if explicit:
        opts = [x.strip() for x in explicit.split(",") if x.strip()]
        if opts:
            return opts
    want = [match.key(x) for x in blocker_path]
    doc = _active_definition_or_none()
    search_root = run_root if run_root is not None else paths.module_root()
    map_candidates: list[Path] = []
    if search_root is not None and Path(search_root).is_dir():
        map_candidates.append(Path(search_root) / "kit2_pass1" / "map_all.json")
        map_candidates.extend(sorted(Path(search_root).glob("*/map*.json"), key=lambda p: p.as_posix()))

    # Check crawl maps for list/dialog rows first (exact option labels without merged multi-setting definition blowup)
    for mp in map_candidates:
        if not mp.is_file():
            continue
        try:
            mdoc = read_json(mp)
        except (OSError, ValueError):
            continue
        for r in mdoc.get("rows") or ():
            rpath = r.get("path") or []
            if [match.key(str(x)) for x in rpath] == want and r.get("kind") in ("list", "dialog"):
                labels = _extract_map_options(r)
                if labels:
                    return labels

    # Check walked safe commit=='ok' tables (e.g. Image Quality Settings > File Format)
    if len(blocker_path) >= 2 and search_root is not None and Path(search_root).is_dir():
        tables_path = Path(search_root) / "kit2_tables" / "tables.json"
        if tables_path.is_file():
            try:
                tdoc = read_json(tables_path)
            except (OSError, ValueError):
                tdoc = {}
            want_table = match.key(blocker_path[0])
            tentry = next(
                (
                    t
                    for k, t in (tdoc or {}).items()
                    if isinstance(t, dict)
                    and (match.key(k) == want_table or match.key(" > ".join(t.get("path") or [k])) == want_table)
                ),
                None,
            )
            if isinstance(tentry, dict) and tentry.get("screen", "table") == "table" and tentry.get("commit", "ok") == "ok":
                from proving.tables import _find_table_cell

                try:
                    cell_doc, _ = _find_table_cell(
                        tentry,
                        blocker_path[1],
                        col_label=blocker_path[2] if len(blocker_path) >= 3 else None,
                    )
                    dedup: list[str] = []
                    seen_t: set[str] = set()
                    for o in cell_doc.get("options") or ():
                        lab = match.clean(o.get("label") or "")
                        tk = match.key(lab)
                        if lab and tk and tk not in seen_t:
                            seen_t.add(tk)
                            dedup.append(lab)
                    if dedup:
                        return dedup
                except Failed:
                    pass

    labels: list[str] = []
    seen_labels: set[str] = set()
    matching_settings = [
        s for s in (doc or {}).get("settings") or []
        if [match.key(str(x)) for x in (s.get("row") or [])] == want
    ]
    primary_settings = [s for s in matching_settings if " / " not in str(s.get("name") or "")]
    for s in (primary_settings or matching_settings):
        for _, lab in s.get("values") or []:
            lab = str(lab)
            k = match.key(lab)
            if k and k not in seen_labels:
                seen_labels.add(k)
                labels.append(lab)
    if labels:
        return labels

    # Fallback to non-dialog map rows, or submenu radio children (e.g. Recognition Target > Auto/Human/...)
    for mp in map_candidates:
        if not mp.is_file():
            continue
        try:
            mdoc = read_json(mp)
        except (OSError, ValueError):
            continue
        for r in mdoc.get("rows") or ():
            rpath = r.get("path") or []
            if [match.key(str(x)) for x in rpath] == want:
                for lab in _extract_map_options(r):
                    k = match.key(lab)
                    if k and k not in seen_labels:
                        seen_labels.add(k)
                        labels.append(lab)
                if labels:
                    return labels
        child_labels: list[str] = []
        child_seen: set[str] = set()
        for r in mdoc.get("rows") or ():
            rpath = r.get("path") or []
            if len(rpath) > len(want) and [match.key(str(x)) for x in rpath[:len(want)]] == want:
                child = str(rpath[len(want)]).strip()
                ck = match.key(child)
                if ck and ck not in child_seen:
                    child_seen.add(ck)
                    child_labels.append(child)
        if len(child_labels) >= 2:
            return child_labels
    sys.exit(
        f"--sweep {' > '.join(blocker_path)!r}: give --options A,B,... "
        "(not found with option values in definition or crawl maps)"
    )


def _blocker_settings_in_doc(doc: dict | None, blocker_path: list[str]) -> list[dict]:
    """Return global non-live-mode settings matching `blocker_path`, excluding child/copy rows and preferring proved."""
    if not doc:
        return []
    want = [match.key(x) for x in blocker_path]
    live_key = str(((doc.get("camera") or {}).get("live_mode") or {}).get("key") or "")
    out = []
    for st in doc.get("settings") or ():
        key = str(st.get("key") or "")
        if not key.startswith("global:") or (live_key and key == live_key):
            continue
        if st.get("under_option") or st.get("copy_of"):
            continue
        row = st.get("row") or []
        if [match.key(str(x)) for x in row] == want:
            out.append(st)
    out.sort(key=lambda st: 1 if (st.get("proved") or {}).get("evidence_tier") == "unverified" else 0)
    return out


def _decode_blocker_code(post_dat: Path | None, blocker_path: list[str], opt_label: str, doc: dict | None) -> int | None:
    """Decode integer value code written for `blocker_path` in `post_dat`, falling back to `doc` option lookup."""
    from proving.screens import option_key

    candidates = _blocker_settings_in_doc(doc, blocker_path)
    want_opt = option_key(opt_label)
    if post_dat is not None and post_dat.is_file() and candidates:
        try:
            cs = camset.read(post_dat)
            from prove_run import held_value

            for st in candidates:
                val = held_value(cs, st["key"])
                if not isinstance(val, int) or isinstance(val, bool):
                    continue
                val_map = {int(v): option_key(str(lab)) for v, lab in st.get("values") or ()}
                if val in val_map and val_map[val] == want_opt:
                    return int(val)
        except (OSError, ValueError):
            pass
    for st in candidates:
        for v, lab in st.get("values") or ():
            if option_key(str(lab)) == want_opt and isinstance(v, int) and not isinstance(v, bool):
                return int(v)
    return None


def _rule_record_id_and_index(setting: dict) -> tuple[int | None, int | None]:
    key = str(setting.get("key") or "")
    if not key.startswith("global:0x"):
        return None, None
    rest = key.split(":", 1)[1]
    if "[" in rest and rest.endswith("]"):
        hex_part, idx_part = rest.split("[", 1)
        try:
            return int(hex_part, 16), int(idx_part[:-1])
        except ValueError:
            return None, None
    try:
        return int(rest, 16), None
    except ValueError:
        return None, None


def draft_rules_from_sweep(
    summary: dict,
    greyrows_lines: list[dict],
    run_name: str,
    doc: dict | None,
    hdmi: str | None = None,
) -> dict:
    """Build schema-compatible draft GREY_RULES and private look evidence from a completed sweep."""
    blocker_path = list(summary.get("blocker") or [])
    mode = str(summary.get("mode") or "Stills")
    hdmi_eff = hdmi or summary.get("hdmi")
    live_names = grey_rules.live_names((doc or {}).get("camera") or {})

    # Map (row_key, option_plain) -> 1-based line index in greyrows.jsonl
    line_index: dict[tuple[str, str], int] = {}
    for idx, ln in enumerate(greyrows_lines, 1):
        sw = ln.get("sweep") or {}
        opt = str(sw.get("option") or "")
        path_s = " > ".join(ln.get("path") or ())
        if path_s and opt:
            line_index[(path_s, safety.plain(opt))] = idx

    blocker_settings = _blocker_settings_in_doc(doc, blocker_path)
    primary_blocker = blocker_settings[0] if blocker_settings else None
    rec_id, rec_idx = _rule_record_id_and_index(primary_blocker) if primary_blocker else (None, None)
    blocker_name = (
        str((primary_blocker.get("row") or [])[-1])
        if primary_blocker and primary_blocker.get("row")
        else (blocker_path[-1] if blocker_path else "")
    )
    doc_tier = ((doc or {}).get("provenance") or {}).get("evidence_tier")

    def _is_unverified(st: dict | None) -> bool:
        if not isinstance(st, dict):
            return False
        return ((st.get("proved") or {}).get("evidence_tier") or doc_tier) == "unverified"

    blocker_unverified = _is_unverified(primary_blocker)

    by_row_settings: dict[tuple[str, ...], list[dict]] = {}
    for st in (doc or {}).get("settings") or ():
        if st.get("under_option") is not None or st.get("copy_of") is not None:
            continue
        row = st.get("row") or []
        key = st.get("key")
        if row and key:
            rp = tuple(match.key(str(x)) for x in row)
            by_row_settings.setdefault(rp, []).append(st)

    use_hdmi_if = (
        hdmi_eff == "in"
        and bool(blocker_path)
        and re.sub(r"[^a-z0-9]+", " ", blocker_path[-1].lower()).strip() == "hdmi info display"
    )

    draft_fixes: dict[str, dict] = {}
    draft_looks: dict[str, dict] = {}
    unmatched_targets: dict[str, dict] = {}
    undecoded_blockers: dict[str, dict] = {}
    unverified_candidates: dict[str, dict] = {}
    problems: dict[str, list[str]] = {}

    for row_name, res in (summary.get("rows") or {}).items():
        if res.get("status") != "varies":
            continue
        looks_data = res.get("looks") or []
        grey_codes: set[int] = set()
        white_pairs: list[tuple[int, str]] = []
        built_looks: list[dict] = []
        missing_code_options: list[str] = []

        for look in looks_data:
            dg = look.get("drawn_grey")
            if dg not in (True, False):
                continue
            opt_lbl = str(look.get("option") or "")
            code = look.get("blocker_code")
            if not isinstance(code, int) or isinstance(code, bool):
                code = _decode_blocker_code(None, blocker_path, opt_lbl, doc)
            if not isinstance(code, int) or isinstance(code, bool):
                missing_code_options.append(opt_lbl)
                continue
            if dg is True:
                grey_codes.add(int(code))
            else:
                white_pairs.append((int(code), opt_lbl))
            line_no = int(look.get("line") or line_index.get((row_name, safety.plain(opt_lbl)), 1))
            lk: dict = {
                "run": run_name,
                "line": line_no,
                "mode": mode,
                "drawn": "grey" if dg else "white",
                "blocker": int(code),
                "kit_set": ["mode", "blocker"],
            }
            look_hdmi = look.get("hdmi") or hdmi_eff
            if look_hdmi in ("in", "out"):
                lk["hdmi"] = look_hdmi
            if dg is True and (look.get("notice") or look.get("help_text")):
                lk["help"] = "another setting"
            built_looks.append(lk)

        if missing_code_options or rec_id is None or not grey_codes or not white_pairs or not built_looks:
            reason = (
                f"missing blocker option code(s): {', '.join(missing_code_options)}"
                if missing_code_options
                else ("missing blocker record id" if rec_id is None else "incomplete looks")
            )
            undecoded_blockers[row_name] = {
                "blocker": blocker_path,
                "grey_options": res.get("grey_options") or [],
                "white_options": res.get("white_options") or [],
                "missing_options": missing_code_options,
                "reason": reason,
            }
            continue

        rule: dict = {
            "record": rec_id,
            **({"index": rec_idx} if rec_idx is not None else {}),
            "name": blocker_name,
            "values": sorted(grey_codes),
            "unlock": white_pairs[0][0],
            "unlock_label": white_pairs[0][1],
        }
        field = "inactive_when"
        if use_hdmi_if:
            rule["hdmi_device"] = True
            field = "inactive_if"

        shape_errs = grey_rules.shape_problems(built_looks, live_names)
        look_errs = grey_rules.look_problems({field: rule}, built_looks, live_names) if field == "inactive_if" else []
        all_errs = shape_errs + look_errs

        row_segs = [x.strip() for x in row_name.split(" > ") if x.strip()]
        target_sts = by_row_settings.get(tuple(match.key(x) for x in row_segs), [])
        if not target_sts:
            unmatched_targets[row_name] = {
                field: rule,
                "looks": built_looks,
                "reason": "no matching setting key in active definition",
            }
            if all_errs:
                problems[row_name] = all_errs
            continue

        for st in target_sts:
            tk = str(st["key"])
            target_unverified = _is_unverified(st)
            if blocker_unverified or target_unverified:
                unverified_candidates[tk] = {
                    "name": st.get("name"),
                    field: rule,
                    "looks": built_looks,
                    "blocker_unverified": blocker_unverified,
                    "target_unverified": target_unverified,
                    "reason": "target or blocker is unverified",
                }
                continue
            draft_fixes[tk] = {field: rule}
            draft_looks[tk] = {"looks": built_looks}
            if all_errs:
                problems[tk] = all_errs

    return {
        "blocker": blocker_path,
        "mode": mode,
        "hdmi": hdmi_eff,
        "GREY_RULES": draft_fixes,
        "evidence": {"GREY_RULES": draft_looks},
        "unmatched_targets": unmatched_targets,
        "undecoded_blockers": undecoded_blockers,
        "unverified_candidates": unverified_candidates,
        "problems": problems,
    }


_NAV_FAIL_PARTS = (
    "not in cell list",
    "not found in ",
    "never showed",
    "did not come round",
    "did not move",
    "left the list",
    "not reached",
    "no row ",
    "page scan does not lead to",
    "could not tell which",
)


def _is_nav_failure(err: Exception) -> bool:
    """Return True when `err` represents cursor/menu navigation failure rather than camera grey/notice refusal."""
    if isinstance(err, NavFailed):
        return True
    msg = str(err).lower()
    return any(part in msg for part in _NAV_FAIL_PARTS)


def _drawn_grey_of(line: dict):
    outcome = line.get("outcome")
    if outcome == greyrow.NOT_GREY:
        return False
    if outcome in GREY_OUTCOMES:
        return True
    return None


def main(argv=None):
    ap = argparse.ArgumentParser(description="Why a menu row is drawn grey: the camera's Help, then one Right for its "
                                             "notice where Help gives no reason (see this file's docstring).")
    ap.add_argument("--row", dest="rows", action="append", default=[], metavar="ROW",
                    help="a row's path, ' > ' between submenus (repeatable, in the order given)")
    ap.add_argument("--scan", default=LATEST_SCAN, type=scan_arg,
                    help="the page scan of the menu the camera shows now (a run in the camera's runs, or a path; "
                         "default: the camera's latest page scan made in the mode --in names)")
    add_in_argument(ap)
    prereq.add_set_argument(ap)
    add_allow_argument(ap)
    add_audio_argument(ap)
    ap.add_argument("--sweep", default=None, metavar="BLOCKER_ROW",
                    help="sweep every option of BLOCKER_ROW and check whether each --row turns grey or white")
    ap.add_argument("--options", default=None, metavar="OPT1,OPT2,...",
                    help="with --sweep: explicit comma-separated blocker options (default: active definition's values)")
    ap.add_argument("--hdmi", choices=("in", "out"), default=None,
                    help="with --sweep: physical HDMI socket state to record on swept looks")
    ap.add_argument("--context", default="",
                    help="the state the camera is in, in words (on every line; a row's one Right is spent per run "
                         "folder, mode and context)")
    ap.add_argument("--run", default="kit2_greyrow", help="the run folder in the camera's runs (default kit2_greyrow)")
    ap.add_argument("--look", action="store_true",
                    help="only look: reach each row and read whether it is drawn grey, white or unsure, pressing "
                         "nothing on it (no Help, no Right) and spending no Right; for a chain that sets a blocker's "
                         "value (mode_switch.py --set) and looks, value by value")
    ap.add_argument("--option-looks", action="store_true",
                    help="open each target list/sidelist row once, step every option with Down (never Enter), "
                         "and record each option's drawn grey/white state")
    a = ap.parse_args(cli.normalize_value_argv(ap, list(sys.argv[1:] if argv is None else argv), ("--options",)))
    rows = row_paths(a.rows)
    if not rows:
        ap.error("--row: at least one row")
    conn = configured_connection()
    sets = prereq.parse_sets(a.set, a.allow, connection=conn, allow_audio=bool(a.allow_audio))
    allowance = allowed_or_exit(a.allow) if a.allow else ""
    base_context = prereq.format_context(sets, a.context) or ""
    blocker_path, options = [], []
    hdmi_state = a.hdmi or ("in" if (a.sweep and current_eyes() == "hdmi") else None)
    doc = _active_definition_or_none() if (a.sweep or a.option_looks) else None
    if a.sweep:
        blocker_path = [x.strip() for x in a.sweep.split(" > ") if x.strip()]
        if not blocker_path:
            ap.error("--sweep: give a non-empty blocker row path")
        options = sweep_options_for(blocker_path, a.options, run_root=paths.module_root())
        prereq.parse_sets(
            [f"{' > '.join(blocker_path)}={opt}" for opt in options],
            a.allow,
            connection=conn,
            allow_audio=bool(a.allow_audio),
        )
        if a.options:
            for opt in options:
                why_slow = slow_states.sets_state(doc, blocker_path, opt)
                if why_slow:
                    sys.exit(why_slow)
        else:
            filtered_opts: list[str] = []
            for opt in options:
                why_slow = slow_states.sets_state(doc, blocker_path, opt)
                if why_slow:
                    _say(f"sweep {' > '.join(blocker_path)}: skipping slow state {opt!r} ({why_slow})")
                else:
                    filtered_opts.append(opt)
            options = filtered_opts
            if not options:
                sys.exit(f"--sweep {' > '.join(blocker_path)!r}: every candidate option is refused by slow_states")
    cycle, model = load_scan(in_mode(a.scan, a.in_mode))
    rows = distinct_rows(cycle, model, rows)
    run = Run(a.run)
    out_path = run.dir / LINES
    look_mode = a.look or a.option_looks
    tried = set() if look_mode else spent_rows(out_path, a.in_mode, base_context)       # a look spends none
    seen = first_open.seen_record(run.root.name)
    labels = blocker_labels(model)
    hdmi = eyes_from_config(run)
    line_num = (
        len(out_path.read_text(encoding="utf-8").splitlines())
        if out_path.exists()
        else 0
    )
    greyrows_written: list[dict] = []
    sweep_summary: dict | None = None
    with open(out_path, "a", encoding="utf-8", newline="\n") as out, \
            prover_session(run, hdmi, reach=this_body_first(run.root.name),
                           **({"may_open": set(a.allow)} if a.allow else {}),
                           **({"allow_audio": True} if a.allow_audio else {})) as s:
        def write(line: dict, keys, ctx: str, extra: dict | None = None, obs_dat: Path | None = None) -> int:
            nonlocal line_num
            spent = {} if look_mode else {"spent": any(k in tried for k in keys)}       # a look's line spends no Right
            rec = {"t": round(time.time(), 3), "mode": a.in_mode, "context": ctx,
                   "start": s.start.name, **line, "keys": [list(k) for k in keys], **spent}
            if allowance:
                rec["allowance"] = allowance
            if extra:
                rec.update(extra)
            out.write(json.dumps(rec) + "\n")
            out.flush()
            line_num += 1
            greyrows_written.append(rec)
            try:
                from camkit import grey_obs
                dg = _drawn_grey_of(line)
                if dg is not None and not line.get("option_looks"):
                    use_dat = obs_dat if obs_dat is not None else (None if (sets or a.sweep) else s.start)
                    grey_obs.record(
                        run.dir,
                        source="greyrow",
                        path=line.get("path") or (),
                        drawn="grey" if dg else "white",
                        dat_path=use_dat,
                        mode=a.in_mode,
                        notice=line.get("notice"),
                        context=ctx,
                    )
            except Exception:
                pass
            return line_num

        if sets:
            prereq.apply_sets(s.cam, s.link, hdmi, cycle, model, s.start, sets, mode=a.in_mode,
                              **({"allowed": tuple(a.allow)} if a.allow else {}),
                              **({"connection": getattr(s.link, "connection", None)} if getattr(s.link, "connection", None) is not None else {}),
                              **({"allow_audio": True} if a.allow_audio else {}))

        if not a.sweep:
            for path, keys in rows:
                if a.option_looks:
                    opt_labels = _option_labels_for(path, doc, run_root=run.root)
                    try:
                        lines_out = look_options(
                            s.cam, cycle, model, path, seen,
                            stored=stored_reason(cycle, model, path),
                            option_labels=opt_labels,
                        )
                    except Exception as e:
                        write(getattr(e, "line", None) or {"kind": greyrow.LOOK, "path": path, "outcome": STOPPED,
                                                           "why": f"{type(e).__name__}: {e}"},
                              keys, base_context)
                        raise
                    for ln in lines_out:
                        opt_lbl = ln.get("option_label")
                        code = _option_code_for(path, opt_lbl, doc) if opt_lbl else None
                        write(ln, keys, base_context, extra={"option_code": code} if code is not None else None)
                else:
                    try:
                        line = one_row(s.cam, cycle, model, path, seen, tried, keys, labels, look=a.look)
                    except Exception as e:
                        write(getattr(e, "line", None) or {**({"kind": greyrow.LOOK} if a.look else {"right": None}),
                                                           "path": path, "outcome": STOPPED,
                                                           "why": f"{type(e).__name__}: {e}"}, keys, base_context)
                        raise
                    write(line, keys, base_context)
                close_screen(s.cam, s.link)
        else:
            from prove_run import to_shooting
            from proving.base import wait_lock

            by_row = {" > ".join(path): [] for path, _ in rows}
            by_option: dict[str, dict[str, list[dict]]] = {" > ".join(path): {} for path, _ in rows}
            for opt_idx, opt in enumerate(options):
                sweep_ctx = prereq.format_context([(blocker_path, opt)], base_context) or opt
                try:
                    prereq.apply_blocker_option(
                        s.cam,
                        s.link,
                        hdmi,
                        cycle,
                        model,
                        blocker_path,
                        opt,
                        mode=a.in_mode,
                        allowed=tuple(a.allow),
                        allow_held=True,
                        close_fn=close_screen,
                        **({"connection": getattr(s.link, "connection", None)} if getattr(s.link, "connection", None) is not None else {}),
                        **({"allow_audio": True} if a.allow_audio else {}),
                    )
                except Failed as e:
                    nav_failed = _is_nav_failure(e)
                    outcome = "blocker_nav_failed" if nav_failed else "blocker_option_refused"
                    why_msg = "navigation failed" if nav_failed else "refused by camera"
                    _say(f"sweep {' > '.join(blocker_path)}={opt!r}: {why_msg} ({e}); skipping option")
                    close_screen(s.cam, s.link)
                    skip_line_no = write(
                        {**({"kind": greyrow.LOOK} if look_mode else {"right": None}),
                         "path": blocker_path, "outcome": outcome, "why": str(e)},
                        (greyrow.label_key(blocker_path),),
                        sweep_ctx,
                        {"sweep": {"blocker": blocker_path, "option": opt},
                         **({"hdmi": hdmi_state} if hdmi_state else {})},
                    )
                    for row_name in by_row:
                        by_row[row_name].append({
                            "option": opt,
                            "drawn_grey": None,
                            "outcome": outcome,
                            "grey": None,
                            "help_text": None,
                            "notice": None,
                            "row_frame": None,
                            "blocker_code": None,
                            "line": skip_line_no,
                            "why": str(e),
                        })
                    continue

                close_screen(s.cam, s.link)
                if hasattr(s.link, "download"):
                    to_shooting(s.link, hdmi, f"sweep {opt}")
                    post_dat = s.link.download(f"sweep-{opt_idx:02d}")
                    done_t = time.monotonic()
                    wait_lock(done_t, hdmi, clock=time)
                else:
                    post_dat = s.start
                    time.sleep(1.0)
                blocker_code = _decode_blocker_code(post_dat, blocker_path, opt, doc)

                if not look_mode:
                    tried = spent_rows(out_path, a.in_mode, sweep_ctx)
                for path, keys in rows:
                    row_name = " > ".join(path)
                    extra_info = {
                        "sweep": {"blocker": blocker_path, "option": opt},
                        "dat": post_dat.name,
                        "kit_set": ["mode", "blocker"],
                    }
                    if blocker_code is not None:
                        extra_info["blocker_code"] = blocker_code
                    if hdmi_state:
                        extra_info["hdmi"] = hdmi_state
                    if a.option_looks:
                        opt_labels = _option_labels_for(path, doc, run_root=run.root)
                        try:
                            lines_out = look_options(
                                s.cam, cycle, model, path, seen,
                                stored=stored_reason(cycle, model, path),
                                option_labels=opt_labels,
                            )
                        except Exception as e:
                            write(getattr(e, "line", None) or {"kind": greyrow.LOOK, "path": path, "outcome": STOPPED,
                                                               "why": f"{type(e).__name__}: {e}"},
                                  keys, sweep_ctx, extra_info, obs_dat=post_dat)
                            raise
                        for ln in lines_out:
                            opt_lbl = ln.get("option_label")
                            code = _option_code_for(path, opt_lbl, doc) if opt_lbl else None
                            line_extra = {**extra_info, **({"option_code": code} if code is not None else {})}
                            written_no = write(ln, keys, sweep_ctx, line_extra, obs_dat=post_dat)
                            if ln.get("option_looks"):
                                by_option[row_name].setdefault(str(opt_lbl or ""), []).append({
                                    "option": opt,
                                    "option_label": opt_lbl,
                                    "option_code": code,
                                    "drawn_grey": ln.get("drawn_grey"),
                                    "outcome": ln.get("outcome"),
                                    "grey": ln.get("grey"),
                                    "row_frame": ln.get("row_frame"),
                                    "dat": post_dat.name,
                                    "blocker_code": blocker_code,
                                    "kit_set": ["mode", "blocker"],
                                    **({"hdmi": hdmi_state} if hdmi_state else {}),
                                    "line": written_no,
                                })
                            else:
                                by_row[row_name].append({
                                    "option": opt,
                                    "drawn_grey": _drawn_grey_of(ln),
                                    "outcome": ln.get("outcome"),
                                    "grey": ln.get("grey"),
                                    "help_text": (ln.get("help") or {}).get("text"),
                                    "notice": (ln.get("notice") or {}).get("text"),
                                    "row_frame": ln.get("row_frame"),
                                    "dat": post_dat.name,
                                    "blocker_code": blocker_code,
                                    "kit_set": ["mode", "blocker"],
                                    **({"hdmi": hdmi_state} if hdmi_state else {}),
                                    "line": written_no,
                                })
                    else:
                        try:
                            line = one_row(s.cam, cycle, model, path, seen, tried, keys, labels, look=a.look)
                        except Exception as e:
                            write(getattr(e, "line", None) or {**({"kind": greyrow.LOOK} if a.look else {"right": None}),
                                                               "path": path, "outcome": STOPPED,
                                                               "why": f"{type(e).__name__}: {e}"},
                                  keys, sweep_ctx, extra_info, obs_dat=post_dat)
                            raise
                        written_no = write(line, keys, sweep_ctx, extra_info, obs_dat=post_dat)
                        by_row[row_name].append({
                            "option": opt,
                            "drawn_grey": _drawn_grey_of(line),
                            "outcome": line.get("outcome"),
                            "grey": line.get("grey"),
                            "help_text": (line.get("help") or {}).get("text"),
                            "notice": (line.get("notice") or {}).get("text"),
                            "row_frame": line.get("row_frame"),
                            "dat": post_dat.name,
                            "blocker_code": blocker_code,
                            "kit_set": ["mode", "blocker"],
                            **({"hdmi": hdmi_state} if hdmi_state else {}),
                            "line": written_no,
                        })
                    close_screen(s.cam, s.link)
            sweep_summary = {
                "blocker": blocker_path,
                "options": options,
                "mode": a.in_mode,
                **({"hdmi": hdmi_state} if hdmi_state else {}),
                "context": base_context,
                "rows": {row_name: classify_sweep(looks) for row_name, looks in by_row.items()},
                **({"option_rows": {
                    row_name: {opt_lbl: classify_sweep(looks) for opt_lbl, looks in opt_map.items()}
                    for row_name, opt_map in by_option.items() if opt_map
                }} if a.option_looks else {}),
            }
            write_json(run.dir / "sweep_summary.json", sweep_summary, indent=1)
            for row_name, res in sweep_summary["rows"].items():
                if res.get("looks"):
                    print(f"sweep {row_name}: {res['status']} "
                          f"(grey={res['grey_options']}, white={res['white_options']})", flush=True)
            for row_name, opt_map in (sweep_summary.get("option_rows") or {}).items():
                for opt_lbl, res in opt_map.items():
                    print(f"sweep {row_name} [{opt_lbl}]: {res['status']} "
                          f"(grey={res['grey_options']}, white={res['white_options']})", flush=True)
    if sweep_summary is not None:
        all_lines = jsonl.read(out_path, bad="skip") if out_path.is_file() else greyrows_written
        drafts = draft_rules_from_sweep(sweep_summary, all_lines, run.dir.name, doc, hdmi=hdmi_state)
        write_json(run.dir / "draft_grey_rules.json", drafts, indent=1)


if __name__ == "__main__":
    main()
