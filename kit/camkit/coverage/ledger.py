"""Ledger universe, status calculation, validity checks, and public/private builders."""
import json
import re
from pathlib import Path
import sys

from .. import atomic, jsonl, placement, row_names, safety
from .model import (
    BLOCKER_KEYS,
    DATE,
    EQUIPMENT_NAMES,
    FIELD_BYTES,
    FORMAT,
    HEX_RUN,
    INFERABLE,
    INFERRED,
    LEFT,
    MENU_MODE,
    NEVER_PUBLIC,
    OTHER_MODE,
    PRIVATE_KEYS,
    PROVED_OR_SHARED,
    PUBLIC_RECORD,
    REQUIRED,
    RUN_FOLDER,
    SCHEMA_REF,
    SEEN_SCHEMA_REF,
    SHARED_OWN,
    STATUS_NAMES,
    UNMAPPED_MEANS,
    latest_looks,
    private_file,
    retractions,
    seen_file,
)
from .sources import (
    Sources,
    _fingerprint,
    _read_json,
    _same,
    equipment_in,
    excluded_under,
    load_sources,
    openers,
    record_base,
    rule_class,
    same_label,
    save_load,
    setting_state,
)
from .facts import (
    Facts,
    Vocab,
)

def _pkg():
    return sys.modules[__package__]

# ---------------------------------------------------------------- the ledger

class Ledger:
    """The generated ledger: rows (top-level and deeper), options (per setting, value -> status) and records, each
    entry with one status; facts kept for the private form (cites, kit messages, validity) beside it."""

    def __init__(self, src: Sources):
        self.src = src
        self.camera = src.camera
        self.rows = []
        self.options = []
        self.records = []
        self.unresolved = []        # looks no entry could be found for
        self.proof_summary = {}
        self.bundles = []
        self.option_validity = {}   # (setting key, value) -> "valid" or "unchecked (<conditions missing>)"

    def stale(self) -> bool:
        """Whether a source the ledger was generated from changed since (the definition, the hand tables, the camera
        file): a stale ledger skips nothing."""
        return any(_fingerprint(p) != self.src.fingerprints.get(k) for k, p in self.src.paths.items())

    def find(self, path, mode=None, tab=None, group=None) -> list:
        """The row entries a path names: by its labels (same_label), in that mode, tab and group where given. A label's
        "#n" (camkit.placement.nth) is read as placement reads it: the label alone, and on a top row the n-th of the
        tab's rows bearing it (an entry's "nth"); the rows below a top row are entries by their labels. A path, and an
        entry's, is the row's as the camera draws it where an older name names it (camkit.row_names)."""
        path = list(row_names.renamed([str(x) for x in path or []]))
        which = placement.nth(str((path or [""])[0]))[1] if path else None
        path = [placement.nth(str(x))[0] for x in path or []]
        if getattr(self, "_by_path", None) is None or self._indexed != len(self.rows):
            self._by_path, self._indexed = {}, len(self.rows)
            for e in self.rows:
                self._by_path.setdefault(tuple(_pkg().plain(p) for p in row_names.renamed(e["path"])), []).append(e)
        key = tuple(_pkg().plain(p) for p in path)
        cands = self._by_path.get(key)
        if cands is None:               # a slip or a label cut short ("Face Priority in Mul..."): judged one by one, once
            memo = self.__dict__.setdefault("_judged", {})
            if (key, self._indexed) not in memo:
                named = [(e, row_names.renamed(e["path"])) for e in self.rows]
                memo[(key, self._indexed)] = [e for e, n in named if len(n) == len(path)
                                              and all(same_label(a, b) for a, b in zip(n, path, strict=True))]
            cands = memo[(key, self._indexed)]
        out = []
        for e in cands:
            if mode and e["mode"] != mode:
                continue
            if tab and _pkg().plain(e["tab"]) != _pkg().plain(tab):
                continue
            if group and _pkg().plain(e["group"]) != _pkg().plain(group):
                continue
            if which is not None and len(e["path"]) == 1 and e.get("nth", 0) != which:
                continue
            out.append(e)
        return out


def _order(defn: dict) -> dict:
    return {t: i for i, t in enumerate(list(defn.get("tabs") or []) + ["My Menu"])}


def build(camera: str = None, *, src: Sources = None, public: bool = False, validity: bool = False) -> Ledger:
    """The camera's ledger, generated from its sources (load_sources; `src` given as made). validity: the proofs'
    validity and evidence bundles too (the private form; kit/tools/coverage.py). The labels' folds are memoised for
    the length of the build (_MEMO), a build inside it (public_ledger's) sharing them."""
    pkg = _pkg()
    outer = pkg._MEMO
    pkg._MEMO = {} if outer is None else outer
    try:
        return pkg._build(camera, src, public, validity)
    finally:
        pkg._MEMO = outer


def _is_unverified(s: dict, doc_tier: str | None) -> bool:
    """Whether `s` carries an unverified (firmware-extracted Draft) status rather than camera proof."""
    p = s.get("proved")
    return ((p.get("evidence_tier") if isinstance(p, dict) else None) or doc_tier) == "unverified"


def _build(camera, src, public, validity) -> Ledger:
    src = src or load_sources(camera, public=public)
    led = _pkg().Ledger(src)
    defn = src.definition
    if not defn:
        return led
    doc_tier = _pkg().definitions.doc_evidence_tier(defn)
    settings = defn.get("settings") or []
    by_key = {s["key"]: s for s in settings}
    _universe(led, defn, settings, src)
    facts = _pkg()._facts(led, src, by_key)
    _row_statuses(led, facts, by_key, src, doc_tier=doc_tier)
    _option_statuses(led, settings, facts, src, doc_tier=doc_tier)
    _cite_shared(led)
    _values_left(led)
    _record_statuses(led, settings, src, facts, doc_tier=doc_tier)
    if validity:
        _validity(led, by_key, src)
    return led


def public_ledger(led: Ledger) -> Ledger:
    """The ledger the public form is made from: `led` itself where it was built from the public sources alone (with
    the seen file's facts), else one built again from them (the private build's own stand-ins: its definition file,
    data folder and record ids) with the facts public_seen gives: the seen file's, and where the looks file is on this
    computer its own allow-listed facts too, its retractions taking committed ones out. Nothing the private sources
    hold reaches it otherwise: no crawl, scan, proof, failure, download, lead or look beyond the allow-list."""
    if not led.src.private:
        return led
    if getattr(led, "_public", None) is None:
        g = led.src.given

        def public(allowed):
            return _pkg().build(src=load_sources(led.camera, public=True, definition=g.get("definition"),
                                          data_dir=g.get("data_dir"), records=g.get("records"), allowed=allowed))
        facts = _pkg().read_seen(led.camera, g.get("data_dir"))
        if led.src.looks_present:
            local = _pkg().allowed_from_looks(led.src.looks, load_sources(led.camera, public=True,
                                                                   definition=g.get("definition"),
                                                                   data_dir=g.get("data_dir"), allowed=[]))
            facts = _pkg().merged_facts(facts, local, retractions(led.src.looks))
        led._seen = _pkg().normalized_facts(facts, public(facts))
        led._public = public(led._seen)
    return led._public


def public_seen(led: Ledger) -> list:
    """The seen file's facts the public form is made with (normalized_facts): public_ledger's."""
    if not led.src.private:
        return _pkg().normalized_facts(led.src.allowed, led)
    public_ledger(led)
    return led._seen


def public_build(camera: str, data_dir: Path = None, definition: Path = None) -> Ledger:
    """The public build, the public form as kit/tools/coverage.py --print prints it in any clone: the camera's public
    sources and its seen file alone (`data_dir`: the folder they are in, else the camera's own; `definition`: its
    definition file, else the camera's own), no looks, no runs."""
    return _pkg().build(src=load_sources(camera, public=True, data_dir=data_dir, definition=definition))


def _entry(mode, tab, group, path, source, order, nth=0) -> dict:
    return {"mode": mode, "tab": tab, "group": group, "path": list(path), "nth": nth, "source": source,
            "order": order, "settings": [], "tied": [], "through": [], "status": None}


def _universe(led: Ledger, defn: dict, settings: list, src: Sources) -> None:
    """The rows: the definition's menu (MENU_MODE), the rows only another mode's menu has (a setting's row_mode), the
    Help Guide's rows no scan has seen (a tab the menu lacks, or another mode's), and every deeper row a setting's row
    path, a look or a crawl names below a top row."""
    tabs = _order(defn)
    tops, seen, menu_subs = [], {}, []
    for i, m in enumerate(defn.get("menu") or []):
        mpath = m.get("path")
        if isinstance(mpath, list) and len(mpath) > 1:
            menu_subs.append((m["tab"], m["group"], mpath))
            continue
        label = mpath[0] if isinstance(mpath, list) and mpath else m["label"]
        k = (MENU_MODE, m["tab"], _pkg().plain(label))
        nth = seen.get(k, 0)
        seen[k] = nth + 1
        tops.append(_entry(MENU_MODE, m["tab"], m["group"], [label], "menu", (tabs.get(m["tab"], 99), 0, i), nth))
    menu_tabs = {m["tab"] for m in defn.get("menu") or []}
    known = {(e["tab"], _pkg().plain(e["path"][0])) for e in tops}
    extra = {}
    for s in settings:
        row, mode = s.get("row"), s.get("row_mode")
        if not row or not mode or mode == MENU_MODE:
            continue
        tab = s.get("row_tab") or s["tab"]
        if (tab, _pkg().plain(row[0])) in known:
            continue
        extra.setdefault((mode, tab, _pkg().plain(row[0])), (mode, tab, s.get("row_group") or s["group"], row[0]))
    for k in sorted(extra, key=lambda k: (tabs.get(k[1], 99), extra[k][2], k[2])):
        mode, tab, group, label = extra[k]
        tops.append(_entry(mode, tab, group, [label], "mode", (tabs.get(tab, 99), 1, len(tops))))
        known.add((tab, _pkg().plain(label)))
    for i, h in enumerate(src.help_rows):
        modes, tab = str(h.get("modes") or ""), h.get("tab")
        item = str(h.get("item") or "").split(": ")[0].strip()
        if not modes or not tab or not item:
            continue
        mode = MENU_MODE if "still image" in modes else OTHER_MODE
        if mode == MENU_MODE and tab in menu_tabs:
            continue                # the scan has seen that tab in that mode: a row it lacks is not on this body's menu
        if any(e["tab"] == tab and same_label(e["path"][0], item) for e in tops):
            continue
        tops.append(_entry(mode, tab, h.get("group") or "", [item], "help guide", (tabs.get(tab, 99), 2, i)))
    led.rows = tops
    # each placed setting onto its top row (row_mode's, else the menu's), then its deeper rows
    index = {}
    for e in tops:
        index.setdefault((e["mode"], e["tab"], _pkg().plain(e["path"][0])), e)
    subs = {}
    for s in settings:
        row = s.get("row")
        if not row:
            continue
        tab = s.get("row_tab") or s["tab"]
        top = (index.get((s.get("row_mode") or MENU_MODE, tab, _pkg().plain(row[0])))
               or index.get((MENU_MODE, tab, _pkg().plain(row[0])))
               or next((e for k, e in index.items() if k[1] == tab and k[2] == _pkg().plain(row[0])), None))
        if top is None:
            top = _entry(s.get("row_mode") or MENU_MODE, tab, s.get("row_group") or s["group"], [row[0]], "setting",
                         (tabs.get(tab, 99), 3, len(led.rows)))
            led.rows.append(top)
            index[(top["mode"], tab, _pkg().plain(row[0]))] = top
        top["settings"].append(s["key"])
        for k in range(2, len(row) + 1):
            key = (id(top), tuple(_pkg().plain(x) for x in row[:k]))
            if key not in subs:
                subs[key] = _entry(top["mode"], top["tab"], top["group"], row[:k], "setting", top["order"])
                subs[key]["top"] = top
            subs[key]["settings"].append(s["key"])
    # a deeper row a look or a crawl names by a label that reads as a row a setting is placed on, under the same row
    # above (same_label: a slip or a cut, "Operation in Vertical Orientati"; an icon read as letters, "S&Q Record
    # Setting"), is that row: no entry of its own, and Ledger.find takes its facts there
    placed = {}
    for (top_id, labels), e in subs.items():
        placed.setdefault((top_id, labels[:-1]), []).append(e)
    for tab, _group, mpath in menu_subs:
        top = (index.get((MENU_MODE, tab, _pkg().plain(mpath[0])))
               or next((e for e in tops if e["tab"] == tab and same_label(e["path"][0], mpath[0])
                        and e["mode"] == MENU_MODE), None))
        if top is None:
            continue
        for k in range(2, len(mpath) + 1):
            key = (id(top), tuple(_pkg().plain(x) for x in mpath[:k]))
            if key not in subs:
                subs[key] = _entry(top["mode"], top["tab"], top["group"], [top["path"][0], *mpath[1:k]], "menu",
                                   top["order"])
                subs[key]["top"] = top
                placed.setdefault((id(top), key[1][:-1]), []).append(subs[key])
    # the deeper rows a look or a crawl names (a submenu's rows holding no setting)
    for path, mode, tab in _seen_paths(src, led):
        top = index.get((mode or MENU_MODE, tab, _pkg().plain(path[0]))) if tab else None
        if top is None:
            cands = [e for e in tops if same_label(e["path"][0], path[0]) and (not mode or e["mode"] == mode)]
            top = cands[0] if len(cands) == 1 else None
        if top is None:
            continue
        for k in range(2, len(path) + 1):
            key = (id(top), tuple(_pkg().plain(x) for x in path[:k]))
            if key not in subs:
                if any(same_label(e["path"][-1], path[k - 1]) for e in placed.get((id(top), key[1][:-1]), [])):
                    break
                subs[key] = _entry(top["mode"], top["tab"], top["group"], [top["path"][0], *path[1:k]], "look",
                                   top["order"])
                subs[key]["top"] = top
    # top rows in order, each followed by its deeper rows by path
    ordered = []
    by_top = {}
    for e in subs.values():
        by_top.setdefault(id(e["top"]), []).append(e)
    for e in sorted(led.rows, key=lambda e: e["order"]):
        ordered.append(e)
        ordered += sorted(by_top.get(id(e), []), key=lambda x: [_pkg().plain(p) for p in x["path"]])
    for e in subs.values():
        e.pop("top", None)
    led.rows = ordered


def _seen_paths(src: Sources, led: Ledger) -> list:
    """(path, mode, tab) of the rows deeper than a top row the private sources name (the latest looks and the crawl
    submenus), or in the public build the allow-listed facts alone. A path a standing retraction of its opening names
    (--record --result retract --did open: a crawl's misreading, "Fixed Speed SIBY" for "Fixed Speed STBY") makes no
    row, and each path is read as the camera draws it (camkit.row_names.renamed: ROW_NAMES)."""
    if not src.private:
        return [(x["path"], x.get("mode"), x.get("tab")) for x in src.allowed
                if len(x.get("path") or []) > 1 and all(isinstance(p, str) and p for p in x["path"])]
    out = []
    for _, lk in latest_looks(src.looks):
        if len(lk.get("path") or []) > 1:
            out.append((lk["path"], lk.get("mode"), lk.get("tab")))
    crumbs = _pkg()._crumbs(src)
    for _run, _line, r in src.crawls:
        tab = (crumbs.get(r.get("page")) or [None])[0]
        for sub in r.get("submenu") or []:
            if isinstance(sub, dict) and sub.get("label"):
                out.append(([r.get("decided") or r.get("label") or "", sub["label"]], None, tab))
    # a retraction naming no mode takes the row out in every mode; one naming a mode, only a look's row in that mode
    gone = {(labels, mode) for labels, mode, did in retractions(src.looks) if did == "open"}
    return [(list(row_names.renamed(p, src.camera)), m, t) for p, m, t in out
            if all(isinstance(x, str) and x for x in p) and not _pkg().named_placeholder(src, p)
            and not {(tuple(_pkg().plain(x) for x in p), None), (tuple(_pkg().plain(x) for x in p), m or None)} & gone]


def placeholder_label(label) -> bool:
    """A label a look lap or a --network walk kept no name for (kit/crawl_run.py's WITHHELD_LABEL, "(withheld)";
    camkit.first_open.placeholder): no row the kit knows, docs/decisions/0024."""
    return str(label or "").startswith("(")


def named_placeholder(src: Sources, path) -> bool:
    """Whether a path holds a placeholder that the crawls name: under the row before its first placeholder, every
    position a crawl's submenu holds a placeholder at is, in another crawl of that row, a known label (a submenu of the
    same length): one of the rows the kit knows by name, so the placeholder is no row of its own. A placeholder no crawl
    names, or one under a row no crawl walked with it, stays a row (and so in view)."""
    cut = next((i for i, x in enumerate(path or []) if placeholder_label(x)), None)
    if not cut:
        return False
    if getattr(src, "_named_ph", None) is None:
        lists = {}

        def walk(node, parent):
            label = node.get("decided") or node.get("label") or ""
            path_ = (*parent, _pkg().plain(label))
            subs = [s for s in node.get("submenu") or [] if isinstance(s, dict)]
            if subs and label and not placeholder_label(label):
                lists.setdefault(path_, []).append([s.get("decided") or s.get("label") or "" for s in subs])
            for s in subs:
                walk(s, path_)
        for _run, _line, r in src.crawls:
            walk(r, ())
        named = set()
        for key, ls in lists.items():
            spots = {(len(ls_), i) for ls_ in ls for i, x in enumerate(ls_) if placeholder_label(x)}
            known = {(len(ls_), i) for ls_ in ls for i, x in enumerate(ls_) if x and not placeholder_label(x)}
            if spots and spots <= known:
                named.add(key)
        src._named_ph = named
    return tuple(_pkg().plain(x) for x in path[:cut]) in src._named_ph


def _crumbs(src: Sources) -> dict:
    """{page key: [tab, group]} of every page model on this computer (a crawl row names its page by key)."""
    if getattr(src, "_crumbs", None) is not None:
        return src._crumbs
    out = {}
    root = src.run_root
    if root is not None and root.is_dir():
        for d in sorted(root.glob("*/model.json"), key=lambda p: p.as_posix()):
            for p in _read_json(d) or []:
                if isinstance(p, dict) and p.get("breadcrumb"):
                    crumb = [x.strip() for x in str(p["breadcrumb"]).split(" > ")][:2]
                    for k in (p.get("key"), p.get("page")):         # a crawl row names its page by its counter
                        if k:
                            out.setdefault(k, crumb)
    src._crumbs = out
    return out




# ---------------------------------------------------------------- statuses

def _tie_unplaced(led: Ledger, settings: list, src: Sources) -> None:
    """Settings with no row tied to the row they belong to (placement missing): the menu row their proof went through
    (the private evidence's proved.menu), the row their name is (or starts "<row>: "), and the My Menu slots onto the
    hand tables' MY_MENU_ROW."""
    tops = [e for e in led.rows if len(e["path"]) == 1]
    by_label = {}
    for e in tops:
        by_label.setdefault(_pkg().plain(e["path"][0]), []).append(e)
    my_menu = set((src.camera_file.get("my_menu") or {}).get("records") or [])
    my_row = str(src.hand.get("MY_MENU_ROW") or "")
    my_entry = None
    if my_row:
        g, _, lab = my_row.rpartition(" > ")
        my_entry = next((e for e in tops if _pkg().plain(e["path"][0]) == _pkg().plain(lab) and (not g or _pkg().plain(e["group"]) == _pkg().plain(g))),
                        None)
    for s in settings:
        if s.get("row"):
            continue
        target = None
        menu = (s.get("proved") or {}).get("menu") if isinstance(s.get("proved"), dict) else None
        if menu:
            top = re.sub(r"\s*\[.*\]$", "", str(menu[0])).split(" > ")[0].strip()
            cands = by_label.get(_pkg().plain(top), [])
            target = next((e for e in cands if e["tab"] == s["tab"]), cands[0] if len(cands) == 1 else None)
        if target is None:
            cands = [e for e in by_label.get(_pkg().plain(s.get("name")), []) if e["tab"] == s["tab"]]
            target = cands[0] if cands else None
        if target is None and ": " in str(s.get("name")):
            cands = by_label.get(_pkg().plain(str(s["name"]).split(": ")[0]), [])
            target = cands[0] if len(cands) == 1 else None
        if target is None and my_entry is not None and s.get("id") in my_menu:
            target = my_entry
        if target is not None:
            target["tied"].append(s["key"])


def _tie_through(led: Ledger, settings: list) -> None:
    """The camera draws one setting under more than one page (a subject's own page and the Auto page): a row that holds
    no setting of its own, which a proof of a setting placed on another row went through (the private evidence's
    proved.menu, the menu rows its proofs went through: proofs chosen there changed that setting's record), takes the
    setting ("through"), and so does each row above it that holds none either. A row holding a setting of its own is
    left as it is; the public build has no proved.menu, and such rows come from looks alone."""
    for s in settings:
        p = s.get("proved")
        menus = p.get("menu") if isinstance(p, dict) else None
        if not s.get("row") or not isinstance(menus, list):
            continue                                # an unplaced setting: _tie_unplaced
        tab = s.get("row_tab") or s["tab"]
        for m in menus:
            # a proof's context ("[Movie mode]") and a table's cell (" / AEL Button @0.key.0") are no rows
            path = [x.strip() for x in re.sub(r"\s*\[[^\]]*\]$", "", str(m)).split(" / ")[0].split(" > ")]
            if len(path) < 2 or not all(path) or [placement.nth(x)[0] for x in path] == list(s["row"]):
                continue
            for n in range(2, len(path) + 1):
                for e in led.find(path[:n], tab=tab):
                    if not e["settings"] and not e["tied"] and s["key"] not in e["through"]:
                        e["through"].append(s["key"])


def _row_statuses(led: Ledger, facts: Facts, by_key: dict, src: Sources, doc_tier: str | None = None) -> None:
    _tie_unplaced(led, list(by_key.values()), src)
    _tie_through(led, list(by_key.values()))
    sony, header = save_load(src.camera_file)
    firsts = {}
    for e in led.rows:
        if len(e["path"]) == 1:
            firsts.setdefault((e["mode"], e["tab"], _pkg().plain(e["path"][0])), e)
    covered = set(records_covered(list(by_key.values())))
    for e in led.rows:
        _one_row(e, facts.of(e), by_key, sony, header, src.hand_proved, covered, doc_tier=doc_tier)
    for e in led.rows:                # a label the menu repeats in a tab: the first one holds the settings
        first = firsts.get((e["mode"], e["tab"], _pkg().plain(e["path"][0])))
        if len(e["path"]) == 1 and e["nth"] and first is not None and _pkg()._row_settings(led, first) \
                and not _pkg()._row_settings(led, e):
            e["status"] = first["status"]
            e["same_label_as"] = first["group"]
            e["_first"] = first             # its values left and options too (_values_left, decide); never written
            e.pop("cites", None)


def _one_row(e: dict, fx: dict, by_key: dict, sony: dict, header: set, hand_proved: dict, covered: set = None,
             doc_tier: str | None = None) -> None:
    """The row's status from its settings and facts (the first of STATUSES that applies), and what the private form
    cites: among them the records a look saw change that no setting covers (`covered`, records_covered's keys; a
    record a setting maps is no lead)."""
    keys = list(dict.fromkeys(e["settings"] + e["tied"] + e.get("through", [])))
    ss = [by_key[k] for k in keys if k in by_key]
    states = [setting_state(s, doc_tier) for s in ss]
    rule, opener, never_choose, closed = None, None, False, None
    for lab in e["path"]:
        rule = rule_class(lab)
        if rule:
            opener = openers(lab)
            never_choose = bool(safety.never_choose(lab))
            break
    # closed by rule: a never-open row a look lap does not open, as if never seen (the public form knows no body's
    # records); any other never-open row a look lap opens, and is not yet tried (docs/decisions/0024)
    if rule:
        closed = next((lab for lab in e["path"] if rule_class(lab) and safety.look_lap_refused(lab, False)), None)
    # a row whose own opening acts (safety.acts_on_open) that the never-open list does not name, its class None: an
    # action all the same (Shooting > Zoom > Zoom, the zoom itself; "Zoom" on that list would close the group Zoom)
    acts = rule is None and bool(e["path"]) and bool(safety.acts_on_open(e["path"][-1]))
    e["rule"], e["opener"] = rule, opener
    if never_choose:
        e["never_choose"] = True
    if e["tied"]:
        e["placement_missing"] = sorted(e["tied"])
    cites = []

    def first_of(*kinds):
        for k in kinds:
            if fx.get(k):
                return fx[k]
        return None
    path_t = tuple(e["path"])
    playback_look = [c for c in fx.get("looked") or [] if c.get("screen") == "playback"]
    status = None
    if ss and all(x == "proved" for x in states):
        status = "proved"
    elif fx.get("hand_changed") or any(bool(hand_proved.get(s["key"])) and setting_state(s, doc_tier) is None for s in ss):
        status = "proved by hand"
        cites = fx.get("hand_changed") or []
    elif ss and all(x in ("proved", "sampled") for x in states):
        status = "sampled"
    elif excluded_under(path_t, sony, header):
        # the row the list names, or a row below it (FTP Transfer Func., "its own file", and its rows)
        under = excluded_under(path_t, sony, header)
        status = "not in the settings file (Sony)"
        if under in header and under not in sony:
            e["header"] = True
        if sony.get(under):
            e["sony_note"] = sony[under]
        if fx.get("no_change_any"):
            e["confirmed"] = True
            cites = fx["no_change_any"]
    elif not ss and (fx.get("info") or rule == "address screen" or safety.address_screen(e["path"][-1])
                     or safety.owner_class(e["path"][-1]) == safety.LIFT_SERIAL
                     or any(re.search(r"disp(?:lay|\.)?\s?serial", r) for r in safety.readings(e["path"][-1]))):
        # before an action: the never-open list counts Display Serial Number among its actions, yet safety classes it a
        # serial number screen; and a row a look saw open an information screen is one. Version and Privacy Notice stay
        # actions: no public source says what they show, so only a look of theirs can make them information screens
        status = "information screen"
        if fx.get("info"):
            cites = fx["info"]
            e["fields"] = list(dict.fromkeys(x for c in fx["info"] for x in c.get("fields") or []))
        else:
            e["inferred"] = "class"
    elif not ss and (rule in ("action", "card action") or acts or fx.get("acted") or playback_look):
        status = "action, nothing to map"
        cites = fx.get("acted") or playback_look
        if not cites:
            e["inferred"] = "class"
    elif first_of("choose_nochange", "proof_nochange") and not first_of("changed", "proof_changed"):
        status = "tested, no record changes"
        cites = first_of("choose_nochange", "proof_nochange")
    elif "needs equipment" in states or fx.get("equipment"):
        status = "needs equipment"
        eq = next((c["blocker"]["equipment"] for c in fx.get("equipment") or [] if (c.get("blocker") or {}).get(
            "equipment")), None)
        e["equipment"] = eq or next((equipment_in((s.get("unproved_reason") or {}).get("why")) or
                                     "named in its setting's reason" for s in ss
                                     if setting_state(s, doc_tier) == "needs equipment"), None)
        cites = fx.get("equipment") or []
    elif "no proof possible" in states and all(x is not None for x in states):
        # every setting's state known: one with neither a proof nor a reason is still to prove
        status = "no proof possible"
        e["reason"] = sorted({(s.get("unproved_reason") or {}).get("kind") for s in ss
                              if setting_state(s, doc_tier) == "no proof possible"} - {None})
    elif fx.get("greyed") or fx.get("proof_refused") \
            or any(s.get("inactive_when") and not _is_unverified(s, doc_tier) for s in ss) \
            or any(isinstance(s.get("inactive_if"), dict) and not s["inactive_if"].get("hdmi_device")
                   and (not s["inactive_if"].get("family") or e.get("mode") in s["inactive_if"]["family"]) for s in ss) \
            or any(isinstance(c, dict) and not c.get("hdmi_device")
                   and (not c.get("family") or e.get("mode") in c["family"])
                   for s in ss for c in s.get("inactive_rules") or ()) \
            or any(e.get("mode") in (s.get("grey_in") or []) for s in ss):
        status = "greyed in state"
        cites = (fx.get("greyed") or []) + (fx.get("proof_refused") or [])
        blockers = [c["blocker"] for c in cites if c.get("blocker")]
        inact = [s["inactive_when"] for s in ss
                 if isinstance(s.get("inactive_when"), dict) and not _is_unverified(s, doc_tier)] + [
            s["inactive_if"] for s in ss if isinstance(s.get("inactive_if"), dict)
            and not s["inactive_if"].get("hdmi_device")
            and (not s["inactive_if"].get("family") or e.get("mode") in s["inactive_if"]["family"])
        ] + [
            r for s in ss for c in s.get("inactive_rules") or ()
            if isinstance(c, dict) and not c.get("hdmi_device")
            and (not c.get("family") or e.get("mode") in c["family"])
            for r in c.get("all") or () if isinstance(r, dict)
        ]
        rules = [{"row": r.get("name")} for r in inact if r.get("name")]
        if blockers or rules:
            e["blocker"] = (blockers or rules)[0]
        if not cites and (inact or any(e.get("mode") in (s.get("grey_in") or []) for s in ss)):
            e["inferred"] = "inactive_when"
    elif fx.get("kit"):
        status = "kit cannot read"
        cites = fx["kit"]
        msg = next((c.get("kit_message") for c in reversed(cites) if c.get("kit_message")), None)
        if msg:
            e["kit_message"] = msg
        e["kit"] = next((c.get("kit") for c in reversed(cites) if c.get("kit")), None)
    elif closed:
        status = "closed by rule"
    else:
        status = "not yet tried"
    e["status"] = status
    if cites:
        e["cites"] = cites
    seen_change = (fx.get("changed") or []) + (fx.get("changed_before") or [])
    if seen_change:
        covered = set(records_covered(list(by_key.values()))) if covered is None else covered
        new = sorted({k for c in seen_change for k in c.get("records") or [] if record_base(k) not in covered})
        if new:
            e["changed_in_looks"] = new
            e.setdefault("cites_changed", seen_change)
    if fx.get("looked"):
        e["looked"] = len(fx["looked"])
        opts = [o for c in fx["looked"] for o in c.get("options") or []]
        if opts:
            e["options_seen"] = list(dict.fromkeys(opts))


def _option_statuses(led: Ledger, settings: list, facts: Facts, src: Sources, doc_tier: str | None = None) -> None:
    sony, _header = save_load(src.camera_file)
    reasons = src.hand.get("UNPROVED") or {}
    follows = readout_follows(settings, doc_tier=doc_tier) if src.private else {}      # INFERRED is the private form's alone
    for s in settings:
        p = s.get("proved") if isinstance(s.get("proved"), dict) else None
        linear = bool(p and _pkg().definitions.is_camera_proved_setting(s, doc_tier)
                      and (p.get("sampled") or {}).get("linear") is True)
        proved, by_sample, inferred, either = proof_values(p, doc_tier=doc_tier)
        offered_not = {x.get("value") for x in s.get("not_offered") or [] if isinstance(x, dict)}
        hand = src.hand_proved.get(s["key"], set())
        state = setting_state(s, doc_tier)
        # a reason the hand tables give a setting a proof reached: no menu choice proves the values that proof does not
        # cover (the a1 II's Base Look copies, which only Camera Settings Reset writes): a fact of the model, by data
        why = reasons.get(s["key"])
        rest = state in ("proved", "sampled") and isinstance(why, list) and bool(why) and why[0] != "equipment"
        row = s.get("row") or []
        closed = next((rule_class(x) for x in row if rule_class(x)), None)
        in_sony = bool(excluded_under(tuple(row), sony, set()))
        values, cites = {}, {}
        for v, _lab in s.get("values") or []:
            fx = facts.by_option.get((s["key"], v), {})
            if v in proved or linear:
                st = "proved"
            elif v in either:
                st = PROVED_OR_SHARED
            elif v in hand or fx.get("hand_changed"):
                st = "proved by hand"
            elif v in by_sample:
                st = "sampled"
            elif v in offered_not:
                st = "not offered"
            elif in_sony:
                st = "not in the settings file (Sony)"
            elif fx.get("choose_nochange"):
                st = "tested, no record changes"
                cites[v] = fx["choose_nochange"]
            elif state == "needs equipment":
                st = "needs equipment"
            elif state == "no proof possible" or rest:
                st = "no proof possible"
            elif fx.get("greyed"):
                st = "greyed in state"
                cites[v] = fx["greyed"]
            elif closed:
                st = "closed by rule"
            else:
                st = "not yet tried"
            on = (follows.get(s["key"]) or {}).get(v)
            values[v] = INFERRED if st in INFERABLE and (v in inferred or on) else st
            if on and values[v] == INFERRED:
                cites[v] = [{"proved_on": on}] + list(cites.get(v) or [])
        if values:
            led.options.append({"key": s["key"], "path": row, "mode": s.get("row_mode") or MENU_MODE,
                                "values": values, "cites": cites})


# a setting whose note says so is a live readout the camera writes, which no choice tries (proof_report's readouts)
VIEW_ONLY = "view only"


def readout_follows(settings: list, doc_tier: str | None = None) -> dict:
    """{readout key: {value: the key of the setting a proof chose it on}} for each view-only readout (VIEW_ONLY in its
    note) that holds the codes of a setting placed on its own menu row: one that is no readout, whose values give two
    names at least of the readout's the readout's codes, and no name of the readout's another code. A value of the
    readout that a proof chose on such a setting (proof_values' proved: a whole proof's own choices, no shared list's
    names, no sample between points) is "inferred from a shared list" in the private form (_option_statuses); never
    proved, nor anything the definition holds (ISO in use, which the ISO setting's choices write). A value
    with no such namesake stays as it is."""
    by_row = {}
    for s in settings:
        if s.get("row"):
            by_row.setdefault(tuple(s["row"]), []).append(s)

    def readout(s):
        return VIEW_ONLY in str(s.get("note") or "").lower()
    out = {}
    for s in settings:
        if not readout(s) or not s.get("row"):
            continue
        mine = {v: lab for v, lab in s.get("values") or [] if isinstance(lab, str)}
        got = {}
        for o in by_row[tuple(s["row"])]:
            if o is s or readout(o) or not _pkg().definitions.is_camera_proved_setting(o, doc_tier):
                continue
            theirs = {v: lab for v, lab in o.get("values") or [] if isinstance(lab, str)}
            same = {v for v, lab in mine.items() if v in theirs and same_label(lab, theirs[v])}
            elsewhere = any(same_label(lab, t) for v, lab in mine.items() for w, t in theirs.items() if w != v)
            if len(same) < 2 or elsewhere:
                continue
            for v in sorted(same & proof_values(o["proved"], doc_tier=doc_tier)[0]):
                got.setdefault(v, o["key"])
        if got:
            out[s["key"]] = got
    return out


def proof_values(p: dict | None, doc_tier: str | None = None) -> tuple:
    """(proved, sampled, inferred, either): a setting's proof's values as the ledger reads them, the one reading for
    both forms (docs/decisions/0025). A whole proof (the private build, its names there) says value by value: proved,
    those its lean form lists that no rule named from another setting's proof nor a sample between its points (chosen
    on the setting, or a held value a hand table names); sampled, those named "sampled"; inferred, those the writer named
    from a shared list (camkit.definitions.inferred). A proof read lean (the public build) says what the public file
    says: its listed values proved, or sampled for a scale off its line, or, where the setting carries the mark
    (proved.shared), either (proved or inferred, the file does not say which). Unverified Draft proofs yield empty."""
    if not p or (p.get("evidence_tier") or doc_tier) == "unverified":
        return set(), set(), set(), set()
    listed = set(_pkg().definitions.lean_proof(p).get("values") or [])
    off_line = "sampled" in p and (p.get("sampled") or {}).get("linear") is not True
    if p.get("names"):
        chosen = set(p.get("values") or [])
        by_sample = {int(v) for v, src in p["names"].items() if src == "sampled"} - chosen
        inferred = _pkg().definitions.inferred(p)
        if off_line:
            return set(), listed - inferred, inferred, set()
        return listed - by_sample - inferred, by_sample, inferred, set()
    if p.get("shared"):
        return set(), set(), set(), listed
    return (set(), listed, set(), set()) if off_line else (listed, set(), set(), set())


def _values_left(led: Ledger) -> None:
    """Each row's values_left, once the values have their statuses: how many values of the settings placed on it (or
    tied to it) are still to try (LEFT: not yet tried, greyed in state, kit cannot read). A row with any is never
    settled, whatever its own status says of its settings (a setting proved on a few of its values is "proved"); a
    label the menu repeats takes the first one's. values_inferred beside it counts those inferred from a shared list
    (the private form's)."""
    by_key = {o["key"]: o for o in led.options}
    for e in led.rows:
        sts = [st for k in _pkg()._row_settings(led, e) for st in (by_key.get(k) or {}).get("values", {}).values()]
        n = sum(1 for st in sts if st in LEFT)
        if n:
            e["values_left"] = n
        if INFERRED in sts:
            e["values_inferred"] = sts.count(INFERRED)
    for e in led.rows:
        first = e.get("_first")
        for k in ("values_left", "values_inferred"):
            if first is not None and first.get(k):
                e[k] = first[k]


def _cite_shared(led: Ledger) -> None:
    """In the full build (the proof lines are this computer's): a value the writer named from a shared list (INFERRED,
    _option_statuses, from the definition's names: the ledger infers no shared list itself, docs/decisions/0025; a
    readout's value, readout_follows, cites its setting there) cites the
    setting of its shared list (shared_lists) it is proved on, before what it was (a notice that greyed it, its
    blocker), where the ledger's grouping finds one; the option carries the list's other settings and its own grounds
    (shared_list). The list's own check (unborne) is said by kit/tools/coverage.py --shared and decides nothing."""
    if not led.src.private:
        return
    opts = {o["key"]: o for o in led.options}
    for x in shared_lists(led):
        for k in x["keys"]:
            o, done = opts[k], False
            for v, st in o["values"].items():
                on = [t for t in x["proved"].get(v, []) if t != k]
                if st == INFERRED and on:
                    o["cites"][v] = [{"proved_on": on[0]}] + list(o["cites"].get(v) or [])
                    done = True
            if done:
                own = x["own"][k]
                o["shared_list"] = {"with": [t for t in x["keys"] if t != k], "own_proved": len(own["proved"]),
                                    "own_proofs": [{"proof": c["proof"], "run": c["run"]} for c in own["proofs"]]}


def unborne(led: Ledger, x: dict) -> list:
    """[(key, how many values inferred, why)] of the settings of a shared list (shared_lists) whose values the writer
    named from the list (INFERRED) where the list's own proof lines do not bear that out: a line of the setting's own
    reads a value as another than it wrote (a contradiction), or its own record shows fewer than SHARED_OWN of the
    list's values as the list names them. The ledger's check beside the writer's rule, said, deciding nothing."""
    opts = {o["key"]: o for o in led.options}
    wrong = {c["key"] for c in x["contradictions"]}
    out = []
    for k in x["keys"]:
        n = sum(1 for st in opts[k]["values"].values() if st == INFERRED)
        if not n:
            continue
        if k in wrong:
            out.append((k, n, "a proof line of its own reads a value as another"))
        elif len(own_values(x, k)) < SHARED_OWN:
            out.append((k, n, f"its own record shows {len(own_values(x, k))} of the list's values (the check asks "
                              f"{SHARED_OWN})"))
    return out


# ---------------------------------------------------------------- shared lists (one picker's slots, one table of codes)

# the statuses that say a value is proved on a setting: what a shared list lends, and what a setting's own record shows
PROVED_VALUE = ("proved", "proved by hand")


def shared_lists(led: Ledger) -> list:
    """The shared lists, settings that store one table of codes, as the definition draws them: settings that list the
    same values under the same names, two at least, and either sit on one menu row (placed on it, or tied to it; none a
    copy of another setting, copy_of: a picker's slots) or are elements of one array record (a profile's parameter, one
    element a profile), none of them a readout or a copy the camera writes with another setting (scalar false); settings
    joined by either way are one list. Each {"row": the first setting's row entry (None for none), "rows", "keys",
    "values": [[value, name]], "proved": {value: [the keys it is proved on]}, "own": {key: {"proved": [its proved
    values], "proofs": [{"proof", "run", "value"}: its own proof lines that agree with the list]}}, "contradictions":
    [{"key", "proof", "run", "wrote", "reads_as"}], "never_proved": [values none is proved on, that a setting still has
    to try], "no_own": [keys with a value still to try whose own record shows no value]}; the proof lines where this
    computer holds the runs (_list_proofs). Kept on the ledger (_cite_shared, unborne and shared_view read it). The
    lists are the ledger's own grouping, a view beside the writer's inference, which decides (docs/decisions/0025)."""
    if getattr(led, "_shared", None) is not None:
        return led._shared
    by_key = {s["key"]: s for s in led.src.definition.get("settings") or []}
    opts = {o["key"]: o for o in led.options}
    order = {k: i for i, k in enumerate(by_key)}
    found, names, row_of = {}, {}, {}
    for e in led.rows:
        if e.get("_first") is not None:
            continue
        for k in dict.fromkeys(e["settings"] + e["tied"]):
            s = by_key.get(k)
            if s is None or k not in opts or (k not in e["tied"] and (s.get("row") or []) != e["path"]):
                continue                            # a setting of a deeper row, counted on its own
            row_of.setdefault(k, e)
            for v, lab in s.get("values") or []:
                if isinstance(lab, str):
                    names.setdefault(id(e), {}).setdefault(v, set()).add(lab)
            if not s.get("copy_of") and s.get("scalar") is not False:
                found.setdefault(("row", id(e), json.dumps(s.get("values"))), []).append(k)
    for k, s in by_key.items():
        m = re.fullmatch(r"(.+)\[\d+\]", k)
        if m and k in opts and s.get("scalar") is not False:
            found.setdefault(("array", m.group(1), json.dumps(s.get("values"))), []).append(k)
    # settings joined by a row or an array are one list (the same values, either way)
    parent = {}

    def root(k):
        while parent.setdefault(k, k) != k:
            k = parent[k]
        return k
    for keys in found.values():
        for k in keys[1:]:
            parent[root(k)] = root(keys[0])
    joined = {}
    for keys in found.values():
        if len(keys) >= 2:
            joined.setdefault(root(keys[0]), set()).update(keys)
    out = []
    for members in joined.values():
        keys = sorted(members, key=order.get)
        values = [list(x) for x in by_key[keys[0]]["values"]]
        rows = list({id(row_of[k]): row_of[k] for k in keys if k in row_of}.values())
        named = {}
        for e in rows:
            for v, labs in names.get(id(e), {}).items():
                named.setdefault(v, set()).update(labs)
        for v, lab in values:
            named.setdefault(v, set()).add(lab)
        proved = {v: [k for k in keys if opts[k]["values"].get(v) in PROVED_VALUE] for v, _ in values}
        # what is left to try: the values some setting still has to try, the settings with such a value
        left = {(k, v) for k in keys for v, _ in values if opts[k]["values"].get(v) in LEFT}
        out.append({"row": rows[0] if rows else None, "rows": rows, "keys": keys, "values": values,
                    "proved": {v: ks for v, ks in proved.items() if ks},
                    "own": {k: {"proved": [v for v, _ in values if opts[k]["values"].get(v) in PROVED_VALUE],
                                "proofs": []} for k in keys},
                    "contradictions": [], "never_proved": [v for v, _ in values if not proved[v]
                                                           and any((k, v) in left for k in keys)],
                    "_names": named, "_left": {k for k, _ in left}})
    out.sort(key=lambda x: order[x["keys"][0]])
    _list_proofs(led, out)
    for x in out:
        x["no_own"] = [k for k in x["keys"] if not own_values(x, k) and k in x["_left"]]
        x.pop("_names")
        x.pop("_left")
    led._shared = out
    return out


def own_values(lst: dict, key: str) -> set:
    """The values a setting's own record shows agreeing with its shared list: those it is proved on, and those its own
    proof lines wrote and read as the list names them."""
    own = lst["own"][key]
    return set(own["proved"]) | {c["value"] for c in own["proofs"]}


def _list_proofs(led: Ledger, lists: list) -> None:
    """Each shared list's proof lines (the runs' proofs.jsonl, where this computer holds them): a line that changed a
    slot of the list (a record, or an element of an array record) is that slot's own; it agrees when one of its readings
    (pass 1's map label, the OCR reading, the reader's, a vote) names the value it wrote as a setting of the row names
    it (camkit.match.same), or reads as another slot's proof of that value read. A line that agrees with nothing and
    changed one slot alone contradicts the list when two independent readings (readings, _independent) name one other
    value of it, a name the row gives the written value aside; a line that changed several slots counts only where it
    agrees (the others moved with it). A value written that the list does not hold contradicts the slot too."""
    member = {k: x for x in lists for k in x["keys"]}
    lines = []
    for run, line, p in led.src.proofs:
        if p.get("applied") is False:
            continue
        hits = []
        for ch in p.get("changes") or []:
            if not isinstance(ch, dict):
                continue
            a, b = ch.get("after"), ch.get("before")
            if isinstance(a, list):
                hits += [(f"{ch.get('key')}[{i}]", y) for i, y in enumerate(a)
                         if not isinstance(b, list) or i >= len(b) or b[i] != y]
            else:
                hits.append((ch.get("key"), a))
        hits = [(k, v) for k, v in hits if k in member and isinstance(v, int) and not isinstance(v, bool)]
        texts = [t for t in [p.get("label")] + [t for _, t in readings(p)] if isinstance(t, str) and t.strip()]
        for k, v in hits:
            lines.append({"key": k, "value": v, "run": run, "proof": line, "texts": texts, "alone": len(hits) == 1,
                          "p": p})
    by_value = {}
    for c in lines:
        by_value.setdefault((id(member[c["key"]]), c["value"]), []).append(c)
    direct_leaves = {}
    pending = []
    for c in lines:
        x = member[c["key"]]
        held = c["value"] in {v for v, _ in x["values"]}
        named = x["_names"].get(c["value"], set())
        others = [t for o in by_value[(id(x), c["value"])] if o["key"] != c["key"] for t in o["texts"]]
        if held and (any(_same(t, n) for t in c["texts"] for n in named)
                     or any(_same(t, o) for t in c["texts"] for o in others)):
            x["own"][c["key"]]["proofs"].append({"proof": c["proof"], "run": c["run"], "value": c["value"]})
            base_len = len((x["row"] or {}).get("path") or ())
            p_path = c["p"].get("path") or ()
            if base_len and len(p_path) > base_len:
                direct_leaves.setdefault((id(x), c["key"]), set()).add(p_path[-1])
            continue
        if c["alone"]:
            pending.append(c)
    for c in pending:
        x = member[c["key"]]
        base_len = len((x["row"] or {}).get("path") or ())
        p_path = c["p"].get("path") or ()
        if base_len and len(p_path) > base_len:
            leaf = p_path[-1]
            own_leaves = direct_leaves.get((id(x), c["key"]), set())
            if own_leaves and leaf not in own_leaves and any(
                sk != c["key"] and leaf in direct_leaves.get((id(x), sk), ()) for sk in x["keys"]
            ):
                continue
        held = c["value"] in {v for v, _ in x["values"]}
        named = x["_names"].get(c["value"], set())
        reads_as = None
        if held:
            indep = readings(c["p"])
            for v, n in x["values"]:
                if v == c["value"] or n in named:
                    continue
                srcs = [s for s, t in indep if _same(t, n)]
                if any(_independent(a, b) for i, a in enumerate(srcs) for b in srcs[i + 1:]):
                    reads_as = v
                    break
            if reads_as is None:
                continue                            # unconfirmed: no two readings name it otherwise
        x["contradictions"].append({"key": c["key"], "proof": c["proof"], "run": c["run"], "wrote": c["value"],
                                    "reads_as": reads_as})


def shared_view(led: Ledger) -> list:
    """The lines kit/tools/coverage.py --shared prints: each shared list (its row, settings, values, how many are proved
    on some setting of it, how many settings show values of their own, its contradictions, and the settings whose
    values the writer named from it where its own proof lines do not bear that out, unborne), then the values no setting
    of its list is proved on and the settings whose own record shows no value, the camera work each needs, and last the
    values the writer named from another setting on settings the ledger groups in no list (its rule beside the
    ledger's grouping, docs/decisions/0025)."""
    lists = shared_lists(led)
    by_key = {s["key"]: s for s in led.src.definition.get("settings") or []}
    opts = {o["key"]: o for o in led.options}

    def place(x):
        e = x["row"]
        where = f"{e['mode']} > {e['tab']} > {e['group']} > {' > '.join(e['path'])}" if e else "no row"
        return where + (f" and {len(x['rows']) - 1} more rows" if len(x["rows"]) > 1 else "") + \
            f" ({x['keys'][0]}, {by_key[x['keys'][0]]['name']}, ...)"
    out = [f"{len(lists)} shared list{'s' if len(lists) != 1 else ''} (settings listing the same values on one row, "
           f"or one array record's elements), {sum(len(x['keys']) for x in lists)} settings; each with a value "
           "inferred or still to try on one of its settings:"]
    quiet = 0
    for x in lists:
        sts = [opts[k]["values"].get(v) for k in x["keys"] for v, _ in x["values"]]
        if not any(st in LEFT or st == INFERRED for st in sts) and not x["contradictions"] and not x["no_own"]:
            quiet += 1
            continue
        own = [len(own_values(x, k)) for k in x["keys"]]
        out.append(f"  {place(x)}: {len(x['keys'])} settings, {len(x['values'])} values; proved on some setting: "
                   f"{len(x['proved'])}; settings showing values of their own: {sum(1 for n in own if n)} (from "
                   f"{min(own)} to {max(own)} each); inferred: {sts.count(INFERRED)}; still to try: "
                   f"{sum(1 for st in sts if st in LEFT)}; contradictions: {len(x['contradictions'])}")
        for c in x["contradictions"]:
            name = dict((v, n) for v, n in x["values"])
            out.append(f"      {c['key']} {by_key[c['key']]['name']}: proof {c['run']} line {c['proof']} wrote "
                       f"{name.get(c['wrote'], c['wrote'])!r} but reads as "
                       f"{name.get(c['reads_as']) if c['reads_as'] is not None else 'a value the list does not hold'!r}")
        for k, n, why in unborne(led, x):
            out.append(f"      {k} {by_key[k]['name']}: {n} values the writer named from this list, not borne out by "
                       f"the list's own proof lines: {why}")
    out.append(f"  ({quiet} other lists: every value proved, or settled without inference, on every setting)")
    never = [(x, v) for x in lists for v in x["never_proved"]]
    out.append(f"values no setting of their list is proved on: {len(never)}")
    for x in lists:
        if x["never_proved"]:
            name = dict((v, n) for v, n in x["values"])
            out.append(f"  {place(x)}: " + "; ".join(f"{name[v]} ({v})" for v in x["never_proved"]))
    none = [(x, k) for x in lists for k in x["no_own"]]
    out.append(f"settings whose own record shows no value of their list: {len(none)}")
    for x, k in none:
        out.append(f"  {k} {by_key[k]['name']} ({place(x)})")
    # the writer's lists the ledger's grouping does not draw (a hold's bracket copy, a copy of another array): its rule
    # beside the ledger's, said
    grouped = {k for x in lists for k in x["keys"]}
    apart = [(o["key"], sum(1 for st in o["values"].values() if st == INFERRED)) for o in led.options
             if o["key"] not in grouped]
    apart = [(k, n) for k, n in apart if n]
    out.append(f"values the writer named from another setting, on settings in no shared list above: "
               f"{sum(n for _, n in apart)}")
    for k, n in apart:
        out.append(f"  {k} {by_key[k]['name']}: {n}")
    return out


def records_covered(settings: list) -> dict:
    """{record key: [the settings on it]}: a setting covers its own record (record_base of its key), and a live one the
    memory sets copy (in_sets) the sets' record of the same id too. A record it does not name is one no setting covers
    (unmapped): the records' statuses and kit/tools/leads.py judge it by this one rule."""
    on = {}
    for s in settings:
        base = record_base(s["key"])
        if not base:
            continue
        on.setdefault(base, []).append(s)
        if s.get("in_sets") and base.startswith("global:"):
            on.setdefault("set:" + base.split(":", 1)[1], []).append(s)
    return on


def _record_statuses(led: Ledger, settings: list, src: Sources, facts: Facts, doc_tier: str | None = None) -> None:
    on = records_covered(settings)
    leads = {}
    for part in ("live", "sets"):
        for x in (src.leads or {}).get(part) or []:
            if isinstance(x, dict) and record_base(x.get("key")):
                leads[record_base(x["key"])] = x
    keys = set(src.records) or set(on)
    for k in sorted(keys, key=lambda k: (k.split(":")[0] != "global", int(k.split(":")[1], 16))):
        size, count = src.records.get(k, (None, None))
        ss = on.get(k, [])
        entry = {"key": k}
        if size is not None:
            entry["bytes"] = size * count
        fields = [s for s in ss if "@" in s["key"]]
        mapped = {int(m.group(1)) for s in ss if (m := re.search(r"\[(\d+)\]$", s["key"]))}
        whole_rec = any("@" not in s["key"] and "[" not in s["key"] for s in ss)
        states = [setting_state(s, doc_tier) for s in ss]
        if fields and size is not None and FIELD_BYTES * len(fields) < size * count:
            entry["status"] = "partly named"
            entry["named_bytes"] = FIELD_BYTES * len(fields)
        elif mapped and size is not None and count and count > 1 and not fields and not whole_rec and len(mapped) < count:
            entry["status"] = "partly named"
            entry["named_bytes"] = size * len(mapped)
        elif ss and all(x is not None for x in states) and any(x in ("proved", "sampled") for x in states):
            entry["status"] = "proved"
        elif ss and all(x in ("needs equipment", "no proof possible") for x in states):
            entry["status"] = "named, no proof possible"
            entry["kind"] = sorted({(s.get("unproved_reason") or {}).get("kind") for s in ss} - {None})
        elif ss:
            entry["status"] = "named, not proved"
        else:
            lead = leads.get(k)
            seen = facts.changed_records.get(k) or ([{"report": "new"}] if k in src.report_new else []) or \
                ([{"accepted": "new"}] if k in src.accepted_new else [])
            if seen or (lead and lead.get("cls") not in (None, "NEVER")):
                entry["status"] = "changed, no row attributed"
                entry["cites"] = seen or [{"leads": lead.get("cls"), "changes": lead.get("changes")}]
            elif lead and lead.get("cls") == "NEVER":
                entry["status"] = "unmapped, never seen to change"
                entry["cites"] = [{"leads": "NEVER"}]
            else:
                entry["status"] = "unmapped, not examined"
        led.records.append(entry)


# ---------------------------------------------------------------- the proofs' validity

def value_of(s: dict, after):
    """The value a change's `after` (a record's value, as camset gives it) holds for the setting `s` (a whole record,
    an element "[i]" or a byte field "@n"), or None where it cannot be told."""
    key = s["key"]
    m = re.search(r"\[(\d+)\]$", key)
    if m:
        return after[int(m.group(1))] if isinstance(after, list) and int(m.group(1)) < len(after) else None
    m = re.search(r"@(\d+)$", key)
    if m:
        if not isinstance(after, list):
            return None
        o, n = int(m.group(1)), FIELD_BYTES
        raw = after[o:o + n]
        if len(raw) != n or not all(isinstance(x, int) and 0 <= x < 256 for x in raw):
            return None
        vals = {v for v, _ in s.get("values") or []}
        for signed in (False, True):
            v = int.from_bytes(bytes(raw), "little", signed=signed)
            if not vals or v in vals:
                return v
        return None
    return after if isinstance(after, int) else None


def readings(p: dict) -> list:
    """[(source, text)] of the independent readings a proof records of the option it chose: the OCR reading under the
    cursor ("shown", source "ocr") and the vision reader's ("vlm", "reader"), and each vote a proof carries
    ({"source": "ocr:<engine>" or "reader:<model>", "text"}: camkit.reading's). pass 1's map label ("label") is none:
    the prover matched it itself before choosing."""
    out = [(src, str(p[k])) for k, src in (("shown", "ocr"), ("vlm", "reader"))
           if isinstance(p.get(k), str) and p[k].strip()]
    out += [(str(v["source"]), str(v["text"])) for v in p.get("votes") or []
            if isinstance(v, dict) and isinstance(v.get("source"), str) and isinstance(v.get("text"), str)
            and v["text"].strip()]
    return out


def _independent(a: str, b: str) -> bool:
    """Two readings' sources are independent: not one source twice, and not a family's reading beside a vote of one of
    that family ("ocr" beside "ocr:<engine>", "reader" beside "reader:<model>": it may be that engine's or that
    model's). Two engines' or two models' votes are independent."""
    return a != b and not any(x in ("ocr", "reader") and y.startswith(x + ":") for x, y in ((a, b), (b, a)))


def readings_agree(p: dict) -> tuple:
    """(how many independent readings name the option, whether two of them agree): two readings of independent sources
    (_independent) naming it alike, compared whole (camkit.match.same: "On" is not "Continuous", "ISO 100" not "ISO
    1000", "1/250" not "1/2500")."""
    rs = readings(p)
    agree = any(_independent(rs[i][0], rs[j][0]) and _same(rs[i][1], rs[j][1])
                for i in range(len(rs)) for j in range(i + 1, len(rs)))
    return len(rs), agree


def _attributed(led: Ledger, path: list, by_key: dict) -> set:
    """The records of the settings placed on the row at `path` (or tied to it), and their copies."""
    memo = led.__dict__.setdefault("_attributed", {})
    if tuple(path) not in memo:
        memo[tuple(path)] = _attributed_now(led, path, by_key)
    return memo[tuple(path)]


def _attributed_now(led: Ledger, path: list, by_key: dict) -> set:
    out = set()
    for e in led.find(path):
        for k in _pkg()._row_settings(led, e):
            out.add(record_base(k))
            s = by_key.get(k) or {}
            for c in (s.get("copies") or []) + [s.get("copy_of")] + list(s.get("copy_for") or []):
                if isinstance(c, str):
                    out.add(record_base(c))
    out |= {record_base(k) for k, s in by_key.items() if (s.get("row") or [])[:len(path)] == list(path)}
    return out - {None}


def _validity(led: Ledger, by_key: dict, src: Sources) -> None:
    """Each proof checked by PROOF_VALIDITY from what proofs.jsonl holds: "valid", "inferred" (the saved option chosen
    again, an attempt's last, changing nothing: its value is the start file's) or "unchecked" naming the conditions
    missing; per (row, context, table slot/cell, option) the first valid proof is its evidence bundle, and every proof beside it a
    repeat. A line the camera did not apply ("applied": false: refused, or an option drawn grey never tried) is no
    proof, whatever it carries (an older refused line's diff is another option's)."""
    volatile = _pkg()._volatile(src)
    closing = _pkg()._closing_proofs(src)
    groups = {}
    checked = []
    for run, line, p in src.proofs:
        if not isinstance(p.get("path"), list) or p.get("applied") is False:
            continue
        path = p["path"]
        changes = [c for c in p.get("changes") or [] if isinstance(c, dict)]
        keys = {record_base(c.get("key")) for c in changes} - volatile - {None}
        attributed = _attributed(led, path, by_key)
        inferred = (run, line) in closing and not keys
        a = bool(keys) and keys <= attributed
        n, agree = readings_agree(p)
        # the value the option wrote into the row's own settings' records alone: a side effect on another record never
        # makes two options look distinct
        own = sorted((c.get("key"), json.dumps(c.get("after"))) for c in changes if record_base(c.get("key")) in attributed)
        sig = "start" if not own else json.dumps(own)
        # Sub-controls (table slots, fields, Creative Look, WB grid, axis, untick) reuse indices within one path.
        sub = _pkg().proof_subscope(p)
        scope = (tuple(path), p.get("context"), json.dumps(sub, sort_keys=True))
        g = (scope, run)
        idx = json.dumps(p.get("index"))
        groups.setdefault(g, []).append((idx, sig))
        checked.append({"run": run, "line": line, "path": path, "context": p.get("context"), "index": idx,
                        "option": p.get("label"), "a": a, "b": agree, "one_reading": n < 2, "inferred": inferred,
                        "d": p.get("attempt") in src.attempts if p.get("attempt") else None, "group": g, "sub": sub,
                        "p": p})
    for c in checked:
        entries = groups[c["group"]]
        by_idx = {}
        sigs = []
        for idx, sig in entries:
            if idx == "null":
                sigs.append(sig)
            else:
                if idx not in by_idx:
                    sigs.append(sig)
                by_idx.setdefault(idx, set()).add(sig)
        distinct = all(len(s) == 1 for s in by_idx.values()) and len(set(sigs)) == len(sigs)
        sub = c["sub"]
        if sub is None:
            walked = src.maps.get(tuple(c["path"]))
        elif sub[0] is not None and sub[0][0] == "fields" and sub[1] is None:
            walked = getattr(src, "field_maps", {}).get((tuple(c["path"]), sub[0][1]))
        else:
            walked = None
        c["c"] = distinct and (walked is None or len(sigs) == walked)
        c["walked"] = walked
        c["missing"] = [k for k in REQUIRED if not c[k]]
        c["valid"] = not c["inferred"] and not c["missing"]
        c["state"] = "valid" if c["valid"] else "inferred" if c["inferred"] else "unchecked"
    by_option, repeats = {}, 0
    for c in checked:
        scope, _ = c["group"]
        k = (*scope, c["index"])
        by_option.setdefault(k, []).append(c)
    shas = {}
    for e in src.downloads:
        if e.get("path") and e.get("sha256"):
            shas[Path(str(e["path"])).name] = e["sha256"]
            shas[str(e["path"])] = e["sha256"]
    bundles = []
    for k, cs in by_option.items():
        valid = [c for c in cs if c["valid"]]
        if valid:
            repeats += len(cs) - 1
            c = valid[0]
            p = c["p"]
            kind = p.get("kind")
            idx_val = p.get("index")
            sub_meta = {}
            if kind == "table":
                if p.get("nth"):
                    sub_meta["nth"] = p["nth"]
                if p.get("option") is not None:
                    sub_meta["slot"] = p["option"]
                if p.get("cell") is not None:
                    sub_meta["cell"] = p["cell"]
            elif kind == "fields":
                if isinstance(idx_val, list) and idx_val:
                    sub_meta["field"] = idx_val[0]
            elif kind == "look":
                if p.get("option") is not None:
                    sub_meta["slot"] = p["option"]
                if p.get("param") is not None:
                    sub_meta["param"] = p["param"]
            elif kind == "wbgrid":
                if p.get("option") is not None:
                    sub_meta["slot"] = p["option"]
                if isinstance(idx_val, list) and len(idx_val) >= 2:
                    sub_meta["axis"] = idx_val[1]
            elif kind in ("axis", "lookbase") and p.get("option") is not None:
                sub_meta["slot"] = p["option"]
            if p.get("untick"):
                sub_meta["untick"] = True
            bundles.append({"path": list(k[0]), "context": k[1], **sub_meta, "option": c["option"], "run": c["run"],
                            "line": c["line"],
                            "before": {"file": p.get("base"), "sha256": shas.get(f"{c['run']}/dat/{p.get('base')}")
                                       or shas.get(str(p.get("base")))},
                            "after": {"file": p.get("dat"), "sha256": shas.get(f"{c['run']}/dat/{p.get('dat')}")
                                      or shas.get(str(p.get("dat")))},
                            "frames": [x for x in (p.get("chosen_frame"), p.get("row_frame")) if x]})
    missing = {}
    for c in checked:
        for m in c["missing"]:
            if not c["inferred"]:
                missing[m] = missing.get(m, 0) + 1
    led.proof_summary = {"proofs": len(checked), "valid": sum(c["valid"] for c in checked),
                         "inferred": sum(c["inferred"] for c in checked),
                         "unchecked": sum(c["state"] == "unchecked" for c in checked), "missing": missing,
                         "one_reading": sum(c["one_reading"] for c in checked),
                         "options_with_a_valid_proof": len(bundles), "repeats_of_a_valid_proof": repeats}
    led.bundles = bundles
    led.proof_checks = [{k: v for k, v in c.items() if k not in ("p", "group", "sub")} for c in checked]
    # each proved value: valid when one proof of the option naming it is, else what its proofs miss; a value only a
    # closing proof chose is inferred
    for c in checked:
        es = led.find(c["path"])
        if not es or not isinstance(c["option"], str):
            continue
        for k, v in _pkg()._values_named(led, es[0], by_key, c["option"]):
            have = led.option_validity.get((k, v))
            if c["valid"]:
                led.option_validity[(k, v)] = "valid"
            elif c["inferred"]:
                if have is None:
                    led.option_validity[(k, v)] = "inferred (the saved option chosen again: the start file's value)"
            elif have != "valid":
                led.option_validity[(k, v)] = f"unchecked ({', '.join(c['missing'])})"
    # each proved row's tally
    per_row = {}
    for c in checked:
        t = per_row.setdefault(tuple(c["path"]), {"valid": 0, "inferred": 0, "unchecked": {}, "repeats": 0})
        if c["valid"]:
            t["valid"] += 1
        elif c["inferred"]:
            t["inferred"] += 1
        for m in (c["missing"] if not c["inferred"] else []):
            t["unchecked"][m] = t["unchecked"].get(m, 0) + 1
    for k, cs in by_option.items():
        if any(c["valid"] for c in cs):
            per_row[k[0]]["repeats"] += len(cs) - 1
    for e in led.rows:
        t = per_row.get(tuple(e["path"]))
        if t:
            e["proofs"] = t


# ---------------------------------------------------------------- the two forms

ROW_PUBLIC = ("mode", "tab", "group", "path", "nth", "status", "same_label_as", "rule", "opener", "never_choose",
              "placement_missing", "blocker", "equipment", "fields", "reason", "confirmed", "header", "sony_note",
              "inferred", "values_left")
ROW_PRIVATE = ROW_PUBLIC + ("values_inferred", "through", "source", "cites", "kit_message", "kit", "changed_in_looks",
                            "cites_changed", "looked", "options_seen", "proofs")
# a blocker's keys the public form holds: the row an inactive_when names, never an option (the state it stood in)
PUBLIC_BLOCKER_KEYS = ("row",)
ABOUT = ("What is settled about this camera's menus and file, printed by kit/tools/coverage.py --print from the "
         "public sources alone (the definition, the hand tables, the camera file, the Help Guide's menu list, "
         "camkit.safety) and the few facts a look establishes that hold for every camera of the model (an "
         "information screen and its field names, a row that acts when opened, a hand check that changed a record, "
         "a row of the maker's Save/Load list seen to change nothing): one status per row, per value of each setting "
         "and per record, in the order of precedence docs/DATA_CONTRACTS.md gives (docs/decisions/0023). Nothing "
         "observed of the camera's state, never a run, a date, a hash, a current option or a value "
         "(docs/decisions/0016). A record \"unmapped\": " + UNMAPPED_MEANS + " (docs/decisions/0027).")


def _row_out(e: dict, keys, private: bool) -> dict:
    out = {}
    for k in keys:
        v = e.get(k)
        if k == "nth":
            if v:
                out[k] = v
            continue
        if v in (None, [], {}, False, 0):
            continue
        if k == "blocker" and isinstance(v, dict):
            v = {bk: bv for bk, bv in v.items() if bk in (BLOCKER_KEYS if private else PUBLIC_BLOCKER_KEYS) and bv}
            if not v:
                continue
        out[k] = v
    return out


def _doc(led: Ledger, private: bool) -> dict:
    model, _, fw = led.camera.partition("_fw")
    options = []
    for o in led.options:
        groups = {}
        for v, st in o["values"].items():
            groups.setdefault(st, []).append(v)
        options.append({"key": o["key"], "statuses": {st: groups[st] for st in STATUS_NAMES if st in groups}})
    records = []
    for r in led.records:
        x = {"key": r["key"], "status": PUBLIC_RECORD.get(r["status"], r["status"])}
        for k in ("kind", "named_bytes"):
            if r.get(k):
                x[k] = r[k]
        records.append(x)
    return {"$schema": SCHEMA_REF, "about": ABOUT, "format": FORMAT, "model": model, "firmware": fw,
            "rows": [_row_out(e, ROW_PRIVATE if private else ROW_PUBLIC, private) for e in led.rows],
            "options": options, "records": records}


def public_doc(led: Ledger) -> dict:
    """The public lean form (kit/tools/coverage.py --print; never kept in a file), made from public_ledger(led): the
    public sources and the allow-listed facts alone, whatever else `led` was built from."""
    return _doc(public_ledger(led), private=False)


def private_doc(led: Ledger) -> dict:
    """The private form (beside the looks file), the full build's: each status with its citations, the kit's
    messages, the records seen changing, the proofs' validity and one evidence bundle per valid proof."""
    doc = _doc(led, private=True)
    doc.pop("$schema", None)
    doc["about"] = ("The private form of " + led.camera + "'s coverage ledger (kit/tools/coverage.py --write): each "
                    "status with its citations (looks, crawls, proofs, scans), the proofs' validity and one evidence "
                    "bundle per valid proof. Never published (docs/decisions/0016).")
    for o, x in zip(led.options, doc["options"], strict=True):
        if o["cites"]:
            x["cites"] = {str(v): c for v, c in o["cites"].items()}
        valid = {str(v): led.option_validity[(o["key"], v)] for v in o["values"] if (o["key"], v) in led.option_validity}
        if valid:
            x["validity"] = valid
        if o.get("shared_list"):
            x["shared_list"] = o["shared_list"]
    doc["records"] = [dict(r) for r in led.records]
    doc["unresolved_looks"] = led.unresolved
    doc["proofs"] = led.proof_summary
    doc["bundles"] = led.bundles
    return doc


def text(doc: dict) -> str:
    """The form as written: its keys in order, each row, option and record on a line of its own (deterministic: the
    same ledger gives the same bytes)."""
    lines = ["{"]
    items = list(doc.items())
    for i, (k, v) in enumerate(items):
        end = "," if i < len(items) - 1 else ""
        if isinstance(v, list) and v and all(isinstance(x, dict) for x in v):
            lines.append(f" {json.dumps(k)}: [")
            for j, x in enumerate(v):
                lines.append("  " + json.dumps(x, ensure_ascii=False) + ("," if j < len(v) - 1 else ""))
            lines.append(" ]" + end)
        else:
            lines.append(f" {json.dumps(k)}: {json.dumps(v, ensure_ascii=False)}{end}")
    lines.append("}")
    return "\n".join(lines) + "\n"


def vocabulary(camera: str, data_dir: Path = None) -> Vocab | None:
    """The closed vocabulary of a camera's public form (Vocab), from its public definition (definitions.path) and the
    data folder's Help Guide list and camera file (`data_dir`, else the camera's own); None with no definition."""
    p = _pkg().definitions.path(camera)
    if not p.exists():
        return None
    ddir = Path(data_dir) if data_dir is not None and Path(data_dir).is_dir() else _pkg().definitions.data_dir(camera)
    try:
        help_rows = jsonl.read(ddir / f"help_guide_menu_{camera}.jsonl", bad="skip")
    except (OSError, ValueError):
        help_rows = []
    return _pkg().Vocab(_pkg().definitions.load_public(p), help_rows, _read_json(ddir / f"camera_{camera}.json") or {})


def schema_problems(doc, schema_name: str = "coverage") -> list:
    """Where a public form (or its seen file, schema_name "coverage-seen") breaks its schema in schemas/, in words (at
    most five)."""
    try:
        import jsonschema
    except ImportError:
        return ["jsonschema is not installed (kit/requirements.txt): the schema could not be checked"]
    schema = json.loads((_pkg().ROOT / "schemas" / f"{schema_name}.schema.json").read_text(encoding="utf-8"))
    errs = sorted(jsonschema.Draft202012Validator(schema).iter_errors(doc), key=lambda e: list(e.absolute_path))
    return [f"schema: {'/'.join(str(x) for x in e.absolute_path) or 'top'}: {e.message[:160]}" for e in errs[:5]]


def _head_problems(doc, camera: str, about: str, schema_ref: str) -> list:
    out = []
    model, _, fw = str(camera).partition("_fw")
    if doc.get("model") != model or doc.get("firmware") != fw:
        out.append(f"model and firmware are not {camera}'s")
    if doc.get("about") != about:
        out.append("about is not the kit's own words")
    if doc.get("$schema", schema_ref) != schema_ref:
        out.append("$schema is not the schema's path")
    return out


def _place_problems(r: dict, w: str, vocab: Vocab, bad) -> None:
    if r.get("mode") not in _pkg().MODES:
        bad(w, "mode", r.get("mode"))
    if r.get("tab") not in vocab.tab_set:
        bad(w, "tab", r.get("tab"))
    if r.get("group") not in vocab.group_set and r.get("group") != "":
        bad(w, "group", r.get("group"))
    for x in r.get("path") or []:
        if x not in vocab.label_set:
            bad(w, "label", x)
    for x in r.get("fields") or []:
        if x not in vocab.fields:
            bad(w, "field", x)


def vocabulary_problems(doc, vocab: Vocab | None, camera: str) -> list:
    """Where a public form holds a word its closed vocabulary does not (Vocab): a row's path, a blocker's row or
    same_label_as that no public source names, a field that is not one of the kit's address field names, an equipment,
    a note or a reason kind of another wording, a mode, tab or group no source has, an about other than the kit's own;
    and a status a state seen or a kit's failure gives (NEVER_PUBLIC), a "greyed in state" not inferred from an
    inactive_when, a value greyed. Nothing is free text."""
    if not isinstance(doc, dict):
        return ["not a JSON object"]
    if vocab is None:
        return [f"no definition for {camera}: the form's words cannot be checked against it"]
    out = _head_problems(doc, camera, ABOUT, SCHEMA_REF)

    def bad(where, what, word):
        out.append(f"{where}: {what} {word!r} is no word of the public sources")
    for i, r in enumerate(doc.get("rows") or []):
        if not isinstance(r, dict):
            continue
        w = f"rows[{i}]"
        _place_problems(r, w, vocab, bad)
        if "same_label_as" in r and r["same_label_as"] not in vocab.group_set:
            bad(w, "same_label_as", r["same_label_as"])
        b = r.get("blocker")
        if b is not None and (not isinstance(b, dict) or set(b) - set(PUBLIC_BLOCKER_KEYS)
                              or b.get("row") not in vocab.label_set):
            bad(w, "blocker", b)
        if "equipment" in r and r["equipment"] not in EQUIPMENT_NAMES:
            bad(w, "equipment", r["equipment"])
        if "sony_note" in r and r["sony_note"] not in vocab.notes:
            bad(w, "sony_note", r["sony_note"])
        for x in r.get("reason") or []:
            if x not in vocab.kinds:
                bad(w, "reason", x)
        st = r.get("status")
        if st in NEVER_PUBLIC:
            out.append(f"{w}: the status {st!r} rests on what this computer's runs hold, never public")
        if st == "greyed in state" and r.get("inferred") != "inactive_when":
            out.append(f"{w}: \"greyed in state\" in public is the definition's inactive_when alone")
    for i, o in enumerate(doc.get("options") or []):
        if not isinstance(o, dict):
            continue
        for st in o.get("statuses") or {}:
            if st in NEVER_PUBLIC or st == "greyed in state":
                out.append(f"options[{i}]: the status {st!r} rests on what this computer's runs hold, never public")
    for i, r in enumerate(doc.get("records") or []):
        for x in (r.get("kind") or []) if isinstance(r, dict) else []:
            if x not in vocab.kinds:
                bad(f"records[{i}]", "kind", x)
    return out


def _text_problems(doc, raw: str = None) -> list:
    """A key of PRIVATE_KEYS at any depth; in any text a hash or a kit commit (seven hex digits or more), a date (a time
    after it too) or a run's folder; in the whole text a run's name or a date (definitions.RUN_OR_DAY)."""
    out = []

    def walk(x, where):
        if isinstance(x, dict):
            for k, v in x.items():
                if k in PRIVATE_KEYS:
                    out.append(f"the key {k!r} ({where or 'top'}): private evidence")
                walk(v, f"{where}.{k}" if where else k)
        elif isinstance(x, list):
            for i, v in enumerate(x):
                walk(v, f"{where}[{i}]")
        elif isinstance(x, str):
            for rx, what in ((HEX_RUN, "a hash or a kit commit"), (DATE, "a date"), (RUN_FOLDER, "a run's folder")):
                m = rx.search(x)
                if m:
                    out.append(f"{what} in {where or 'top'} ({m.group(0)!r})")
    walk(doc, "")
    raw = raw if raw is not None else json.dumps(doc)
    return out + [f"names {m!r}" for m in sorted(set(_pkg().definitions.RUN_OR_DAY.findall(raw)))]


def _vocab_for(doc, vocab, camera, data_dir) -> tuple:
    camera = camera or (f"{doc.get('model')}_fw{doc.get('firmware')}" if isinstance(doc, dict) else "")
    if vocab is None and isinstance(doc, dict):
        try:
            vocab = vocabulary(camera, data_dir)
        except (SystemExit, OSError, ValueError):
            vocab = None
    return vocab, camera


def public_problems(doc, raw: str = None, vocab: Vocab = None, camera: str = None, data_dir: Path = None) -> list:
    """Where a public coverage form holds what decision 16 keeps private, in words; [] for a lean one: _text_problems,
    what the schema refuses (schemas/coverage.schema.json) and any word outside its closed vocabulary
    (vocabulary_problems: `vocab`, else the camera's, `camera` or the form's own model and firmware, its Help Guide list
    and camera file in `data_dir`)."""
    vocab, camera = _vocab_for(doc, vocab, camera, data_dir)
    return _text_problems(doc, raw) + schema_problems(doc) + vocabulary_problems(doc, vocab, camera)


def seen_problems(doc, raw: str = None, vocab: Vocab = None, camera: str = None, data_dir: Path = None) -> list:
    """Where a seen file holds what decision 16 keeps private or a word its closed vocabulary does not, in words:
    _text_problems, its schema (schemas/coverage-seen.schema.json), and in each fact a mode, tab, group or row label no
    public source has, a field that is not one of the kit's address field names, a value not of the setting it names;
    an about other than the kit's own."""
    vocab, camera = _vocab_for(doc, vocab, camera, data_dir)
    out = _text_problems(doc, raw) + schema_problems(doc, "coverage-seen")
    if not isinstance(doc, dict):
        return out
    if vocab is None:
        return out + [f"no definition for {camera}: the seen file's words cannot be checked against it"]
    out += _head_problems(doc, camera, _pkg().SEEN_ABOUT, SEEN_SCHEMA_REF)

    def bad(where, what, word):
        out.append(f"{where}: {what} {word!r} is no word of the public sources")
    for i, x in enumerate(doc.get("facts") or []):
        if not isinstance(x, dict):
            continue
        _place_problems(x, f"facts[{i}]", vocab, bad)
        for key, codes in (x.get("values") or {}).items() if isinstance(x.get("values"), dict) else ():
            for code in codes if isinstance(codes, list) else [codes]:
                if code not in vocab.values.get(key, ()):
                    bad(f"facts[{i}]", "value", f"{key} {code}")
    return out


def public_build_text(camera: str, data_dir: Path = None, definition: Path = None) -> str:
    """The public form as the camera's public sources and its seen file give it (public_build), as written."""
    return _pkg().text(public_doc(public_build(camera, data_dir, definition)))


def public_build_problems(camera: str, data_dir: Path = None) -> list:
    """Where the camera's public form, as its public sources and seen file give it (public_build_text), is not one the
    public form may be (public_problems: its schema, its closed vocabulary, no private key, date, hash or run), or its
    seen file is not (seen_problems, each line starting with the file's name), in words; [] for a lean pair. The form
    is printed, never kept (docs/decisions/0023), so there is no file to compare it with: this is what
    kit/tools/coverage.py --check and the tests ask of it, in any clone."""
    if not _pkg().definitions.path(camera).exists():
        return [f"no definition for {camera}: kit/definition_update.py --write makes one"]
    try:
        t = public_build_text(camera, data_dir)
    except (SystemExit, OSError, ValueError) as e:
        return [f"its public build could not be made ({type(e).__name__}: {e})"]
    vocab = vocabulary(camera, data_dir)
    out = public_problems(json.loads(t), t, vocab=vocab, camera=camera)
    seen = seen_file(camera, data_dir)
    if seen.exists():
        st = seen.read_text(encoding="utf-8")
        try:
            doc = json.loads(st)
        except ValueError:
            return out + [f"{seen.name}: it is not valid JSON"]
        out += [f"{seen.name}: {x}" for x in seen_problems(doc, st, vocab=vocab, camera=camera)]
    return out


def seen_doc(camera: str, facts: list) -> dict:
    model, _, fw = camera.partition("_fw")
    return {"$schema": SEEN_SCHEMA_REF, "about": _pkg().SEEN_ABOUT, "format": FORMAT, "model": model, "firmware": fw,
            "facts": facts}


def _replace(p: Path, t: str, private: bool = False) -> Path:
    mode = 0o600 if private else None
    return atomic.atomic_write_text(p, t, mode=mode)


def write(led: Ledger, private_path: Path = None, seen_path: Path = None) -> list:
    """The seen file and (unless private_path is False) the private form written; the paths written. The public form
    is never written (docs/decisions/0023): kit/tools/coverage.py --print prints it, the build of the public sources and
    the seen file. The seen file (public_seen: the committed facts with the looks' own, the looks' retractions taking
    committed ones out) is written where the looks file is on this computer, or where there is none yet. Nothing is
    written when seen_problems refuses the seen file or public_problems the public form it gives (ValueError)."""
    out = []
    seen = Path(seen_path) if seen_path is not None else seen_file(led.camera, led.src.given.get("data_dir"))
    vocab = _pkg().vocab_of(public_ledger(led).src)
    t = _pkg().text(public_doc(led))
    why = public_problems(json.loads(t), t, vocab=vocab, camera=led.camera)
    st = _pkg().text(seen_doc(led.camera, public_seen(led)))
    why += seen_problems(json.loads(st), st, vocab=vocab, camera=led.camera)
    if why:
        raise ValueError(f"nothing written: the seen file or the public form it gives would hold private evidence: "
                         f"{'; '.join(why[:3])}")
    if led.src.looks_present or not seen.exists():
        out.append(_replace(seen, st))
    if private_path is not False and led.src.private:
        out.append(_replace(Path(private_path) if private_path is not None else private_file(led.camera),
                            _pkg().text(private_doc(led)), private=True))
    return out


