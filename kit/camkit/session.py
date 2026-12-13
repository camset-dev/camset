"""A run's session with the camera, the parts every runner shares (docs/decisions/0015: every run starts from a known
file and ends restoring it).

    wait_for(eyes, kinds, why, link=link)   wait for the shooting screen (or another kind) before a download; never
                                            longer than WAIT_LIMIT, and given up when a STOP arrives meanwhile; returns
                                            the kind found ("playback" where kinds names it: playback_kind)
    playback_kind(link, kind)               the one place a screen read as the shooting screen is told from the camera's
                                            playback view, on the camera's word (Link.in_playback): every place that
                                            waits for or acts on the shooting screen asks it (kind_seen, wait_for,
                                            proving.nav.to_shooting, camkit.live.LiveCamera's readings, runner's end)
    finish(link, start)                     the session's end: download, list the records that differ from the start
                                            file (ended) and, when any do, upload the start file (put_back; the
                                            camera restarts); neither while the camera says it is in Playback
                                            (held_in_playback: RESTORE_BY_HAND, exit 5)
    check_restore(run, ending, start)       after that upload: reconnect, download again and count what still differs
    expected={"set1:0x023c", ...}           finish and check_restore leave out records a settings file does not set
                                            which the run is known to write (a memory slot's registration marks):
                                            said by key, never counted, never a reason to upload
    compared(start, after)                  the records that differ, said after one warning line when a file frames a
                                            record id twice in a section (camset.duplicates_note)

crawl_run, drive, prove_run, unblock_run, help_run, table_walk, axis_walk, card_actions, the provers in kit/provers/ and
upload_check (which a chain's upload steps run) end through finish and check_restore, so no runner leaves the
camera changed without saying so, and none restores in a way of its own.
"""
import contextlib
import os
import time
from dataclasses import dataclass, field
from pathlib import Path

from . import camset, screen
from . import link as links
from .start import kit_command
from .frames import link_connection, load
from .link import Disconnected, Link, LinkError, StopRequested

WAIT_LIMIT = 900        # s a run waits for a screen before it gives up: a run nobody watches must not hold the camera

# The menu's lock after a settings download: a MENU sent too soon is not taken. LOCK_S is the wait the kit has always
# made (proving.base.LOCK_S is this one). LOCK_HDMI_S, measured on the a1 II (runs/ILCE-1M2_fw4.00/kit2_speed_lock,
# HDMI eyes at 1080p, Stills mode M, from the shooting screen, MENU the only key, 60 trials): the lock is
# the camera's saving notice. 1.6 s after the download's reply the notice was on show 10 of 10 times and MENU was
# taken 5 of 10; at 2.0, 2.4, 2.8, 3.2 and 3.6 s the shooting screen was on show 50 of 50 times and MENU was taken 50
# of 50, 0.13 to 0.30 s after the press. Then kit2_speed_lock/lock_seen.jsonl (48 trials, the same setup): MENU sent
# 0.0 to 0.3 s after the first frame that read as the shooting screen after the notice opened the menu 12 of 12 times
# at each step, 0.18 to 0.23 s after the press, the shooting screen back 1.92 to 2.06 s after the reply (median 1.97):
# the camera takes MENU the moment the notice is gone. Movie mode behaves alike (runs/ILCE-1M2_fw4.00/
# kit2_speed_lock_mv: HDMI eyes at 1080p, Movie mode P, the same two measurements): lock_seen.jsonl (16
# trials), MENU sent 0.00 to 0.01 s after the shooting screen came back, 1.79 to 1.84 s after the reply, opened the menu
# 8 of 8 times, 0.18 to 0.46 s after the press, and sent 0.31 s after it 8 of 8; lock.jsonl (18 trials), MENU 1.6, 2.0
# and 2.4 s after the reply opened it 6 of 6 times each. So with HDMI eyes in a mode measured (LOCK_MEASURED) the wait
# ends as soon as a frame reads as the shooting screen (or a menu page) after one read as the notice, with no floor;
# where no notice was seen (the looks began after it had gone, or missed it), once the shooting screen has been seen
# and LOCK_HDMI_S has passed (2.0 measured good, plus 0.4). A save that takes longer keeps its notice up, and the wait
# goes on while the notice is on show, past LOCK_S, up to LOCK_NOTICE_LIMIT. With OSD eyes (the camera's own picture
# over the link, which lags the screen), Stills alone was measured (runs/ILCE-1M2_fw4.00/kit2_probe_osd_lock:
# Stills, wired LAN, 20 trials): the notice was seen gone 2.02 to 2.26 s after the download's reply, and MENU sent 0,
# 0.1, 0.2 or 0.4 s after the first frame read as the shooting screen after it opened the menu 20 times of 20. There,
# over a LAN link alone (LOCK_LINKS: the picture's renewal follows the link), the wait ends on that frame alone: never on the shooting screen with no notice seen (a picture that lags or froze can show
# the one from before the download while the notice is up), nor is a notice on show waited past LOCK_S. S&Q, Movie with
# OSD eyes, and a mode not known keep LOCK_S as before. A MENU that is not taken all the same is caught by the callers'
# own guarded retry. The watched rule is MENU's alone until another key is measured: a wait before any
# other key on the shooting screen (afreg_run's Fn hold, framepos_run's and orient_run's multi-selector moves) keeps
# LOCK_S as its floor (lock_over's and wait_lock's floor), since a key the camera drops silently there is counted all
# the same (a put-back one move too many, the focus frame a step off, which no file puts back) or proves nothing.
LOCK_S = 4.5
LOCK_HDMI_S = 2.4
LOCK_NOTICE_LIMIT = 25.0    # s a wait goes on while the notice stays on show (proving.nav.after_download's limit)
# the shooting modes the watched lock was measured in, by the eyes' name (runner.SCAN_MODES' spelling, as MODE holds it)
LOCK_MEASURED = {"hdmi": frozenset({"Stills", "Movie"}), "osd": frozenset({"Stills"})}
# eyes that see through the link were measured over these kinds of link alone (kit2_probe_osd_lock: the wired LAN);
# over any other, or one whose kind cannot be read, LOCK_S until the probe has run there (camkit.frames.link_connection)
LOCK_LINKS = {"osd": frozenset({"lan"})}
LOCK_READY = ("shooting", "menu", "submenu", "tiles")       # the screens whose sight says the notice has gone
LOCK_NOTICE = "notice"                                      # the saving notice's kind (camkit.screen)
# the shooting mode the camera is in by the kit's own record: the one the run's page scan was made in (runner.load_scan
# sets it; kit/page_scan.py its --mode), and, where a run changes it, the one it left the camera in (kit/provers/
# mode_switch.py, and back once its start file is put back): the mode lock_measured goes by when a caller names none;
# None, not known, keeps LOCK_S
MODE = None


def lock_measured(eyes, mode=None) -> bool:
    """Whether the watched lock applies: eyes in a shooting mode it was measured in with them (LOCK_MEASURED; `mode`,
    else MODE), and, for eyes that see through the link, over a kind of link it was measured over (LOCK_LINKS: the
    eyes' link, Link.connection)."""
    name = getattr(eyes, "name", None)
    if (MODE if mode is None else mode) not in LOCK_MEASURED.get(name, ()):
        return False
    return name not in LOCK_LINKS or link_connection(getattr(eyes, "link", None)) in LOCK_LINKS[name]


class LockSeen:
    """What the looks after a download have seen since its reply (see each frame's kind in turn): the notice, a
    shooting screen or menu page, one of those after the notice, and whether the notice is on show now."""

    def __init__(self):
        self.notice = self.ready = self.after_notice = self.notice_now = False

    def see(self, kind) -> None:
        self.notice_now = kind == LOCK_NOTICE
        self.notice = self.notice or self.notice_now
        if kind in LOCK_READY:
            self.ready = True
            self.after_notice = self.after_notice or self.notice


def lock_over(waited: float, seen: LockSeen, eyes=None, mode=None, longest: float = LOCK_S, floor: float = 0.0) -> str:
    """Whether the menu's lock after a download is over, `waited` s after the download's reply, given what the looks
    have `seen` since: what ended it, or "" while it lasts. With eyes in a mode measured with them (lock_measured): the
    shooting screen or a menu page after the notice ends it at once. With HDMI eyes, besides, the notice on show keeps
    it, past `longest`, up to LOCK_NOTICE_LIMIT, and the shooting screen seen with no notice ends it once LOCK_HDMI_S has
    passed; with OSD eyes neither (their picture lags). In every case `longest`, the wait the caller made before
    (LOCK_S), ends it once passed. Never before `floor` s: a wait before a
    key that is not MENU gives floor=LOCK_S (the comment above LOCK_S). The one rule every wait after a download goes by
    (wait_lock, and the callers that look at the screen themselves: proving.nav.after_download, kit/page_scan.py,
    afreg_run.ready_to_hold)."""
    if waited < floor:
        return ""
    measured = lock_measured(eyes, mode)
    hdmi = measured and getattr(eyes, "name", None) == "hdmi"
    if measured and seen.after_notice:
        return "the shooting screen after the notice"
    if hdmi and seen.notice_now:
        return f"the notice still on show after {LOCK_NOTICE_LIMIT:g} s" if waited > LOCK_NOTICE_LIMIT else ""
    if waited > longest:
        return f"{longest:g} s"
    if hdmi and seen.ready and waited >= LOCK_HDMI_S:
        return f"the shooting screen, no notice seen, and {LOCK_HDMI_S:g} s"
    return ""


def lock_log(eyes, why: str, waited: float) -> None:
    """One line per wait after a download in the run's events.jsonl ("lock_wait": what ended it, the seconds since
    the download's reply), through the eyes' run where they have one."""
    log = getattr(getattr(eyes, "run", None), "log", None)
    if log:
        with contextlib.suppress(Exception):
            log("lock_wait", ended=why, seconds=round(waited, 3))


def wait_lock(since: float, eyes=None, mode=None, clock=time, longest: float = LOCK_S, poll: float = 0.05,
              floor: float = 0.0) -> str:
    """Wait out the menu's lock after a download whose reply came at `since` (clock.monotonic(); clock: the caller's
    time module): lock_over's rule, never ending before `floor` s (LOCK_S before a key that is not MENU). Where it can
    end early (lock_measured), frames are grabbed unsaved every `poll` s and each one's kind seen (LockSeen; a frame
    that cannot be grabbed or read is none); else it sleeps what is left of `longest`. Logs the wait (lock_log) and
    returns what ended it."""
    if not lock_measured(eyes, mode):
        longest = max(longest, floor)
        left = longest - (clock.monotonic() - since)
        if left > 0:
            clock.sleep(left)
        why = f"{longest:g} s"
        lock_log(eyes, why, clock.monotonic() - since)
        return why
    seen = LockSeen()
    while True:
        try:
            kind = screen.read(eyes.grab(save=False)).kind
        except Exception:       # noqa: BLE001 (a frame that cannot be read is neither)
            kind = None
        seen.see(kind)
        waited = clock.monotonic() - since
        why = lock_over(waited, seen, eyes, mode, longest, floor)
        if why:
            lock_log(eyes, why, waited)
            return why
        clock.sleep(poll)


def _say(msg: str):
    print(msg, flush=True)


def _osd_info(link) -> tuple[str | None, int | None]:
    """Read the camera's own OSD picture once through `link.osd`: (screen kind, max RGB value), or (None, None)."""
    osd_fn = getattr(link, "osd", None)
    if not callable(osd_fn):
        return None, None
    import tempfile
    path = Path(tempfile.gettempdir()) / f"camkit_osd_{os.getpid()}.png"
    try:
        osd_f = load(osd_fn(path))
        img = getattr(osd_f, "image", None)
        hi = int(img.max()) if callable(getattr(img, "max", None)) and getattr(img, "size", 0) else None
        return screen.read(osd_f).kind, hi
    except Exception:
        return None, None
    finally:
        with contextlib.suppress(OSError):
            path.unlink()


def osd_shooting(link, f) -> bool:
    """HDMI black (Auto Framing On blanked it in Movie mode and the run gave up before its restore,
    ): the SDK's own picture of the screen says whether the camera is on the shooting
    screen. Only for a black frame: anything drawn over HDMI is read from HDMI."""
    img = getattr(f, "image", None)
    mean = getattr(img, "mean", None)
    if not callable(mean) or float(mean()) > 6:
        return False
    return _osd_info(link)[0] == "shooting"


PLAYBACK = "playback"       # the kind of the camera's playback view (playback_kind)
# what the owner is told where the camera says it is in Playback when a run would download or upload its settings
# (runner.restorable_now, held_in_playback): no download or upload is asked then, whatever the screen reads as
LEAVE_BY_HAND = "leave the camera's playback view by hand (its Playback button, or a half-press of the shutter)"
PLAYBACK_HELD = f"the camera says it is in Playback, where it refuses a settings download: {LEAVE_BY_HAND}"


def in_playback_now(link) -> bool:
    """Whether the camera says it is in Playback now: link.in_playback() True, asked afresh; False where it says another
    mode or cannot say (None), and for no link or one that cannot ask."""
    asked = getattr(link, "in_playback", None) if link is not None else None
    return callable(asked) and asked() is True


def playback_kind(link, kind):
    """The kind a screen read as `kind` is for whatever waits for or acts on the shooting screen: PLAYBACK where the
    reader read the shooting screen and the camera says it is in Playback (in_playback_now, asked afresh on every
    call), since the camera's playback view (one picture with its file name, date and exposure along the bottom)
    reads as the shooting screen, and there a download is refused and a key changes the picture shown or acts on it
    (docs/decisions/0021); else `kind` as read, also where the camera's word is not had (no link, a link that cannot
    ask, a body that lists no operating mode, a read that fails: in_playback None)."""
    return PLAYBACK if kind == "shooting" and in_playback_now(link) else kind


def held_in_playback(link, start: Path, say=_say) -> None:
    """Where the camera says it is in Playback (in_playback_now) when the session's end would download or upload its
    settings (ended, put_back): nothing is asked of it; RESTORE_BY_HAND is written for `start` (camkit.runs: no link
    opens until kit/tools/upload_check.py has put it back), the owner is told to leave the playback view by hand and
    then to put the start file back, and the run exits EXIT_RESTORE_BY_HAND (kit/exit_status.py), as over a screen no
    restore may go over (runner.hold_for_owner). Returns where the camera does not say Playback."""
    if not in_playback_now(link):
        return
    from exit_status import EXIT_RESTORE_BY_HAND

    from .runs import mark_restore_by_hand
    run = link.run
    try:
        marker = mark_restore_by_hand(run.root, run.dir.name, start, PLAYBACK_HELD)
    except OSError as e:
        marker = f"RESTORE_BY_HAND (not written: {e}; start no run before the upload below)"
    run.log("restore_held_playback", marker=str(marker))
    try:
        shown = Path(start).relative_to(run.root).as_posix()
    except ValueError:
        shown = str(start)
    say(f"{PLAYBACK_HELD}: no settings download or upload was asked. Once the camera shows its shooting screen, put the "
        f"start file back with\n  {kit_command('kit/tools/upload_check.py', shown, unbuffered=True)}\n({marker} names it; "
        "docs/decisions/0015)")
    raise SystemExit(EXIT_RESTORE_BY_HAND)


def kind_seen(link, f, s=None) -> str:
    """The kind of the screen on frame `f` (its reading `s`, read here when None) for whatever waits for or acts on the
    shooting screen: the reader's, a black frame the camera's own picture reads as the shooting screen taken for one
    (osd_shooting), an empty-card Playback placeholder, or a clean Playback photo whose SDK OSD reads as the shooting
    screen or is completely blank (zero pixels) or a headerless Playback layout misread as `"table"` while the camera
    says it is in Playback (PLAYBACK), and the shooting screen told from the playback view (playback_kind)."""
    s_obj = s if s is not None else screen.read(f)
    kind = s_obj.kind
    if kind != "shooting" and link is not None and osd_shooting(link, f):
        kind = "shooting"
    if kind == "table" and link is not None:
        feats = getattr(s_obj, "features", None) or {}
        if feats.get("title_line", 0) < 0.5 and feats.get("footer_line", 0) < 0.5 and in_playback_now(link):
            return PLAYBACK
    if kind == "unknown" and link is not None:
        img = getattr(f, "image", None)
        if screen.is_playback_placeholder(img) and in_playback_now(link):
            return PLAYBACK
        if getattr(f, "source", None) == "osd":
            if (callable(getattr(img, "max", None)) and getattr(img, "size", 0)
                    and int(img.max()) == 0 and in_playback_now(link)):
                return PLAYBACK
        elif callable(getattr(link, "osd", None)) and in_playback_now(link):
            osd_kind, osd_max = _osd_info(link)
            if osd_kind == "shooting" or (osd_kind == "unknown" and osd_max == 0):
                return PLAYBACK
    return playback_kind(link, kind)


def wait_for(eyes, kinds, why, grace=2.0, link=None, limit=WAIT_LIMIT, stop=None):
    """Wait for a screen of one of `kinds`, and return the kind found. With `link`, a black HDMI frame is read on the
    SDK's OSD instead, and a screen read as the shooting screen while the camera says it is in Playback is the playback
    view, PLAYBACK, never the shooting screen (kind_seen): a caller that names PLAYBACK among `kinds` gets it back and
    leaves the view itself (proving.nav.leave_playback: first_open's check, runner.wait_shooting); for any other the
    wait goes on as on any screen not asked for.

    Never longer than `limit` s (WAIT_LIMIT when None): then RuntimeError, since a run nobody watches must not hold
    the camera (a crawl waited 2.5 h on a black feed with Auto Framing On). `stop` (by default the link's
    run's STOP check) ends the wait with StopRequested when a stop is asked for while it waits; a stop already asked
    for when the wait began does not, since a stopping run waits here on its way to its restore."""
    limit = WAIT_LIMIT if limit is None else limit
    if stop is None:
        run = getattr(link, "run", None)
        stop = run.stop_requested if run is not None else (lambda: False)
    stopped_before = stop()
    said = False
    start = time.monotonic()
    end_grace = start + grace                     # a MENU just pressed may still be closing the menu
    while True:
        f = eyes.grab(save=False)
        s = screen.read(f)
        kind = kind_seen(link, f, s) if "shooting" in kinds else s.kind
        if kind in kinds:
            return kind
        if time.monotonic() < end_grace:
            time.sleep(0.2)
            continue
        if not stopped_before and stop():
            raise StopRequested(f"a stop was asked for while waiting ({why}) on a {kind!r} screen: the wait ends here")
        if time.monotonic() - start > limit:
            raise RuntimeError(f"gave up waiting ({why}) after {limit} s on a {kind!r} screen")
        if not said:
            todo = ("leave Playback by hand with the camera's Playback button" if kind == PLAYBACK
                    else "close the menu by hand")
            _say(f"waiting ({why}): please {todo} (at most {limit:.0f} s)")
            said = True
        time.sleep(0.5)


@dataclass
class Ending:
    """How a session ended: the download at its end (None: the camera kept refusing it, so nothing was restored), the
    records that differ from the start file, and whether the start file was uploaded (check_restore next)."""
    after: Path | None
    changes: list = field(default_factory=list)
    uploaded: bool = False
    held_marker: bool = False


def ended(link, start: Path, tag: str = "after", tries: int = 4, pause: float = 10.0, show: int = 20,
          say=_say, expected=frozenset(), keys: bool = False) -> Ending:
    """The session's last download, on the shooting screen (a card going in or out made the camera refuse one once,
    `tries` times, `pause` s apart), and the records that differ from `start`. put_back next.
    expected: keys ("set1:0x023c") of records no settings file sets which the run is known to write (registering a
    memory slot marks the slot filled, its family and its exposure mode, and an upload leaves them: runs/<model>_fw<fw>/
    kit2_small_1109, 00159_restored.DAT and 00289_restored.DAT). They are said by key and left out of the
    changes, so they alone never make an upload, which could not put them back. keys (with show=0): the records that
    differ said by their keys alone, never a value (said_keys: a --network or --owner run, whose records can hold an
    address, an identity or a credential). Before each try the camera's word is asked: where it says it is in Playback,
    no download is asked (held_in_playback: RESTORE_BY_HAND, the owner told, exit EXIT_RESTORE_BY_HAND)."""
    after = None
    for attempt in range(tries):
        held_in_playback(link, start, say)
        try:
            after = link.download(tag)
            break
        except Disconnected:
            break
        except LinkError as e:
            if (callable(getattr(link, "gone", None)) and link.gone()) or attempt == tries - 1:
                break
            say(f"settings download refused ({e}); trying again")
            time.sleep(pause)
    if after is None:
        say("the camera kept refusing the settings download: the start file is not restored; put it back with "
            f"kit/tools/upload_check.py {start}")
        return Ending(None)
    changes, known = _apart(compared(start, after, say), expected, after)
    say(f"{len(changes)} records differ from the start file {start.name}{_besides(known)}")
    for c in changes[:show]:
        say(f"   {c.key}: {c.before!r} -> {c.after!r}")
    if keys and not show:
        said_keys(changes, say)
    return Ending(after, changes)


KEYS_SAID = 40          # the most record keys said_keys lists on its line


def said_keys(changes: list, say=_say) -> None:
    """The records that differ said by their keys alone, on one line ("   records: global:0x0123, set1:0x0456"), never a
    value; nothing when none differ."""
    if changes:
        more = f" (and {len(changes) - KEYS_SAID} more)" if len(changes) > KEYS_SAID else ""
        say(f"   records: {', '.join(c.key for c in changes[:KEYS_SAID])}{more}")


def _apart(changes: list, expected, after=None) -> tuple:
    """(the changes, the ones `expected` names): records no settings file sets, which the run is known to write.
    `expected` may be a function of the download `after` giving those keys (camkit.not_by_file.filled_left_of: a memory
    slot's records only where that download shows the slot filled); with no download it names none."""
    if callable(expected):
        expected = expected(after) if after is not None else frozenset()
    expected = frozenset(expected or ())
    return [c for c in changes if c.key not in expected], [c for c in changes if c.key in expected]


def _besides(known: list) -> str:
    """The expected changes said by key, never by value: " (besides 2 no settings file sets: set1:0x023c, ...)"."""
    return (f" (besides {len(known)} no settings file sets, which the run writes: {', '.join(c.key for c in known)})"
            if known else "")


def compared(start: Path, after: Path, say=_say) -> list:
    """The records that differ between two settings files (camset.diff), with one warning line said first when either
    frames a record id twice in a section (camset.duplicates_note): the comparison then sees the last copy only."""
    a, b = camset.read(start), camset.read(after)
    note = camset.duplicates_note({Path(start).name: a, Path(after).name: b})
    if note:
        say(note)
    return camset.diff(a, b)


def put_back(link, ending: Ending, start: Path, say=_say) -> Ending:
    """`start` uploaded when anything differs from it: the run's changes never stay on the camera (decision 15). The
    camera restarts after an upload and the link drops: check_restore next, with the link closed. Never while the
    camera says it is in Playback (held_in_playback)."""
    if ending.after is not None and ending.changes:
        held_in_playback(link, start, say)
        say(f"restoring the start file {start.name}")
        say(str(link.upload(start)))
        ending.uploaded = True
    return ending


def finish(link, start: Path, tag: str = "after", say=_say, **kw) -> Ending:
    """The session's end: ended, then put_back."""
    return put_back(link, ended(link, start, tag, say=say, **kw), start, say=say)


# The camera after an upload, measured on the a1 II (runs/ILCE-1M2_fw4.00/kit2_speed_restart, 3 trials):
# the upload answers in 0.2 s, HDMI shows the notice at about 1 s and the shooting screen again 15.1 to 17.8 s after the
# upload's reply; a link tried while the camera restarts fails cleanly before any login (camlink: "fingerprint:
# Connect_SSH_GetFingerprintFailed") and does no harm, and the try that opened took 9.3 to 14.1 s by itself (the
# camera's network comes up some seconds after its screen): a link open at 29.9 to 37.9 s, against the 51 to 52 s of a
# fixed 40 s wait. RESTART_FIRST: the latest the first try waits; RESTART_RETRY: between tries that did not connect.
RESTART_FIRST = 20.0
RESTART_RETRY = 3.0
RESTORE_SETTLE_RETRY = 8.0
# The latest a restore check starts a try, from its call: the one ceiling every check goes by (verify_restore, which
# prover_session's, prove_run's, crawl_run's, drive.py's, mode_switch.py's, filter_run's per item and upload_check.py's,
# a chain's end file, all go through), so no caller gives up earlier than another. The a1 II's 368 restores
# to 20 opened a link 26 to 50 s after the upload (median 35 s); two were far later, the camera taking a
# link about 154 s after one upload and between 134 and 193 s after the other, and the old deadline (a 40 s wait plus
# six tries 15 s apart: 130 s) gave both up while the camera was only late. Tries fail cleanly while it restarts (above),
# so the ceiling keeps room over the slowest seen: 300 s. A camera that truly does not come back is said so then.
RESTORE_CEILING = 300.0
# A notice can already be on show when the check begins, which is not the restart's: the end download's saving
# notice (the check began 1.49 to 1.87 s after that download's reply in the a1 II's 65 watched restore waits of
#  and 19, and the saving notice was seen gone 1.79 to 2.06 s after a download's reply: LOCK_HDMI_S's
# measurements), or a notice with OK alone that the restore went over (runner.restorable_after_close). Where such a
# notice gives way to the shooting screen before the restart's own notice, that shooting screen is no restart's end.
# So a notice counts once a readable frame that is no notice has been seen since the call (the restart's notice is
# then a fresh one); the notice on show from the call counts only for a shooting screen then read on RESTART_HELD
# looks in a row, since in those 65 waits the restart's notice followed the saving notice with no shooting screen read
# between (none ended before 11.5 s into the check): a notice on show from the call to the restart's end is the usual
# case, not a stale one, and the row costs it one look (0.25 s).
RESTART_HELD = 2


def restarted(eyes, clock=time, longest: float = RESTART_FIRST, poll: float = 0.25) -> str:
    """Wait for the camera to come back after an upload: with HDMI eyes until a frame reads as the shooting screen
    after the restart's notice, or `longest` s, whichever comes first; with OSD eyes (they need the link the upload
    closed) or none, `longest` s. The restart's notice: one read after a readable frame that is no notice since the
    call, the shooting screen after it ending the wait at once; or the notice already on show at the call, the
    shooting screen after it ending the wait only once read on RESTART_HELD looks in a row (the comment above
    RESTART_HELD). A frame that cannot be grabbed or read counts as neither, and breaks a row. What it waited for: "the
    shooting screen after the notice" or f"{longest:g} s"."""
    start = clock.monotonic()
    if getattr(eyes, "name", "") == "hdmi":
        other = notice = fresh = False      # other: a readable frame that is no notice, since the call
        shooting = 0                        # looks in a row read as the shooting screen
        while clock.monotonic() - start < longest:
            try:
                kind = screen.read(eyes.grab(save=False)).kind
            except Exception:       # noqa: BLE001 (a feed that drops while the camera restarts: no frame)
                kind = None
            if kind == "notice":
                notice, fresh = True, fresh or other
            elif kind is not None:
                other = True
            shooting = shooting + 1 if kind == "shooting" else 0
            if kind == "shooting" and (fresh or (notice and shooting >= RESTART_HELD)):
                return "the shooting screen after the notice"
            clock.sleep(min(poll, max(longest - (clock.monotonic() - start), 0.0)))
        return f"{longest:g} s"
    left = longest - (clock.monotonic() - start)
    if left > 0:
        clock.sleep(left)
    return f"{longest:g} s"


def _connect_failed(e: BaseException) -> bool:
    """A try that did not connect: the link never opened (camkit.link.LinkError opened False: camlink's "camera link
    did not connect", the fingerprint not fetched while the camera restarts), nothing sent to the camera."""
    return isinstance(e, LinkError) and not getattr(e, "opened", True)


def verify_restore(run, start: Path, settle: float = 40.0, pause: float = 15.0, link_class=Link,
                   ready: float = 3.0, say=_say, show: int = 20, expected=frozenset(), keys: bool = False, eyes=None,
                   clock=time) -> int | None:
    """After an upload the camera restarts: wait for it (restarted: with HDMI `eyes` the shooting screen back after
    the notice, else RESTART_FIRST s, never longer than `settle`), reconnect, give it `ready` s more, download and count
    the records that differ from `start`, saying the first `show` of them (0: the count only, for a run whose start file
    holds a value it never prints; with keys, their keys too: said_keys); None when no connection came. A try that did
    not connect (_connect_failed) is tried again RESTART_RETRY s later, any other failure `pause` s later, as before;
    no try starts past RESTORE_CEILING s from the call, the one ceiling every caller's check goes by. The records
    `expected` names (ended) are said by key and not counted. Each wait is in the run's events.jsonl ("restore_wait":
    what it waited for and the seconds; "restore_reconnected" or "restore_unreached" with the tries and the seconds from
    the call). A person at the terminal is told once, before the first try, what the wait is for and how long it can
    last, and a first Ctrl-C meanwhile says the check goes on (camkit.link.WAITING_ON): each failed try's line alone
    could read as a hang, and a second Ctrl-C there leaves the restore unchecked."""
    minutes = f"{RESTORE_CEILING / 60:g} minutes"
    say(f"the camera restarts after the upload: checking that the file took, trying for up to {minutes}")
    before, links.WAITING_ON = links.WAITING_ON, (
        f"the check that the uploaded file took goes on while the camera restarts (up to {minutes}), and the run stops "
        "after it. Press Ctrl-C again only to stop at once, which leaves that check undone: whether the camera holds "
        "the file is then not known.")
    try:
        return _check_restore_tries(run, start, settle, pause, link_class, ready, say, show, expected, keys, eyes, clock)
    finally:
        links.WAITING_ON = before


def _check_restore_tries(run, start, settle, pause, link_class, ready, say, show, expected, keys, eyes, clock):
    """verify_restore's wait and tries, its docstring's."""
    log = getattr(run, "log", None) or (lambda kind, **f: None)
    t0 = clock.monotonic()
    deadline = t0 + RESTORE_CEILING
    waited = restarted(eyes, clock, min(RESTART_FIRST, settle))
    log("restore_wait", waited_for=waited, seconds=round(clock.monotonic() - t0, 3))
    attempt = 0
    while True:
        attempt += 1
        try:
            with link_class(run) as link:
                log("restore_reconnected", tries=attempt, seconds=round(clock.monotonic() - t0, 3))
                clock.sleep(ready)
                restored = link.download("restored")
                ch, known = _apart(compared(start, restored, say), expected, restored)
                if ch and ready > 0:
                    log("restore_settle_retry", count=len(ch), seconds=RESTORE_SETTLE_RETRY)
                    clock.sleep(RESTORE_SETTLE_RETRY)
                    restored = link.download("restored")
                    ch, known = _apart(compared(start, restored, say), expected, restored)
                say(f"after the restore: {len(ch)} records differ from the start file{_besides(known)}")
                for c in ch[:show]:
                    say(f"   {c.key}: {c.before!r} -> {c.after!r}")
                if keys and not show:
                    said_keys(ch, say)
                return len(ch)
        except Exception as e:
            say(f"reconnect {attempt} failed: {str(e)[:80]}")
            gap = RESTART_RETRY if _connect_failed(e) else pause
            if clock.monotonic() + gap > deadline:
                log("restore_unreached", tries=attempt, seconds=round(clock.monotonic() - t0, 3))
                return None
            log("restore_wait", waited_for="the next try" + ("" if gap == RESTART_RETRY else " after a failure"),
                seconds=gap)
            clock.sleep(gap)


def check_restore(run, ending: Ending | None, start: Path, **kw) -> int | None:
    """The records that differ from `start` once the session has ended: 0 when nothing had changed, the count after
    the restore when the start file was uploaded, None when it is not known (no download at the end, or no
    reconnection): a caller treats anything but 0 as a restore that did not check out."""
    if ending is None or ending.after is None:
        return None
    return verify_restore(run, start, **kw) if ending.uploaded else 0


def poll_thermal(link, *, last_check: float = 0.0, interval: float = 300.0,
                 clock=time.monotonic, say=print) -> tuple[float, str | None]:
    """Poll `link.power_thermal_status()` when `interval` seconds have elapsed since `last_check`.
    Returns `(new_last_check, overheating_state)` where `overheating_state` is `'Overheating'`, `'PreOverheating'`,
    `'NotOverheating'`, or `None` when skipped/unavailable."""
    now = clock()
    if not hasattr(link, "power_thermal_status"):
        return (last_check, None)
    if last_check > 0 and (now - last_check) < interval:
        return (last_check, None)
    try:
        status = link.power_thermal_status()
    except Disconnected:
        raise
    except (LinkError, OSError, AttributeError, ValueError):
        return (now, None)
    heat = (status or {}).get("overheating")
    if heat == "PreOverheating":
        say("thermal check: camera reports PreOverheating; monitoring temperature")
    elif heat == "Overheating":
        say("thermal check: camera reports Overheating; stopping cleanly between items so the start file can be restored")
    return (now, heat)
