"""Upload a settings file, wait for the camera's restart, download and list what did not take.
Or, with --diff REF.DAT, download TAG from the camera and print the record diff against REF.DAT.

    .venv/bin/python -u kit/tools/upload_check.py kit2_pass2/start_2026-10-29b.DAT # in the camera's runs/<model>_fw<fw>/
    .venv/bin/python kit/tools/upload_check.py --diff REFERENCE.DAT TAG [--run kit2_dial]
    CAMSET_USB=1 .venv/bin/python -u kit/tools/upload_check.py FILE      # over USB
    .venv/bin/python kit/tools/upload_check.py --adopt          # take in downloads made before the manifest

Only a file the camera wrote is uploaded: its bytes must be a download's in this camera's
runs/<model>_fw<fw>/downloads.jsonl (camkit.provenance, docs/decisions/0006), checked before any connection. A file
named by a path that is not there is looked for in the camera's runs (kit2_pass2/dat/00001_start.DAT); one in another
camera's folder is refused. --adopt adds the downloads the
runs' events.jsonl logged before the manifest existed (each one unchanged since its download).

While the camera's runs/<model>_fw<fw>/RESTORE_BY_HAND.json is there (a run's last press may have dropped the link:
kit/drive.py --owner, exit status 5) no link opens, this tool's included, but to upload the start file it names; once
that restore checks out (0 records differ, the records no settings file sets back left out and said) the file is
removed and runs may start again (camkit.runs). When records still differ it lists them and the file stays; the
owner, having looked at them on the camera, may accept them by naming them back, --accept 0x1126,0x18cb (or
set1:0x023c for one section's), which removes the file only when those are exactly the records that differ now. That is
the owner's step, never an agent's: the ids are the ones the run before printed, so the flag cannot be passed blind.

Before an upload the camera is downloaded and compared with the file, as the restore check compares (held_already):
where no record differs, the camera already holds it, and nothing is uploaded (exit 0, "differences: 0"); a chain's
upload steps and its end file go through here, so a chain of small runs no longer restarts the camera onto the file it
holds. --always uploads all the same; with a restore by hand pending nothing is compared, as before.

Needs no HDMI. An upload ends the session (the camera restarts); camkit.session.verify_restore
reconnects and counts the records that differ. Some never take from a file (0x18cb's fourth slot,
0x1126, the memory slots' registration records, Remote Shooting while it is the session in use):
they are listed by name so a person can tell them from a failed restore.

An upload exits 0 once its restore checks out (no record differs but those no settings file sets back, KNOWN_LEFT and
the registration records of each memory slot the camera's download shows filled; with a restore by hand pending, once
RESTORE_BY_HAND.json is removed), and 4 (EXIT_UNRESTORED,
kit/exit_status.py) when it does not: other records still differ, or the camera did not answer after its restart. A
chain's upload step stops there (kit/tools/chain.py).
"""
import argparse
import contextlib
import functools
import glob
import json
import os
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from camkit import ROOT, camset, definitions, paths, provenance  # noqa: E402
from camkit.link import Link, LinkError  # noqa: E402
from camkit.not_by_file import filled_left_of  # noqa: E402
from camkit.runs import RESTORE_BY_HAND, Run, clear_restore_by_hand, restore_pending_any  # noqa: E402
from camkit.session import compared, verify_restore  # noqa: E402
from exit_status import EXIT_UNRESTORED  # noqa: E402

IN_USE = ("live", "stills", "movie")       # picture_profile_in_use's records: the profile in use, stills', movie's


def the_camera() -> str | None:
    """The key of the camera the kit works on (camkit.paths), or None when nothing names it."""
    try:
        got = paths.camera()
    except paths.NoCamera:
        return None
    return got[0] if got else None


def in_use_records(camera: str | None = None) -> dict | None:
    """{"model", "ids"} from the camera's data/<model>_fw<fw>/camera_<model>_fw<fw>.json (by default the camera the
    kit works on): its model, and picture_profile_in_use's live, stills and movie record ids, each holding the
    profile in use (1-11: PP1-PP11). None when the camera, its camera file or the field is missing."""
    camera = camera or the_camera()
    f = definitions.camera_file(camera) if camera else None
    if f is None or not f.exists():
        return None
    facts = json.loads(f.read_text(encoding="utf-8"))
    pp = facts.get("picture_profile_in_use")
    if not pp:
        return None
    return {"model": facts["model"], "ids": tuple(int(pp[k], 16) for k in IN_USE)}


def _family_prefixes(defn: dict) -> tuple[str, ...]:
    """Group prefixes for mutable profile families (`camera.families` entries marked `copy_reset`)."""
    prefixes = [
        f["prefix"]
        for f in (defn.get("camera") or {}).get("families") or []
        if isinstance(f, dict) and f.get("copy_reset") and isinstance(f.get("prefix"), str) and f["prefix"]
    ]
    return tuple(prefixes)


def _family_selector_range(defn: dict) -> tuple[int, int] | None:
    """Valid 1-based selector value range derived from the definition's mutable family groups."""
    prefixes = _family_prefixes(defn)
    if not prefixes:
        return None
    nums: list[int] = []
    for e in defn.get("settings") or []:
        grp = e.get("group") or ""
        for pfx in prefixes:
            if grp.startswith(pfx):
                tail = grp[len(pfx):].strip().split()[0] if grp[len(pfx):].strip() else ""
                if tail.isdigit():
                    nums.append(int(tail))
    return (min(nums), max(nums)) if nums else None


def pp_param_ids(camera: str | None = None) -> set:
    """Every Picture Profile parameter record in the camera's definition (by default the camera the kit works on),
    derived from `camera.families` entries marked `copy_reset`. Empty without a definition."""
    camera = camera or the_camera()
    if not camera or not definitions.path(camera).exists():
        return set()
    defn = definitions.load(camera)
    prefixes = _family_prefixes(defn)
    if not prefixes:
        return set()
    out = set()
    for e in defn["settings"]:
        if e["group"].startswith(prefixes):
            out.add(int(e["key"].split("0x")[1][:4], 16))
    return out


def setting_names() -> dict:
    """{key: name} of the settings of the camera the kit works on (its definition), or {} while it has none."""
    p = definitions.active()
    return {s["key"]: s["name"] for s in definitions.load(p)["settings"]} if p.exists() else {}


def in_use_changes(new: camset.Camset, ref: camset.Camset, camera: str | None = None) -> list | None:
    """(record, profile) pairs where `new` changes a parameter of a profile in use in either mode, by the camera's
    picture_profile_in_use (in_use_records; by default the camera the kit works on); None when its camera file names
    none, so the check cannot be made. Files of another model than the camera's are not checked ([]).
    a test file that rewrote PP11's copies while Movie had PP11 in use boot-looped the
    camera in Movie mode until the owner ran Initialize."""
    camera = camera or the_camera()
    rec = in_use_records(camera)
    if rec is None:
        return None
    if new.model != rec["model"] or ref.model != rec["model"]:
        return []                              # the in-use records and the profile groups are the camera's own
    defn = definitions.load(camera) if camera and definitions.path(camera).exists() else None
    bounds = _family_selector_range(defn) if defn else None
    if not bounds:
        return []
    lo, hi = bounds
    used = {v - lo for cs in (new, ref) for rid in rec["ids"]
            if (r := cs.get(0, rid)) and isinstance(v := r.value(), int) and lo <= v <= hi}
    return [(rid, i) for rid in sorted(pp_param_ids(camera)) for i in sorted(used)
            if new.get(0, rid) and ref.get(0, rid) and new.get(0, rid).values()[i] != ref.get(0, rid).values()[i]]


def read_noted(*files) -> list:
    """The settings files read (camset.read), with one warning line printed first when any frames a record id twice in
    a section (camset.duplicates_note): what this tool compares then sees the last copy only."""
    read = [camset.read(f) for f in files]
    note = camset.duplicates_note({Path(f).name: cs for f, cs in zip(files, read, strict=True)})
    if note:
        print(note, flush=True)
    return read


# The records a settings file never sets back, by model (the module docstring's list): Recall Custom's registration
# working copy (0x18cb, its fourth slot: kit/proving/tables.py) and 0x1126, which only Camera Settings Reset and
# Initialize change (data/<model>_fw<fw>/hand_tables_<model>_fw<fw>.json); and the memory slots' registration records
# (camkit.not_by_file: NOT_BY_FILE, and 0x0170 in the S&Q and Time-lapse sets), only for the slots the camera's own
# download shows filled (filled_left_of: a slot that reads empty tolerates nothing; any of the twelve sections since
# Memory 1-3 by key alone before). A restore by hand after an Initialize leaves them as it wrote them
KNOWN_LEFT: dict[str, tuple[str, ...]] = {}


def _definition_known_left(model: str, firmware: str | None = None) -> set[str]:
    """Read optional 'not_restored_by_file' / 'known_left' keys from camera data or definition files matching
    `(model, firmware)` first, falling back to `model` alone."""
    exact_candidates: list[Path] = []
    model_candidates: list[Path] = []
    cam = the_camera()
    if cam and firmware and cam == f"{model}_fw{firmware}":
        exact_candidates.extend([definitions.camera_file(cam), definitions.path(cam)])
    elif cam and cam.startswith(f"{model}_"):
        model_candidates.extend([definitions.camera_file(cam), definitions.path(cam)])
    data_dir = ROOT / "data"
    if data_dir.is_dir():
        if firmware:
            exact_candidates.extend(sorted(data_dir.glob(f"{model}_fw{firmware}/camera_{model}_fw{firmware}.json")))
        model_candidates.extend(sorted(data_dir.glob(f"{model}_fw*/camera_{model}_fw*.json")))
    with contextlib.suppress(Exception):
        active = definitions.active(required=False)
        if active is not None:
            model_candidates.append(active)

    def _collect(candidates: list[Path], require_fw: bool) -> set[str]:
        found: set[str] = set()
        seen: set[Path] = set()
        for p in candidates:
            if p is None or p in seen or not p.is_file():
                continue
            seen.add(p)
            try:
                doc = json.loads(p.read_text(encoding="utf-8"))
            except (OSError, ValueError):
                continue
            doc_model = doc.get("model") or (doc.get("camera") or {}).get("model")
            if doc_model != model:
                continue
            if require_fw:
                doc_fws = {str(x.get("firmware")) for x in doc.get("layouts") or [] if isinstance(x, dict) and x.get("firmware")}
                if doc.get("firmware"):
                    doc_fws.add(str(doc["firmware"]))
                if firmware not in doc_fws:
                    continue
            for item in (doc.get("not_by_file") or {}).get("known_left") or ():
                if isinstance(item, str) and item.strip():
                    found.add(item.strip())
            for field in ("not_restored_by_file", "known_left"):
                for item in doc.get(field) or ():
                    if isinstance(item, str) and item.strip():
                        found.add(item.strip())
                    elif isinstance(item, dict) and isinstance(item.get("key"), str):
                        found.add(item["key"].strip())
        return found

    if firmware:
        exact = _collect(exact_candidates, require_fw=True)
        if exact:
            return exact
    return _collect(exact_candidates + model_candidates, require_fw=False)


def known_left(f: Path, camera: Path | None = None) -> frozenset:
    """The keys of the records a settings file never sets back, for the model of the file `f`: KNOWN_LEFT, definition
    metadata, and the registration records of each memory slot the camera's download `camera` shows filled."""
    try:
        cs = camset.read(f)
        model, firmware = cs.model, getattr(cs, "firmware", None)
    except Exception:
        return frozenset()
    base = set(KNOWN_LEFT.get(model, ())) | _definition_known_left(model, firmware)
    return frozenset(base) | (filled_left_of(camera) if camera is not None else frozenset())


def pending_file(pending: dict, f: Path, root: Path) -> bool:
    """Whether `f` is the start file a RESTORE_BY_HAND (`pending`, camkit.runs.restore_pending) names: the same file,
    or the same bytes (its path in the camera's runs as the record writes it, or as given)."""
    named = pending.get("start")
    if not isinstance(named, str) or not named.strip():
        return False
    want = Path(named) if Path(named).is_absolute() else Path(root) / named
    try:
        return want.resolve() == Path(f).resolve() or (
            want.is_file() and Path(f).is_file() and provenance.sha256(want) == provenance.sha256(Path(f)))
    except OSError:
        return False


def held_already(link, f: Path) -> Path | None:
    """The camera's own download (a download like any other, in the run's dat/ and the manifest), compared with `f` by
    the restore check's comparison (camkit.session.compared): the download where no record differs, so the camera
    already holds the file and an upload would only restart it (about 45 s with its check, which a chain of
    small runs paid before and after each); else None, said with the count. None too where the camera refuses the
    download, or where the two cannot be compared (a records checksum that does not hold, a layout the reader does not
    know, a file that cannot be read): said in one line, and the upload goes as before."""
    try:
        got = link.download("held")
    except LinkError as e:
        print(f"the camera refused the download that compares it with {f.name} ({e}): uploading it as before",
              flush=True)
        return None
    try:
        changes = compared(f, got, say=lambda m: print(m, flush=True))
    except (ValueError, OSError) as e:
        print(f"the camera's download {got.name} could not be compared with {f.name} ({type(e).__name__}: {e}): "
              "uploading it as before", flush=True)
        return None
    reg_only = filled_left_of(got)
    changes = [c for c in changes if c.key not in reg_only]
    if changes:
        print(f"{len(changes)} records on the camera differ from {f.name}: uploading it", flush=True)
        return None
    return got


def match_video_system(run, want_sys: str, *, pending_restore: bool = False, scan=None) -> str:
    """Switch the camera's video system to `want_sys` via mode_switch without leaving kit/provers on sys.path."""
    provers = str(Path(__file__).resolve().parents[1] / "provers")
    added = provers not in sys.path
    if added:
        sys.path.insert(1, provers)
    try:
        import mode_switch
    finally:
        if added and provers in sys.path:
            sys.path.remove(provers)
    use_scan = mode_switch.scan_arg(scan) if scan else mode_switch.LATEST_SCAN
    return mode_switch.switch_video_system(run, want_sys, scan=use_scan, pending_restore=pending_restore)


def main() -> int | None:
    """Returns the exit status of an upload (the module docstring's last paragraph); None (0) for --diff and --adopt."""
    ap = argparse.ArgumentParser()
    ap.add_argument("file", nargs="?", help="settings file to upload, or download tag when used with --diff")
    ap.add_argument("--diff", metavar="REF.DAT", default=None, type=paths.run_arg,
                    help="download FILE as a tag and print record diff against REF.DAT")
    ap.add_argument("--run", default="kit2_pass2",
                    help="run folder for the evidence (downloads), in the camera's runs/<model>_fw<fw>/")
    ap.add_argument("--ref", default=None, type=paths.run_arg,
                    help="with --check-in-use: the download to compare with (default: the newest)")
    ap.add_argument("--check-in-use", action="store_true", help="say whether the file changes the Picture Profile in use")
    ap.add_argument("--adopt", action="store_true",
                    help="record the downloads the runs' events.jsonl logged before the manifest existed, and stop")
    ap.add_argument("--accept", metavar="IDS", default=None,
                    help="the owner's step, with a restore by hand pending: the records that still differ from the "
                         "start file after the upload, named back as the run before listed them, comma-separated "
                         "(0x1126,0x18cb; set1:0x023c names one section's): RESTORE_BY_HAND.json is removed only when "
                         "they are exactly the records that differ now")
    ap.add_argument("--always", action="store_true",
                    help="upload the file even where the camera's download shows it already holds it (the camera then "
                         "restarts, and the restore is checked)")
    ap.add_argument("--match-video-system", action="store_true",
                    help="if the camera's video system (NTSC/PAL) differs from the file's header, switch it via "
                         "NTSC/PAL Selector before uploading")
    ap.add_argument("--scan", default=None,
                    help="with --match-video-system: the page scan for NTSC/PAL Selector navigation (a run in "
                         "runs/<model>_fw<fw>/, or a path; default: the camera's latest scan)")
    a = ap.parse_args()
    if a.adopt:
        added = provenance.adopt(Run(a.run).root)
        for e in added:
            print(f"adopted {e['path']} ({e['adopted_from']})")
        print(f"{len(added)} downloads adopted into {provenance.manifest_path(Run(a.run).root)}")
        return
    if not a.file:
        ap.error("give the settings file to upload (or --adopt)")
    if not a.diff:
        a.file = paths.run_arg(a.file)           # a file to upload (with --diff, FILE is the download's tag)
    if a.diff:
        with Link(Run(a.run)) as link:
            got = link.download(a.file)
        names = setting_names()
        ch = camset.diff(*read_noted(a.diff, got))
        print(got.name, len(ch), "records differ from", Path(a.diff).name)
        for c in ch:
            name = names.get(c.key) or names.get("set:" + c.key.split(":")[1]) or "?"
            if isinstance(c.before, list):
                idx = [i for i, (x, y) in enumerate(zip(c.before, c.after, strict=True)) if x != y]
                print(f"  {c.key} {name} [{len(idx)} elements] " +
                      ", ".join(f"[{i}] {c.before[i]}->{c.after[i]}" for i in idx[:8]) + (" ..." if len(idx) > 8 else ""))
            else:
                print(f"  {c.key} {name} {c.before} -> {c.after}")
        return
    f, run = Path(a.file), Run(a.run)
    # "we should never set settings outside boundaries, we should be setting settings on
    # the camera and seeing changes". Only files the camera wrote (their bytes a download's in the manifest)
    # go back to it, to put a state back; nothing built or edited by hand is uploaded
    try:
        provenance.check(f, run.root)
    except provenance.NotADownload as e:
        sys.exit(str(e))
    # and a download that would change the Picture Profile in use is checked against the newest one
    downloads = [d for d in glob.glob(str(run.dat / "*.DAT")) if not Path(d).name.startswith("_camlink_upload")]
    ref = Path(a.ref) if a.ref else (max(downloads, key=os.path.getmtime) if downloads else None)
    if ref and a.check_in_use:
        bad = in_use_changes(*read_noted(f, ref))
        if bad is None:
            print(f"note: the Picture Profile in-use check is skipped: {the_camera() or 'the camera'}'s camera file "
                  f"names no picture_profile_in_use (data/<model>_fw<fw>/camera_<model>_fw<fw>.json)", flush=True)
        elif bad:
            print(f"note: {len(bad)} parameters of a Picture Profile in use differ from {Path(ref).name}", flush=True)
    # a run that may have dropped its link left RESTORE_BY_HAND naming its start file (camkit.runs): no link opens but to
    # put that very file back (Link's pending_restore), and the file is removed once the restore checks out
    found = restore_pending_any(run.root)
    marked_at, pending = found if found is not None else (None, None)
    if pending is not None and not pending_file(pending, f, marked_at):
        sys.exit(f"{marked_at / RESTORE_BY_HAND} says a run ({pending.get('run')}) may have dropped the link: put its "
                 f"start file back first ({pending.get('start')}), then this one (docs/decisions/0015); nothing was sent")
    restoring = {"pending_restore": True} if pending is not None else {}
    if a.match_video_system:
        want_sys = camset.peek_video_system(f.read_bytes())
        if want_sys in ("NTSC", "PAL"):
            cur_sys = ""
            try:
                with Link(run, **restoring) as link:
                    probe = link.download("video-system")
                cur_sys = camset.peek_video_system(probe.read_bytes())
            except LinkError as e:
                print(f"video system check download refused ({e}): letting video system switcher check on screen",
                      flush=True)
            if cur_sys != want_sys:
                if cur_sys:
                    print(f"camera is on {cur_sys}, {f.name} is {want_sys}: switching video system first", flush=True)
                try:
                    match_video_system(run, want_sys, pending_restore=pending is not None, scan=a.scan)
                except Exception as e:
                    print(f"video system switch to {want_sys} failed ({type(e).__name__}: {e}); nothing was uploaded",
                          flush=True)
                    return EXIT_UNRESTORED
    # the records a file never sets back (KNOWN_LEFT), said by key and left out of the count, while a restore by hand
    # is pending: an Initialize or a registration leaves them as it wrote them, whatever the start file holds. Without
    # one they are counted and listed as before, and never make the restore one that did not check out
    # (the memory slots' records only where the camera's own download after the restore shows the slot filled)
    known = known_left(f)
    left_of = (lambda after: known_left(f, after)) if pending is not None else None
    with Link(run, **restoring) as link:
        if callable(getattr(link, "in_playback", None)) and link.in_playback() is True:
            print("camera is in Playback; exit Playback on the camera first (nothing was uploaded)", flush=True)
            return EXIT_UNRESTORED
        # the camera compared with the file first (held_already), but with a restore by hand pending, which puts its
        # start file back and checks it as it always did, or --always
        held = held_already(link, f) if pending is None and not a.always else None
        if held is None:
            print(link.upload(f), flush=True)
    if held is not None:
        print(f"the camera already holds {f.name}: no record differs from it in the camera's download {held.name}, so "
              "nothing was uploaded and the camera did not restart (--always uploads all the same)", flush=True)
        print("differences: 0", flush=True)
        if a.accept is not None:
            print("--accept is for a restore by hand pending, and none is: it changed nothing", flush=True)
        return 0
    n = verify_restore(run, f, **({"link_class": functools.partial(Link, **restoring)} if restoring else {}),
                       **({"expected": left_of} if left_of else {}))
    print("differences:", n, flush=True)
    restored = glob.glob(str(run.dat / "*restored.DAT"))
    got = max(restored, key=os.path.getmtime) if restored else None
    if got is not None:
        known = known_left(f, Path(got))        # with the slots the camera's own download shows filled
    left = known if pending is not None else frozenset()
    differ = []
    if n:
        names = setting_names()
        for c in camset.diff(*read_noted(f, got)):
            name = names.get(c.key) or names.get("set:" + c.key.split(":")[1]) or "?"
            print(f"   {c.key} {name}", flush=True)
            if c.key not in left:
                differ.append(c.key)
    if pending is not None:
        if left:
            print(f"left out of the count, as no settings file sets them back: {', '.join(sorted(left))}", flush=True)
        why = ("" if n == 0 else "no reconnection counted the records" if n is None
               else "the records that still differ could not be listed" if not differ
               else "records still differ, and --accept does not name them" if a.accept is None
               else accept_refused(a.accept, differ))
        if not why:
            if n:
                print(f"--accept: the owner names the {len(set(differ))} records that still differ "
                      f"({', '.join(sorted(set(differ)))}) and accepts them", flush=True)
            clear_restore_by_hand(run.root)
            print(f"the start file of {pending.get('run')} is back on the camera and checked: "
                  f"{RESTORE_BY_HAND} removed, runs may start again", flush=True)
        else:
            print(f"the restore did not check out ({why}): {RESTORE_BY_HAND} stays, and no run starts until it does",
                  flush=True)
            if n:
                print(f"records that still differ: {', '.join(sorted(set(differ)))}. If the owner, having looked at "
                      "them on the camera, accepts them, they name them back with --accept "
                      f"{','.join(sorted({k.split(':')[-1] for k in differ}))} (the owner's step, never an agent's)",
                      flush=True)
        return EXIT_UNRESTORED if why else 0
    if a.accept is not None:
        print("--accept is for a restore by hand pending, and none is: it changed nothing", flush=True)
    if n is None:
        print("the restore could not be checked: the camera did not answer after its restart. Check that it is on and "
              "connected, then run this again", flush=True)
        return EXIT_UNRESTORED
    if n and not differ:
        print("the restore did not check out: records differ, and they could not be listed. Run this again", flush=True)
        return EXIT_UNRESTORED
    if set(differ) - known:
        print("the restore did not check out: the records listed above still differ from the file. Look at those "
              "settings on the camera, then run this again", flush=True)
        return EXIT_UNRESTORED
    if n:
        print(f"only records no settings file sets back differ ({', '.join(sorted(set(differ)))}): the restore checked "
              "out", flush=True)
    return 0


def accept_refused(given: str, differ) -> str:
    """Why --accept's record ids (`given`, comma-separated: 0x1126, or set1:0x023c for one section's) are not exactly the
    records that still differ (`differ`: their keys, as "global:0x1126" or "set1:0x023c"), or "": an id names every
    record of that id that differs, a section's key that one alone; each must name one that differs, and every one that
    differs must be named. So the marker cannot be cleared blind: the ids are the ones the run before printed."""
    differ, named = set(differ), set()
    for item in (x.strip().lower() for x in str(given).split(",")):
        if not item:
            continue
        section, _, rid = item.rpartition(":")
        try:
            rid = f"0x{int(rid, 16):04x}"
        except ValueError:
            return f"{item!r} is no record id (0x1126, or set1:0x023c for one section's)"
        hits = {k for k in differ if k.split(":")[-1] == rid and (not section or k.split(":")[0] == section)}
        if not hits:
            return f"{item!r} names no record that differs now"
        named |= hits
    if differ - named:
        return f"--accept does not name {', '.join(sorted(differ - named))}, which still differ"
    return ""


if __name__ == "__main__":
    sys.exit(main())
