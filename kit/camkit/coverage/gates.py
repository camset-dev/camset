"""Runtime settled() evaluation, drive/crawl/prove gates, and coverage queries."""
import contextlib
import json
import threading
from pathlib import Path
import sys

from .. import budget, grey_rules, jsonl, match, paths, safety
from .model import (
    CRAWL_SKIPPED,
    FIELD_KINDS,
    INFERRED,
    KIT_DETERMINISTIC,
    KIT_TRANSIENT,
    LEFT,
    PUBLIC_RECORD,
    RANK,
    RECORD_KEY,
    SETTLED,
    TODO,
    kit_commit,
    now,
    refused_notice,
)
from .sources import (
    Sources,
    _jsonl,
    _read_json,
    kit_words,
    record_base,
    same_label,
)
from .ledger import (
    Ledger,
)

def _pkg():
    return sys.modules[__package__]

# ---------------------------------------------------------------- settled

class Verdict:
    """What the ledger says of a row (or one of its options) a run is about to handle: skip, whether it counts settled
    (a run given --skip-settled leaves it out); words, the row, its status and why; reason, the line a run prints
    ("settled: <words>" for a settled one); status."""

    def __init__(self, skip: bool, words: str, status: str | None = None):
        self.skip, self.words, self.status = skip, words, status
        self.reason = f"settled: {words}" if skip else words

    def __bool__(self):
        return self.skip

    def __repr__(self):
        return f"Verdict({self.skip}, {self.reason!r})"


def _when(cites) -> str:
    for c in cites or []:
        t = c.get("t")
        if t:
            return f" ({str(t)[:10]} {c.get('by') or 'look'})"
        if c.get("run"):
            return f" ({c['run']})"
        if c.get("scan"):
            return f" (scan {c['scan']})"
    return ""


def _record_raw(path, key) -> bytes | None:
    from .. import camset
    try:
        cs = camset.read(path)
    except (OSError, ValueError):
        return None
    area, rid = key.split(":")
    r = cs.get(0 if area == "global" else 1, int(rid, 16))
    return r.raw if r is not None else None


def _download_by_sha(src: Sources, sha) -> Path | None:
    for e in src.downloads:
        if e.get("sha256") == sha and src.run_root is not None:
            p = src.run_root / str(e.get("path", ""))
            if p.exists():
                return p
    return None


def _rec_value(rec, index):
    if index is None:
        return rec.value()
    if hasattr(rec, "values"):
        vals = rec.values()
        return vals[index] if 0 <= index < len(vals) else None
    val = rec.value()
    if isinstance(val, (list, tuple)):
        return val[index] if 0 <= index < len(val) else None
    return val


def ungreyed(led: Ledger, e: dict, start: Path | None) -> bool | None:
    """Whether the start file un-greys a row found greyed: by its settings' grey_in, inactive_when, mode-matching
    inactive_if, and compound inactive_rules (camkit.grey_rules.holds), else by the blocker's records holding other
    bytes than in the file the look started from; None when neither can tell."""
    if start is None:
        return None
    by_key = {s["key"]: s for s in led.src.definition.get("settings") or []}
    ss = [by_key[k] for k in _pkg()._row_settings(led, e) if k in by_key]
    if any(e.get("mode") in (s.get("grey_in") or []) for s in ss):
        return False
    clauses = []
    for s in ss:
        if isinstance(s.get("inactive_when"), dict):
            clauses.append({"all": [s["inactive_when"]], "hdmi": False})
        iif = s.get("inactive_if")
        if isinstance(iif, dict) and (not iif.get("family") or e.get("mode") in iif["family"]):
            clauses.append({"all": [iif], "hdmi": bool(iif.get("hdmi_device"))})
        for c in s.get("inactive_rules") or ():
            if isinstance(c, dict) and (not c.get("family") or e.get("mode") in c["family"]):
                clauses.append({"all": c.get("all") or [], "hdmi": bool(c.get("hdmi_device"))})
    if clauses:
        from .. import camset
        try:
            cs = camset.read(start)
        except (OSError, ValueError):
            return None
        unsure = False
        for c in clauses:
            if not c["all"]:
                continue
            vals = []
            for r in c["all"]:
                rec = cs.get(0, int(r.get("record", -1)))
                if rec is None:
                    return None
                v = _rec_value(rec, r.get("index"))
                if v is None:
                    return None
                vals.append(grey_rules.holds(r, v))
            if all(vals):
                if not c["hdmi"]:
                    return False
                unsure = True
        if not unsure:
            return True
    blocker = (e.get("blocker") or {}).get("row")
    sha = next((c.get("start_sha256") for c in e.get("cites") or [] if c.get("start_sha256")), None)
    if not blocker or not sha:
        return None
    looked_from = _pkg()._download_by_sha(led.src, sha)
    recs = {record_base(s["key"]) for s in by_key.values() if any(same_label(x, blocker) for x in s.get("row") or [])}
    if looked_from is None or not recs:
        return None
    for k in recs:
        a, b = _pkg()._record_raw(looked_from, k), _pkg()._record_raw(start, k)
        if a is None or b is None:
            return None
        if a != b:
            return True
    return False


def decide(led: Ledger, e: dict, start: Path | None = None, option=None, judge: bool = True) -> Verdict:
    """Whether the ledger counts the row `e` (or its option, a label) settled, in words. Settled: a status of SETTLED on
    a row with no value still to try (values_left), an option by the least settled of the values its label names (one
    naming no value is not settled, whatever the row's status); greyed in state only while the start file still greys
    it (ungreyed); kit cannot read only while the kit's commit is the failing look's (kit_newer). Never: an action or an
    information screen known by its class alone (no look yet: only a run allowed to open it reaches it), and closed by
    rule, which says its opener and leaves it to the run's own guards. judge=False (a run that only prints, without
    --skip-settled) says a greyed row and a row the kit could not read by their status alone, reading no download and
    asking git nothing: nothing it says is acted on."""
    st = e.get("status")
    name = " > ".join(e["path"])
    if option is not None:
        name = f"{name} = {option!r}"
        ost = _option_status(led, e, option)
        if ost is None:
            return _pkg().Verdict(False, f"{name}: no value of the row's settings is named so", st)
        st = ost
    elif e.get("values_left"):
        return _pkg().Verdict(False, f"{name}: {st}, {e['values_left']} value(s) still to try", st)
    if st in SETTLED and e.get("inferred") == "class" and option is None:
        return _pkg().Verdict(False, f"{name}: {st}, by its class alone (no look yet): this run's own guards decide", st)
    if st in SETTLED:
        return _pkg().Verdict(True, f"{name}: {st}{_when(e.get('cites')) if option is None else ''}", st)
    if not judge and st == "greyed in state":
        b = e.get("blocker") or {}
        by = b.get("row") or b.get("equipment") or b.get("remote") or "not named"
        return _pkg().Verdict(False, f"{name}: greyed in state (blocker {by})", st)
    if not judge and st == "kit cannot read":
        return _pkg().Verdict(False, f"{name}: kit cannot read (at kit {e.get('kit') or 'not recorded'})", st)
    if st == "greyed in state":
        un = _pkg().ungreyed(led, e, start)
        b = e.get("blocker") or {}
        by = b.get("row") or b.get("equipment") or b.get("remote") or "a blocker not named"
        if un is False:
            return _pkg().Verdict(True, f"{name}: greyed in state (blocker {by}), and the start file still greys it, for now",
                           st)
        if un is True:
            return _pkg().Verdict(False, f"{name}: greyed in state before, and the start file un-greys it", st)
        return _pkg().Verdict(False, f"{name}: greyed in state before (blocker {by}); whether the start file un-greys it "
                              "cannot be told", st)
    if st == "kit cannot read":
        newer = _pkg().kit_newer(e.get("kit"))
        if newer is False:
            return _pkg().Verdict(True, f"{name}: the kit could not read it at this kit commit, until a newer one", st)
        return _pkg().Verdict(False, f"{name}: the kit could not read it before; "
                              f"{'a newer kit commit' if newer else 'the kit commit cannot be compared'}", st)
    if st == "closed by rule":
        first = "; its first open on this body is the owner's own run" if any(safety.look_destructive(x)
                                                                             for x in e["path"]) else ""
        return _pkg().Verdict(False, f"{name}: closed by rule ({e.get('rule')}){first}; opens with "
                              f"{', '.join(e.get('opener') or [])}: this run's own guards decide", st)
    return _pkg().Verdict(False, f"{name}: {st}", st)


def _option_status(led: Ledger, e: dict, option) -> str | None:
    """The least settled status of the values of the row's settings (a repeated label's: the first one's) whose label is
    `option` (camkit.match.same), None where no value is named so."""
    if getattr(led, "_option_index", None) is None:
        led._option_index = {o["key"]: o for o in led.options}
        led._setting_index = {s["key"]: s for s in led.src.definition.get("settings") or []}
    found = []
    for k in _pkg()._row_settings(led, e.get("_first") or e):
        o, s = led._option_index.get(k), led._setting_index.get(k) or {}
        for v, lab in s.get("values") or [] if o else []:
            if isinstance(lab, str) and v in o["values"] and match.same(lab, option):
                found.append(o["values"][v])
    return max(found, key=lambda st: RANK[st]) if found else None


_LEDGERS = {}
# one build at a time in a process: a caller asking while warm's build is under way waits for it, and no build is made
# twice; the threads warm started, which forget waits for
_BUILDING = threading.Lock()
_WARMING: list = []


def warm(camera: str = None) -> None:
    """The camera's ledger (ledger_for) built now on a thread of its own, named "ledger", while a run's start goes on
    (its eyes, its readers' check, its link opening): the run's gate, asking ledger_for later, waits there for this
    build (_BUILDING) instead of making its own. A one-press look spent 17.4 s before its link opened, the ledger 5.3 s
    of it measured offline. Python runs one thread at a time, so it gains while the start waits (the link's
    open, about 6 s, the readers' answers), not against the page scan's reading. Nothing it raises reaches the run: the
    gate builds again and says why. Timed as "ledger (background)" (camkit.budget)."""
    camera = camera or (paths.camera() or (None,))[0]
    if not camera:
        return

    def build_it():
        with contextlib.suppress(Exception, SystemExit), budget.phase("ledger (background)"):
            _pkg().ledger_for(camera)
    th = threading.Thread(target=build_it, name="ledger", daemon=True)
    _WARMING.append(th)
    th.start()


def ledger_for(camera: str, why_not: list = None) -> Ledger | None:
    """The camera's ledger for settled(), built once a process, or None when it cannot be built: no definition, or no
    looks file yet (the first run on a camera: nothing is settled until a look has been recorded). `why_not` gets the
    reason. A build under way on another thread (warm) is waited for, not made again."""
    with _BUILDING:
        return _ledger_for(camera, why_not)


def _ledger_for(camera: str, why_not: list = None) -> Ledger | None:
    why_not = why_not if why_not is not None else []
    if camera in _LEDGERS and not _LEDGERS[camera].stale():
        return _LEDGERS[camera]
    try:
        dpath = _pkg().definitions.path(camera)
    except SystemExit:
        why_not.append(f"{camera!r} is no camera's key")
        return None
    if not dpath.exists():
        why_not.append(f"no definition for {camera} ({paths.shown(dpath)})")
        return None
    if not _pkg().looks_file(camera).exists():
        why_not.append(f"no looks file yet ({paths.shown(_pkg().looks_file(camera))}): the first look writes it")
        return None
    try:
        led = _pkg().build(camera)
    except Exception as e:      # noqa: BLE001 (a ledger that cannot be built settles nothing)
        why_not.append(f"the ledger could not be built ({type(e).__name__}: {e})")
        return None
    _LEDGERS[camera] = led
    return led


def forget() -> None:
    """The ledgers and definitions this process read, dropped (a test's camera never reaches the next test), once the
    builds warm started have ended."""
    while _WARMING:
        _WARMING.pop().join(120)
    _LEDGERS.clear()
    _PUBLIC.clear()


def settled(path, option=None, mode=None, *, tab=None, group=None, camera=None, start=None,
            ledger: Ledger = None, judge: bool = True) -> Verdict:
    """What the ledger says of the row at `path` (its labels from the top-level row; an option's label too): decide()
    on its entry (judge: decide's). Not settled when the ledger is missing or stale, when no entry is found for the
    path in that mode, tab and group (no entry of another mode stands in), nor when entries of it in several modes (no
    mode given) disagree: the least settled decides."""
    why = []
    camera = camera or (paths.camera() or (None,))[0]
    led = ledger or (_pkg().ledger_for(camera, why) if camera else None)
    name = " > ".join(str(x) for x in path or [])
    if led is None:
        return _pkg().Verdict(False, f"no coverage ledger ({'; '.join(why) or 'no camera named'}): nothing is settled")
    if led.stale():
        return _pkg().Verdict(False, "the coverage ledger is stale (the definition, the hand tables or the camera file changed "
                              "since it was built): nothing is settled")
    es = led.find(path, mode, tab, group)
    if not es:
        return _pkg().Verdict(False, f"{name}: no ledger entry for it{f' in {mode}' if mode else ''}")
    verdicts = [decide(led, e, start, option, judge) for e in es]
    held = [v for v in verdicts if not v.skip]
    return held[0] if held else verdicts[0]


# ---------------------------------------------------------------- the runs' gates (one call before, one after)

def add_skip_argument(ap, crawl: bool = False) -> None:
    """--skip-settled, for kit/crawl_run.py (crawl=True) and kit/prove_run.py; kit/drive.py never skips."""
    if crawl:
        ap.add_argument("--skip-settled", action="store_true",
                        help="leave out the rows the coverage ledger has settled (docs/decisions/0023), each said in "
                             "one line; without it every row is opened as ever and the ledger's word on each is only "
                             "printed. The crawl's map.json then has holes where it skipped: a crawl meant to build "
                             "pass 1's map must not skip (kit/crawl_map.py refuses such a crawl for kit2_pass1)")
    else:
        ap.add_argument("--skip-settled", action="store_true",
                        help="leave out a list or dialog row whose every planned option the coverage ledger has "
                             "settled (docs/decisions/0023), each said in one line; never with --context, --first, "
                             "--tables, --wb, --wb-corners, --looks, --look-base, --redo or --help-text, and never "
                             "another kind of job. Without it every row is proved as ever and the ledger's word on "
                             "each is only printed")


def _say(message: str) -> None:
    print(f"coverage: {message}", flush=True)


def _failed(where: str, e: BaseException) -> None:
    """A ledger error in a gate, said in one line: the run goes on as if the ledger were not there."""
    _say(f"{where}: the ledger failed ({type(e).__name__}: {e}); nothing changes for the run")


def _latest_download(camera: str) -> Path | None:
    try:
        from .. import provenance
        root = paths.runs_top() / camera
        for e in reversed(provenance.entries(root)):
            p = root / str(e.get("path", ""))
            if p.exists():
                return p
    except Exception:       # noqa: BLE001
        return None
    return None


def _mode_of(scan) -> str | None:
    try:
        import runner
        return runner.recorded_mode(runner.scan_dir(scan))
    except (Exception, SystemExit):     # noqa: BLE001 (a scan that cannot be found names no mode)
        return None


class DriveGate:
    """kit/drive.py's: made before anything connects, its ledger then built on a thread of its own (warm); once the
    link is open, what the ledger says of the --path is printed in one line (say), and the run goes on whatever it says
    (drive.py never skips, so nothing waits on the line: it came before the link opened, the build's
    5 s with it). After the run, one look line from what the run's drive.jsonl gained. None of them ever breaks the run
    nor changes its exit status."""

    def __init__(self, a):
        self.camera = self.run_dir = self.log = self.mode = None
        self.size, self.private, self.path = 0, False, []
        try:
            self.camera = (paths.camera() or (None,))[0]
            self.run_dir = (paths.runs_top() / self.camera / a.run) if self.camera else None
            self.log = self.run_dir / "drive.jsonl" if self.run_dir else None
            self.size = self.log.stat().st_size if self.log and self.log.exists() else 0
            self.path, self.mode = list(a.path), _mode_of(getattr(a, "scan", None))
            self.private = bool(getattr(a, "network", False) or getattr(a, "owner", False))
            if self.camera is not None:
                warm(self.camera)
        except (Exception, SystemExit) as e:    # noqa: BLE001
            _failed("drive.py's gate", e)

    def say(self) -> None:
        """What the ledger says of the --path, in one line, once the build warm began has ended (timed as "ledger
        waited", camkit.budget); never raises."""
        try:
            if self.camera is not None:
                with budget.phase("ledger waited"):
                    # drive.py never skips: the row's status alone, no download read and no git asked (judge=False)
                    v = _pkg().settled(self.path, None, self.mode, camera=self.camera, judge=False)
                _say(v.reason + ("; drive.py goes on (it never skips)" if v.skip else ""))
        except (Exception, SystemExit) as e:    # noqa: BLE001
            _failed("drive.py's gate", e)

    def after(self) -> bool:
        """One look from the run's own result line (the last drive.jsonl line it wrote); never raises."""
        try:
            if not self.log or not self.log.exists():
                return False
            with open(self.log, "rb") as f:
                f.seek(self.size)
                new = [json.loads(x) for x in f.read().decode("utf-8", "replace").splitlines() if x.strip()]
            if not new:
                return False
            return _pkg().append_look(self.camera, _pkg().drive_look(new[-1], self.camera, self.mode, self.run_dir.name),
                               private=self.private)
        except (Exception, SystemExit) as e:    # noqa: BLE001
            _say(f"the look was not recorded ({type(e).__name__}: {e})")
            return False


def drive_gate(a) -> DriveGate:
    return DriveGate(a)


_PUBLIC = {}


def _public(camera: str) -> dict:
    """The camera's public definition and the labels and values a look is judged by (known_labels, from it, its Help
    Guide list and its camera file; the values its settings name), read once a process; empty where there is none."""
    if camera not in _PUBLIC:
        doc, help_rows, cam = {}, [], {}
        try:
            p = _pkg().definitions.path(camera)
            doc = _pkg().definitions.load_public(p) if p.exists() else {}
            ddir = _pkg().definitions.data_dir(camera)
            help_rows = jsonl.read(ddir / f"help_guide_menu_{camera}.jsonl", bad="skip") \
                if (ddir / f"help_guide_menu_{camera}.jsonl").exists() else []
            cam = _read_json(ddir / f"camera_{camera}.json") or {}
        except (SystemExit, OSError, ValueError):
            pass
        _PUBLIC[camera] = {"doc": doc, "labels": _pkg().known_labels(doc, help_rows, cam),
                           "values": {lab for s in doc.get("settings") or [] for _v, lab in s.get("values") or []
                                      if isinstance(lab, str)}}
    return _PUBLIC[camera]


def _label_set(camera: str) -> set:
    return _public(camera)["labels"]


def _value_set(camera: str) -> set:
    return _public(camera)["values"]


def _place(camera: str, path: list) -> tuple:
    """(tab, group) of a path's top row, where the definition's menu names its label once."""
    hits = [m for m in _public(camera)["doc"].get("menu") or []
            if len(m.get("path") or ()) <= 1 and path and same_label(m["label"], path[0])]
    return (hits[0]["tab"], hits[0]["group"]) if len(hits) == 1 else (None, None)


def _sha(p) -> str | None:
    try:
        from .. import provenance
        return provenance.sha256(p) if p and Path(p).exists() else None
    except OSError:
        return None


OPENING_KEYS = ("right", "ms_right", "enter", "ms_enter")


def press_key(p) -> str:
    """A --press argument's key alone, as drive.py writes it in drive.jsonl's presses ("enter:Drive Mode", "enter!:x",
    "down@3"): what precedes its regex, its row and a vouching "!", in lower case."""
    head = str(p).split(":", 1)[0].strip().strip(safety.QUOTES)
    return head.split("@", 1)[0].removesuffix("!").strip().lower()


def drive_look(line: dict, camera: str, mode: str | None, run: str) -> dict:
    """The look a drive.jsonl result line makes: what was done (did "open" only where every press after the one that
    opened the row is a looking key, safety.LOOK_KEYS: up, down and MENU, what a look lap sends inside a row, each key
    judged as drive.py sends it, look-alike letters folded; or where none follows it, or nothing opened the row; the
    Enter that opens it, "enter:<row>", is the opening press. Any other press after it, left, right, a dial, Enter, a
    named key or C4, makes it "choose": a slider moved and cancelled with MENU that changed a record was
    written as an open, which camkit.first_open took for a first open that failed; and so does a line drive.py wrote
    "stepped": true, where --stepped and its own reading saw a press inside the row step its value, an Up on a live
    adjust screen among them, kit2_fin_vs_up1), the screen the opening showed, its
    field names (only what the run kept: safety.kept_screen's on a private run, the known labels and field names of a
    plain screen's text), the result (a notice: greyed with its blocker as a rule, unless it shows the camera's own address
    fields and no refusal, an information screen's notice; records differing: changed; the presses cut short by a
    deterministic failure: kit_failed; the run unfinished or cut short otherwise: not_reached) and the records changed
    by key."""
    path = [str(x) for x in line.get("path") or []]
    owner = next(iter((line.get("owner") or {}).values()), {}) or {}
    place = list(owner.get("path") or [])
    tab, group = (place[0], place[1]) if len(place) >= 3 else _place(camera, path)
    presses = [press_key(p) for p in line.get("presses") or []]
    opened_at = next((i for i, p in enumerate(presses) if p in OPENING_KEYS), None)
    did = ("choose" if opened_at is not None
           and (line.get("stepped") is True
                or any(safety.canonical_input(p) not in safety.LOOK_KEYS for p in presses[opened_at + 1:])) else "open")
    screens = [s for s in line.get("screens") or [] if isinstance(s, dict)]
    opened = next((s for s in screens if press_key(s.get("after", "")) in OPENING_KEYS), screens[0] if screens else {})
    kind = opened.get("kind")
    labels = _label_set(camera)
    fields = []
    for s in screens:
        if "fields" in s:
            fields += [x for x in s.get("fields") or [] if isinstance(x, str)]
        elif isinstance(s.get("text"), str) and s.get("kind") in FIELD_KINDS:
            fields += safety.screen_fields(s["text"].splitlines(), labels, _value_set(camera))[0]
    fields = list(dict.fromkeys(fields))
    changes = [c.get("key") for c in line.get("changes") or [] if isinstance(c, dict) and c.get("key")]
    blocker, words = None, ""
    if kind == "notice":
        words = opened.get("notice") or opened.get("text") or ""
        blocker = _pkg().blocker_of(words, labels)
    # a notice that refuses nothing the kit knows and shows the camera's own address fields: an information screen's
    info_notice = kind == "notice" and not blocker and not safety.notice_refuses(words) and \
        any(x in safety.ADDRESS_FIELDS for x in fields)
    outcome = str(line.get("outcome") or "")
    if line.get("restore") in ("not finished", "by hand") or line.get("after") is None and "changes" not in line:
        result = "not_reached"
    elif not line.get("completed", True):
        result = "kit_failed" if KIT_DETERMINISTIC.match(outcome) else "not_reached"
    elif kind == "notice" and not info_notice:
        result = "greyed"
    elif changes:
        result = "changed"
    else:
        result = "no_change"
    decision = None
    if line.get("network"):
        decision = "network " + ", ".join(sorted({str(v) for v in line["network"].values()}))
    elif owner:
        decision = f"owner {owner.get('date', '')}".strip()
    return {"t": now(), "run": run, "kit": kit_commit(), "by": "drive", "mode": mode, "tab": tab, "group": group,
            "path": path, "option": None, "did": did, "screen": kind, "result": result, "blocker": blocker,
            "fields": fields,
            "kit_message": kit_words(outcome) if result in ("kit_failed", "not_reached") else None,
            "decision": decision,
            "start_sha256": _sha(Path(paths.runs_top() / camera / run / "dat" / str(line.get("before")))
                                 if line.get("before") else None),
            "end_sha256": _sha(Path(paths.runs_top() / camera / run / "dat" / str(line.get("after")))
                               if line.get("after") else None),
            "records_changed": [k for k in changes if RECORD_KEY.match(str(k))]}


class CrawlGate:
    """kit/crawl_run.py's: skip(page, row) before a row is opened (camkit.crawl): it prints what the ledger says of the
    row, and only on a --skip-settled run gives why a settled row is not opened; after(row, model) for each row's
    summary, lap(ending) at the run's end. None of them ever breaks the run."""

    def __init__(self, run, a, start: Path | None):
        self.led, self.skipping, self.start, self.start_sha = None, False, start, None
        self.camera = self.run = self.mode = None
        self.private = False
        try:
            self.camera, self.run = run.root.name, run.dir.name
            self.skipping = bool(getattr(a, "skip_settled", False))
            self.mode = _mode_of(getattr(a, "scan", None))
            self.private = bool(getattr(a, "network", False))
            self.start_sha = _sha(start)
            why = []
            with budget.phase("ledger waited"):         # the build warm began before the link opened, if it did
                self.led = _pkg().ledger_for(self.camera, why)
            if self.led is None:
                _say(f"no coverage ledger ({'; '.join(why)}): nothing is settled, no row is skipped")
            elif self.skipping:
                _say("--skip-settled: a row the ledger has settled is not opened, and this crawl's map.json has a hole "
                     "there (kit/crawl_map.py refuses such a crawl for pass 1's map)")
        except (Exception, SystemExit) as e:    # noqa: BLE001
            self.led = None
            _failed("crawl_run.py's gate", e)

    def skip(self, page: dict, row: dict, opened: bool = True) -> str | None:
        """Why a --skip-settled run leaves the row out (settled), else None, the ledger's word printed; `opened` False
        where the lap leaves the row unopened all the same (camkit.crawl.left_unopened: never-open, or not seen opened
        on this body without a first open), whose line then never says it is opened."""
        try:
            if self.led is None:
                return None
            crumb = [x.strip() for x in str(page.get("breadcrumb") or "").split(" > ")]
            v = _pkg().settled([row.get("label") or ""], None, self.mode, tab=crumb[0] if crumb else None,
                        group=crumb[1] if len(crumb) > 1 else None, camera=self.camera, start=self.start,
                        ledger=self.led, judge=self.skipping)
            if self.skipping and v.skip:
                return v.reason                 # the row's outcome: "skipped: settled: ..." (CRAWL_SKIPPED)
            _say(v.reason + ("; opened all the same (--skip-settled leaves it out)" if v.skip and opened else ""))
            return None
        except (Exception, SystemExit) as e:    # noqa: BLE001
            _failed("crawl_run.py's gate", e)
            return None

    def after(self, row: dict, model: dict, hold=None) -> None:
        """The row's looks written; `hold(look)` keeps back one it returns True for (camkit.first_open.FirstOpens.takes:
        a row's first open not yet checked)."""
        try:
            page = model.get(row.get("page")) or next((p for p in model.values() if isinstance(p, dict)
                                                        and p.get("page") == row.get("page")), {})
            crumb = [x.strip() for x in str(page.get("breadcrumb") or "").split(" > ")]
            for lk in _pkg().crawl_looks(row, crumb, self.mode, self.run, self.camera):
                lk["start_sha256"] = self.start_sha
                if hold is None or not hold(lk):
                    _pkg().append_look(self.camera, lk, private=self.private)
        except (Exception, SystemExit) as e:    # noqa: BLE001
            _say(f"the look was not recorded ({type(e).__name__}: {e})")

    def lap(self, ending) -> None:
        try:
            changes = [c.key for c in getattr(ending, "changes", None) or []]
            after = getattr(ending, "after", None)
            _pkg().append_look(self.camera, {"t": now(), "run": self.run, "kit": kit_commit(), "by": "crawl",
                                      "mode": self.mode, "path": [], "did": "lap",
                                      "result": "changed" if changes else "no_change",
                                      "start_sha256": self.start_sha, "end_sha256": _sha(after),
                                      "records_changed": [k for k in changes if RECORD_KEY.match(k)]},
                        private=self.private)
        except (Exception, SystemExit) as e:    # noqa: BLE001
            _say(f"the lap's look was not recorded ({type(e).__name__}: {e})")


def crawl_gate(run, a, start) -> CrawlGate:
    return CrawlGate(run, a, start)


def crawl_skipped(run, prefix: str = CRAWL_SKIPPED) -> int:
    """How many rows of a crawl's rows.jsonl, its submenus' included, a run left out with an outcome led by `prefix`: a
    --skip-settled run's (CRAWL_SKIPPED), whose map has a hole at each, or a first open's rule's
    (camkit.first_open.SKIPPED)."""
    def count(rows) -> int:
        return sum(str(r.get("outcome") or "").startswith(prefix) + count(r.get("submenu") or [])
                   for r in rows if isinstance(r, dict))
    return count(_jsonl(Path(run) / "rows.jsonl"))


def crawl_looks(row: dict, crumb: list, mode, run: str, camera: str, parent=()) -> list:
    """The looks a crawl's row summary (kit/crawl_run.py's, kept_row's on a --network run) makes: one for the row and
    one for each row of a submenu it crawled; none for a row it skipped. A walked row was looked at (the lap's diff,
    written by lap(), says whether anything changed); a notice greyed it, a notice --info-ok named and did not pass
    too, while one it passed was looked at (refused_notice); an unknown screen or no response to Right is kit_failed
    (it comes again until the kit changes); a lost row, an error or a walk cut short is not_reached."""
    label = row.get("decided") or row.get("label") or ""
    out = str(row.get("outcome") or "")
    if not label or label.startswith("(") or out.startswith("skipped"):
        return []               # no row the kit knows (a label withheld), or one it did not open
    path = [*parent, label]
    if KIT_DETERMINISTIC.match(out):
        result, msg = "kit_failed", kit_words(out)
    elif KIT_TRANSIENT.match(out):
        result, msg = "not_reached", kit_words(out)
    elif refused_notice(out):
        result, msg = "greyed", None
    else:
        result, msg = "looked", None
    lk = {"t": now(), "run": run, "kit": kit_commit(), "by": "crawl", "mode": mode,
          "tab": crumb[0] if crumb and crumb[0] else None, "group": crumb[1] if len(crumb) > 1 else None,
          "path": path, "option": None, "did": "open", "screen": row.get("kind") or None, "result": result,
          "blocker": _pkg().blocker_of(row.get("notice"), _label_set(camera)) if row.get("notice") else None,
          "fields": [], "kit_message": msg, "records_changed": []}
    looks = [lk]
    for sub in row.get("submenu") or []:
        if isinstance(sub, dict):
            looks += _pkg().crawl_looks(sub, crumb, mode, run, camera, path)
    return looks


# the prove_run.py arguments under which --skip-settled leaves nothing out: a switched state, a value chosen first, a
# table, a grid, a look, proving again, reading help
SKIP_OFF = (("context", "--context"), ("first", "--first"), ("tables", "--tables"), ("wb", "--wb"),
            ("wb_corners", "--wb-corners"), ("looks", "--looks"), ("look_base", "--look-base"), ("redo", "--redo"),
            ("help_text", "--help-text"))
SKIPPED_KINDS = ("list", "dialog", "submenu")


def skip_off(a) -> str | None:
    """Why --skip-settled leaves nothing out on a prove_run.py run (SKIP_OFF given), or None."""
    given = [flag for k, flag in SKIP_OFF if getattr(a, k, None)]
    return f"{', '.join(given)} given" if given else None


def prove_filter(todo: list, a, planned=None) -> list:
    """kit/prove_run.py's, before anything connects: what the ledger says of each job, printed in one line (a list or
    dialog job's planned options counted settled one by one: settled(path, option=label)); with --skip-settled, and
    none of SKIP_OFF given, a list or dialog job whose every planned option is settled left out, said so. No other job
    is ever left out. `planned(job)`: the option indices the job proves (proving.jobs.planned). A ledger error leaves
    the jobs as they were."""
    try:
        camera = (paths.camera() or (None,))[0]
        if not camera:
            return todo
        why = []
        led = _pkg().ledger_for(camera, why)
        if led is None:
            _say(f"no coverage ledger ({'; '.join(why)}): nothing is settled, no row is left out")
            return todo
        skipping = bool(getattr(a, "skip_settled", False))
        off = skip_off(a) if skipping else None
        if off:
            _say(f"--skip-settled leaves nothing out on this run: {off}")
            skipping = False
        mode = _mode_of(getattr(a, "scan", None))
        start = (Path(a.start) if getattr(a, "start", None) else _latest_download(camera)) if skipping else None
        kept = []
        for j in todo:
            path = [str(x) for x in j.get("path") or []]
            v = _pkg().settled(path, None, mode, camera=camera, start=start, ledger=led, judge=skipping)
            whole, said = False, v.words
            labels = j.get("labels") or []
            if j.get("kind") in SKIPPED_KINDS and labels:
                idx = planned(j) if planned else (j["choose"] if j.get("choose") is not None else range(len(labels)))
                vs = [_pkg().settled(path, labels[k], mode, camera=camera, start=start, ledger=led, judge=skipping)
                      for k in sorted(idx) if isinstance(k, int) and 0 <= k < len(labels)]
                n = sum(x.skip for x in vs)
                whole = bool(vs) and n == len(vs)
                said = f"{v.words}; {n} of its {len(vs)} planned options settled"
            if skipping and whole:
                _say(f"settled: {said}: left out (--skip-settled)")
                continue
            _say(said + ("; proved all the same (--skip-settled leaves it out)" if whole else ""))
            kept.append(j)
        return kept
    except (Exception, SystemExit) as e:    # noqa: BLE001
        _failed("prove_run.py's gate", e)
        return todo


class ProveLooks:
    """kit/prove_run.py's, after each row: one look from what the row added to proofs.jsonl and failures.jsonl. A row
    proved in a switched state (--context) is said looked at only, and so is a network row that changed nothing (its
    proofs may be the saved option chosen again): neither tells what the row does in general."""

    def __init__(self, run, proofs: Path, fails: Path, network: bool = False, context=None):
        self.camera, self.run = run.root.name, run.dir.name
        self.proofs, self.fails = Path(proofs), Path(fails)
        self.at = {p: (p.stat().st_size if p.exists() else 0) for p in (self.proofs, self.fails)}
        self.private, self.context = network, context

    def _new(self, p: Path) -> list:
        if not p.exists():
            return []
        with open(p, "rb") as f:
            f.seek(self.at[p])
            data = f.read()
        self.at[p] += len(data)
        out = []
        for x in data.decode("utf-8", "replace").splitlines():
            try:
                out.append(json.loads(x))
            except ValueError:
                continue
        return out

    def after(self, job: dict) -> None:
        try:
            proofs, fails = self._new(self.proofs), self._new(self.fails)
            if not proofs and not fails:
                return
            # only a line the camera applied tells what the row changed: a refused or a grey option's line never counts
            # (an older refused line's diff is another option's)
            applied = [p for p in proofs if p.get("applied") is not False]
            changed = sorted({c.get("key") for p in applied for c in p.get("changes") or [] if isinstance(c, dict)
                              and RECORD_KEY.match(str(c.get("key")))})
            refused = [p for p in proofs if p.get("applied") is False]
            blocked = next((f for f in fails if f.get("blocked")), None)
            note = None
            if blocked:
                result, blocker, msg = "refused", _pkg().blocker_of(blocked.get("blocked"), _label_set(self.camera)), None
            elif fails:
                why = fails[-1].get("why")
                result = "kit_failed" if KIT_DETERMINISTIC.match(str(why or "")) else "not_reached"
                blocker, msg = None, kit_words(why)
            elif refused and not changed:
                # nothing applied changed anything, and the camera refused or greyed options: the row was not tested
                # (what applied may be the put-back alone), it was refused, its blocker the first one named
                labels = _label_set(self.camera)
                result, msg = "refused", None
                blocker = next((b for b in (_pkg().proof_blocker(p, labels) for p in refused) if b), None)
            else:
                result, blocker, msg = ("changed" if changed else "no_change"), None, None
            if self.context and result in ("changed", "no_change"):
                result, note = "looked", "in a switched state (--context)"
            elif job.get("network_row") and result == "no_change":
                result = "looked"
            _pkg().append_look(self.camera, {
                "t": now(), "run": self.run, "kit": kit_commit(), "by": "prove", "mode": None,
                "path": [str(x) for x in job.get("path") or []],
                "option": job.get("option") if isinstance(job.get("option"), str) else None, "did": "choose",
                "screen": job.get("kind"), "result": result, "blocker": blocker, "fields": [], "kit_message": msg,
                "records_changed": changed, "note": note}, private=self.private)
        except (Exception, SystemExit) as e:    # noqa: BLE001
            _say(f"the look was not recorded ({type(e).__name__}: {e})")


class NoLooks:
    def after(self, job=None) -> None:
        return None


NO_LOOKS = NoLooks()


def prove_looks(run, proofs: Path, fails: Path, network: bool = False, context=None):
    """kit/prove_run.py's ProveLooks, or NO_LOOKS (said in one line) where it cannot be made: the run goes on."""
    try:
        return ProveLooks(run, proofs, fails, network, context)
    except (Exception, SystemExit) as e:    # noqa: BLE001
        _failed("prove_run.py's looks", e)
        return _pkg().NO_LOOKS


# ---------------------------------------------------------------- asking it: counts, what is left, one row

def counts(led: Ledger, public: bool = False) -> dict:
    """{"rows": {tab: {status: n}} of the top rows, "deeper": {status: n}, "options": {status: n}, "records":
    {area: {status: [n, value bytes]}}} (area "global", the live records; "set", one memory set's, the sets sharing one
    layout); the record statuses merged as the public form has them with public=True."""
    out = {"rows": {}, "deeper": {}, "options": {}, "records": {"global": {}, "set": {}}}
    for e in led.rows:
        if len(e["path"]) == 1:
            t = out["rows"].setdefault(e["tab"], {})
            t[e["status"]] = t.get(e["status"], 0) + 1
        else:
            out["deeper"][e["status"]] = out["deeper"].get(e["status"], 0) + 1
    for o in led.options:
        for st in o["values"].values():
            out["options"][st] = out["options"].get(st, 0) + 1
    for r in led.records:
        st = PUBLIC_RECORD.get(r["status"], r["status"]) if public else r["status"]
        n = out["records"].setdefault(r["key"].split(":")[0], {}).setdefault(st, [0, 0])
        n[0] += 1
        n[1] += r.get("bytes") or 0
    return out


def needs_of(e: dict) -> str:
    """What the next step on an entry left to do needs (NEEDS): equipment, a kit fix, an owner decision (the opener a
    closed row names), the owner's hand (a row nothing opens, a blocker only the owner's hand changes, a row no look
    lap chooses in once looked at), a remote proof (a row with a setting no proof established, or one a look saw change
    records no setting maps) or a remote look. A row no look lap chooses in (never_choose: decision 8), not yet tried
    or greyed, needs a look only until one has opened it ("looked", the private form's) and only where a look lap
    opens it (its opener holds --network): another look settles nothing there, and what is left is the owner's."""
    st = e.get("status")
    if e.get("changed_in_looks"):
        return "remote-proof"
    if st == "needs equipment":
        return "equipment"
    if st == "kit cannot read":
        return "kit"
    if st == "closed by rule":
        return "hand" if (e.get("opener") or ["never"]) == ["never"] or e.get("never_choose") else "decision"
    if e.get("never_choose") and st in ("not yet tried", "greyed in state"):
        return "hand" if e.get("looked") or "--network" not in (e.get("opener") or []) else "remote-look"
    if st == "greyed in state":
        return "hand" if (e.get("blocker") or {}).get("remote") else "remote-look"
    return "remote-proof" if e.get("settings") or e.get("tied") or e.get("through") else "remote-look"


NEXT = {"remote-look": "open it remotely and read what it shows (kit/drive.py --path ... --press right)",
        "remote-proof": "prove its options remotely (kit/prove_run.py --rows ...), or name what a look saw change",
        "hand": "by the owner's hand, a camera download before and after (kit/tools/coverage.py --record)",
        "equipment": "attach the equipment named, then look again remotely",
        "decision": "a dated owner decision naming the row (the opener), then a remote look",
        "kit": "mend the kit (its message is in the private form), then look again"}
COST = {"remote-look": 1, "remote-proof": 2, "kit": 2, "equipment": 3, "decision": 3, "hand": 4}


def _neighbours(led: Ledger) -> dict:
    """{id(top row entry): [unmapped record keys]} of each row whose records are the nearest mapped ones below or
    above an unmapped record (in the file's id order, each area apart): a lead, never a proof."""
    on = {}
    for e in led.rows:
        if len(e["path"]) == 1:
            for k in _pkg()._row_settings(led, e):
                on.setdefault(record_base(k), e)
    out = {}
    for area in ("global", "set"):
        recs = [r for r in led.records if r["key"].startswith(area + ":")]
        mapped = [i for i, r in enumerate(recs) if r["key"] in on]
        for i, r in enumerate(recs):
            if not r["status"].startswith(("unmapped", "changed")):
                continue
            below = max((j for j in mapped if j < i), default=None)
            above = min((j for j in mapped if j > i), default=None)
            for j in (below, above):
                if j is not None:
                    out.setdefault(id(on[recs[j]["key"]]), []).append(r["key"])
    return out


def held_values(led: Ledger, e: dict) -> tuple:
    """(values still to try, values inferred from a shared list) of the settings a row holds itself: placed on that very
    row, or tied to it, never those of a row below it nor those a proof drew through it, whose own rows count them
    (values_left counts them all: a row with any value left below it is never settled)."""
    if getattr(led, "_own_index", None) is None:
        led._own_index = ({o["key"]: o for o in led.options},
                          {s["key"]: s for s in led.src.definition.get("settings") or []})
    opts, by_key = led._own_index
    keys = [k for k in e["settings"] if (by_key.get(k) or {}).get("row") == e["path"]] + e["tied"]
    sts = [st for k in dict.fromkeys(keys) for st in (opts.get(k) or {}).get("values", {}).values()]
    return sum(1 for st in sts if st in LEFT), sts.count(INFERRED)


def todo(led: Ledger, tab: str = None, mode: str = None, needs: str = None) -> list:
    """What is left ([{entry, needs, next, yield, near, left, inferred}]): the rows in TODO statuses, the rows holding
    values still to try themselves (held_values: each value counted once, on the row its setting is placed on, "left";
    "inferred" beside it, whatever the row's own status) and those a look saw change records no setting maps, filtered
    by tab, mode and what the next step needs, sorted by expected yield: the unmapped records next to the row (weighted
    by how the leads class them: a record seen to change counts three), the records a look saw change, whether the row
    has settings, less the cost of the step."""
    near = _neighbours(led)
    leads = {}
    for part in ("live", "sets"):
        for x in (led.src.leads or {}).get(part) or []:
            if isinstance(x, dict) and record_base(x.get("key")):
                leads[record_base(x["key"])] = x.get("cls")
    status_of = {r["key"]: r["status"] for r in led.records}
    out = []
    for e in led.rows:
        left, inferred = held_values(led, e)
        if e["status"] not in TODO and not e.get("changed_in_looks") and not left:
            continue
        if tab and _pkg().plain(e["tab"]) != _pkg().plain(tab):
            continue
        if mode and _pkg().plain(e["mode"]) != _pkg().plain(mode):
            continue
        n = needs_of(e)
        if needs and n != needs:
            continue
        recs = near.get(id(e), []) if len(e["path"]) == 1 else []
        weight = sum(3 if (leads.get(k) not in (None, "NEVER") or status_of.get(k) == "changed, no row attributed")
                     else 1 for k in recs)
        y = weight + 5 * len(e.get("changed_in_looks") or []) + \
            (2 if e.get("settings") or e.get("tied") or e.get("through") else 0) - COST[n]
        out.append({"entry": e, "needs": n, "next": NEXT[n], "yield": y, "near": recs, "left": left,
                    "inferred": inferred})
    out.sort(key=lambda x: (-x["yield"], x["entry"]["order"], [_pkg().plain(p) for p in x["entry"]["path"]]))
    return out


def row_view(led: Ledger, label: str, public: bool = False) -> list:
    """The lines kit/tools/coverage.py --row prints for every entry whose last label is `label`: its place, status,
    class and opener, blocker, equipment, field names, settings, and (unless public) its citations: runs and looks."""
    out = []
    for e in led.rows:
        if not same_label(e["path"][-1], label):
            continue
        out.append(f"{e['mode']} > {e['tab']} > {e['group']} > {' > '.join(e['path'])}: {e['status']}"
                   + (f" (as the first {e['path'][0]!r}, in {e['same_label_as']})" if e.get("same_label_as") else ""))
        if e.get("rule"):
            out.append(f"   rule: {e['rule']}; opens with {', '.join(e.get('opener') or [])}"
                       + ("; no option is ever chosen" if e.get("never_choose") else ""))
        for k in ("blocker", "equipment", "fields", "reason", "placement_missing", "inferred", "values_left",
                  "values_inferred"):
            if e.get(k):
                out.append(f"   {k}: {e[k]}")
        if e.get("confirmed"):
            out.append("   confirmed: a look or a hand check showed no record differ")
        keys = _pkg()._row_settings(led, e)
        if keys:
            out.append(f"   settings: {len(keys)} ({', '.join(keys[:6])}{' ...' if len(keys) > 6 else ''})")
        if public:
            continue
        for c in e.get("cites") or []:
            out.append("   cites: " + ", ".join(f"{k} {v}" for k, v in c.items() if v not in (None, [], "")))
        if e.get("kit_message"):
            out.append(f"   the kit's message: {e['kit_message']}")
        if e.get("changed_in_looks"):
            out.append(f"   a look saw these records change: {', '.join(e['changed_in_looks'])}")
        if e.get("looked"):
            out.append(f"   looked at {e['looked']} time(s)" + (f"; options seen {e['options_seen']}"
                                                                if e.get("options_seen") else ""))
        if e.get("proofs"):
            out.append(f"   proofs: {e['proofs']}")
    return out


# ---------------------------------------------------------------- the evidence each valid proof rests on

def bundles_report(led: Ledger) -> list:
    """Per run folder ({"run", "frames": [backing, not, bytes backing, bytes not], "downloads": [...]}): which of its
    frames (shots/) and downloads (dat/) back a valid proof's bundle and which do not. Nothing is deleted: the basis
    for a later decision of the owner's."""
    root = led.src.run_root
    if root is None or not root.is_dir():
        return []
    back = {}
    for b in led.bundles:
        s = back.setdefault(b["run"], set())
        s |= set(b.get("frames") or [])
        s |= {x.get("file") for x in (b.get("before") or {}, b.get("after") or {}) if x.get("file")}
    out = []
    for d in sorted((p for p in root.iterdir() if p.is_dir()), key=lambda p: p.name):
        row = {"run": d.name}
        for kind, sub, pat in (("frames", "shots", "*.png"), ("downloads", "dat", "*.DAT")):
            n = [0, 0, 0, 0]
            for f in (d / sub).glob(pat) if (d / sub).is_dir() else []:
                i = 0 if f.name in back.get(d.name, set()) else 1
                n[i] += 1
                n[2 + i] += f.stat().st_size
            row[kind] = n
        if any(row["frames"]) or any(row["downloads"]):
            out.append(row)
    return out
