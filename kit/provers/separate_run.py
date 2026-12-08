"""Prove whether a separation switch (such as Different Set for Still/Mv) keeps target copies apart."""
import argparse
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
sys.path.insert(1, str(Path(__file__).resolve().parent))
from camkit import camset, cli  # noqa: E402
from camkit.frames import eyes_from_config  # noqa: E402
from camkit.runs import Run  # noqa: E402
from camkit.live import lit_text  # noqa: E402
from proving import checklists, prereq  # noqa: E402
from proving.base import Failed, wait_lock  # noqa: E402
from proving.screens import INFO_OK, option_key, pass_named_notice  # noqa: E402
from runner import (add_allow_argument, add_in_argument, add_info_ok_argument, allowed_or_exit,  # noqa: E402
                    close_screen, in_mode, info_ok_for, LATEST_SCAN, load_scan, menu_from_shooting,
                    notes_named_or_exit, prover_session, scan_arg, scan_position, write_json)

RUN = "kit2_separate"


def _keys_of(diffs: list) -> set[str]:
    out = set()
    for item in diffs or ():
        if isinstance(item, str):
            out.add(item)
        elif isinstance(item, dict) and "key" in item:
            out.add(str(item["key"]))
        elif hasattr(item, "key"):
            out.add(str(item.key))
    return out


def judge_keeps_apart(switch_off_diff: list, switch_on_diff: list, copy_keys: list[str]) -> dict:
    """Compare target diffs under switch Off vs On against expected copy record keys."""
    off_keys = _keys_of(switch_off_diff)
    on_keys = _keys_of(switch_on_diff)
    want = list(copy_keys or ())
    shared_when_off = bool(want) and all(k in off_keys for k in want)
    apart_when_on = bool(want) and not any(k in on_keys for k in want)
    return {
        "keeps_apart": shared_when_off and apart_when_on,
        "shared_when_off": shared_when_off,
        "apart_when_on": apart_when_on,
        "moved_when_off": sorted(off_keys),
        "moved_when_on": sorted(on_keys),
        "copy_keys": want,
    }


def _set_checklist_box(cam, link, cycle, model, switch_path: list[str], box_name: str, want_ticked: bool) -> None:
    from proving.nav import enter_any
    from crawl_run import go_to
    row_name = " > ".join(switch_path)
    menu_from_shooting(cam)
    j = scan_position(cam, cycle)
    if j is None or go_to(cam, cycle, model, j, switch_path[0]) is None:
        raise Failed(f"could not reach {switch_path[0]!r} by the scan")
    enter_any(cam, switch_path, 0)
    phrase = info_ok_for(INFO_OK, row_name)
    lit = lit_text(cam.frame.image, cam.frame.path) if phrase is not None else ""
    cam.press("right")
    if phrase is not None and cam.read().kind == "notice":
        got = pass_named_notice(cam, row_name, phrase, lit)
        if "refused" in got:
            raise Failed(f"{row_name}: Right opened a notice, not passed: {got['refused']}")
    if cam.read().kind != "checklist" or getattr(cam.read(), "focus", "rows") != "rows":
        raise Failed(f"{row_name}: Right opened {cam.read().kind}, not the checklist's rows")
    labels = [box_name]
    for _ in range(30):
        if checklists.is_box(checklists.check_box_label(cam), labels, 0):
            break
        cam.press("down")
    else:
        raise Failed(f"checklist box {box_name!r} not found under {row_name}")
    state = checklists.check_state(cam)
    if state != want_ticked:
        cam.press("enter")
        if checklists.check_state(cam) != want_ticked:
            raise Failed(f"Enter did not toggle {box_name!r} under {row_name} to {want_ticked}")
        for _ in range(30):
            if getattr(cam.read(), "focus", None) == "button":
                break
            cam.press("down")
        if getattr(cam.read(), "focus", None) != "button" or \
                option_key(checklists.focused_button(cam)) not in (option_key("OK"), option_key("Enter")):
            raise Failed(f"{row_name}: cursor is not on OK ({checklists.focused_button(cam)!r})")
        cam.press("enter")
    close_screen(cam, link)


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(description="Verify whether turning a separation switch On keeps copies apart.")
    ap.add_argument("--switch", required=True, help="separation switch menu path (' > ' between submenus)")
    ap.add_argument("--box", default=None, help="checklist item label when --switch opens a checklist")
    ap.add_argument("--off-option", default="Off", help="switch option for shared/off state (default Off)")
    ap.add_argument("--on-option", default="On", help="switch option for separated/on state (default On)")
    ap.add_argument("--target", required=True, help="target row path (' > ' between submenus)")
    ap.add_argument("--option", required=True, help="option to choose on --target under both switch states")
    ap.add_argument("--copy-key", dest="copy_keys", action="append", default=[], metavar="KEY",
                    help="copy record key expected to move when Off and stay fixed when On (repeatable)")
    ap.add_argument("--scan", default=LATEST_SCAN, type=scan_arg)
    ap.add_argument("--context", default=None)
    ap.add_argument("--run", default=RUN)
    add_in_argument(ap)
    prereq.add_set_argument(ap)
    add_allow_argument(ap)
    add_info_ok_argument(ap)
    raw_argv = list(sys.argv[1:] if argv is None else argv)
    a = ap.parse_args(cli.normalize_value_argv(ap, raw_argv, ("--option", "--off-option", "--on-option")))
    sets = prereq.parse_sets(
        [*a.set, f"{a.switch}={a.off_option}", f"{a.switch}={a.on_option}", f"{a.target}={a.option}"],
        a.allow,
    )
    prereq_sets = sets[:len(a.set)]
    switch_path = sets[len(a.set)][0]
    target_path = sets[-1][0]
    notes_named_or_exit(a.info_ok, [switch_path[-1]])
    if a.allow:
        allowed_or_exit(a.allow)
    context = prereq.format_context(prereq_sets, a.context)
    cycle, model = load_scan(in_mode(a.scan, a.in_mode))
    run = Run(a.run)
    hdmi = eyes_from_config(run)
    sess_kw = {"may_open": set(a.allow)} if a.allow else {}

    def _run_arm(switch_opt: str, box_ticked: bool, tag_prefix: str):
        with prover_session(run, hdmi, close_eyes=False, **sess_kw) as s:
            if prereq_sets:
                prereq.apply_sets(s.cam, s.link, hdmi, cycle, model, s.start, prereq_sets, mode=a.in_mode)
            with prereq._provers_on_path():
                from afreg_run import set_setup_row
                from mode_switch import open_menu
                from prove_run import to_shooting

            def set_and_dl(path, option, tag):
                open_menu(s.cam)
                set_setup_row(s.cam, cycle, model, path, option, mode=a.in_mode)
                close_screen(s.cam, s.link)
                time.sleep(1.0)
                to_shooting(s.link, hdmi, f"the download after {tag}")
                dl = s.link.download(tag)
                wait_lock(time.monotonic(), hdmi, clock=time)
                return camset.read(dl)

            if a.box:
                _set_checklist_box(s.cam, s.link, cycle, model, switch_path, a.box, box_ticked)
                to_shooting(s.link, hdmi, f"download after {tag_prefix}")
                base_cs = camset.read(s.link.download(f"{tag_prefix}-base"))
                wait_lock(time.monotonic(), hdmi, clock=time)
            else:
                base_cs = set_and_dl(switch_path, switch_opt, f"{tag_prefix}-base")
            after_cs = set_and_dl(target_path, a.option, f"{tag_prefix}-target")
            return camset.diff(base_cs, after_cs)

    try:
        off_diff = _run_arm(a.off_option, False, "switch-off")
        on_diff = _run_arm(a.on_option, True, "switch-on")
    finally:
        hdmi.close()

    result = judge_keeps_apart(off_diff, on_diff, a.copy_keys)
    result.update({"t": round(time.time(), 3), "switch": switch_path, "box": a.box, "target": target_path,
                   "option": a.option, "context": context})
    write_json(run.dir / "separate.json", result, indent=1)
    print(f"separate {' > '.join(switch_path)} / {' > '.join(target_path)}: keeps_apart={result['keeps_apart']} "
          f"(off={len(result['moved_when_off'])}, on={len(result['moved_when_on'])})", flush=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
