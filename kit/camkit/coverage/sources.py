"""Ledger input sources loading, caching, and label/setting helpers."""
import json
import re
from pathlib import Path
import sys

from .. import definitions, jsonl, match, paths, placement, safety
from .model import (
    leads_file,
    looks_dir,
    read_looks,
)

def _pkg():
    return sys.modules[__package__]

# ---------------------------------------------------------------- the sources

def _read_json(p) -> dict | list | None:
    try:
        return json.loads(Path(p).read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return None


def _fingerprint(p) -> tuple | None:
    try:
        st = Path(p).stat()
        return (st.st_size, st.st_mtime_ns)
    except OSError:
        return None


class Sources:
    """Everything a ledger is generated from (load_sources), each source as read; the private ones empty where the
    computer holds none (a fresh clone, CI, public=True)."""

    def __init__(self, camera: str):
        self.camera = camera
        self.definition = {}
        self.hand = {}
        self.hand_proved = {}       # HAND_PROOFS private proved values per key: {key: set[int]}
        self.camera_file = {}
        self.help_rows = []
        self.looks = []             # [(line, look)]
        self.crawls = []            # [(run, line, row)] (rows.jsonl)
        self.page_models = {}       # mode -> (run, model)
        self.proofs = []            # [(run, line, proof)]
        self.failures = []          # [(run, line, failure)]
        self.attempts = set()       # finished attempt ids
        self.report_new = set()     # record keys pass 2's report calls "new"
        self.accepted_new = set()
        self.downloads = []         # downloads.jsonl entries
        self.maps = {}              # (path tuple) -> number of options pass 1's map walked
        self.field_maps = {}        # (path tuple, field idx) -> number of options pass 1's map walked for that field
        self.records = {}           # "global:0x...." / "set:0x...." -> (size, count) of the file the records come from
        self.records_from = ""
        self.latest = None          # the latest camera download's path
        self.leads = None
        self.run_root = None
        self.fingerprints = {}
        self.private = False
        self.given = {}             # load_sources' stand-ins (definition, data_dir, records): the public build's too
        self.looks_present = False  # whether the looks file is on this computer (else the seen file's facts alone)
        # the public build's: the allow-listed facts (ALLOWED), the seen file's (read_seen), with the looks' own where
        # the private build has them (public_ledger)
        self.allowed = []


def records_of(path) -> dict:
    """{record key: (size, count)} of a settings file: section 0's as "global:0x....", the memory sets' (one layout)
    as "set:0x...."."""
    from .. import camset
    cs = camset.read(path)
    out = {}
    for s, sec in enumerate(cs.sections):
        area = "global" if s == 0 else "set"
        if s > 1:
            continue
        for rid, r in sec.items():
            out[f"{area}:0x{rid:04x}"] = (r.size, r.count)
    return out


def load_sources(camera: str, *, public: bool = False, definition: Path = None, data_dir: Path = None,
                 runs_root: Path = None, looks: Path = None, leads: Path = None, records: dict = None,
                 allowed: list = None) -> Sources:
    """The sources of the camera's ledger. public=True reads the public ones alone (the definition without its
    evidence, data/, safety.py), as a fresh clone has them, with the allow-listed facts `allowed`, else the seen file's
    (read_seen). The paths stand in for the camera's own (a made-up camera in the tests): the definition file, its data
    folder, its runs' folder, its looks file and its leads file; `records` stands in for the file's record ids ({key:
    (size, count)})."""
    src = Sources(camera)
    src.given = {"definition": definition, "data_dir": data_dir, "records": records}
    dpath = Path(definition) if definition is not None else _pkg().definitions.path(camera)
    src.definition = _pkg().definitions.load(dpath, evidence=not public) if dpath.exists() else {}
    ddir = Path(data_dir) if data_dir is not None else _pkg().definitions.data_dir(camera)
    src.hand = _read_json(ddir / f"hand_tables_{camera}.json") or {}
    src.camera_file = _read_json(ddir / f"camera_{camera}.json") or src.definition.get("camera") or {}
    hg = ddir / f"help_guide_menu_{camera}.jsonl"
    try:
        src.help_rows = jsonl.read(hg, bad="skip")
    except (OSError, ValueError):
        src.help_rows = []
    src.fingerprints = {"definition": _fingerprint(dpath), "hand": _fingerprint(ddir / f"hand_tables_{camera}.json"),
                        "camera": _fingerprint(ddir / f"camera_{camera}.json")}
    src.paths = {"definition": dpath, "hand": ddir / f"hand_tables_{camera}.json",
                 "camera": ddir / f"camera_{camera}.json"}
    if records is not None:
        src.records, src.records_from = dict(records), "given"
    if public:
        src.allowed = list(allowed) if allowed is not None else _pkg().read_seen(camera, ddir)
    else:
        src.private = True
        hand_p = _pkg().definitions.evidence_path(dpath).with_name(f"{camera}.hand.json")
        if not hand_p.exists():
            alt = _pkg().definitions.EVIDENCE_DIR / f"{camera}.hand.json"
            if alt.exists():
                hand_p = alt
        src.fingerprints["hand_evidence"] = _fingerprint(hand_p)
        src.paths["hand_evidence"] = hand_p
        if hand_p.exists():
            he = _read_json(hand_p)
            if isinstance(he, dict) and he.get("camera") == camera:
                tabs = he.get("tables") or {}
                fp_ev = tabs.get("HAND_PROOFS") or {}
                public_fp = src.hand.get("HAND_PROOFS") or {}
                for k, entry in fp_ev.items():
                    if k in public_fp and isinstance(entry, dict) and isinstance(entry.get("proved"), list) and entry["proved"]:
                        src.hand_proved[k] = set(entry["proved"])
        lpath = Path(looks) if looks is not None else _pkg().looks_file(camera)
        src.looks_present = lpath.exists()
        src.looks = read_looks(path=lpath)
        root = Path(runs_root) if runs_root is not None else paths.runs_top() / camera
        src.run_root = root
        if root.is_dir():
            _load_runs(src, root)
        accepted = _read_json(looks_dir() / camera / f"accepted_{camera}.json") \
            if looks is None else _read_json(Path(looks).parent / f"accepted_{camera}.json")
        src.accepted_new = _new_keys(accepted, accepted=True)
        lp = Path(leads) if leads is not None else (leads_file(camera) if looks is None
                                                     else Path(looks).parent / f"leads_{camera}.json")
        src.leads = _read_json(lp) if lp.exists() else None
    if not src.records:
        sample = _pkg().definitions.sample(src.definition, dpath) if src.definition else None
        for p, what in ((src.latest, "the latest download"), (sample, "the definition's sample")):
            if p is not None and Path(p).exists():
                try:
                    src.records, src.records_from = records_of(p), what
                    break
                except (OSError, ValueError):
                    continue
    return src


def _new_keys(doc, accepted: bool = False) -> set:
    """The record keys a report (or the accepted rulings) calls "new" (seen to change, no setting), found wherever
    they sit in the file: {"records": {key: {"verdict": "new"}}}, or an accepted entry {"kind": "new", "key"}."""
    out = set()

    def walk(x):
        if isinstance(x, dict):
            if accepted and x.get("kind") == "new" and isinstance(x.get("key"), str):
                out.add(x["key"])
            recs = x.get("records")
            if isinstance(recs, dict):
                for k, v in recs.items():
                    if isinstance(v, dict) and v.get("verdict") == "new":
                        out.add(k)
            for v in x.values():
                walk(v)
        elif isinstance(x, list):
            for v in x:
                walk(v)
    walk(doc)
    return {record_base(k) for k in out if record_base(k)}


def _jsonl(p) -> list:
    try:
        return jsonl.read(p, bad="skip")
    except (OSError, ValueError):
        return []


def _recorded_mode(scan) -> str | None:
    """The shooting mode a page scan recorded (runner.recorded_mode, as runner.SCAN_MODES spell it), None for none."""
    try:
        import runner
        return runner.recorded_mode(scan)
    except (Exception, SystemExit):     # noqa: BLE001 (kit/ not importable here: the scan names no mode)
        return None


def _load_runs(src: Sources, root: Path) -> None:
    """The run folders' logs (rows.jsonl, proofs.jsonl, failures.jsonl, attempts.jsonl), the latest page model of each
    mode, pass 2's report, pass 1's map, the downloads manifest and the latest download."""
    for d in sorted((p for p in root.iterdir() if p.is_dir()), key=lambda p: p.name):
        for i, r in enumerate(_jsonl(d / "rows.jsonl")):
            src.crawls.append((d.name, i + 1, r))
        for i, r in enumerate(_jsonl(d / "proofs.jsonl")):
            src.proofs.append((d.name, i + 1, r))
        for i, r in enumerate(_jsonl(d / "failures.jsonl")):
            src.failures.append((d.name, i + 1, r))
        src.attempts |= {x.get("attempt") for x in _jsonl(d / "attempts.jsonl") if x.get("complete")}
        model = d / "model.json"
        if model.exists():
            mode = _recorded_mode(d)
            if mode:
                have = src.page_models.get(mode)
                stamp = model.stat().st_mtime_ns
                if have is None or stamp > have[2]:
                    doc = _read_json(model)
                    if isinstance(doc, list):
                        src.page_models[mode] = (d.name, doc, stamp)
        if (d / "report.json").exists() and d.name.endswith("pass2"):
            src.report_new |= _new_keys(_read_json(d / "report.json"))
        if (d / "map_all.json").exists():
            for r in (_read_json(d / "map_all.json") or {}).get("rows") or []:
                if isinstance(r, dict) and isinstance(r.get("path"), list):
                    n = len({json.dumps(o.get("index")) for o in r.get("options") or [] if isinstance(o, dict)})   # a panel's index is a list
                    if n and r.get("wrapped", True) is not False:
                        src.maps[tuple(r["path"])] = n
                    if r.get("kind") == "fields" and r.get("wrapped", True) is not False:
                        by_field = {}
                        for o in r.get("options") or []:
                            idx = o.get("index") if isinstance(o, dict) else None
                            if isinstance(idx, list) and idx:
                                by_field.setdefault(idx[0], set()).add(json.dumps(idx))
                        for f_idx, idxs in by_field.items():
                            if idxs:
                                src.field_maps[(tuple(r["path"]), f_idx)] = len(idxs)
    src.downloads = _jsonl(root / "downloads.jsonl")
    for e in reversed(src.downloads):
        p = root / str(e.get("path", ""))
        if p.exists():
            src.latest = p
            break


# ---------------------------------------------------------------- keys and labels

def record_base(key) -> str | None:
    """A setting's or a change's key as its record's: "global:0x05af[6]" and "global:0x018c@45" give "global:0x05af"
    and "global:0x018c"; "set3:0x0180" gives "set:0x0180"."""
    m = re.match(r"^(global|set)\d*:(0x[0-9a-f]{4})", str(key or ""))
    return f"{m.group(1)}:{m.group(2)}" if m else None


def proof_subscope(p: dict) -> tuple | None:
    """Sub-row identifier for multi-control proofs that reuse option indices within one menu path."""
    kind = p.get("kind")
    idx = p.get("index")
    sub = None
    if kind == "table":
        sub = ("table", p.get("nth") or 0, p.get("option"), p.get("cell"))
    elif kind == "fields":
        sub = ("fields", idx[0] if isinstance(idx, list) and idx else None)
    elif kind == "look":
        sub = ("look", p.get("option"), p.get("param"))
    elif kind == "wbgrid":
        sub = ("wbgrid", p.get("option"), idx[1] if isinstance(idx, list) and len(idx) >= 2 else None)
    elif kind in ("axis", "lookbase"):
        sub = (kind, p.get("option"))
    untick = True if p.get("untick") else None
    if sub is None and untick is None:
        return None
    return (sub, untick)


# the labels' folds and comparisons memoised while a build runs (build: {function: {arguments: result}}, else None):
# a build folds the same labels about a million times (1,641 distinct strings and 65,920 pairs on the a1 II,
# ), and the folds themselves (camkit.safety, camkit.match) stay uncached, as the guards use them
_MEMO = None


def _memo(fn, *args):
    """fn(*args), from this build's memo when it is there (_MEMO): `fn` is a pure fold or comparison of labels."""
    memo = _pkg()._MEMO
    if memo is None:
        return fn(*args)
    table = memo.setdefault(fn, {})
    try:
        return table[args]
    except KeyError:
        got = table[args] = fn(*args)
        return got
    except TypeError:                   # an argument that cannot be a key: not memoised
        return fn(*args)


def _same(a, b) -> bool:
    """camkit.match.same(a, b), memoised for the build (_memo)."""
    return _pkg()._memo(match.same, a, b)


def plain(text) -> str:
    """A label as the ledger compares it: safety.plain's (folded, the signs an icon reads as left out, case and spacing
    aside), and "" for none."""
    return _pkg()._memo(safety.plain, str(text or ""))


def same_label(a, b) -> bool:
    """Two labels of one row: camkit.match.same's (an OCR slip aside, digits and short words exact), or one the other
    cut short ("Face Priority in Mul...", a page model's), which match.same does not take. A proof path's "#n", which
    names the n-th of the rows bearing a label (camkit.placement.nth: "Recording Media#1"), is read as placement reads
    it: the label alone, and two labels naming different places are never one row's."""
    (x, i), (y, j) = placement.nth(str(a or "")), placement.nth(str(b or ""))
    if i is not None and j is not None and i != j:
        return False
    return _pkg()._memo(_same_label, x, y)


def _same_label(a, b) -> bool:
    x, y = _pkg().plain(a), _pkg().plain(b)
    if not x or not y:
        return False
    # match.same takes no pair this far apart in length (its ratio of 0.85 needs three quarters): asked of the others
    if x == y or (min(len(x), len(y)) >= 0.7 * max(len(x), len(y)) and _same(a, b)):
        return True
    x, y = (" ".join(str(t or "").casefold().split()) for t in (a, b))
    return any(p.endswith("...") and len(p) > 3 and q.startswith(p[:-3]) for p, q in ((x, y), (y, x)))


def setting_state(s: dict, doc_tier: str | None = None) -> str | None:
    """A setting's own status: proved, sampled (a scale off its line), needs equipment, no proof possible, or None
    (named, not proved). Settings marked unverified (Draft extraction) are treated as not yet camera-proved."""
    p = s.get("proved")
    if definitions.is_camera_proved_setting(s, doc_tier):
        if "sampled" in p and (p.get("sampled") or {}).get("linear") is not True:
            return "sampled"
        return "proved"
    r = s.get("unproved_reason")
    if isinstance(r, dict):
        return "needs equipment" if r.get("kind") == "equipment" else "no proof possible"
    return None


def rule_class(label: str) -> str | None:
    """The class of camkit.safety's never-open list a row's label is of, in the words the ledger keeps, or None (the
    row is open): action, card action, credentials, identity/by hand, sound/light (by hand), motion, network setting,
    address screen."""
    why = safety.never_open(label)
    if not why:
        return None
    if why.startswith("action:"):
        return "card action" if re.search(r"\b(format|delete)\b", label, re.I) else "action"
    if why.startswith("credentials:"):
        return "credentials"
    if why.startswith("by hand only:"):
        return "identity/by hand" if safety.identity_row(label) else "sound/light (by hand)"
    if why.startswith(safety.MOTION):
        return "motion"
    return "address screen" if safety.address_screen(label) else "network setting"


def openers(label: str) -> list:
    """What opens a never-open row under today's code: --network (a look lap, docs/decisions/0024: every row
    safety.look_lap_refused lets open on a body with no records, so never a format, a delete or a reset, whose first open
    is the owner's own run; or a dated network decision: safety.lift_class), --owner (a dated owner decision,
    kit/drive.py: safety.owner_class), --allow (a run's own allowance: safety.allow_refused), motion (an approved_rows
    decision: safety.owner_may_approve), or never."""
    why = safety.never_open(label)
    if not why:
        return []
    out = []
    if safety.lift_class(label) or not safety.look_lap_refused(label, False):
        out.append("--network")
    if safety.owner_class(label):
        out.append("--owner")
    if not safety.allow_refused(label):
        out.append("--allow")
    if safety.owner_may_approve(why):
        out.append("motion")
    return out or ["never"]


def kit_words(message) -> str | None:
    """The kit's own message as the ledger keeps it: its quoted texts withheld (safety.quoted_withheld: a quote can be
    an option read off the screen, the camera's state), at most 200 characters; None for none."""
    if not message:
        return None
    return safety.quoted_withheld(str(message))[:200]


def equipment_in(text) -> str | None:
    """The equipment a notice's or a reason's words want (safety.NOTICE_EQUIPMENT), or None."""
    for rx, what in safety.NOTICE_EQUIPMENT:
        if rx.search(str(text or "")):
            return what
    return None


def excluded_under(path: tuple, sony: dict, header: set) -> tuple | None:
    """The row of Sony's Save/Load list (or of the file's header) that a row's path is, or is below, the nearest one,
    as the list writes it; None for none: a row below a row the list leaves out of the settings file is left out with
    it. Compared folded (plain), as the ledger compares labels everywhere else: "FTP Transfer Func" is the list's
    "FTP Transfer Func."."""
    folded = {}
    for k in (*header, *sony):          # the list's own spelling where both name the row
        folded[tuple(_pkg().plain(x) for x in k)] = k
    for n in range(len(path), 0, -1):
        k = folded.get(tuple(_pkg().plain(x) for x in path[:n]))
        if k is not None:
            return k
    return None


def save_load(camera_file: dict) -> tuple:
    """({row path tuple: note or ""} Sony's Save/Load list names, {row path tuple} the header holds) from the camera
    file's save_load_excluded."""
    x = camera_file.get("save_load_excluded") or {}
    rows = {}
    for e in x.get("rows") or []:
        if isinstance(e, dict) and isinstance(e.get("row"), str):
            rows[tuple(p.strip() for p in e["row"].split(" > "))] = e.get("note") or ""
    header = {tuple(p.strip() for p in str(r).split(" > ")) for r in x.get("header_rows") or []}
    return rows, header


