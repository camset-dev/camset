"""The plain pass, for any definition but the ILCE-1M2 firmware 4.00's: each proved value the label the camera showed,
a record the definition lacks a setting named by its menu row, and the evidence; a camera with no definition yet gets
one started from its data/ folder and the run's newest download (seed). The camera's own hand tables
(data/<model>_fw<fw>/hand_tables_<model>_fw<fw>.json, writer/hand_tables.py, its hand evidence put back) are applied
where it has them (writer/hand_facts.py says which tables, and refuses the ones only the ILCE-1M2's pass reads); a
camera with none, or with every table empty, gets the plain pass as it was before it read any."""
import collections
import copy
import re
import sys
from pathlib import Path
from types import SimpleNamespace

from camkit import definitions, help_files, option_tree, paths
from proof_report import (has_proofs, latest_run, mirrored_values, num, proof_runs, registration_mirrors,
                          report_proofs, scale_number)
from runner import read_json

from . import hand_evidence, help_attach, listgaps, hand_facts, hand_tables
from .copies import copy_names, with_copies, with_keeps_apart
from .limits import with_limit_pairs
from .frames import with_frames
from .fromdata import from_data, model_refused, places_as_read, say_stale, write_definition
from .gate import gate, questions
from .labels import check_labels, clean, squashed
from .offered import check_video_systems, with_video_systems
from .proofs import (axis_value_rows, blocked, box_numbers, disputed_out, kept_proof, menu_row, mixed, note_readers,
                     one_slot_table, picker_groups, print_kept, reworded, sampled_scale, with_allowances, with_drawn,
                     with_in_sets_proved, with_menu_rows, still_values, walked_whole, written_by_row, written_values,
                     with_option_trees, with_scales, with_menu_modes, without_observed, without_set_twins)
from .staging import apply_staging_slots, credit_whole_array, is_staging_setting


def newest_download(run: Path) -> Path:
    files = sorted((p for p in (run / "dat").glob("*.DAT") if not p.name.startswith("_camlink_upload")),
                   key=lambda p: (p.stat().st_mtime, p.name))    # never the copy an upload left (kit/link/camlink.cpp)
    if not files:
        files = sorted((p for part in proof_runs(Path(run)) for p in (part / "dat").glob("*.DAT")
                        if not p.name.startswith("_camlink_upload")),
                       key=lambda p: (p.stat().st_mtime, p.name))
    if not files:
        sys.exit(f"definition_update: {run}/dat holds no settings file to read the layout from")
    return files[-1]


def seed(camera: str, run: Path) -> dict:
    """A definition to start from, for a camera with none yet: its model, firmware and layout signature from the run's
    newest download (read through the camera file's container block), its tabs from the camera file's tab colours,
    and no settings; generic() adds what the report proves, from_data() the camera section."""
    from camkit import camset
    cam = definitions.camera_file(camera)
    if not cam.exists():
        sys.exit(f"definition_update: no camera file for {camera} ({cam}): write data/{camera}/camera_{camera}.json first, "
                 "its container block and tab colours among it (docs/DATA_CONTRACTS.md; docs/REMAPPING_PLAYBOOK.md, "
                 "\"New model: first day\")")
    facts = read_json(cam)
    cs = camset.read(newest_download(run))
    model, firmware = paths.split(camera)
    out = {"model": model, "tabs": list(facts.get("tab_colors") or {}),
           "layouts": [{"signature": cs.signature(), "model": model, "firmware": firmware,
                        "note": f"{model} firmware {firmware}",
                        "doc": f"docs/models/{camera}.md"}],
           "settings": [], "menu": [], "camera": {}}
    if facts.get("partial") is True:
        out["provenance"] = {"evidence_tier": "mixed"}
    return out


GENERIC_KEY = re.compile(r"global:0x([0-9a-f]{4})(?:\[(\d+)\]|@(\d+))?")


def grid_labels(s: dict, proved: dict, changed: list) -> None:
    """A White Balance grid record's names in the plain pass, which has no range and step to name every point from:
    the camera's readout ("B7", "0", "A7") of the points every grid walk visits whatever the grid held, both ends of
    the axis and 0, into the setting's values where they lack it. The grid stays sampled, its proofs not listed, and a
    point only the walk's put-back gave (kit/proof_report.py's grid_values: the value the grid held when the walk
    began) is left out, for it is the camera's own setting (docs/decisions/0016)."""
    nums = [v for v in proved.values() if isinstance(v, (int, float))]
    if not nums:
        return
    keep = {min(nums), max(nums), 0}
    labels = dict((v, lab) for v, lab in s.get("values") or [])
    for lab, v in proved.items():
        if v in keep and labels.get(v) != clean(lab):
            changed.append((s["key"], s["name"], v, labels.get(v), clean(lab)))
            labels[v] = clean(lab)
    s["values"] = [[v, lab] for v, lab in sorted(labels.items())]


def _parse_scale_point(lab: str) -> tuple[float, str] | None:
    """Parse a scale label via scale_number, falling back to plain numeric num when unitless."""
    sn = scale_number(lab)
    if sn is not None:
        return sn
    n = num(lab)
    return (float(n), "") if n is not None else None


def _populate_sampled_scale(s: dict, r: dict, changed: list) -> None:
    """Populate range/step or full interpolated values on an unmapped sampled linear scale without leaking owner values."""
    if s.get("range") or s.get("values"):
        return
    is_two_point_endpoint = r.get("sampled") is True and r.get("linear") is None and bool(r.get("scale_labels"))
    if r.get("linear") is not True and not is_two_point_endpoint:
        return
    raw_pts = {**(r.get("start_only") or {}), **(r.get("proved") or {})}
    parsed: list[tuple[float, int, str]] = []
    for lab, v in raw_pts.items():
        if not isinstance(v, int) or isinstance(v, bool):
            continue
        p = _parse_scale_point(lab)
        if p is None:
            return
        parsed.append((p[0], v, p[1]))
    units = {u for _, _, u in parsed}
    if len(units) != 1:
        return
    unit = next(iter(units))
    pts = sorted({(x, y) for x, y, _ in parsed})
    if len(pts) < 2 or pts[-1][0] == pts[0][0]:
        return
    if is_two_point_endpoint and len(pts) != 2:
        return
    (x0, y0), (x1, y1) = pts[0], pts[-1]
    if not all(abs(y0 + (y1 - y0) * (x - x0) / (x1 - x0) - y) < 1e-6 for x, y in pts):
        return
    slope = (y1 - y0) / (x1 - x0)
    scale_labels = r.get("scale_labels") or []
    if scale_labels:
        menu_pts = [(str(lab), _parse_scale_point(str(lab))) for lab in scale_labels]
        if all(p is not None and p[1] == unit for _, p in menu_pts):
            mapped: list[tuple[int, str, float]] = []
            for lab, (x, _) in menu_pts:
                cf = y0 + slope * (x - x0)
                code = round(cf)
                if abs(cf - code) >= 1e-6:
                    mapped = []
                    break
                mapped.append((int(code), lab, x))
            if mapped and len({c for c, _, _ in mapped}) == len(mapped) and (not is_two_point_endpoint or len(mapped) >= 3):
                mapped.sort(key=lambda item: item[0])
                has_fmt = (
                    bool(unit)
                    or any(("/" in lab or "±" in lab or lab.strip().startswith("+")) for _, lab, _ in mapped)
                    or any(float(c) != x for c, _, x in mapped)
                )
                if has_fmt:
                    vals = [[c, lab] for c, lab, _ in mapped]
                    s["values"] = vals
                    changed.append((s["key"], s["name"], "values", None, f"{vals[0][1]} to {vals[-1][1]} (sampled)"))
                    return
                codes = [c for c, _, _ in mapped]
                s["range"] = [codes[0], codes[-1]]
                steps = {b - a for a, b in zip(codes, codes[1:], strict=False)}
                if len(steps) == 1 and next(iter(steps)) > 0:
                    s["step"] = next(iter(steps))
                changed.append((s["key"], s["name"], "range", None, s["range"]))
                return
    if is_two_point_endpoint:
        return
    ys = [y for _, y in pts]
    s["range"] = [min(ys), max(ys)]
    changed.append((s["key"], s["name"], "range", None, s["range"]))


def no_tables() -> hand_tables.Tables:
    """A camera's hand tables when it has none: every table empty, no evidence."""
    return hand_tables.Tables(**hand_tables.empty(), HAND_EVIDENCE=None)


def generic(doc: dict, report: list, run: Path, date: str, tables=None, unresolved: list = None,
            allowed: dict = None, evidence: dict = None, taken_out: set = None, sample: Path = None) -> list:
    """Pass 2's report into a definition: each proved value the label the camera showed (a number field keeps its
    numbers), a live record the definition lacks a setting named by its menu row, and each proved setting its evidence
    ("proved": the run, the date, the rows, the values; of what it held before only a value a counted line still wrote,
    kept_proof; a record another proof run proved names that run and the day of its latest proof, latest_run), with
    what backs each value's name (proved.names). Memory-set records are left out; a record the report
    marks not one to one loses its proof and is marked disputed (disputed_out). Returns the changes, as main() prints
    them.

    `tables`: the camera's public hand tables and `evidence` its hand evidence apart (writer/hand_tables.load_plain;
    None: every table empty, no evidence): a proved value VALUE_FIXES or CAROUSEL names takes the table's name ("hand
    table") whatever the proof read; a KEEP_LABELS record's values keep the definition's names (a value it does not
    name yet takes the camera's label), its conflicts added to `unresolved` for the gate; a record NEW_LIKE names is
    laid out like its sibling once every row is read (lay_like: the report's order changes nothing, and a later run
    lays out one an earlier run could not); a HAND_PROOFS entry listing values with no hand proof is proved by the
    report's lines alone (hand_facts.by_lines); then the hand facts (writer/hand_facts.py: NEW_RECORDS, VALUE_FIXES,
    SETTING_OVERRIDES, GREY_RULES, UNPROVED, EXTRA_VALUES, HAND_PROOFS, a registration's allowance into `allowed`, what the tables no
    longer name taken out, the entries that cannot take effect said) before a disputed record loses its proof, the
    pickers' lists cut to their walks (PICKER_LISTS, the definition's sample file `sample` checked) and the
    not-offered marks (NOT_OFFERED) before the names' sources are set (hand_facts.name_sources, as the ILCE-1M2's
    pass sets them: a value a hand table names that no proof and no shared list covers named "counted", no rule's or
    table's word kept from the old proof), and a NEW_LIKE record's filled values named as its sibling's stand
    (hand_facts.like_fill_names). The evidence reaches only the fields the definition keeps private; a reason's day or
    a mark's evidence the hand evidence no longer gives is taken out on purpose, said and added to `taken_out` for the
    write. Every step is a no-op on empty tables. CONTEXT_WORDS is generic_main's (proofs.reworded)."""
    from camkit import camset
    T = tables if tables is not None else no_tables()
    E = evidence or {}
    taken_out = set() if taken_out is None else taken_out
    unresolved = [] if unresolved is None else unresolved
    allowed = collections.defaultdict(set) if allowed is None else allowed
    cs = camset.read(newest_download(run))
    doc_tier = definitions.doc_evidence_tier(doc)
    if doc_tier == "unverified":
        for s in doc["settings"]:
            p = s.get("proved")
            if isinstance(p, dict) and p and "evidence_tier" not in p:
                p["evidence_tier"] = "unverified"
    orig_unverified = {s["key"] for s in doc["settings"] if definitions.is_unverified_setting(s, doc_tier)}
    promoted_fresh: set[str] = set()
    by_key = {s["key"]: s for s in doc["settings"]}
    changed, menus, proved, sampled = [], collections.defaultdict(set), collections.defaultdict(set), {}
    from_start = collections.Counter()
    start_only = collections.defaultdict(set)      # values only a start line credited (proof_report.start_lines)
    came = collections.defaultdict(dict)       # the runs whose proofs proved each record, each its latest day
    readers, disputed = collections.defaultdict(dict), set()
    # what backs a value's name against the reading (a hand table's), and a rule's copy (a sibling's fill):
    # hand_facts.name_sources
    over, derived = collections.defaultdict(dict), collections.defaultdict(dict)
    like_rows = {}                             # a NEW_LIKE record's rows, laid out after the loop (lay_like)
    named = set()                              # every record key a report row names
    order = max([s.get("order", 0) for s in doc["settings"]] + [0])
    # an axis row named after the value its axis stood on is named by its item alone (menu_row), in a new setting's
    # name and note as in its proof's rows: that value was the camera's own setting when the row began
    axis_rows = axis_value_rows(option_tree.read_proofs(run))
    # the values the lines the report counts wrote: of the proof the definition held before, only such a value is kept
    # beside the report's (kept_proof); an old menu row never is; and each row's own, which says a sampled record walked
    # whole by some run (walked_whole)
    lines = report_proofs(run)[:2] if has_proofs(run) else None
    kinds = hand_facts.proof_kinds(lines[0], definitions.key(doc)) if lines else {}
    spelled = hand_facts.label_fixes(doc, T, changed)
    modes = hand_facts.camera_modes(definitions.key(doc))     # lines of one mode never stand for another's
    by_row = written_by_row(*lines, {e["row"] for e in report}, modes) if lines else {}
    still = still_values(*lines, report, modes=modes) if lines else {}     # values a walk chose with nothing to show
    written = written_values([], set(), by_row=by_row)
    for e in report:
        row = menu_row(re.sub(r" \[field \d+\]$", "", e["row"]), axis_rows)
        if T.MY_MENU_ROW and row.startswith(T.MY_MENU_ROW):
            continue                                   # read from its proofs (hand_facts.my_menu_items)
        for k, r in e["records"].items():
            named.add(k)                       # every key a row names, proved or not (hand_facts.new_records)
            m = GENERIC_KEY.fullmatch(k)
            if mixed(r) or r["verdict"] == "readout" or not m:
                if mixed(r):
                    print(f"  left out, not one to one: {k} {row[:60]} (prove it again)")
                    disputed.add(k)
                continue
            s = by_key.get(k)
            if s is not None and is_staging_setting(s):
                continue                               # owned by apply_staging_slots, never placed on a hold row
            created = False
            is_check = (kinds.get(row) == "checklist") or row.startswith("Reg. Custom Shoot Set") or (
                any(lab.endswith((": ticked", ": unticked")) for lab in r["proved"]))
            grid = "wbgrid" in e.get("kinds", ())
            # a number field, a list of numbers, a box's numbers (box_numbers: "±5", "100+"), a White Balance grid (its
            # ends and 0 named, grid_labels), or a listed
            # scale whose samples lie on a line (sampled_scale): sampled, its proofs not listed, for one is the
            # camera's own setting (docs/decisions/0016)
            all_labels = {**r["proved"], **(r.get("start_only") or {})}
            all_numeric = bool(all_labels) and all(num(lab) is not None for lab in all_labels)
            start_vals = {v for v in (r.get("start_only") or {}).values() if not isinstance(v, (list, dict))}
            proved_vals = {v for v in r["proved"].values() if not isinstance(v, (list, dict))}
            unchosen_start = start_vals - proved_vals
            walked_all_start = (
                not unchosen_start
                or (len(unchosen_start) == 1 and unchosen_start <= still.get((e["row"], k), frozenset()))
            )
            numbers = "[field" in e["row"] \
                or (all_numeric and (
                    (s is not None and bool(s.get("range")))
                    or r.get("sampled") is True
                    or not walked_all_start
                )) \
                or box_numbers(e, r) or grid \
                or (r.get("sampled") is True and r.get("linear") is True) \
                or (s is not None and r.get("linear") is True and sampled_scale(s, set(r["proved"].values())))
            if s is None and "[" in k and k.split("[")[0] in by_key:
                credit_whole_array(k, r, row, by_key, menus, proved, came, allowed, default_run=run.name)
                continue                               # a slot of a record the definition holds whole
            if k in T.NEW_LIKE:
                # laid out like its sibling once every row is read (lay_like), whatever the report's order
                like_rows.setdefault(k, []).append((e, r, row))
            elif s is None:
                if is_check:
                    s = hand_facts.checklist_setting(k, row, r["proved"], doc.get("menu"), T, cs)
                    if s is None:
                        continue
                    created = True
                    doc["settings"].append(s)
                    by_key[k] = s
                    changed.append((k, s["name"], "new", None, s["values"]))
                else:
                    s = menu_setting(k, m, row, cs, order + 1, run)
                    if s is None:
                        continue
                    order += 1
                    doc["settings"].append(s)
                    by_key[k] = s
                    changed.append((k, s["name"], "new", None, row))
            menus[k].add(row)
            for by, day in (r.get("runs") or {run.name: None}).items():
                came[k][by] = max(filter(None, (came[k].get(by), day)), default=None)
            start_only[k] |= {v for v in (r.get("start_only") or {}).values() if not isinstance(v, (list, dict))}
            if r.get("sampled_from_start"):
                # a sample stepped from the option the camera held (proof_report.sampled_from_start): a count, its values
                # and their readings nowhere (docs/decisions/0016), unless another row walks the record whole
                from_start[k] += r.get("sample_proofs", e["options"])
                continue
            if created and is_check:
                note_readers(readers, k, r)
                proved[k] |= set(r["proved"].values())
                continue
            if is_check and any(lab.endswith((": ticked", ": unticked")) for lab in r["proved"]):
                if check_labels(s, r["proved"], changed) == "kept":
                    over[k].update({v: "schema kept" for v in r["proved"].values()})
                note_readers(readers, k, r)
                proved[k] |= set(r["proved"].values())
                continue
            if numbers:
                sampled.setdefault(k, {"proofs": 0, "linear": None})
                sampled[k]["proofs"] += e["options"]
                if r.get("linear") is not None:
                    was = sampled[k]["linear"]
                    sampled[k]["linear"] = bool(r["linear"]) if was is None else was and bool(r["linear"])
                if grid and s is not None:
                    grid_labels(s, r["proved"], changed)
                elif s is not None and not s.get("range") and not s.get("values") and "[field" in e["row"] \
                        and r["proved"] \
                        and all(isinstance(v, int) and re.fullmatch(r"[0-9A-Fa-f]{2}", str(lab).strip())
                                and int(str(lab).strip(), 16) == v for lab, v in r["proved"].items()):
                    s["range"] = [0, 255]
                    changed.append((s["key"], s["name"], "range", None, s["range"]))
                elif s is not None and not s.get("range") and not s.get("values") \
                        and not box_numbers(e, r) and (r.get("sampled") is True or "[field" in e["row"]):
                    _populate_sampled_scale(s, r, changed)
                continue
            if k in T.KEEP_LABELS or k in T.NEW_LIKE:
                # proved, but not named by the options (KEEP_LABELS: a flag several options share), its conflicts left
                # to the gate; or a record laid out like its sibling (NEW_LIKE), named once every row is read (lay_like)
                proved[k] |= set(r["proved"].values())
                note_readers(readers, k, r)
                if k in T.NEW_LIKE:
                    continue
                # the names the definition holds stay, a hand table's where the camera read otherwise; a value it does
                # not name yet takes the camera's label, its readers' source, so no proved value is left without a name
                labels = {} if (k in orig_unverified and k not in promoted_fresh) else dict((v, lab) for v, lab in s.get("values") or [])
                promoted_fresh.add(k)
                for lab, v in r["proved"].items():
                    if isinstance(v, (list, dict)):
                        continue
                    cleaned = clean(lab)
                    fixed = T.LABEL_FIXES.get(cleaned) or T.LABEL_FIXES.get(lab)
                    want = fixed or cleaned
                    if v not in labels:
                        labels[v] = want
                        if fixed is not None:
                            over[k][v] = "hand table"
                        changed.append((k, s["name"], v, None, want))
                    elif labels[v] != want:
                        over[k][v] = "hand table"
                s["values"] = [[v, lab] for v, lab in sorted(labels.items())]
                unresolved += [{"key": k, "row": re.sub(r" \[field \d+\]$", "", e["row"]), "value": n["value"],
                                "label": n.get("schema"), "camera": n.get("camera")}
                               for n in r.get("notes") or [] if n.get("kind") == "conflict"]
                continue
            labels = {} if (k in orig_unverified and k not in promoted_fresh) else dict((v, lab) for v, lab in s.get("values") or [])
            promoted_fresh.add(k)
            conflicts = {n["value"]: n for n in r.get("notes") or [] if n.get("kind") == "conflict"}
            for lab, v in r["proved"].items():
                if not isinstance(v, (list, dict)) and v in conflicts and labels.get(v) and \
                        (k, v) not in T.VALUE_FIXES and (k, v) not in T.CAROUSEL:
                    # a conflict never reaches the definition as a name, whatever counts it: the name stands and the
                    # conflict is the gate's open question until a person accepts it (or a hand table names the value)
                    over[k][v] = "schema kept"
                    unresolved.append({"key": k, "row": re.sub(r" \[field \d+\]$", "", e["row"]), "value": v,
                                       "label": labels[v], "camera": conflicts[v].get("camera")})
                    continue
                # a label checked by hand stands (VALUE_FIXES), a carousel's option takes its own name (CAROUSEL), and an
                # OCR slip mended in LABEL_FIXES takes its fixed spelling
                cleaned = clean(lab)
                fixed = T.LABEL_FIXES.get(cleaned) or T.LABEL_FIXES.get(lab)
                new = T.VALUE_FIXES.get((k, v)) or T.CAROUSEL.get((k, v)) or fixed or cleaned
                if (k, v) in T.VALUE_FIXES or (k, v) in T.CAROUSEL or fixed is not None:
                    over[k][v] = "hand table"
                if labels.get(v) != new:
                    changed.append((k, s["name"], v, labels.get(v), new))
                    labels[v] = new
            s["values"] = [[v, lab] for v, lab in sorted(labels.items())]
            proved[k] |= set(r["proved"].values())
            note_readers(readers, k, r)
    # a chain's sibling first, else in key order: the same definition whatever the report's or the file's order
    for k in [x for x in hand_facts.like_order(T) if x in like_rows]:
        order = lay_like(doc, by_key, k, like_rows[k], T, run, cs, order, derived, changed)
        if k not in by_key:                    # not added (lay_like said why): nothing of its proofs is written
            for d in (proved, sampled, from_start, menus, came, start_only):
                d.pop(k, None)
    blocks = blocked(run)
    refused = {k: {lab for row in menus[k] for lab, _ in blocks.get(re.sub(r" \[[^\]]*\]$", "", row), ())}
               | {b["label"] for b in by_key[k].get("menu_blocked") or []} for k in proved if k in by_key}
    n_one_table = one_slot_table(doc, proved, derived, changed, refused)
    if n_one_table:
        print(f"one table: {n_one_table} values named afresh from another slot of their array")
    walked_whole(report, by_row, sampled, by_key, proved, still, readers)    # every value some line chose: proved
    old_proved = {k: set((s.get("proved") or {}).get("values") or ()) for k, s in by_key.items()}
    kept_old = {}
    by_lines = hand_facts.by_lines(T, E)       # what a hand table listed, proved by the lines alone
    for k in set(proved) | set(sampled) | set(from_start):
        s = by_key[k]
        by, day = latest_run(came.get(k), run.name, date)          # another proof run's, dated by its download
        new = {"run": by, "date": day, "menu": sorted(menus[k])}
        if k in sampled:
            new["sampled"] = sampled[k]
        elif from_start[k] and not proved[k]:
            new["sampled"] = {"proofs": from_start[k], "linear": None, "from_start": True}
        else:
            new["values"] = sorted(proved[k])
        # what the definition held stays, but a value only a start line accounted for
        s["proved"], kept_old[k] = kept_proof(None if k in by_lines else s.get("proved"), new,
                                              frozenset(start_only[k] - proved[k]), frozenset(written.get(k, ())))
        mb = []
        for row in s["proved"]["menu"]:
            for lab, why in blocks.get(row, []):
                v = next((v for v, l2 in s.get("values") or [] if squashed(l2) == squashed(lab)), None)
                mb.append({"value": v, "label": lab, "reason": why, "menu": row})
        if mb:
            s["menu_blocked"] = mb
        elif "menu_blocked" in s:
            del s["menu_blocked"]
    print_kept(kept_old, by_key)
    # a key or tile proved in full lends the codes it proved to sibling slots sampled against it
    for full, against in picker_groups(run).items():
        if full not in by_key:
            continue
        group = [full] + sorted(k for k in against if k != full)
        labels_full = {v: lab for v, lab in by_key[full].get("values") or []}
        table = {v: labels_full[v] for v in sorted(proved.get(full) or ()) if v in labels_full}
        for k in group[1:]:
            labs = {v: lab for v, lab in (by_key.get(k) or {}).get("values") or []}
            for v in sorted(proved.get(k) or ()):
                if v in labels_full and labs.get(v) == labels_full[v]:
                    table.setdefault(v, labels_full[v])
        if not table:
            continue
        full_size = by_key[full].get("size")
        for k in group:
            s = by_key.get(k)
            if s is None or s.get("size") != full_size or (not s.get("values") and from_start.get(k, 0) <= 0):
                continue
            have = {v for v, _ in s.get("values") or []}
            derived[k].update({v: "derived" for v in table})
            add = [[v, lab] for v, lab in sorted(table.items()) if v not in have]
            for v, lab in add:
                changed.append((k, s["name"], v, None, lab))
            s["values"] = sorted((s.get("values") or []) + add)
    # the hand facts, in the ILCE-1M2's pass's order (writer/hand_facts.py); each a no-op on empty tables
    reported = named | set(proved) | set(sampled) | set(from_start)     # what a row names stays though no table does
    hand_facts.checklist_fixes(doc, by_key, T, changed)
    hand_facts.new_records(doc, by_key, T, E, cs, over, changed, reported, derived)
    hand_facts.value_fixes(by_key, T, over, changed)
    hand_facts.record_fixes(by_key, T, E, changed)
    hand_facts.iso_table(doc, by_key, T, derived, changed)
    if T.MY_MENU_ROW or T.MY_MENU_EMPTY:
        mm_records, mm_empty = hand_facts.my_menu_meta(doc)
        if mm_records and T.MY_MENU_ROW and lines:
            hand_facts.my_menu_tables(doc, hand_facts.my_menu_items(lines[0], by_key, mm_records), mm_records,
                                      changed, readers, derived, proved, T.MY_MENU_ROW, run.name, date)
        if mm_records and T.MY_MENU_EMPTY:
            hand_facts.my_menu_empty(doc, mm_records, mm_empty, T, E, over, changed)
        if mm_records:
            hand_facts.my_menu_slot_names(doc, mm_records, changed)
    hand_facts.oriented_notes(by_key, report, T, date, changed)
    with_drawn(report, by_key, sampled, changed)    # a box's numbers drawn "±5" or "100+", named so over its range
    hand_facts.unproved(doc, by_key, T, E, changed, taken_out)
    hand_facts.extra_values(by_key, T, over, changed)
    hand_facts.ev_down_from_20(by_key, proved, old_proved, written, start_only, T, over, changed)
    hand_facts.hold_tables(by_key, proved, report, over, derived, changed, T.CUSTOM_SHOOT_COPIES, run)
    hand_facts.hold_table_lines(by_key, proved, menus, T.KEEP_LABELS, run, changed)
    staging_keys = apply_staging_slots(
        doc, by_key, lines[0] if lines else [], proved, menus, came, derived, changed, allowed,
        cut_short=lines[1] if lines else None, default_run=run.name, default_date=date,
    )
    for sk in staging_keys:
        ss = by_key[sk]
        by, day = latest_run(came.get(sk), run.name, date)
        new = {"run": by, "date": day, "menu": sorted(menus[sk]), "values": sorted(proved[sk])}
        ss["proved"], _ = kept_proof(ss.get("proved"), new, frozenset(), frozenset(written.get(sk, ())))
    named.update(staging_keys)
    fp_tables = T
    if getattr(T, "VALUES_FROM", None):
        patched_fp = copy.deepcopy(T.HAND_PROOFS)
        hand_facts.apply_values_from(by_key, patched_fp, T.VALUES_FROM)
        fp_tables = SimpleNamespace(**{**vars(T), "HAND_PROOFS": patched_fp})
    hand_facts.frame_proofs(by_key, fp_tables, E, over, changed, mirrored_values(run) if T.HAND_PROOFS else {}, allowed)
    hand_facts.not_found(by_key, T)
    disputed_out(doc, disputed & set(by_key))
    hand_facts.walked_lists(doc, T, E, report, run, sample)
    hand_facts.not_offered(doc, T, E, report, run.parent, derived, taken_out,
                           hand_facts.counted_proofs(run) if T.NOT_OFFERED else None)
    hand_facts.spelled_names(by_key, spelled, over, derived)
    # the names' sources, as the ILCE-1M2's pass sets them: a value a hand table alone names, no proof and no shared
    # list backing it, counted (named, not proved), and no rule's or table's word kept from the old proof
    hand_facts.name_sources(doc, readers, over, derived)
    hand_facts.like_fill_names(doc, T)         # a NEW_LIKE record's fill: established only where the sibling's is
    return changed


def menu_setting(k: str, m, row: str, cs, order: int, run: Path) -> dict | None:
    """A live record the definition lacks, a setting named by its menu row (`row`, the proof's, `m` its key's match),
    laid out from the run's newest download (`cs`), numbered `order`; None when the download holds no such record (or
    when a `@offset` 16-bit byte field runs past its bytes)."""
    rid = int(m[1], 16)
    index = int(m[2]) if m[2] is not None else None
    off = int(m[3]) if m[3] is not None else None
    rec = cs.get(0, rid)
    if rec is None:
        return None
    if off is not None:
        if off + 2 > rec.size * rec.count:
            return None
        index = 0x8000 | off
    path = row.split(" [")[0].split(" > ")
    return {"key": k, "area": "global", "id": rid, **({"index": index} if index is not None else {}),
            "name": path[-1], "source": "Menu", "tab": path[0] if len(path) > 1 else "",
            "group": " > ".join(path[:-1]) if len(path) > 1 else path[0], "order": order, "values": [],
            # how it was found is evidence (camkit.definitions keeps note_evidence private)
            "note": "", "note_evidence": f"proved on the camera through {row} (runs/{run.name})",
            "in_sets": cs.get(1, rid) is not None,
            "scalar": index is not None or rec.count == 1, "size": rec.size, "count": rec.count, "modes": ""}


# the fields a record NEW_LIKE lays out takes from its sibling and the start file (hand_facts.like_setting), which a
# later run puts right when the record was laid out otherwise (its sibling missing then, or the entry changed)
LIKE_FIELDS = ("area", "source", "tab", "group", "order", "scalar", "modes", "id", "name", "note", "note_evidence",
               "in_sets", "size", "count")


def lay_like(doc: dict, by_key: dict, k: str, rows: list, tables, run: Path, cs, order: int, derived: dict,
             changed: list) -> int:
    """A record NEW_LIKE names, laid out like its sibling once the report is read (hand_facts.like_setting, from the
    run's start file and the first of its rows; its later rows' values named by the same rule, like_more), so the
    report's order changes nothing. The definition lacks it: added. It holds it laid out otherwise (named by its menu
    row on a run that lacked the sibling, or before the entry changed): laid out again, its values the rule's and any
    other it held kept. It holds it so laid out: its names stay, a value it does not name yet named by the rule. The
    definition lacks the sibling, or the start file the record: said, and a record it lacks is named by its menu row
    (a later run lays it out). Returns the order number taken so far."""
    from camkit import camset
    like, name = tables.NEW_LIKE[k]
    whole = k in tables.NEW_WHOLE_LABELS
    s = by_key.get(k)
    start = hand_facts.run_start(run.parent, run)
    if like not in by_key or camset.read(start).get(0, int(k.split("0x")[1], 16)) is None:
        print(f"  new like  {k}: " + (f"the definition has no {like} to lay it out like yet" if like not in by_key
                                      else f"the run's start file ({start.name}) holds no such record")
              + ("; named by its menu row" if s is None else "; left as it is"))
        if s is None:
            s = menu_setting(k, GENERIC_KEY.fullmatch(k), rows[0][2], cs, order + 1, run)
            if s is None:
                print(f"  new like  {k}: not added, the run's newest download holds no such record either")
                return order
            order += 1
            doc["settings"].append(s)
            by_key[k] = s
            changed.append((k, s["name"], "new", None, rows[0][2]))
        for e, r, _row in rows:
            like_more(s, e, r, whole)
        return order
    e0, r0, _ = rows[0]
    fresh = hand_facts.like_setting(k, by_key, e0, r0, tables.NEW_LIKE, tables.NEW_WHOLE_LABELS, start, run.name)
    for e, r, _row in rows[1:]:
        like_more(fresh, e, r, whole)
    proved = {v for _e, r, _row in rows if not r.get("sampled_from_start") for v in r["proved"].values()
              if not isinstance(v, (list, dict))}
    fill = {v for v, _ in fresh["values"] if v not in proved}
    fix = (getattr(tables, "SETTING_OVERRIDES", None) or {}).get(k) or {}
    names = {name, fix.get("name")}
    # laid out otherwise: a name, tab, group or order unlike the layout's, its own SETTING_OVERRIDES' fields counted
    # as the layout's (they are put on it after, hand_facts.record_fixes)
    differs = s is not None and (s.get("name") not in names
                                 or any(s.get(f) != fix.get(f, fresh.get(f)) for f in ("tab", "group", "order")))
    if s is None:
        doc["settings"].append(fresh)
        by_key[k] = fresh
        derived[k].update({v: "derived" for v in fill})
        changed.append((k, fresh["name"], "new", None, fresh["values"]))
    elif differs:
        kept = {v: lab for v, lab in s.get("values") or [] if v not in {x for x, _ in fresh["values"]}}
        print(f"  new like  {k}: laid out like {like} now (it was laid out otherwise)")
        for f in LIKE_FIELDS:
            if f in fresh:
                s[f] = fresh[f]
        s["values"] = sorted([[v, lab] for v, lab in fresh["values"]] + [[v, lab] for v, lab in kept.items()])
        derived[k].update({v: "derived" for v in fill})
        changed.append((k, s["name"], "laid out", None, like))
    else:
        for e, r, _row in rows:
            like_more(s, e, r, whole)
    return order


def like_more(s: dict, e: dict, r: dict, whole: bool) -> None:
    """A value a later row proves of a record laid out like its sibling, named by its rule (the part of the label after
    its colon unless `whole`), where the record does not name it yet; none from a box's numbers (box_numbers), samples
    whose labels would tell the camera's own setting, nor from a row's record marked "sampled_from_start" (its codes
    cross at the pair held: hand_facts.like_setting names it from the sibling's list alone)."""
    if box_numbers(e, r) or r.get("sampled_from_start"):
        return
    labels = dict((v, lab) for v, lab in s.get("values") or [])
    for lab, v in r["proved"].items():
        labels.setdefault(v, clean(lab if whole else lab.split(":", 1)[-1].strip()))
    s["values"] = sorted([v, lab] for v, lab in labels.items())


def generic_main(target: Path, run: Path, write: bool, force: bool = False, accept_stale: bool = False,
                 accept_lost=None, overlay_out: Path | None = None) -> dict:
    """definition_update for any definition but the ILCE-1M2 firmware 4.00's: the plain pass, from a seed when the camera
    has no definition yet, with the camera's own hand tables and their evidence apart (writer/hand_tables.load_plain
    of target's camera: either file refused in plain words where it does not fit its JSON Schema, the evidence holding
    evidence fields only, every part on an entry the tables hold). Before anything else is read it stops, in plain
    words: on a table only the ILCE-1M2's pass reads, or an entry no table it reads would use (hand_facts.refusals);
    with write, when the tables hold entries the hand evidence completes and that file is not here
    (hand_evidence.missing: a look says the same as a note, and goes on); and on a hand proof the evidence gives
    without its run, day or menu rows (hand_facts.hand_proof_gaps). The camera's proof contexts are put in other words
    (CONTEXT_WORDS) while it runs; a pattern that matches no row is said. Returns the definition, written with
    write."""
    camera = target.stem
    T, E = hand_tables.load_plain(camera)
    why = hand_facts.refusals(T)
    if why:
        sys.exit(hand_facts.refusal_words(camera, why))
    missing = hand_evidence.missing(camera, T.HAND_EVIDENCE, vars(T))
    if write and overlay_out is None and missing:
        sys.exit(missing)
    gaps = hand_facts.hand_proof_gaps(E)
    if gaps:
        sys.exit(hand_facts.hand_proof_stop(camera, gaps))
    # a grey_in or inactive_if rests on the kit's looks of each side, in the hand evidence (camkit.grey_rules): when
    # HAND_EVIDENCE is absent, any new/changed grey_in or inactive_if not already identically on the existing public
    # definition is still refused if its looks are missing
    if T.HAND_EVIDENCE is not None:
        gaps = hand_facts.grey_look_gaps(T.GREY_RULES, E, hand_facts.camera_modes(camera))
    else:
        existing_pub = definitions.load_public(target) if target.exists() else None
        unbacked = hand_facts.unbacked_grey_rules(T.GREY_RULES, existing_pub)
        gaps = hand_facts.grey_look_gaps(unbacked, {}, hand_facts.camera_modes(camera))
    if gaps:
        sys.exit(hand_facts.grey_look_stop(camera, gaps))
    if missing:                                 # a look goes on, and says what --write would stop on
        print(f"note, before --write: {missing}")
    with reworded(T.CONTEXT_WORDS):             # the camera's proof contexts the runs reworded (menu_row)
        kwargs = {"accept_lost": accept_lost}
        if overlay_out is not None:
            kwargs["overlay_out"] = overlay_out
        return plain(target, run, write, force, accept_stale, T, E, **kwargs)


def plain(target: Path, run: Path, write: bool, force: bool, accept_stale: bool, tables, evidence: dict = None,
          accept_lost=None, overlay_out: Path | None = None) -> dict:
    """generic_main's pass, once the camera's hand tables (`tables`) and hand evidence (`evidence`) are read and
    checked."""
    import datetime
    camera = target.stem
    report_file = run / "report.json"
    if not report_file.exists():
        sys.exit(f"definition_update: no pass-2 report in {run} (kit/proof_report.py writes it)")
    doc = definitions.load(target) if target.exists() else seed(camera, run)
    orig_tier = definitions.doc_evidence_tier(doc)
    rebuild = places_as_read(doc)           # on the definition as read, before this pass's proofs (from_data)
    why = model_refused(run, doc)
    if why:
        sys.exit(f"definition_update: {why}")
    if not target.exists():
        print(f"{camera} has no definition yet: starting {paths.shown(target)} from data/{camera}/ "
              f"and {run.name}'s downloads")
    date = datetime.date.fromtimestamp(report_file.stat().st_mtime).isoformat()
    report = read_json(report_file)
    # a reworded context that matches no row the report or the definition holds rewords nothing: said
    rows = [e["row"] for e in report] + [m for s in doc["settings"] for m in (s.get("proved") or {}).get("menu") or []
                                         if isinstance(m, str)]
    unmatched = [p for p in tables.CONTEXT_WORDS if not any(re.search(p, x) for x in rows)]
    for pattern in unmatched:
        print(f"  context words  {pattern!r}: matches no row of the report or the definition, not applied")
    # a live setting's memory copy seen taken by a registration, and the owner's word for a never-open row in the
    # evidence of what it proved (a hand proof's registration among them), as the ILCE-1M2's pass has them
    mirrors = registration_mirrors(run)
    refused = hand_facts.live_only_refused(tables.NEW_RECORDS, mirrors)     # "live_only" against a copy a proof showed
    if refused:
        sys.exit(hand_facts.live_only_stop(camera, refused))
    allowed = collections.defaultdict(set)
    for e in report:
        for k, r in e["records"].items():
            allowed[k] |= set(r.get("allowances") or ())
    for k, m in mirrors.items():
        if m.get("allowance"):
            allowed[k].add(m["allowance"])
    unresolved = []                 # the conflicts a hand table keeps against the camera's reading (KEEP_LABELS)
    taken_out = set()               # evidence the pass took out on purpose, said (a reason's day, a mark's evidence)
    changed = generic(doc, report, run, date, tables, unresolved, allowed, evidence, taken_out,
                      definitions.sample(doc, target))
    print(f"in sets: {with_in_sets_proved(doc, mirrors)} settings whose memory copy a registration took; allowances: "
          f"{with_allowances(doc, allowed)} settings took the owner's word into their evidence")
    without_set_twins(doc)          # a record a memory set's own setting describes is shown once in a set
    # the rows a definition kept, named so too; the patterns said applied are those that match a row
    with_menu_rows(doc, axis_value_rows(option_tree.read_proofs(run)), len(tables.CONTEXT_WORDS) - len(unmatched))
    with_option_trees(doc, run)
    with_scales(doc, run)
    # the values offered under one video system only, where rows were walked under each, else the hand table's
    if with_video_systems(doc, report, report_proofs(run)[0] if has_proofs(run) else [],
                          tables.VIDEO_SYSTEM_VALUES, run.parent, run) is None and tables.VIDEO_SYSTEM_VALUES:
        print("  video system  VIDEO_SYSTEM_VALUES: the run has no proofs to set it beside, not applied")
    check_video_systems(doc, run.parent)
    # the copies the camera keeps of a live value (COPIES), where its downloads bear the rule out; a definition whose
    # table is emptied loses them
    if tables.COPIES or any({"copies", "copy_of", "copy_for"} & set(s) for s in doc["settings"]):
        with_copies(doc, tables.COPIES, run.parent, modes=tables.COPY_MODES, unknown=tables.COPY_MODES_UNKNOWN)
    # the switches that keep a family's copies apart (KEEPS_APART), on the copies just written
    if tables.KEEPS_APART or any("keeps_apart" in s for s in doc["settings"]):
        with_keeps_apart(doc, tables.KEEPS_APART, run.parent, (evidence or {}).get("KEEPS_APART"))
    # a copy's list is its setting's: the values its setting established, named from that setting's proof
    print(f"copies: {copy_names(doc)} values a copy takes from its setting's proof (copy_names)")
    # the limits the camera keeps in order (LIMIT_PAIRS), where its downloads bear the order out; a definition whose
    # table is emptied loses them
    if tables.LIMIT_PAIRS or any({"at_most", "at_least"} & set(s) for s in doc["settings"]):
        with_limit_pairs(doc, tables.LIMIT_PAIRS, run.parent,     # a marked direction held to its evidence, if any
                         ((evidence or {}).get("LIMIT_PAIRS") or {}) if tables.HAND_EVIDENCE else None)
    # how far each focus frame travels (FRAME_TRAVEL), on the records of its places; a definition whose table is emptied
    # loses it
    if tables.FRAME_TRAVEL or any("frame" in s for s in doc["settings"]):
        with_frames(doc, tables.FRAME_TRAVEL, (evidence or {}).get("FRAME_TRAVEL"))
    without_observed(doc)
    # the modes the camera's own files give the proofs whose context names none, into their evidence (placement reads
    # them there, never in the runs)
    print(f"menu modes: {with_menu_modes(doc, run, save=write)} settings with proofs the camera's own files place in "
          "another mode (kept in their evidence)")
    hdir = run.parent / "kit2_help"
    private = help_files.PRIVATE / help_files.name(doc)
    sony = None
    if hdir.is_dir() and any((hdir / n).exists() for n in ("help.jsonl", "option_help.jsonl", "drive_help.jsonl",
                                                          "field_help.jsonl", "carousel_help.jsonl")):
        had = help_files.taken(doc)
        help_files.put(doc, help_files.read(private, doc) or had)
        if has_proofs(run):
            all_p, cut = report_proofs(run)[:2]
            counted = [r for i, r in enumerate(all_p) if i not in cut]
        else:
            counted = []
        help_attach.attach_help(doc, report, counted, frame_proofs=tables.HAND_PROOFS, help_dir=hdir,
                                shoot_mode_records=tables.SHOOT_MODE_RECORDS)
        sony = {
            k: {f: v for f, v in t.items() if f in ("help", "option_help")}
            for k, t in help_files.taken(doc).items()
            if any(f in ("help", "option_help") for f in t)
        }
    elif tables.SHOOT_MODE_RECORDS:
        print("  shoot mode help  SHOOT_MODE_RECORDS: kit2_help/carousel_help.jsonl is not here, not applied")
    has_proved_now = any(definitions.is_camera_proved_setting(s, None) for s in doc["settings"])
    has_unv_now = any((s.get("proved") or {}).get("evidence_tier") == "unverified" for s in doc["settings"])
    cam_file = definitions.camera_file(camera)
    is_partial = bool(read_json(cam_file).get("partial")) if cam_file.exists() else False
    if (has_proved_now and has_unv_now) or is_partial:
        prov = doc.setdefault("provenance", {})
        if isinstance(prov, dict):
            prov["evidence_tier"] = "mixed"
            prov.pop("bundle_sha256", None)
            prov.pop("bundle_sri", None)
    elif has_proved_now and not has_unv_now and not is_partial and orig_tier in ("unverified", "mixed"):
        doc.pop("provenance", None)
    doc = from_data(doc, rebuild)
    mm_records, _ = hand_facts.my_menu_meta(doc)
    if mm_records:
        n_mc = hand_facts.my_menu_codes(doc, mm_records)
        if n_mc:
            print(f"my menu: linked menu_code on {n_mc} settings")
    print(f"{sum(1 for s in doc['settings'] if s.get('proved'))} of {len(doc['settings'])} settings proved; "
          f"{len(changed)} labels changed or added")
    for k, name, v, old, new in changed:
        print(f"  {k} {name[:44]:44s} {v!s:>4}: {old!r} -> {new!r}")
    # the plain pass gives every proved value the camera's label, so no conflict stands but one a hand table keeps; the
    # rest is the gate's
    # and a public list one value short, after the names and the marks (writer/listgaps.py): an open question; one of a
    # start's value, a refusal
    gate(questions(report, unresolved, frozenset(s["key"] for s in doc["settings"])) + listgaps.questions(doc, run.parent),
         camera, force, write and overlay_out is None)
    if overlay_out is not None:
        pub, _ = definitions.split(doc)
        overlay_out.parent.mkdir(parents=True, exist_ok=True)
        definitions._dump(overlay_out, definitions.public_text(pub))
        print(f"wrote overlay {overlay_out}")
        return doc
    if write:
        write_definition(target, doc, accept_stale, taken_out=taken_out, accept_lost=accept_lost)   # every refusal first, the reset file, this
        print(f"wrote {target}")
        if sony is not None:
            help_files.write(private, doc, sony, help_files.SONY_SOURCE)
        say_stale(target)
    return doc
