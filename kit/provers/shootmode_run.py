"""Prove Shoot Mode when the Shooting Mode Dial is set with the menu (Mode Dial Control Set).

    .venv/bin/python -u kit/provers/shootmode_run.py --start kit2_pass2/start_dialmenu_2026-10-30.DAT

The row opens a two-axis carousel: Up/Down chooses the family (stills, Movie, S&Q Motion, Time-lapse,
round), Left/Right the exposure mode within it (round); each family remembers its own mode, and the
orange title names the mode. Choosing a Movie or S&Q mode puts the whole camera in that mode (its
own menu), so every proof ends by uploading the start file again, and the next proof opens a new link.

First a look per family (Right until the title comes round), then one proof per family and mode:
the row, Right, Down to the family, Right to the mode, OK, a settings download, a diff with the start,
the start file back on. The screen after OK is read by proving.commit.after_ok: a mode the camera refuses is written
"applied": false with its notice, one it keeps behind an information notice "applied": true with it. Only the five exposure modes are ever chosen: the memory-recall modes (MR, M1-M4)
are left out, since recalling a memory rewrites dozens of settings, and so is any entry whose title reads as no
exposure mode (choosable, title_mode). Proofs go to runs/<model>_fw<fw>/kit2_pass2/proofs.jsonl as "axis" proofs, one row per family
("Shoot Mode / Movie"), plus one "dialog" proof per family holding only the records every mode of the
family wrote alike (the family's own). Tagged with the context "Mode Dial Control Set = Set with Menu".
"""
import argparse
import json
import re
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from camkit import camset, ocr, paths, safety, session  # noqa: E402
from camkit.frames import eyes_from_config  # noqa: E402
from camkit.link import Link  # noqa: E402
from camkit.live import LiveCamera  # noqa: E402
from camkit.not_by_file import filled_left_of  # noqa: E402
from camkit.vlm import check_readers  # noqa: E402
from camkit.runs import Run  # noqa: E402
from camkit.session import verify_restore  # noqa: E402
from crawl_run import go_to  # noqa: E402
from prove_run import Failed, option_key, to_shooting, vlm_option  # noqa: E402
from proving.commit import after_ok  # noqa: E402
from proving.greyed import AUTO_ENTRY, choice_refused  # noqa: E402
from proving.screens import later, settled  # noqa: E402
from runner import (EXIT_UNRESTORED, add_scan_argument, changes_of, close_for_restore, definition, slow_or_exit,  # noqa: E402
                    close_screen, end_session, load_scan, menu_from_shooting, proofs_file, restore_checked,
                    restoring, scan_mode, scan_position, session_start)

CONTEXT = "Mode Dial Control Set = Set with Menu"
FAMILIES = ["Stills", "Movie", "S&Q Motion", "Time-lapse"]       # Down order from stills, round
_CANON_MODES = {"Stills": "Stills", "Movie": "Movie", "S&Q": "S&Q Motion", "Time-lapse": "Time-lapse"}
NAMES = ["Intelligent Auto", "Program Auto", "Aperture Priority", "Shutter Priority", "Manual Exposure"]
TITLE = (115, 50, 640, 112)


def families_for(doc: dict | None = None) -> list[str]:
    """Ordered Shoot Mode carousel families for `doc`'s body, falling back to the 4 canonical families."""
    cam_block = (doc or {}).get("camera") if isinstance((doc or {}).get("camera"), dict) else (doc or {})
    modes = ((cam_block or {}).get("memory_sets") or {}).get("modes") if isinstance(cam_block, dict) else None
    if not isinstance(modes, dict) or len(modes) < 2:
        return list(FAMILIES)
    names = {_CANON_MODES.get(k, k) for k in modes}
    ordered = [f for f in FAMILIES if f in names]
    for k in modes:
        cand = _CANON_MODES.get(k, k)
        if cand not in ordered:
            ordered.append(cand)
    return ordered if len(ordered) >= 2 else list(FAMILIES)


def lines(cam):
    return ocr.read([cam.frame.path])[cam.frame.path]


def memory_recall(text) -> bool:
    """Whether a title reads as a memory-recall entry ("MR Cam.Set1", "MR Cam. Set M2"), whatever case and look-alike
    letters the reader gave it: "MR" at its start, an icon read as signs before it, or "Cam. Set" anywhere (
    "Mr Cam. Set M1", and "Mr Cam.Set MЗ" with a Cyrillic Ze for the 3)."""
    t = safety.fold(text).casefold()
    return bool(re.match(r"^\W*mr", t) or re.search(r"cam\W*set", t))


def title_mode(text) -> str:
    """The mode a title read names: a memory-recall entry as "MR ...", before any exposure mode it may hold too; one of
    NAMES where the title holds it (an icon before it reads as letters: "A Manual Exposure"); else the title as read."""
    t = str(text or "").strip()
    if memory_recall(t):
        return "MR " + re.sub(r"^\W*m\s*r\s*", "", safety.fold(t), flags=re.I).strip()
    k = option_key(t)
    for n in NAMES:
        if option_key(n) in k:
            return n
    return t


def auto_allowed_or_exit(labels) -> bool:
    """--allow's values (the owner's word for the run, kit/provers/mode_switch.py's and this prover's): "Intelligent
    Auto" alone, which lets Shoot Mode's Intelligent Auto be chosen where its lit icon is drawn in its normal look
    (proving.greyed.auto_look); True where it is given, False with none; any other value exits before
    anything connects."""
    other = [x for x in labels or () if x != AUTO_ENTRY]
    if other:
        sys.exit(f"--allow {other[0]!r}: this run's --allow names only {AUTO_ENTRY!r} (Shoot Mode's entry the owner "
                 "allowed); nothing was sent to the camera")
    if labels:
        print(f"--allow {AUTO_ENTRY!r}: chosen only where its lit icon is drawn in its normal look (the owner's word)",
              flush=True)
    return bool(labels)


def downs(f: int, opened: int = 0, families=None) -> int:
    """The Downs from the family the carousel opens on (`opened`: Stills from the Stills menu, the camera's own family
    from its own menu, a kept switch's) to family `f`, round the active families."""
    fams = families or FAMILIES
    return (f - opened) % len(fams)


def choosable(modes: list) -> list:
    """The places of a family's modes a proof may choose: those whose title is one of the five exposure modes (NAMES),
    never another, whatever it reads as: a memory recall rewrites dozens of settings, and a title read wrong is no
    choice (fail closed)."""
    return [m for m, name in enumerate(modes) if name in NAMES]


def mode_name(cam) -> str:
    """The mode the orange title names (title_mode)."""
    time.sleep(0.3)
    cam.refresh("reread")
    return title_mode(ocr.text_in(lines(cam), TITLE))


def open_row(cam, cycle, model):
    menu_from_shooting(cam)              # MENU, once more if it went unanswered after a download
    j = scan_position(cam, cycle)
    if j is None or go_to(cam, cycle, model, j, "Shoot Mode") is None:
        raise Failed("could not reach 'Shoot Mode' by the scan")
    cam.press("right")
    head = ocr.text_in(lines(cam), (0, 0, 640, 50))
    if cam.read().kind != "dialog" or "shoot mode" not in head.lower():
        raise Failed(f"Right on Shoot Mode opened {cam.read().kind} ({head!r})")


def look(cam, link, cycle, model, f: int, opened: int = 0, families=None) -> list:
    """The family's modes in Right order, from the one it remembers."""
    open_row(cam, cycle, model)
    for _ in range(downs(f, opened, families=families)):
        cam.press("down")
    modes = [mode_name(cam)]
    for _ in range(20):
        cam.press("right")
        m = mode_name(cam)
        if m == modes[0] or (len(modes) >= 2 and m == modes[1]) or (m and len(modes) >= 3 and m in modes and m != "?"):
            break
        modes.append(m)
    close_screen(cam, link)
    return modes


def on_start_or_exit(base, here: Path, start: Path) -> None:
    """The run stops, before anything is pressed, when the camera's download `here` differs from the start file
    `start` (read as `base`): the proofs are made from that file alone."""
    now = camset.read(here)
    reg_only = filled_left_of(here)
    left = [c for c in camset.diff(base, now) if c.key not in reg_only]
    if left:
        sys.exit(f"the camera is not on {start.name} ({len(left)} records differ): load it first")


def main():
    active_families = families_for(definition())
    ap = argparse.ArgumentParser()
    ap.add_argument("--start", required=True, type=paths.run_arg,
                    help="the settings file with the dials set with the menu (kit2_pass2/... is in the camera's "
                         "runs/<model>_fw<fw>/)")
    add_scan_argument(ap)
    ap.add_argument("--families", default=",".join(str(i) for i in range(len(active_families))),
                    help=f"which families to prove (0..{len(active_families) - 1}: {', '.join(active_families)})")
    ap.add_argument("--only", action="append", default=[], metavar="MODE",
                    help="prove only these of each family's modes (Intelligent Auto, Program Auto, ...; repeatable)")
    ap.add_argument("--opened-on", choices=active_families, default=active_families[0],
                    help="the family Shoot Mode's carousel opens on: Stills from the Stills menu (the default), or the "
                         "camera's own family where a kept switch left it in another mode (its menu, its --scan)")
    ap.add_argument("--allow", action="append", default=[], metavar="ENTRY",
                    help=f"{AUTO_ENTRY!r} alone: the owner's word for this run that Shoot Mode's Intelligent Auto may be "
                         "chosen where its lit icon is drawn in its normal look (proving.greyed.auto_look); without it "
                         "its green icon cannot be told and it is refused, as every entry is that cannot be")
    start = None
    a = ap.parse_args()
    auto = auto_allowed_or_exit(a.allow)
    bad = [x for x in a.only if x not in NAMES]
    if bad:
        sys.exit(f"--only {bad[0]!r}: one of {NAMES}")
    fams = [int(x) for x in a.families.split(",")]
    if any(not (0 <= f < len(active_families)) for f in fams):
        sys.exit(f"--families {a.families!r}: each index must be in 0..{len(active_families) - 1} ({active_families})")
    opened = active_families.index(a.opened_on)
    start = Path(a.start)
    # its proofs choose each family's entries, landing the camera in each family's state of the start file: none may be
    # one where the camera acts on one press twice (runner.slow_or_exit), judged before the link opens
    live = ((definition().get("camera") or {}).get("live_mode") or {}).get("modes") or {}
    for f in fams:
        if live.get(str(f)):
            slow_or_exit(start, "shootmode_run.py", mode=live[str(f)])
    cycle, model = load_scan(a.scan)
    started = session.MODE              # the start's mode, as load_scan set it: the lock's rule after its restore
    run = Run("kit2_pass2")
    out = proofs_file(run, CONTEXT)
    check_readers()     # no reader listed: stop before the link opens, nothing pressed
    hdmi = eyes_from_config(run)
    base = camset.read(start)
    try:
        with Link(run) as link:
            hdmi.attach(link)
            # the session's start (runner.session_start): the shooting screen, the download, which must hold the start
            # file's settings (else the run stops before anything is pressed), then the menu's lock waited out
            session_start(link, hdmi, reach=to_shooting, say=False,
                          prepare=lambda here: on_start_or_exit(base, here, start))
            cam = LiveCamera(link, hdmi, run)
            looked = None
            try:
                modes = {f: look(cam, link, cycle, model, f, **({'opened': opened} if opened else {}),
                                 **({'families': active_families} if len(active_families) != len(FAMILIES) else {}))
                         for f in fams}
            except Exception as e:
                # a STOP, a refused press or the feed gone with the chooser open: closed with cleanup presses and
                # the start file put back before the link closes, since a dropped session applies the dialog on screen
                print(f"stopped: {type(e).__name__}: {e}", flush=True)
                looked = e
                close_for_restore(cam, link, start)
                ending = end_session(link, hdmi, start, "the restore after a stop", tag="stop",
                                     expected=filled_left_of)
        if looked is not None:
            restore_checked(run, ending, start, expected=filled_left_of)
            raise Failed(f"reading the Shoot Mode chooser: {looked}") from looked
        for f in fams:
            print(f"{active_families[f]}: {modes[f]}", flush=True)
        for f in fams:
            todo = choosable(modes[f])
            if f == 0:                                 # stills: its remembered mode is the start's; last
                todo = [m for m in todo if m != 0] + [0]
            if a.only:
                todo = [m for m in todo if modes[f][m] in a.only]
            recs = []
            for m in todo:
                time.sleep(4)
                with Link(run) as link:
                    hdmi.attach(link)
                    cam = LiveCamera(link, hdmi, run)
                    to_shooting(link, hdmi, "before the proof")
                    failed, ch = None, []
                    try:
                        open_row(cam, cycle, model)
                        for _ in range(downs(f, opened, families=active_families)):
                            cam.press("down")
                        for _ in range(m):
                            cam.press("right")
                        got = mode_name(cam)
                        if got != modes[f][m] or got not in NAMES:          # never OK on any other entry
                            close_screen(cam, link)
                            raise Failed(f"{active_families[f]}: the title reads {got!r}, not {modes[f][m]!r}")
                        # never OK on a greyed entry, nor on one no reading can tell (proving.greyed); Intelligent
                        # Auto's green icon only on the owner's word, drawn in its normal look
                        refused = choice_refused(cam, "Shoot Mode", f"{active_families[f]}, {got}",
                                                 auto_allowed=auto and got == AUTO_ENTRY)
                        if refused:
                            close_screen(cam, link)
                            raise Failed(refused)
                        chosen, seen_vlm = cam.frame.path.name, later(vlm_option, cam)
                        cam.press("enter")
                        # what the camera did with it (proving.commit.after_ok): a refusal or an information notice
                        # closed with MENU, never OK, and only the refusal is no applied mode (any
                        # notice was); the menu closed, as a mode chosen closes it
                        got = after_ok(cam, "Shoot Mode", label=modes[f][m])
                        if got.applied:
                            # the camera is in the family's mode from here: the menu's lock after a download goes by
                            # it (camkit.session.MODE, as kit/provers/mode_switch.py sets it)
                            session.MODE = scan_mode(active_families[f])
                        notice = got.notice
                        to_shooting(link, hdmi, "the download after OK")
                        time.sleep(1)   # the camera settling into the shooting mode just chosen (not the lock)
                        dat = link.download(f"shootmode-{f}-{m}")
                        ch = camset.diff(base, camset.read(dat))
                        rec = {"path": ["Shoot Mode"], "kind": "axis", "option": active_families[f], "index": m,
                               "label": f"{active_families[f]}: {modes[f][m]}", "shown": modes[f][m],
                               "final": f == 0 and m == 0, "chosen_frame": chosen, "vlm": settled(seen_vlm),
                               "dat": dat.name, "base": start.name, "notice": notice, "applied": got.applied,
                               "changes": changes_of(ch)}
                        if auto and got == AUTO_ENTRY:
                            rec["allowance"] = safety.allowance([AUTO_ENTRY])
                        out.write(json.dumps(rec) + "\n")
                        out.flush()
                        recs.append(rec)
                        brief = ", ".join(f"{c.key} {c.before!r}->{c.after!r}" for c in ch[:5]) or "no change"
                        print(f"   {active_families[f]:10s} {modes[f][m]:18s} {brief}", flush=True)
                    except Exception as e:
                        # whatever the choice applied goes back before the run stops (decision 15): the error came
                        # after OK at the latest, before the upload that puts the start file back
                        print(f"stopped: {type(e).__name__}: {e}", flush=True)
                        failed = e
                        close_for_restore(cam, link, start)
                        ending = end_session(link, hdmi, start, "the restore after a stop", tag="stop",
                                             expected=filled_left_of)
                    if failed is None and ch:
                        with restoring("the restore after the proof"):      # refused or unanswered: exit 4
                            link.upload(start)
                session.MODE = started          # the start file's mode again: put back, or never left
                if failed is not None:
                    restore_checked(run, ending, start, expected=filled_left_of)
                    raise Failed(f"{active_families[f]}: {modes[f][m]}: {failed}") from failed
                if ch and verify_restore(run, start, expected=filled_left_of) != 0:
                    raise Failed(f"the start file did not take after {active_families[f]}: {modes[f][m]}")
            # the family's own records: changed alike by every applied mode of the family
            applied = [r for r in recs if r["applied"]]
            if applied:
                common = None
                for r in applied:
                    kv = {(c["key"], json.dumps(c["after"])) for c in r["changes"]}
                    common = kv if common is None else common & kv
                own = [c for c in applied[0]["changes"] if (c["key"], json.dumps(c["after"])) in (common or set())]
                out.write(json.dumps({"path": ["Shoot Mode"], "kind": "dialog", "index": f, "label": active_families[f],
                                      "shown": active_families[f], "dat": applied[0]["dat"], "base": start.name,
                                      "applied": True, "family_of": [r["index"] for r in applied],
                                      "changes": own}) + "\n")
                out.flush()
                print(f"   {active_families[f]}: its own records {[c['key'] for c in own]}", flush=True)
    except Failed as e:
        print(f"stopped: {e}", flush=True)
    finally:
        hdmi.close()
        out.close()
    if start is None:
        sys.exit(1)
    n = verify_restore(run, start, expected=filled_left_of)
    print(f"at the end: {n} records differ from the start file", flush=True)
    if n != 0:
        sys.exit(EXIT_UNRESTORED)            # the camera is not known to be as the start file (runner)


if __name__ == "__main__":
    main()
