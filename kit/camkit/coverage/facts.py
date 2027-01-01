"""Facts extraction from looks, crawls, page models, proofs, failures, and seen allow-lists."""
from __future__ import annotations

import json
from pathlib import Path
import sys
from typing import TYPE_CHECKING

if TYPE_CHECKING:
    from .ledger import Ledger

from .. import match, placement, safety
from .model import (
    INFO_KINDS,
    KIT_DETERMINISTIC,
    KIT_TRANSIENT,
    REMOTE,
    hidden_changes,
    latest_looks,
    refused_notice,
    seen_file,
)
from .sources import (
    Sources,
    _read_json,
    _same,
    equipment_in,
    excluded_under,
    kit_words,
    record_base,
    save_load,
)

def _pkg():
    return sys.modules[__package__]

# ---------------------------------------------------------------- facts: the private sources, and the allow-list

class Facts:
    def __init__(self):
        self.by_row = {}            # id(entry) -> {kind: [fact]}
        self.by_option = {}         # (setting key, value) -> {kind: [fact]}
        self.changed_records = {}   # record key -> [cite]

    def row(self, e, kind, fact):
        self.by_row.setdefault(id(e), {}).setdefault(kind, []).append(fact)

    def option(self, key, value, kind, fact):
        self.by_option.setdefault((key, value), {}).setdefault(kind, []).append(fact)

    def of(self, e) -> dict:
        return self.by_row.get(id(e), {})


def known_labels(defn: dict, help_rows=(), camera_file: dict = None) -> set:
    """Every row label the public sources know, as they write it: the definition's menu, its settings' row labels and
    names and the rows their inactive_when names; each part of a Help Guide item ("Image Quality Settings: File
    Format"); the rows of the maker's Save/Load list (the camera file's save_load_excluded)."""
    out = {m["label"] for m in defn.get("menu") or []}
    for s in defn.get("settings") or []:
        out |= set(s.get("row") or [])
        out.add(s.get("name") or "")
        for f in ("inactive_when", "inactive_if"):
            if isinstance(s.get(f), dict):
                out.add(s[f].get("name") or "")
        for clause in s.get("inactive_rules") or ():
            if isinstance(clause, dict):
                for r in clause.get("all") or ():
                    if isinstance(r, dict):
                        out.add(r.get("name") or "")
        for entry in s.get("option_inactive") or ():
            if isinstance(entry, dict):
                for r in entry.get("all") or ():
                    if isinstance(r, dict):
                        out.add(r.get("name") or "")
    for h in help_rows or ():
        out |= {p.strip() for p in str(h.get("item") or "").split(": ")}
    for row in save_load(camera_file or {})[0]:
        out |= set(row)
    return {x for x in out if isinstance(x, str) and x}


class Vocab:
    """The words a public form and its seen file may hold (public_problems' closed vocabulary), from the public sources
    alone: row labels (known_labels), groups and tabs of the definition and the Help Guide's list, field names (the kit's
    address field names, safety.ADDRESS_FIELDS, alone), the equipment (EQUIPMENT_NAMES), the notes of the maker's
    Save/Load list, the unproved_reason kinds, each setting's value codes. label(), group() and tab() give a word as the
    sources write it, None for one they do not know."""

    def __init__(self, defn: dict, help_rows=(), camera_file: dict = None):
        defn = defn or {}
        self.label_set = _pkg().known_labels(defn, help_rows, camera_file)
        self.labels = {_pkg().plain(x): x for x in sorted(self.label_set)}
        groups = {m.get("group") for m in defn.get("menu") or []}
        groups |= {s.get(k) for s in defn.get("settings") or [] for k in ("group", "row_group")}
        groups |= {h.get("group") for h in help_rows or ()}
        self.group_set = {g for g in groups if isinstance(g, str)}
        tabs = set(defn.get("tabs") or []) | {"My Menu"} | {m.get("tab") for m in defn.get("menu") or []}
        tabs |= {s.get(k) for s in defn.get("settings") or [] for k in ("tab", "row_tab")}
        tabs |= {h.get("tab") for h in help_rows or ()}
        self.tab_set = {t for t in tabs if isinstance(t, str) and t}
        self.fields = set(safety.ADDRESS_FIELDS)
        self.notes = {n for n in save_load(camera_file or {})[0].values() if n}
        self.kinds = {(s.get("unproved_reason") or {}).get("kind") for s in defn.get("settings") or []
                      if isinstance(s.get("unproved_reason"), dict)} - {None}
        self.values = {s["key"]: {v for v, _ in s.get("values") or []} for s in defn.get("settings") or []}

    def label(self, x) -> str | None:
        return self.labels.get(_pkg().plain(x)) if isinstance(x, str) else None

    def group(self, x) -> str | None:
        return x if x in self.group_set else None

    def tab(self, x) -> str | None:
        return x if x in self.tab_set else None


def vocab_of(src: Sources) -> Vocab:
    if getattr(src, "_vocab", None) is None:
        src._vocab = _pkg().Vocab(src.definition, src.help_rows, src.camera_file)
    return src._vocab


def blocker_of(text, labels) -> dict | None:
    """A blocker as a rule from a notice's or a failure's words: first the row label the kit knows that they name after
    "as follows" (or whole), never the value after it ("... as follows Flash Mode Flash Off" is Flash Mode, "Release
    w/o Lens Disable" Release w/o Lens); else the equipment they ask for (safety.NOTICE_EQUIPMENT); else a remote
    session when they say one is open (safety.NOTICE_REMOTE)."""
    t = " ".join(str(text or "").split())
    if not t:
        return None
    tail = t.split("as follows", 1)[-1].strip(" .:") if "as follows" in t else t
    label = safety.blocker_known(tail, labels) or next(
        (x for x in sorted(labels, key=lambda x: (-len(x), x)) if _pkg().plain(tail).startswith(_pkg().plain(x) + " ") or
         _pkg().plain(tail) == _pkg().plain(x)), None)
    if label:
        return {"row": label}
    eq = equipment_in(t)
    if eq:
        return {"equipment": eq}
    return {"remote": REMOTE} if safety.NOTICE_REMOTE.search(t) else None


# a registration's proof line (kit/proof_report.py's MIRROR_KIND: memreg_run.py, framepos_run.py --zone-grid,
# customshoot_values.py --follow): one not applied says the record did not follow the registration, never that the
# camera refused an option, so it is no "proof_refused" and no "greyed" fact
MIRROR_KIND = "registration mirror"


def reader_alone(p: dict) -> bool:
    """A proof line of an option only the second reader called grey, the camera never asked: written greyed as drawn
    with "greyed_by" "reader" and no notice of its own (proving.greyed: skipped with no key, its row's reason read on
    another option). No refusal the camera gave, so no blocker is taken from it (here, proof_refused; definition_update's
    blocked) and it is no grey truth (kit/tools/reader_census.py's line_grey): the option stays open, as nobody tried
    it. One rule for the three."""
    return p.get("greyed") == "drawn" and p.get("greyed_by") == "reader" and not p.get("notice")


def proof_blocker(p: dict, labels) -> dict | None:
    """The blocker of a proof line the camera did not apply: its notice's (blocker_of), else the one the line carries
    (an option drawn grey that no key was pressed on: proving.greyed), as blocker_of gives one: a row, equipment or a
    remote session, each a text."""
    n = p.get("notice") if isinstance(p.get("notice"), dict) else {}
    b = _pkg().blocker_of(n.get("text") or n.get("notice"), labels)
    if b is None and isinstance(p.get("blocker"), dict):
        b = {k: v for k, v in p["blocker"].items() if k in ("row", "equipment", "remote") and isinstance(v, str)
             and v.strip()} or None
    return b


def info_fields(lk: dict, vocab: Vocab, public: bool = False) -> list:
    """The field names that make a look one of an information screen, or [] for a look that is none: a look that opened
    the row (did "open") and changed nothing, on a screen of a classified read-only kind (INFO_KINDS: never "unknown",
    never "fields"), whose fields hold one of the kit's address field names (safety.ADDRESS_FIELDS) or a row label
    outside the row's own path. Privately those names and the labels the sources know are given; public=True gives the
    address field names alone, and nothing where there is none: a row label (another row's, a list's, what the screen
    showed in that state) qualifies a look privately only."""
    if lk.get("did") != "open" or lk.get("result") != "no_change" or lk.get("screen") not in INFO_KINDS:
        return []
    own = {_pkg().plain(p) for p in lk.get("path") or []}
    named = [x for x in lk.get("fields") or [] if isinstance(x, str)]
    if not any(x in safety.ADDRESS_FIELDS or (vocab.label(x) and _pkg().plain(x) not in own) for x in named):
        return []
    if public:
        return list(dict.fromkeys(x for x in named if x in safety.ADDRESS_FIELDS))
    return list(dict.fromkeys(x if x in safety.ADDRESS_FIELDS else vocab.label(x) for x in named
                              if x in safety.ADDRESS_FIELDS or vocab.label(x)))


def _volatile(src: Sources) -> set:
    return {f"global:0x{r:04x}" for r in (src.camera_file.get("volatile_records") or [])}


# the facts a look establishes that the public form may hold, true of every camera of the model (docs/decisions/0016),
# as the seen file names them: an information screen and its address field names, a row acting when opened, a hand
# check that changed a record, a row on the maker's Save/Load list seen to change nothing; and the facts of the ledger
# each one gives
ALLOWED = ("info", "acted", "hand_changed", "confirmed")
FACT_OF = {"info": "info", "acted": "acted", "hand_changed": "hand_changed", "confirmed": "no_change_any"}
# the facts a retraction of a look takes out of the seen file, by what the look did
RETRACTS = {"open": ("info", "acted", "confirmed"), "choose": ("hand_changed", "confirmed"), "act": ("acted",)}
MODES = ("Stills", "Movie", "S&Q")
SEEN_ABOUT = ("The facts this camera's looks established that its coverage ledger's public form carries, the one part "
              "of it no public source gives, written by kit/tools/coverage.py --write where the mapper's looks file is "
              "(docs/decisions/0023): rows that open an information screen with the kit's address field names, rows "
              "that act when opened, rows and values a hand check saw change a record, rows of the maker's Save/Load "
              "list seen to change nothing. Each holds true of every camera of the model: never a run, a date, a "
              "state seen or a value (docs/decisions/0016).")


def read_seen(camera: str, data_dir: Path = None) -> list:
    """The facts of the camera's seen file (seen_file), [] where there is none or it cannot be read."""
    doc = _read_json(seen_file(camera, data_dir))
    facts = doc.get("facts") if isinstance(doc, dict) else None
    return [x for x in facts or [] if isinstance(x, dict)]


def allowed_from_looks(looks: list, src: Sources) -> list:
    """The allow-listed facts (ALLOWED) of the looks (the latest per row, did and option: latest_looks), each with the
    row's path as the public sources write it (a look naming a label they do not know gives none), its mode, tab and
    group where they know them, an information screen's address field names (info_fields, public) and a hand check's
    option label (which only finds the values it names, written as their codes: normalized_facts): nothing else."""
    v = _pkg().vocab_of(src)
    volatile = _pkg()._volatile(src)
    sony, header = save_load(src.camera_file)
    out = []
    for _line, lk in latest_looks(looks):
        if lk.get("did") == "lap":
            continue
        path = [v.label(p) for p in lk.get("path") or []]
        if not path or None in path:
            continue
        place = {"path": path, "mode": lk.get("mode") if lk.get("mode") in _pkg().MODES else None,
                 "tab": v.tab(lk.get("tab")), "group": v.group(lk.get("group"))}
        res = lk.get("result")
        changed = [k for k in lk.get("records_changed") or [] if record_base(k) not in volatile]
        fields = info_fields(lk, v, public=True)
        if fields:
            out.append({"kind": "info", **place, "fields": fields})
        elif res == "acted":
            out.append({"kind": "acted", **place})
        elif lk.get("by") == "hand" and (res == "changed" or changed):
            out.append({"kind": "hand_changed", **place,
                        **({"option": lk["option"]} if isinstance(lk.get("option"), str) else {})})
        if res == "no_change" and excluded_under(tuple(path), sony, header):
            out.append({"kind": "confirmed", **place})
    return out


def merged_facts(committed: list, local: list, gone: list) -> list:
    """The seen file's facts (`committed`) with the local looks' own (`local`), so a computer whose looks file lacks
    some committed fact keeps it; a local retraction (`gone`: retractions' (row, mode, did) or retracted's (row, did))
    takes out the committed facts of that row and mode the look's kind gives (RETRACTS)."""
    def taken(x):
        row = tuple(_pkg().plain(p) for p in x.get("path") or [])
        for g in gone:
            r, m, did = (g[0], None, g[1]) if len(g) == 2 else g
            if row == r and (m is None or x.get("mode") == m) and x.get("kind") in RETRACTS.get(did, ()):
                return True
        return False
    return [x for x in committed if not taken(x)] + list(local)


def _fact_entry(led: Ledger, x: dict) -> dict | None:
    path = x.get("path") or []
    es = led.find(path, x.get("mode"), x.get("tab"), x.get("group")) or led.find(path, None, x.get("tab")) \
        or led.find(path)
    es = [e for e in es if e["nth"] == (x.get("nth") or 0)] or es
    return es[0] if es else None


def normalized_facts(facts: list, led: Ledger) -> list:
    """The seen file's facts as it is written: each on the row of `led` it names (one it names none of is left out),
    with that row's mode, tab, group, path (and nth), an information screen's address field names, a hand check's
    values as {setting key: [value codes]} (its option label read through the row's settings, never written); one fact
    per kind and row (fields and values merged), in the ledger's row order."""
    v = _pkg().vocab_of(led.src)
    by_key = {s["key"]: s for s in led.src.definition.get("settings") or []}
    order = {id(e): i for i, e in enumerate(led.rows)}
    out = {}
    for x in facts:
        kind = x.get("kind")
        e = _fact_entry(led, x) if kind in ALLOWED else None
        if e is None:
            continue
        k = (order[id(e)], ALLOWED.index(kind))
        f = out.setdefault(k, {"kind": kind, "mode": e["mode"], "tab": e["tab"], "group": e["group"],
                               "path": list(e["path"]), **({"nth": e["nth"]} if e["nth"] else {})})
        if kind == "info":
            f["fields"] = list(dict.fromkeys(f.get("fields", []) + [y for y in x.get("fields") or []
                                                                    if y in safety.ADDRESS_FIELDS]))
        if kind == "hand_changed":
            named = [(key, code) for key, codes in (x.get("values") or {}).items() if isinstance(codes, list)
                     for code in codes if code in v.values.get(key, ())]
            if isinstance(x.get("option"), str):
                named += _pkg()._values_named(led, e, by_key, x["option"])
            values = f.setdefault("values", {})
            for key, code in named:
                values[key] = sorted(set(values.get(key, [])) | {code})
            if not values:
                f.pop("values")
    return [out[k] for k in sorted(out) if out[k]["kind"] != "info" or out[k].get("fields")]


def _allowed_facts(f: Facts, led: Ledger, src: Sources, by_key: dict) -> None:
    """The public build's facts: the allow-listed ones alone (src.allowed: the seen file's, and the looks' own),
    onto the rows and values they name."""
    v = _pkg().vocab_of(src)
    for x in src.allowed:
        kind = FACT_OF.get(x.get("kind"))
        e = _fact_entry(led, x) if kind else None
        if e is None:
            continue
        fact = {"allowed": kind, "fields": [y for y in x.get("fields") or [] if y in safety.ADDRESS_FIELDS]}
        if kind == "info" and not fact["fields"]:
            continue
        f.row(e, kind, fact)
        if kind == "hand_changed":
            for key, codes in (x.get("values") or {}).items():
                for code in codes if isinstance(codes, list) else []:
                    if code in v.values.get(key, ()):
                        f.option(key, code, kind, fact)
            if isinstance(x.get("option"), str):
                _option_fact(f, led, e, by_key, x["option"], kind, fact)


def _mode_of(r: dict) -> str | None:
    if r.get("mode") in _pkg().MODES:
        return r["mode"]
    ctx = r.get("context")
    return placement.mode_of(f"x [{ctx}]", _pkg().MODES) if ctx else None


def _look_entry(led: Ledger, lk: dict) -> dict | None:
    path = lk.get("path") or []
    es = led.find(path, lk.get("mode"), lk.get("tab"), lk.get("group")) or led.find(path, None, lk.get("tab"), None) \
        or led.find(path)
    return es[0] if es else None


def _facts(led: Ledger, src: Sources, by_key: dict) -> Facts:
    f = _pkg().Facts()
    if not src.private:
        _allowed_facts(f, led, src, by_key)
        return f
    v = _pkg().vocab_of(src)
    labels = v.label_set
    volatile = _pkg()._volatile(src)
    # looks: the latest per (row, did, option) alone (a retraction leaves none)
    for line, lk in latest_looks(src.looks):
        if lk.get("did") == "lap" or _pkg().named_placeholder(src, lk.get("path")):
            continue                        # a lap; a placeholder the crawls name (no row of its own)
        e = _look_entry(led, lk)
        if e is None:
            led.unresolved.append({"line": line, "path": lk.get("path"), "tab": lk.get("tab")})
            continue
        cite = {"look": line, "run": lk.get("run"), "t": lk.get("t"), "by": lk.get("by"), "kit": lk.get("kit")}
        changed = [k for k in lk.get("records_changed") or [] if record_base(k) not in volatile]
        res, did = lk.get("result"), lk.get("did")
        fact = {**cite, "result": res, "did": did, "screen": lk.get("screen"), "fields": lk.get("fields") or [],
                "blocker": lk.get("blocker"), "kit_message": lk.get("kit_message"), "option": lk.get("option"),
                "records": changed, "options": lk.get("options") or [], "start_sha256": lk.get("start_sha256")}
        opt = lk.get("option")
        if res == "changed" or changed:
            for k in changed:
                f.changed_records.setdefault(record_base(k), []).append(cite)
            kind = "hand_changed" if lk.get("by") == "hand" else "changed"
            f.row(e, kind, fact)
            if opt and kind == "hand_changed":
                _option_fact(f, led, e, by_key, opt, kind, fact)
        elif res == "no_change":
            fields = info_fields(lk, v)
            if did == "choose":
                f.row(e, "choose_nochange", fact)
                if opt:
                    _option_fact(f, led, e, by_key, opt, "choose_nochange", fact)
            elif fields:
                f.row(e, "info", {**fact, "fields": fields})
            else:
                f.row(e, "looked", fact)
            f.row(e, "no_change_any", fact)
        elif res == "acted":
            f.row(e, "acted", fact)
        elif res in ("refused", "greyed"):
            b = lk.get("blocker") or {}
            f.row(e, "equipment" if b.get("equipment") else "greyed", fact)
            if opt:
                _option_fact(f, led, e, by_key, opt, "greyed", fact)
        elif res == "kit_failed" and KIT_DETERMINISTIC.match(str(lk.get("kit_message") or "")):
            f.row(e, "kit", fact)
        elif res in ("kit_failed", "not_reached"):
            f.row(e, "not_reached", fact)
        elif res == "looked":
            f.row(e, "looked", fact)
    # the records an earlier look saw change, where a later look of its row, did and option took its place above:
    # leads and the row's changed_in_looks alone, never its status
    for line, lk in hidden_changes(src.looks):
        changed = [k for k in lk.get("records_changed") or [] if record_base(k) not in volatile]
        if not changed or _pkg().named_placeholder(src, lk.get("path")):
            continue
        cite = {"look": line, "run": lk.get("run"), "t": lk.get("t"), "by": lk.get("by"), "kit": lk.get("kit")}
        for k in changed:
            f.changed_records.setdefault(record_base(k), []).append(cite)
        e = _look_entry(led, lk)
        if e is not None and lk.get("by") != "hand":
            f.row(e, "changed_before", {**cite, "result": lk.get("result"), "did": lk.get("did"),
                                        "option": lk.get("option"), "records": changed})
    # crawl outcomes
    crumbs = _pkg()._crumbs(src)
    for run, line, r in src.crawls:
        crumb = crumbs.get(r.get("page")) or [None, None]
        _crawl_fact(f, led, run, line, r, crumb, [], labels)
    # the latest page scan of each mode: its greyed rows
    for mode, (run, model, _stamp) in src.page_models.items():
        for p in model:
            crumb = [x.strip() for x in str(p.get("breadcrumb") or "").split(" > ")]
            if len(crumb) < 2:
                continue
            for row in p.get("rows") or []:
                if row.get("greyed") is True and row.get("label"):
                    es = led.find([row["label"]], mode, crumb[0], crumb[1])
                    for e in es[:1]:
                        f.row(e, "greyed", {"scan": run, "page": " > ".join(crumb[:2]), "blocker": None})
    # proofs: refused options, options chosen with nothing changed, records changed that no setting covers
    covered = {record_base(k) for k in by_key} | {f"set:{record_base(k).split(':')[1]}" for k, s in by_key.items()
                                                  if s.get("in_sets") and k.startswith("global:")}
    closing = _pkg()._closing_proofs(src)
    for run, line, p in src.proofs:
        path = p.get("path") or []
        pmode = _mode_of(p)
        es = (led.find(path, pmode) if pmode else []) or led.find(path)
        cite = {"proof": line, "run": run}
        # a line the camera refused, or one never tried (an option drawn grey), is never credited, whatever it carries: an
        # older refused line's diff is another option's, the record still differing from the row's base
        changes = [c for c in p.get("changes") or [] if isinstance(c, dict)] if p.get("applied") is not False else []
        keys = {record_base(c.get("key")) for c in changes} - volatile - {None}
        for k in keys - covered:
            f.changed_records.setdefault(k, []).append(cite)
        if not es:
            continue
        e = es[0]
        label = p.get("label")
        if reader_alone(p):
            continue                    # the reader alone called it grey and nobody tried it: no fact, the option open
        if p.get("applied") is False and p.get("kind") == MIRROR_KIND:
            continue                    # a registration whose record did not follow: the camera refused nothing
        if p.get("applied") is False:
            # the camera's notice names the blocker; an option drawn grey that no key was pressed on carries the row's
            # (proving.greyed: from the camera's Help or the one notice its row was entered for)
            b = _pkg().proof_blocker(p, labels)
            f.row(e, "proof_refused", {**cite, "blocker": b, "option": label})
            if isinstance(label, str):
                _option_fact(f, led, e, by_key, label, "greyed", {**cite, "blocker": b})
        elif not keys and (run, line) not in closing and not p.get("network") and isinstance(label, str):
            # a network row's options are proved in their own order, the saved one anywhere among them: a proof of one
            # that changed nothing may be the saved option chosen again, so none of them counts
            # A picker can end by reselecting its saved assignment. With no delta
            # the cell cannot be tied to a record element by its label alone.
            # Keep the row observation without clearing any per-setting work.
            cell = p.get("kind") == "table" and p.get("cell") is not None
            # An axis label can also occur on many settings tied to the same row.
            # Only a unique mapping can support a per-option no-change observation.
            ambiguous = p.get("kind") == "axis" and len(_pkg()._values_named(led, e, by_key, label)) != 1
            if not cell and not ambiguous:
                _option_fact(f, led, e, by_key, label, "choose_nochange", cite)
            f.row(e, "proof_nochange", cite)
        elif keys:
            f.row(e, "proof_changed", cite)
    # failures: a refusal names its blocker; the kit's own failure is "kit cannot read" only when it comes again
    for run, line, x in src.failures:
        xpath = x.get("path") or []
        xmode = _mode_of(x)
        es = (led.find(xpath, xmode) if xmode else []) or led.find(xpath)
        if not es:
            continue
        cite = {"failure": line, "run": run}
        if x.get("blocked"):
            f.row(es[0], "greyed", {**cite, "blocker": _pkg().blocker_of(x.get("blocked"), labels)})
        elif KIT_DETERMINISTIC.match(str(x.get("why") or "")):
            f.row(es[0], "kit", {**cite, "kit_message": kit_words(x.get("why"))})
        else:
            f.row(es[0], "not_reached", {**cite, "kit_message": kit_words(x.get("why"))})
    # the kit read a row it once could not: a look after its last failing look that read it (the looks file is in
    # order, and newer than the crawls and failures before it) sets the kit's failures aside
    for fx in f.by_row.values():
        ok = [c["look"] for k in ("looked", "info", "choose_nochange", "changed", "hand_changed", "acted")
              for c in fx.get(k) or [] if "look" in c]
        failed = [c["look"] for c in fx.get("kit") or [] if "look" in c]
        if ok and max(ok) > max(failed, default=0):
            fx.pop("kit", None)
    return f


def _crawl_fact(f, led, run, line, r, crumb, parent, labels):
    label = r.get("decided") or r.get("label") or ""
    if not label:
        return
    path = [*parent, label]
    group = crumb[1] if len(crumb) > 1 and not parent else None
    es = (led.find(path, None, crumb[0], group) if crumb and crumb[0] else []) or led.find(path)
    out = str(r.get("outcome") or "")
    cite = {"crawl": line, "run": run, "outcome": out}
    if es:
        e = es[0]
        if KIT_DETERMINISTIC.match(out):
            f.row(e, "kit", {**cite, "kit_message": kit_words(out)})
        elif KIT_TRANSIENT.match(out):
            f.row(e, "not_reached", {**cite, "kit_message": kit_words(out)})
        elif refused_notice(out):
            f.row(e, "greyed", {**cite, "blocker": _pkg().blocker_of(r.get("notice"), labels) if r.get("notice") else None})
        elif not out.startswith("skipped"):
            f.row(e, "looked", cite)
    for sub in r.get("submenu") or []:
        if isinstance(sub, dict):
            _crawl_fact(f, led, run, line, sub, crumb, path, labels)


def _closing_proofs(src: Sources) -> set:
    """(run, line) of each attempt's last proof: the saved option chosen again, which changes nothing by design, so
    never "tested, no record changes" (an attempt cut short too: its last proof may be that one), and never a valid
    proof: its value is the start file's, inferred. A number field's proofs (kind "fields", index [field, value]) carry
    no attempt: the prover chooses each field's own start value last (camkit's proving.fields), so the last line of
    each run of lines on one row and field is that field's closing proof. Either last line is one only when it changes
    nothing (no record but the camera's volatile ones): a block cut short by a failure ends on an ordinary line, which
    is no closing proof."""
    volatile = _pkg()._volatile(src)

    def unchanged(p):
        return not {record_base(c.get("key")) for c in p.get("changes") or [] if isinstance(c, dict)} - volatile - {None}
    last = {}
    for run, line, p in src.proofs:
        a = p.get("attempt")
        if a and p.get("applied") is not False:         # the put-back is a choice the camera applied, never a refusal
            last[a] = (run, line, p)
    out = {(run, line) for run, line, p in last.values() if unchanged(p)}
    for run, line, p in src.proofs:
        if p.get("applied") is False:
            continue
        idx = p.get("index")
        if unchanged(p) and (
            (p.get("kind") in ("look", "wbgrid") and isinstance(idx, list) and idx and idx[-1] == "back")
            or p.get("planned") is False
        ):
            out.add((run, line))
    group, at = None, None
    for run, line, p in src.proofs:
        idx = p.get("index")
        key = (run, json.dumps(p.get("path")), idx[0]) if p.get("kind") == "fields" and isinstance(idx, list) \
            and len(idx) == 2 else None
        if key != group and at is not None and unchanged(at[2]):
            out.add(at[:2])
        group, at = key, ((run, line, p) if key is not None else None)
    if at is not None and unchanged(at[2]):
        out.add(at[:2])
    sgroup, sat, slen = None, None, 0
    for run, line, p in src.proofs:
        if p.get("applied") is False:
            continue
        key = (run, json.dumps(p.get("path")), p.get("context"), json.dumps(_pkg().proof_subscope(p), sort_keys=True)) \
            if not p.get("attempt") and p.get("kind") in ("axis", "lookbase", "table") else None
        if key != sgroup:
            if sat is not None and slen >= 2 and sat[2].get("index") == 0 and unchanged(sat[2]):
                out.add(sat[:2])
            sgroup, sat, slen = key, ((run, line, p) if key is not None else None), (1 if key is not None else 0)
        elif key is not None:
            sat = (run, line, p)
            slen += 1
    if sat is not None and slen >= 2 and sat[2].get("index") == 0 and unchanged(sat[2]):
        out.add(sat[:2])
    return out


def _row_settings(led: Ledger, e: dict) -> list:
    """The settings a row holds: placed on it or below it, tied to it (placement missing), and drawn there too, a
    proof of theirs having gone through it (_tie_through)."""
    return list(dict.fromkeys(e["settings"] + e["tied"] + e.get("through", [])))


def _option_fact(f, led, e, by_key, label, kind, fact):
    """A fact about an option (by its label) onto each value of the row's settings that the label names: by the
    option's key (camkit.match.norm), else by camkit.match.same, each label of a row judged once."""
    for k, v in _pkg()._values_named(led, e, by_key, label):
        f.option(k, v, kind, fact)


def _values_named(led, e, by_key, label) -> list:
    def norm(t):
        return _pkg()._memo(match.norm, t)
    same = _same
    memo = led.__dict__.setdefault("_named", {})
    if (id(e), label) in memo:
        return memo[(id(e), label)]
    table = led.__dict__.setdefault("_labels", {})
    if id(e) not in table:
        by = {}
        for k in _pkg()._row_settings(led, e):
            s = by_key.get(k)
            if not s or (e["path"] and (s.get("row") or [])[:len(e["path"])] != e["path"] and k not in e["tied"]
                         and k not in e.get("through", [])):
                continue
            for v, lab in s.get("values") or []:
                if isinstance(lab, str):
                    by.setdefault(norm(lab), []).append((k, v, lab))
        table[id(e)] = by
    by = table[id(e)]
    hits = [x for x in by.get(norm(label), []) if same(x[2], label)]
    if not hits:
        hits = [x for xs in by.values() for x in xs if same(x[2], label)]
    memo[(id(e), label)] = [(k, v) for k, v, _ in hits]
    return memo[(id(e), label)]


