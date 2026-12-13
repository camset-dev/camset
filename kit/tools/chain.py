"""Run a chain of camera steps from a TOML file, unattended.

    .venv/bin/python -u kit/tools/chain.py my_chain.toml --end kit2_pass2/dat/<owner>.DAT
    .venv/bin/python -u kit/tools/chain.py my_chain.toml --dry       # list the steps only

A chain file is written for the work at hand: the example at the end of this text is one.

The chains used to be shell scripts; one waited 2.5 hours on a blank HDMI feed and one lost its prover
calls to shell word splitting. Here:
- each step is an argument list (no shell), a `.py` first argument runs with this Python;
- a step that fails, any status but 0, stops the chain there, which says which step and why, before the next step
  changes anything else: the steps after it would run in a state nobody checked. The end file is uploaded all the same
  (below). A step marked `go_on_after_error = true` lets the chain go on after it when it fails with a status the kit
  gives no meaning (1, 2, 3 or 9 and up: a crash, a wrong argument), listing it as failed; never after an `upload` step
  (the mark is refused there before anything runs, as is a mark that is not true or false), nor after a step killed by
  a signal or one that exits with a status below, whatever it is marked;
- an `upload` step loads a start file through kit/tools/upload_check.py, which uploads nothing where the camera's
  download shows it already holds that file; if it fails, the chain stops there (the next steps would run in the wrong
  state and tag their proofs with the wrong context);
- a step killed by a signal (macOS and Linux: Windows gives such a step a status of its own) ran no restore of its own,
  and one that exits with status 4 (EXIT_UNRESTORED, kit/exit_status.py: its restore did not check out, or the camera
  refused its last download) left the camera perhaps not on its start file: the chain stops there too, before the
  next step changes anything else, and the end file is uploaded (decision 15); a step that exits with status 5
  (EXIT_RESTORE_BY_HAND: its last press, which an owner decision allowed with "link_loss", may have dropped the link)
  stops the chain too, and then no end file is uploaded: the step's start file goes back by hand first
  (kit/tools/upload_check.py, the file the camera's RESTORE_BY_HAND.json names), and no link opens before that; a
  step that exits with status 6 (EXIT_NOT_CONFIRMED: that press only brought up its row's own question, which the step
  cancelled with MENU, its start file restored and checked) stops the chain as status 4 does, since nothing was
  confirmed; a step that exits with status 7 (EXIT_REFUSED: a refusal stopped its work part way, kit/crawl_run.py, its
  start file restored and checked) or 8 (EXIT_INCOMPLETE: anything else stopped it short, restored and checked) stops
  the chain as status 4 does;
- a step over its `limit` (seconds) is asked to stop through its `stop` file (a run's STOP: the
  walkers cancel to the menu and close it). The runner never kills a step: a camera left in a
  dialog is worse than a late chain. A step with no `stop` file is only reported;
- touching the chain's `stop` file (default STOP_CHAIN in the camera's runs/<model>_fw<fw>/) ends the chain between
  steps;
- the `--end` file (or the chain's `end`) is uploaded last whatever happened, so the camera is left
  as its owner had it, but after a step that exited with status 5 (above). The owner's file is given on the command
  line, not kept in the chain file;
- the chain's own exit status says how it ended: 0 when every step ran and the end file went back (a STOP_CHAIN
  between steps too); 1 when a step failed (the chain stopped there, or went on past a step marked go_on_after_error);
  5 (EXIT_RESTORE_BY_HAND) after a step that exited 5; 4 (EXIT_UNRESTORED) when the end file did not go back, or, with
  no end file, when the chain stopped on a step after which the camera may not be on its start file (status 4, a step
  killed by a signal, or an `upload` step that did not check out).

The chain runs on one camera, the one the kit works on when it starts (camkit.paths; --camera names another), and
every step is told which (CAMSET_CAMERA). A relative path in a chain file (upload, log, stop, end) is in that
camera's runs/<model>_fw<fw>/; one written from the clone's root (runs/...) is refused, since the runs moved under
their camera's folder. On the command line, --end and --stop are paths as given, else in the camera's
runs.

A chain file:

    name = "holds"
    end = "kit2_pass2/dat/owner.DAT"                 # optional; --end overrides
    [env]
    CAMSET_EYES = "osd"                              # optional, for every step

    [[step]]
    title = "quiet Stills start file"
    upload = "kit2_pass2/dat/00001_quiet_start.DAT"  # a download of the camera's own (kit/tools/upload_check.py)

    [[step]]
    title = "hold 2"
    run = ["kit/provers/customshoot_values.py", "--allow", "Reg. Custom Shoot Set", "--hold", "2", "--items", "Shoot Mode,Drive Mode"]
    log = "kit2_pass2/customshoot_values2.log"       # the step's output (default: the chain's own log)
    show = "options|stopped|records differ|restore"  # lines of it to echo to the chain's output
    limit = 3600
    stop = "kit2_pass2/STOP"
    go_on_after_error = true                         # optional: the chain goes on if this step fails with an error
"""
import argparse
import os
import re
import signal
import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
# camkit before tomllib (Python 3.11): an older Python is told so in plain words (camkit/start.py), not a traceback
from camkit import ROOT, jsonl, paths, provenance, runs  # noqa: E402
import tomllib  # noqa: E402
# a step's exit status when the camera may not be back on its start file, the runners' own: from kit/exit_status.py,
# which imports nothing (kit/runner.py would bring the camera's screen and frames along)
from exit_status import (EXIT_INCOMPLETE, EXIT_NOT_CONFIRMED, EXIT_REFUSED, EXIT_RESTORE_BY_HAND,  # noqa: E402
                         EXIT_UNRESTORED)

PY = sys.executable
RUN_ROOT = None          # the camera's runs, set in main()
# a step's mark: the chain goes on after the step when it fails with a status the kit gives no meaning (the docstring)
GO_ON = "go_on_after_error"
# the statuses the kit gives a meaning, after which the chain stops whatever the step is marked
NAMED = (EXIT_UNRESTORED, EXIT_RESTORE_BY_HAND, EXIT_NOT_CONFIRMED, EXIT_REFUSED, EXIT_INCOMPLETE)


def at(p) -> Path:
    """A chain file's path: absolute as it is, else in the camera's runs (runs/<model>_fw<fw>/)."""
    p = Path(p)
    if p.is_absolute():
        return p
    if p.parts[:1] == ("runs",):
        sys.exit(f"{p}: a chain file's paths are in the camera's runs folder, {paths.shown(RUN_ROOT)}/, since the "
                 f"runs moved under their camera's folder (2026-11-05): write {Path(*p.parts[1:]).as_posix()}")
    return RUN_ROOT / p


def rel(p: Path) -> str:
    """A path as the chain's output shows it: from the clone's root when under it, with forward slashes on every OS
    (camkit.paths.shown)."""
    return paths.shown(p)


def load(chain_file) -> dict:
    """The chain file read; a file TOML cannot read stops in plain words. A Windows path written in double quotes
    ("C:\\runs\\my.log") is the usual cause: TOML reads a backslash in them as an escape. A file saved in another
    encoding than UTF-8 (an older Notepad's "ANSI") is the other."""
    try:
        with open(chain_file, "rb") as f:
            return tomllib.load(f)
    except UnicodeDecodeError as e:
        sys.exit(f"{chain_file}: not a chain file TOML can read: it is not saved as UTF-8 text ({e}). Save it again "
                 "as UTF-8 (in Notepad: File, Save as, Encoding: UTF-8) and run the chain again")
    except tomllib.TOMLDecodeError as e:
        sys.exit(f"{chain_file}: not a chain file TOML can read ({e}). A path with backslashes (a Windows path) goes in "
                 "single quotes ('C:\\runs\\my.log') or with forward slashes (\"C:/runs/my.log\"). A relative path "
                 "(my.log) needs neither: the chain reads it from the camera's runs folder")


def marks_refused(steps: list) -> str:
    """Why the chain cannot honour a step's go_on_after_error, "" when it can: the mark on an upload step, whose next
    steps need the state it loads, or a mark that is not true or false (read one way or the other, it could carry a
    chain past a failure its owner meant to stop it)."""
    for i, s in enumerate(steps, 1):
        if GO_ON not in s:
            continue
        where = f"step {i} ({s.get('title') or s.get('upload') or ''})"
        if not isinstance(s[GO_ON], bool):
            return f"{where}: {GO_ON} is true or false, not {s[GO_ON]!r}"
        if s[GO_ON] and "upload" in s:
            return f"{where}: an upload step never goes on after an error: the steps after it need the state it loads"
    return ""


def killed_by(rc: int) -> str:
    """The signal or crash status that ended a step (POSIX -sig, or Windows NTSTATUS / abort)."""
    if rc < 0:
        try:
            return signal.Signals(-rc).name
        except ValueError:
            return str(-rc)
    u32 = rc & 0xFFFFFFFF
    return f"0x{u32:08X}" if u32 >= 0x80000000 else f"exit {rc}"


def was_killed_or_crashed(rc: int) -> bool:
    """True when a step exited abnormally by signal or crash (POSIX < 0, Windows NTSTATUS >= 0x80000000)."""
    if rc < 0:
        return True
    if os.name == "nt":
        return (rc & 0xFFFFFFFF) >= 0x80000000
    return False


_MUTATING_CMD_VERBS = frozenset({"press", "dial", "set", "setstr", "release", "importlut"})


def step_left_unrestored_run(run_root: Path | None, started_wall_s: float) -> str | None:
    """Return a reason string if any run touched since ``started_wall_s`` left RESTORE_BY_HAND or an
    unclosed/unrestored camera session behind; else None."""
    if run_root is None or not Path(run_root).is_dir():
        return None
    root_p = Path(run_root)
    if runs.restore_pending_any(root_p) is not None:
        return f"{runs.RESTORE_BY_HAND} is present"
    for log in sorted(root_p.glob("*/events.jsonl"), key=lambda p: p.as_posix()):
        try:
            st = log.stat()
        except OSError:
            continue
        if st.st_mtime < started_wall_s - 2.0:
            continue
        open_links = 0
        mutated = False
        pending_upload = False
        downloaded_after_mutate = False
        for ev in jsonl.read(log, bad="skip"):
            if not isinstance(ev, dict):
                continue
            t = ev.get("t")
            if not isinstance(t, (int, float)) or t < started_wall_s - 0.5:
                continue
            kind = ev.get("kind")
            if kind in ("restore_unreached", "upload_unconfirmed"):
                return f"{log.parent.name} logged {kind}"
            if kind == "link_open" and isinstance(ev.get("reply"), dict) and ev["reply"].get("ok") is True:
                open_links += 1
            elif kind == "run_moved":
                open_links = max(0, open_links - 1)
            elif kind == "run_continued":
                open_links += 1
            elif kind == "link_close":
                open_links = max(0, open_links - 1)
            elif kind == "restore_reconnected":
                pending_upload = False
            elif kind == "cmd":
                cmd_str = str(ev.get("cmd") or "").strip()
                verb = cmd_str.split(None, 1)[0] if cmd_str else ""
                ok = isinstance(ev.get("reply"), dict) and ev["reply"].get("ok") is True
                if verb in _MUTATING_CMD_VERBS:
                    mutated = True
                    downloaded_after_mutate = False
                elif verb in ("upload", "uploadftp"):
                    mutated = True
                    pending_upload = True
                    downloaded_after_mutate = False
                elif verb == "download" and ok and mutated:
                    downloaded_after_mutate = True
        if open_links > 0:
            return f"{log.parent.name} left an open camera link without link_close"
        if pending_upload:
            return f"{log.parent.name} uploaded a file without confirmed restore reconnection"
        if mutated and not downloaded_after_mutate:
            return f"{log.parent.name} mutated the camera without a clean post-action settings download"
    return None


def say(msg: str):
    print(f"{time.strftime('%H:%M:%S')} {msg}", flush=True)


def argv_of(step: dict) -> list:
    if "upload" in step:
        return [PY, "-u", str(ROOT / "kit" / "tools" / "upload_check.py"), str(at(step["upload"]))]
    run = [str(x) for x in step["run"]]
    return [PY, "-u", *run] if run[0].endswith(".py") else run


def _touch_stop(stop: Path | None) -> bool:
    """Ensure parent dir exists and create STOP without letting filesystem errors mask child process reaping."""
    if not stop:
        return False
    try:
        stop.parent.mkdir(parents=True, exist_ok=True)
        stop.touch()
        return True
    except OSError as exc:
        print(f"   warning: could not write stop file {stop}: {exc}", file=sys.stderr, flush=True)
        return False


def run_step(step: dict, env: dict, chain_log) -> int:
    argv = argv_of(step)
    log_path = at(step["log"]) if step.get("log") else None
    if log_path:
        log_path.parent.mkdir(parents=True, exist_ok=True)
    out = open(log_path, "w", encoding="utf-8", newline="\n") if log_path else chain_log  # noqa: SIM115 (closed in the finally below)
    stop = at(step["stop"]) if step.get("stop") else None
    limit, asked = step.get("limit"), False
    t0 = time.monotonic()
    try:
        p = subprocess.Popen(argv, cwd=ROOT, env=env, stdout=out, stderr=subprocess.STDOUT)
    except OSError:
        if log_path:
            out.close()
        raise
    try:
        while True:
            # returns as soon as the step ends; the 2 s bound only how late its limit is seen, and let a Ctrl-C reach
            # this loop on Windows, where a wait without one cannot be interrupted
            try:
                p.wait(timeout=2)
                break
            except subprocess.TimeoutExpired:
                pass
            if limit and not asked and time.monotonic() - t0 > limit:
                asked = True
                if stop:
                    if _touch_stop(stop):
                        say(f"   over its {limit} s: asked it to stop ({rel(stop)})")
                else:
                    say(f"   over its {limit} s, and it has no stop file: still waiting")
    finally:
        # whatever stopped the loop (Ctrl-C, an error here), the step finishes before anything else
        # reaches the camera: the end file is never uploaded under a running step
        try:
            if p.poll() is None and stop and _touch_stop(stop):
                asked = True
            p.wait()
        finally:
            if log_path:
                out.close()
    if stop and asked and stop.exists():
        stop.unlink()                     # the step's STOP must not stop the next step as well
    if log_path:
        show = step.get("show")
        text = log_path.read_text(errors="replace", encoding="utf-8").splitlines()
        lines = [ln for ln in text if re.search(show, ln)] if show else text[-6:]
        for ln in lines[-int(step.get("tail", 12)):]:
            print(f"   {ln}", flush=True)
    return p.returncode


def clear_stale_switches(run_root: Path | None, before: set[Path], end_file: Path, say) -> list[Path]:
    """After a clean end-file upload, forget newly created `mode_switch.json` records when `runner.forget_refused`
    confirms the uploaded end file's mode already left the switched mode."""
    if run_root is None or not run_root.is_dir():
        return []
    fresh = sorted(set(run_root.glob("*/mode_switch.json")) - before, key=lambda p: p.as_posix())
    if not fresh:
        return []
    import json
    from camkit import camset, definitions, live_modes
    try:
        cs = camset.read(end_file)
        cam_file = definitions.camera_file(paths.key(cs.model, cs.firmware))
        if not cam_file.is_file():
            return []
        cam_data = json.loads(cam_file.read_text(encoding="utf-8"))
        live_mode = cam_data.get("live_mode") if isinstance(cam_data, dict) else None
    except (OSError, ValueError):
        return []
    end_mode = live_modes.Reader(live_mode, None).mode(end_file)
    if not end_mode:
        return []
    from runner import forget_refused, switch_left
    cleared: list[Path] = []
    for p in fresh:
        try:
            info = json.loads(p.read_text(encoding="utf-8"))
        except (OSError, ValueError):
            say(f"   {rel(p)}: unreadable mode_switch.json, left in place")
            continue
        if not isinstance(info, dict) or not info:
            say(f"   {rel(p)}: empty or invalid mode_switch.json, left in place")
            continue
        try:
            why = forget_refused(info, end_mode, switch_left(info))
        except ValueError as e:
            say(f"   {rel(p)}: left in place ({e})")
            continue
        if why is not None:
            say(f"   {rel(p)}: left in place ({why})")
            continue
        to = p.with_name(f"{p.stem}.forgotten-{time.strftime('%Y%m%d-%H%M%S')}{p.suffix}")
        to.write_text(json.dumps({**info, "forgotten": {"shows": end_mode, "t": time.strftime("%Y-%m-%d %H:%M:%S"),
                                                        "said": "the chain uploaded its end file back onto the camera"}},
                                 indent=1) + "\n", encoding="utf-8")
        p.unlink()
        say(f"   cleared stale {rel(p)} -> {to.name} (end file restored {end_mode} mode)")
        cleared.append(to)
    return cleared


def check_chain_thermal(
    run_root: Path | None,
    *,
    cooldown_s: float = 60.0,
    max_wait_s: float = 600.0,
    stop_chain: Path | None = None,
    link_class=None,
    sleep_fn=time.sleep,
    clock_fn=time.monotonic,
    say=say,
) -> bool:
    """Poll camera overheating state between chain steps; wait to cool if Overheating, else return False."""
    if link_class is None:
        from camkit.link import Link, LinkError
        link_cls = Link
    else:
        from camkit.link import LinkError
        link_cls = link_class

    def _query() -> str | None:
        run = runs.Run("kit2_thermal", root=run_root) if run_root is not None else runs.Run("kit2_thermal")
        with link_cls(run) as link:
            st = link.power_thermal_status()
        return (st or {}).get("overheating")

    try:
        heat = _query()
    except (LinkError, OSError, AttributeError, ValueError) as e:
        say(f"   thermal check skipped ({e})")
        return True
    if heat == "PreOverheating":
        say("   thermal check: camera reports PreOverheating; continuing carefully")
        return True
    if heat != "Overheating":
        return True
    started = clock_fn()
    while True:
        if stop_chain is not None and stop_chain.exists():
            say(f"   {rel(stop_chain)}: stopping during thermal cooldown")
            return False
        elapsed = clock_fn() - started
        if elapsed >= max_wait_s:
            say("   thermal check: camera remained Overheating after cooldown; stopping chain safely")
            return False
        wait = min(cooldown_s, max_wait_s - elapsed)
        say(f"   thermal check: camera Overheating; cooling for {wait:g} s")
        sleep_fn(wait)
        try:
            heat = _query()
        except (LinkError, OSError, AttributeError, ValueError) as e:
            say(f"   thermal check re-query failed ({e}); stopping chain safely")
            return False
        if heat != "Overheating":
            say(f"   thermal check: camera cooled ({heat or 'unknown'}); resuming chain")
            return True


def main() -> int:
    """Runs the chain; returns its exit status (the module docstring's last point)."""
    ap = argparse.ArgumentParser()
    ap.add_argument("chain")
    ap.add_argument("--end", type=paths.run_arg,
                    help="the file to leave on the camera (the owner's); overrides the chain's")
    ap.add_argument("--stop", default="STOP_CHAIN", type=paths.run_arg,
                    help="touch it to end the chain between steps (default: STOP_CHAIN in the camera's runs)")
    ap.add_argument("--thermal-check", action="store_true",
                    help="poll camera overheating state between steps and pause/stop safely on Overheating")
    ap.add_argument("--dry", action="store_true", help="list the steps and the commands, run nothing")
    a = ap.parse_args()
    global RUN_ROOT
    RUN_ROOT = paths.run_root()
    chain = load(a.chain)
    steps = chain.get("step", [])
    refused = marks_refused(steps)
    if refused:                                  # before anything runs, and before --dry lists the steps as fine
        sys.exit(refused)
    # the end file as an absolute path now: --end names an existing file as given (relative to this folder), which the
    # upload step would otherwise take for one in the camera's runs, after every step had run
    end = str(Path(a.end).resolve()) if a.end else (str(at(chain["end"])) if chain.get("end") else None)
    stop_chain = Path(a.stop)
    # PYTHONUTF8: each step's Python reads and writes UTF-8 on Windows too (camkit refuses to run otherwise); every
    # step works on this chain's camera, whatever named it
    env = {**os.environ, "PYTHONUTF8": "1", **{k: str(v) for k, v in chain.get("env", {}).items()},
           paths.ENV: RUN_ROOT.name}
    if a.dry:
        for i, s in enumerate(steps, 1):
            extra = {k: s[k] for k in ("log", "limit", "stop", "env", GO_ON) if k in s}
            argv = argv_of(s)
            shown = [str(Path(x).relative_to(ROOT)) if x.startswith(str(ROOT)) else x for x in argv[2:]] \
                if argv[0] == PY else argv
            print(f"{i:2d}. {s.get('title', '')}\n    {' '.join(shown)}"
                  + (f"\n    {extra}" if extra else ""))
        print(f"camera: {RUN_ROOT.name} ({paths.shown(RUN_ROOT)}/)")
        print(f"end: {end or '(none: the camera keeps the state of the last step)'}")
        return 0
    if stop_chain.exists():
        sys.exit(f"{rel(stop_chain)} exists: remove it to run the chain")
    pending = runs.restore_pending_any(RUN_ROOT)
    if pending is not None:
        where, info = pending
        print(f"{rel(where / runs.RESTORE_BY_HAND)} exists ({info.get('run')}): restore by hand with "
              f"kit/tools/upload_check.py {info.get('start')} before running a chain", flush=True)
        sys.exit(EXIT_RESTORE_BY_HAND)
    for i, s in enumerate(steps, 1):
        stop_p = s.get("stop")
        if stop_p and at(stop_p).exists():
            sys.exit(f"step {i} ({s.get('title', '')}) has stale stop file {rel(at(stop_p))}: remove it to run")
    if end and not Path(end).is_file():          # found missing now, not after hours of steps
        sys.exit(f"the end file {end} is not there: the camera could not be left as its owner had it")
    if end and provenance.manifest_path(RUN_ROOT).is_file():
        try:
            provenance.check(Path(end), RUN_ROOT)
        except provenance.NotADownload as e:
            sys.exit(str(e))
    say(f"chain {chain.get('name', Path(a.chain).stem)}: {len(steps)} steps"
        + (f", ending on {Path(end).name}" if end else ", no end file"))
    before_switches = set(RUN_ROOT.glob("*/mode_switch.json")) if RUN_ROOT and RUN_ROOT.is_dir() else set()
    thermal_enabled = bool(a.thermal_check or chain.get("thermal_check"))
    failed, status = [], 0
    unrestored = False          # the chain stopped where the camera may not be on the step's start file
    try:
        for i, s in enumerate(steps, 1):
            if stop_chain.exists():
                say(f"{rel(stop_chain)}: stopping before step {i}")
                break
            if thermal_enabled and i > 1 and not check_chain_thermal(RUN_ROOT, stop_chain=stop_chain):
                status = 1
                break
            say(f"== {i}/{len(steps)} {s.get('title', '')}")
            step_env = {**env, **{k: str(v) for k, v in s.get("env", {}).items()}}
            step_started = time.time()
            rc = run_step(s, step_env, sys.stdout)
            if rc:
                failed.append(i)
                status = 1
                marked = s.get(GO_ON) is True
                crashed = was_killed_or_crashed(rc)
                if rc < 0:
                    say(f"   step {i} was killed by signal {killed_by(rc)}")
                elif crashed:
                    say(f"   step {i} ended abnormally ({killed_by(rc)})")
                else:
                    say(f"   step {i} exited {rc}")
                if marked and (crashed or rc in NAMED):
                    say(f"   {GO_ON} does not go past a step killed or crashed, nor one that exits 4, 5, 6, 7 or 8")
                if "upload" in s:
                    say("   the start file did not load: stopping the chain (its next steps need that state)")
                    unrestored = True
                    break
                if crashed:
                    say("   it ran no restore of its own, so the camera may not be on its start file: stopping the "
                        "chain before another step changes it")
                    unrestored = True
                    break
                if rc == EXIT_UNRESTORED:
                    say("   the camera may not be back on its start file (the step's restore did not check out, or its "
                        "last download was refused): stopping the chain before another step changes it")
                    unrestored = True
                    break
                if rc == EXIT_RESTORE_BY_HAND:
                    # the step's last press, which an owner decision allowed with "link_loss", may have dropped the
                    # link: its start file goes back by hand (camkit.runs RESTORE_BY_HAND), and no link opens before
                    # that, so the end file is not uploaded either
                    say("   the step's last press may have dropped the link (its owner decision's link_loss): stopping the "
                        "chain; no end file is uploaded. Look at the camera first and cancel there by hand whatever it "
                        "still shows (a question, a pairing, search or connection screen), with MENU or Cancel, never "
                        "Enter or OK. Put the step's start file back by hand once the camera is reachable, with "
                        "kit/tools/upload_check.py and the file RESTORE_BY_HAND.json names, then upload the end file "
                        "the same way")
                    end, status = None, EXIT_RESTORE_BY_HAND
                    break
                if rc == EXIT_REFUSED:
                    # a refusal stopped the step's work part way (kit/crawl_run.py), its start file back and checked: what
                    # the next steps expect was not done
                    say("   a refusal stopped the step part way (its start file is back and checked): stopping the chain")
                    break
                if rc == EXIT_INCOMPLETE:
                    say("   the step stopped short (its start file is back and checked): stopping the chain")
                    break
                if rc == EXIT_NOT_CONFIRMED:
                    # the step's last press brought up its row's own question, which it cancelled with MENU before it
                    # restored its start file: nothing was confirmed, so what the next steps expect did not happen
                    say("   the step's last press only brought up its row's question, cancelled with MENU: nothing was "
                        "confirmed (its drive.jsonl keeps the question's frame); stopping the chain")
                    break
                if marked:
                    why_unrestored = step_left_unrestored_run(RUN_ROOT, step_started)
                    if why_unrestored:
                        say(f"   {GO_ON} stopped: {why_unrestored}; stopping the chain before another step changes it")
                        unrestored = True
                        break
                    say(f"   it is marked {GO_ON}: the chain goes on")
                    continue
                say(f"   stopping the chain: a step that fails stops it before the next changes anything (a step marked "
                    f"{GO_ON} = true lets it go on after that step's errors)")
                break
    finally:
        if end:
            say(f"== the end file: {Path(end).name}")
            if run_step({"upload": end}, env, sys.stdout):
                say(f"   the end file did not go back on the camera (the lines above say why): put it back with "
                    f"kit/tools/upload_check.py {end} before anything else runs on the camera")
                status = EXIT_UNRESTORED
            else:
                clear_stale_switches(RUN_ROOT, before_switches, Path(end), say)
        elif unrestored:
            status = EXIT_UNRESTORED          # no end file put the camera back
        say(f"done{'; steps that failed: ' + str(failed) if failed else ''}")
    return status


if __name__ == "__main__":
    sys.exit(main())
