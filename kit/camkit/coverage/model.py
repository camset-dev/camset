"""Coverage status tables, constants, regexes, git state, and looks-file operations."""
import os
import re
import subprocess
from pathlib import Path
import sys

from .. import jsonl, safety

def _pkg():
    return sys.modules[__package__]

FORMAT = 1
# the mode the definition's menu was walked in (pass 1 runs in Stills: runner.SCAN_MODES' first); a setting's
# row_mode names another
MENU_MODE = "Stills"
OTHER_MODE = "Movie"

# ---------------------------------------------------------------- the statuses, in the order of precedence

STATUSES = (
    ("proved", "The definition's proved establishes it: an option's value is one its proof lists and no rule named "
               "from another setting's proof (privately read from the whole proof: chosen on the setting; publicly "
               "from a proof whose setting carries no proved.shared mark), or its setting's scale is proved on one "
               "line (sampled.linear true); a row, when every setting placed on it is proved. A row whose setting has "
               "no row of its own but is tied to it (its proof went through it, or its name is the row's) keeps this "
               "status, flagged placement_missing."),
    ("proved or named from a shared list", "Options only, where a proof is read lean (the public form, or a "
                                           "definition read without its evidence): its setting's proof lists the value "
                                           "and says some of the values it lists were named from another setting's "
                                           "proof (proved.shared), never which, so whether this one was chosen on the "
                                           "setting or inferred is not said; the private form, which reads the proof's "
                                           "names, says which (docs/decisions/0025)."),
    ("proved by hand", "A hand-table fact with hand evidence: the owner set it by hand and the kit diffed the camera's "
                       "downloads before and after (a FRAME_PROOFS entry the definition does not carry yet, or a hand "
                       "look that changed records)."),
    ("sampled", "A number scale proved by samples not on one line (sampled.linear null): its values are derived, not "
                "all chosen (privately those its proof names \"sampled\", publicly those it lists). A row, when every "
                "setting placed on it is proved or sampled, one at least sampled."),
    ("not offered", "Options only: a not_offered mark, the camera's menu never offers the value."),
    ("not in the settings file (Sony)", "Sony's Save/Load exclusion list names the row or a row above it (the camera "
                                        "file's save_load_excluded), or the file's header holds it (header_rows); "
                                        "confirmed when a look or a hand check also showed no record differ."),
    ("information screen", "Opening it shows information only: a look saw a screen of a classified read-only kind (a "
                           "notice) whose field names hold one of safety's address field names or a label outside the "
                           "row's path, and no record differ; or its class is a screen of the camera's addresses or its "
                           "serial number. Its field names are kept, never its values. Taken before an action, so an "
                           "information screen the never-open list counts among actions is one."),
    ("action, nothing to map", "The row acts (safety's action class, a row whose own opening acts on safety's "
                               "acts-on-open list, or a look saw it act) and no setting is placed on it."),
    ("tested, no record changes", "Private only: an option was chosen while the row was active, then a camera download "
                                  "was diffed against the run's start: no record but the volatile ones differed. It "
                                  "cites a look or a proof line; a network row's proof that changed nothing never "
                                  "counts (one of them is the saved option chosen again)."),
    ("needs equipment", "Refused for want of named equipment (a lens with a function ring, a power-zoom lens, a shoe "
                        "accessory, a RAW recorder, a flash): a setting's unproved_reason of kind equipment (public), or "
                        "a look's blocker (private only: which equipment the owner had)."),
    ("no proof possible", "Every setting placed on it is proved or carries an unproved_reason, one at least of another "
                          "kind than equipment (state, camera_only, not_on_camera, network, unknown): the reason says "
                          "why no menu choice proves it. An option also where the hand tables' UNPROVED gives a setting "
                          "a proof reached such a reason: its values the proof does not list, which no menu choice "
                          "writes (a fact of the model: the a1 II's Base Look copies, which only Camera Settings Reset "
                          "writes)."),
    ("inferred from a shared list", "Options only, private only, never proved: no proof chose the value on this "
                                    "setting, and the definition's writer named it from another setting's proof (a "
                                    "shared list: a picker's slots, one array's elements, a hold and its live setting, "
                                    "a copy; the whole proof's name source \"derived\", camkit.definitions.inferred, "
                                    "docs/decisions/0025); or, on a view-only readout the camera writes, a proof chose "
                                    "the value on the setting of its row whose codes it holds (readout_follows). It "
                                    "takes the place of greyed in state, closed by rule or not "
                                    "yet tried, whose citations the private form keeps beside the setting of its shared "
                                    "list it was proved on, where the ledger's own grouping finds one "
                                    "(kit/tools/coverage.py --shared, which also says where that list's own proof "
                                    "lines do not bear the writer out)."),
    ("greyed in state", "Greyed or refused by a notice. Public only from the definition's inactive_when (inferred: "
                        "inactive_when, the blocker the row it names); privately also from a look line, a crawl row, a "
                        "proof or failure line, or the latest page scan's greyed flag, the blocker the row (and option) "
                        "the notice names, equipment or a remote session open."),
    ("kit cannot read", "Private only: opened or tried, but the kit failed in a way it fails again until the kit "
                        "changes (an unknown screen, no response to Right); the kit's message is kept. A lost row, an "
                        "error or a walk cut short is retried, never this. A kit issue, never a camera fact."),
    ("closed by rule", "camkit.safety.never_open names it, a look lap does not open it (camkit.safety."
                       "look_lap_refused: what OWNER_NEVER names and the Screen Reader, never; a row whose opening acts, "
                       "the owner's own run each time; a format, a delete or a reset, whose first open on a body is the "
                       "owner's own run), and nothing above applies; its class and what opens it today (--network, "
                       "--owner, --allow, an approved motion decision, or never) are kept. Another never-open row is "
                       "not yet tried: a look lap opens it."),
    ("not yet tried", "None of the above."),
)
STATUS_NAMES = tuple(n for n, _ in STATUSES)
RANK = {n: i for i, n in enumerate(STATUS_NAMES)}
# a value the writer named from another setting's proof that no proof chose on its own (camkit.definitions.inferred),
# and the statuses it takes the place of
INFERRED = "inferred from a shared list"
INFERABLE = ("greyed in state", "closed by rule", "not yet tried")
# a value a proof read lean lists, whose setting says some of its listed values were named from another setting's
# proof (proved.shared): proved or inferred, the lean proof does not say which
PROVED_OR_SHARED = "proved or named from a shared list"
# how many values a setting's own record shows as its shared list names them, below which kit/tools/coverage.py
# --shared says the list's own proof lines do not bear the writer's inference out (it decides nothing)
SHARED_OWN = 2
# what settled() counts settled (a run given --skip-settled leaves it out): an answer that holds whatever the camera's
# state, on a row with no value still to try (values_left)
SETTLED = frozenset(("proved", PROVED_OR_SHARED, "proved by hand", "not offered",
                     "not in the settings file (Sony)", "information screen", "action, nothing to map",
                     "tested, no record changes", "no proof possible", INFERRED))
# what kit/tools/coverage.py --todo lists, with the next step each needs (and every row with values_left)
TODO = ("needs equipment", "greyed in state", "kit cannot read", "closed by rule", "not yet tried")
# the statuses of a setting's value still to try: values_left counts them on a row, and such a row is never settled
LEFT = ("greyed in state", "kit cannot read", "not yet tried")
# what the public form never holds (public_problems refuses it there): a state seen, a kit's failure, an inference
# from the proof lines (the public build has none)
NEVER_PUBLIC = ("tested, no record changes", "kit cannot read", INFERRED)

RECORD_STATUSES = (
    ("proved", "Every setting on the record is proved (an element no proof can reach, with its unproved_reason, "
               "aside)."),
    ("partly named", "Byte fields (key@offset) or array elements (key[i]) of the record are named, fewer bytes than the "
                     "record holds."),
    ("named, no proof possible", "Every setting on it carries an unproved_reason (its kind is kept)."),
    ("named, not proved", "A setting on it has neither a proof nor a reason."),
    ("changed, no row attributed", "Private: no setting covers it, and the camera's downloads were seen to change it "
                                   "(the leads, a proof's diff, a look, pass 2's \"new\", an accepted ruling)."),
    ("unmapped, never seen to change", "Private: no setting covers it, and it held one value in every camera-written "
                                       "download the leads examined."),
    ("unmapped, not examined", "Private: no setting covers it, and nothing examined its variation."),
)
RECORD_NAMES = tuple(n for n, _ in RECORD_STATUSES)
# the public form merges the last three: whether a record varied is the owner's evidence
# what the public form's "unmapped" says of a record, true of every one of them whether it ever changed or not: which
# changed stays in this private build (docs/decisions/0027); in the public form's about and the counts the tool prints
UNMAPPED_MEANS = ("no setting covers the record: the mapping found no menu row that changes it, so it does not know "
                  "what the record holds, and a change to it is not proved on the camera")
PUBLIC_RECORD = {"changed, no row attributed": "unmapped", "unmapped, never seen to change": "unmapped",
                 "unmapped, not examined": "unmapped"}
PUBLIC_RECORD_NAMES = RECORD_NAMES[:4] + ("unmapped",)

# ---------------------------------------------------------------- the proof-validity rule

PROOF_VALIDITY = (
    ("a", True, "the diff is the row's own: the records the proof changed, beyond the camera's volatile ones, are all "
                "records of settings placed on the row (or their copies), and there is one at least. The proof that "
                "chooses the saved option again (an attempt's last) changes nothing by design: its value is the start "
                "file's, inferred, so it is never valid (\"inferred\")"),
    ("b", True, "two INDEPENDENT readings recorded in the proof name the option alike, compared whole (camkit.match."
                "same, never a part of one in the other): the OCR reading under the cursor (\"shown\") and the vision "
                "reader's (\"vlm\"), or two OCR engines' votes. pass 1's map label does not count: the prover matched "
                "it itself before choosing. A proof with one reading says so"),
    ("c", True, "across the row (and its context), every option proved writes a different value into the records of "
                "the row's own settings (a side effect on another record never makes two options look distinct), and "
                "as many options are proved as the camera's walked list offers where pass 1's map holds that list"),
    ("d", False, "a round trip: the attempt finished, its last proof (the saved option chosen again) changing nothing"),
)
REQUIRED = tuple(k for k, req, _ in PROOF_VALIDITY if req)

# ---------------------------------------------------------------- the looks file (recorded)

LOOK_BY = ("drive", "crawl", "prove", "hand")
LOOK_DID = ("open", "choose", "act", "lap")
# retract: kit/tools/coverage.py --record --result retract, the latest look of its (row, did, option), says nothing
LOOK_RESULTS = ("no_change", "changed", "refused", "greyed", "kit_failed", "not_reached", "acted", "looked", "retract")
LOOK_KEYS = ("t", "run", "kit", "by", "mode", "tab", "group", "path", "option", "did", "screen", "result", "blocker",
             "fields", "options", "kit_message", "decision", "start_sha256", "end_sha256", "records_changed", "note")
LOOK_REQUIRED = ("t", "by", "path", "did", "result")
BLOCKER_KEYS = ("row", "option", "equipment", "remote")
RECORD_KEY = re.compile(r"^(global|set(\d+)?):0x[0-9a-f]{4}$")
SHA = re.compile(r"^[0-9a-f]{64}$")
# keys the public form never holds, at any depth (kit/tools/check_public.py refuses them there): runs, days, kit
# commits, hashes, frames, citations, what was current or held, values, addresses
PRIVATE_KEYS = frozenset({"t", "run", "runs", "date", "day", "kit", "kit_commit", "commit", "sha256", "start_sha256",
                          "end_sha256", "before", "after", "frame", "frames", "chosen_frame", "row_frame", "dat",
                          "base", "bundle", "bundles", "cites", "cite", "line", "current", "held", "saved", "state",
                          "value", "address", "addresses", "text", "shown", "vlm", "kit_message", "records_changed",
                          "changed_in_looks", "looked", "validity", "proofs", "decision", "by", "note"})
# in any text of the public form: a kit commit or a hash (seven hex digits or more), a date (also one a time follows),
# a run's folder
HEX_RUN = re.compile(r"[0-9a-fA-F]{7,}")
DATE = re.compile(r"\b20\d\d-\d\d-\d\d(?:\b|T)")
RUN_FOLDER = re.compile(r"runs[/\\]")
NEEDS = ("remote-look", "remote-proof", "hand", "equipment", "decision", "kit")
# the equipment a notice or a reason names (safety.NOTICE_EQUIPMENT, beside safety's notice shapes: Sony's wording is a
# camera fact, docs/decisions/0020), and what the public form says where the reason names none of them
EQUIPMENT_NAMES = tuple(dict.fromkeys(n for _, n in safety.NOTICE_EQUIPMENT)) + ("named in its setting's reason",)
REMOTE = "a remote session open"
# the classified screen kinds nothing is chosen on (camkit.screen's notice; "info" for a kind the kit may yet tell):
# only a look at one of them makes an information screen. Never "unknown" (the kit failed to classify it) nor "fields"
# (an editor of number fields)
INFO_KINDS = frozenset({"notice", "info"})
# the kinds whose text a look reads field names from (safety.screen_fields): the information kinds, and the screens a
# private look keeps as field names alone
FIELD_KINDS = INFO_KINDS | {"unknown", "fields"}
# a byte field of a record ("<record>@<offset>": an offset into the record's bytes) is two bytes, little-endian, as the
# editor reads one; the setting's size and count are its record's
FIELD_BYTES = 2
# the kit's failures that come again until the kit changes (camkit.crawl.visit_row's outcomes, a drive look's, a
# prover's): only they make "kit cannot read"; every other failure (lost, error, a walk or a submenu cut short, no label
# read, a run that did not finish or reach the row) is not_reached, tried again by any run
KIT_DETERMINISTIC = re.compile(r"^(unknown screen|no response to right)", re.I)
KIT_TRANSIENT = re.compile(r"^(lost|incomplete|error|submenu: |skipped: no label read)", re.I)
# a crawl row a --skip-settled run left out: its outcome starts so (camkit.crawl writes "skipped: <CrawlGate.skip's>")
CRAWL_SKIPPED = "skipped: settled"


def refused_notice(outcome) -> bool:
    """Whether a crawl row's outcome is a notice that stopped the row (camkit.crawl's "notice", and "notice (named, not
    passed: ...)" where --info-ok named it and it was not passed): greyed; never "notice passed: ...", whose screen
    behind the notice was reached (looked at)."""
    out = str(outcome or "")
    return out.startswith("notice") and not out.startswith("notice passed")


# ---------------------------------------------------------------- where the files are

def looks_dir() -> Path:
    """The folder holding each camera's private ledger files: private/evidence/ (definitions.EVIDENCE_DIR), or
    CAMSET_LOOKS_DIR (the tests point it at a folder of their own, so no test writes the mapper's evidence)."""
    env = os.environ.get("CAMSET_LOOKS_DIR")
    return Path(env) if env else _pkg().definitions.EVIDENCE_DIR


def looks_file(camera: str) -> Path:
    return looks_dir() / camera / f"looks_{camera}.jsonl"


def private_file(camera: str) -> Path:
    return looks_dir() / camera / f"coverage_{camera}.json"


def leads_file(camera: str) -> Path:
    return looks_dir() / camera / f"leads_{camera}.json"


def seen_file(camera: str, data_dir: Path = None) -> Path:
    """The camera's seen file, data/<model>_fw<fw>/seen_<model>_fw<fw>.json: the allow-listed facts its looks
    established (ALLOWED), the one part of the public form no public source gives (schemas/coverage-seen.schema.json)."""
    return (Path(data_dir) if data_dir is not None else _pkg().definitions.data_dir(camera)) / f"seen_{camera}.json"


SCHEMA_REF = "../../schemas/coverage.schema.json"
SEEN_SCHEMA_REF = "../../schemas/coverage-seen.schema.json"


# ---------------------------------------------------------------- the kit's commit

_COMMIT = {}


def _git(*args) -> str | None:
    try:
        out = subprocess.run(["git", "-C", str(_pkg().ROOT), *args], capture_output=True, text=True, encoding="utf-8", timeout=10)
    except (OSError, subprocess.SubprocessError):
        return None
    return out.stdout.strip() if out.returncode == 0 else None


def _kit_dirty() -> bool | None:
    """Whether kit/ holds changes no commit has (git status --porcelain -- kit, taking no lock on the index), None where
    git cannot tell."""
    out = _pkg()._git("--no-optional-locks", "status", "--porcelain", "--", "kit")
    return None if out is None else bool(out)


def kit_commit() -> str | None:
    """The kit's commit (git's short hash of HEAD, "+dirty" after it while kit/ holds uncommitted changes, so no later
    run takes the look for one of that commit's), or None where git cannot tell; read once a process."""
    if "head" not in _pkg()._COMMIT:
        head = _pkg()._git("rev-parse", "--short=7", "HEAD")
        _pkg()._COMMIT["head"] = f"{head}+dirty" if head and _kit_dirty() else head
    return _pkg()._COMMIT["head"]


def kit_newer(than: str | None) -> bool | None:
    """Whether the kit's commit now is newer than `than` (a look's): True when `than` is an ancestor of HEAD and not
    HEAD, False when it is HEAD and kit/ holds no uncommitted change, None when it cannot be told (no commit recorded,
    no git, unrelated commits, a look made on a changed tree, or kit/ changed now: an uncommitted fix may mend it)."""
    if not than or str(than).endswith("+dirty") or _kit_dirty() is not False:
        return None
    head = _pkg()._git("rev-parse", "HEAD")
    old = _pkg()._git("rev-parse", f"{than}^{{commit}}")
    if not head or not old:
        return None
    if head == old:
        return False
    try:
        r = subprocess.run(["git", "-C", str(_pkg().ROOT), "merge-base", "--is-ancestor", old, head], capture_output=True,
                           timeout=10)
    except (OSError, subprocess.SubprocessError):
        return None
    return True if r.returncode == 0 else None


# ---------------------------------------------------------------- writing a look

def now() -> str:
    import datetime
    return datetime.datetime.now().replace(microsecond=0).isoformat()


def look_problems(entry) -> list:
    """Why a look line is not one the looks file holds, in words; [] for one it does (schemas/looks.schema.json says
    the same): its keys LOOK_KEYS, those of LOOK_REQUIRED there, `by`, `did` and `result` of their lists, the path
    labels words, records_changed record keys only and fields words only: never a value."""
    if not isinstance(entry, dict):
        return ["not an object"]
    out = [f"the key {k!r}" for k in entry if k not in LOOK_KEYS]
    out += [f"no {k!r}" for k in LOOK_REQUIRED if k not in entry]
    for k, allowed in (("by", LOOK_BY), ("did", LOOK_DID), ("result", LOOK_RESULTS)):
        if k in entry and entry[k] not in allowed:
            out.append(f"{k} {entry[k]!r} (one of {', '.join(allowed)})")
    if "path" in entry and not (isinstance(entry["path"], list) and all(isinstance(x, str) for x in entry["path"])):
        out.append("path is not a list of labels")
    for k in ("fields", "options"):
        if k in entry and not (isinstance(entry[k], list) and all(isinstance(x, str) for x in entry[k])):
            out.append(f"{k} is not a list of words")
    rc = entry.get("records_changed", [])
    if not (isinstance(rc, list) and all(isinstance(x, str) and RECORD_KEY.match(x) for x in rc)):
        out.append("records_changed holds something other than record keys")
    b = entry.get("blocker")
    if b is not None and not (isinstance(b, dict) and all(k in BLOCKER_KEYS for k in b)):
        out.append("blocker is not {row, option, equipment, remote}")
    for k in ("start_sha256", "end_sha256"):
        if entry.get(k) is not None and not (isinstance(entry[k], str) and SHA.match(entry[k])):
            out.append(f"{k} is not a SHA-256")
    for k in ("t", "run", "kit", "mode", "tab", "group", "option", "screen", "kit_message", "decision", "note"):
        if entry.get(k) is not None and not isinstance(entry[k], str):
            out.append(f"{k} is not words")
    if entry.get("result") == "retract" and (entry.get("records_changed") or entry.get("fields")):
        out.append("a retraction holds no records or fields")
    return out


def append_look(camera: str, entry: dict, private: bool = False, say=None) -> bool:
    """One look added to the camera's looks file (looks_file), never breaking the run that writes it: a line that is
    not one (look_problems) or a write that fails is said in one line and False returned, the run going on with its
    exit status as it was. On a private run (--network, --owner, an address screen) the file and its folder are made
    owner-only (0600, 0700) on POSIX; the line holds what the run itself keeps (safety.kept_screen's field names and
    option names), never a value."""
    say = say or (lambda m: print(m, file=sys.stderr, flush=True))
    try:
        entry = {k: v for k, v in entry.items() if v is not None or k in LOOK_REQUIRED}
        why = look_problems(entry)
        if why:
            say(f"coverage: the look for {' > '.join(entry.get('path') or [])!r} was not recorded ({'; '.join(why[:3])})")
            return False
        p = _pkg().looks_file(camera)
        p.parent.mkdir(parents=True, exist_ok=True)
        jsonl.append(p, entry)
        if private and os.name != "nt":
            os.chmod(p.parent, 0o700)
            os.chmod(p, 0o600)
        return True
    except Exception as e:          # noqa: BLE001 (a look that cannot be written never stops a run)
        say(f"coverage: the look could not be recorded ({type(e).__name__}: {e}); the run goes on")
        return False


def read_looks(camera: str = None, path: Path = None) -> list:
    """[(line number, look)] of the camera's looks file; [] when there is none. A line that is not a look is left out."""
    p = Path(path) if path is not None else _pkg().looks_file(camera)
    try:
        lines = jsonl.read(p, bad="skip")
    except (OSError, ValueError):
        return []
    return [(i + 1, x) for i, x in enumerate(lines) if not look_problems(x)]


def latest_looks(looks: list) -> list:
    """[(line, look)] the ledger reads of the looks file: per (row, mode, did, option) the LATEST look alone (the file
    is in the order the looks were made), so a look made since corrects one before it, and a retraction (result
    "retract") leaves nothing; a crawl's lap lines pass through. Rows by their labels compared plain; a look in one
    shooting mode never hides one in another (Shoe Audio Set.: greyed in Movie for want of a shoe audio accessory, in
    S&Q by the Shoot Mode), and a look or a retraction that names no mode stands for every mode (_last_looks)."""
    last, laps = _last_looks(looks)
    out = [x for x in last.values() if x[1].get("result") != "retract"] + laps
    return sorted(out, key=lambda x: x[0])


def _look_key(lk: dict) -> tuple:
    """A look's (row, mode, did, option), the row by its labels compared plain, the mode as the look names it (None for
    none): the key latest_looks keeps one look of."""
    return (tuple(_pkg().plain(p) for p in lk.get("path") or []), lk.get("mode") or None, lk.get("did"),
            _pkg().plain(lk.get("option") or ""))


def _last_looks(looks: list) -> tuple:
    """({(row, mode, did, option): (line, look)} the latest look of each, a retraction included, [(line, lap)]). Looks
    of one row in two shooting modes stand side by side; one that names no mode (a retraction, a look recorded without
    one) takes the place of the row's looks in every mode, and a later look in any mode takes the place of it. A look
    that did not reach the row (not_reached: an unfinished run, a lost row) never takes the place of an earlier look
    that did: it says nothing of the row."""
    last, laps = {}, []
    for line, lk in looks:
        if lk.get("did") == "lap":
            laps.append((line, lk))
            continue
        k = _look_key(lk)
        rest = (k[0], k[2], k[3])
        over = [x for x in last if (x[0], x[2], x[3]) == rest and (k[1] is None or x[1] in (None, k[1]))]
        if lk.get("result") == "not_reached" and any(last[x][1].get("result") != "not_reached" for x in over):
            continue
        for x in over:
            del last[x]
        last[k] = (line, lk)
    return last, laps


def hidden_changes(looks: list) -> list:
    """[(line, look)] of the looks that saw records change and that latest_looks leaves out, a later look of the same
    row, did and option standing in their place: what a look saw change stays seen when a later one changed nothing or
    other records (the a1 II's Bracket Type looks, all with no option, of which the last, changing 0x13f9, hid the two
    that changed 0x13f3 and 0x13f5). A retraction withdraws its key's looks before it; a lap is no row's."""
    last, _laps = _last_looks(looks)
    kept = {line for line, _lk in last.values()}
    since = {}                      # the latest retraction of each (row, mode, did, option); mode None: every mode
    for line, lk in looks:
        if lk.get("did") != "lap" and lk.get("result") == "retract":
            since[_look_key(lk)] = line

    def withdrawn(line, lk):
        k = _look_key(lk)
        return line < max(since.get((k[0], None, k[2], k[3]), 0), since.get(k, 0) if k[1] else 0)
    return [(line, lk) for line, lk in looks if lk.get("did") != "lap" and line not in kept
            and lk.get("result") != "retract" and lk.get("records_changed") and not withdrawn(line, lk)]


def retracted(looks: list) -> list:
    """[(row labels compared plain, did)] of the looks file's retractions that stand (each the latest of its key)."""
    return [(row, did) for row, _mode, did in retractions(looks)]


def retractions(looks: list) -> list:
    """[(row labels compared plain, mode, did)] of the looks file's retractions that stand, each with the mode it names
    (None: every mode)."""
    last, _laps = _last_looks(looks)
    return [(k[0], k[1], k[2]) for k, (_line, lk) in last.items() if lk.get("result") == "retract"]


