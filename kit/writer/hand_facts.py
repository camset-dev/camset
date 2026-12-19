"""A camera's hand tables put on its definition by the plain pass (writer/generic.py), the pass every camera's
definition takes but the ILCE-1M2 firmware 4.00's (docs/DATA_CONTRACTS.md, "The hand tables file"). The tables are
the camera's own, read without their evidence (writer/hand_tables.load_plain), every one optional: a camera with no
hand tables file, or with every table empty, gets the plain pass as it was before it read any.

What the plain pass reads (PLAIN): settings whose name, tab, group, range, unit, modes or note the camera proved
wrong (SETTING_OVERRIDES), grey-out rules (GREY_RULES), records the menus never write, found by hand (NEW_RECORDS,
laid out from the run's newest download, and a Recall Custom hold's
bracket copies from CUSTOM_SHOOT_BRACKETS), a record a proof found laid out like a sibling (NEW_LIKE,
NEW_WHOLE_LABELS), what a record holds and its hand proof (HAND_PROOFS), value names no proof gives (CAROUSEL,
VALUE_FIXES, EXTRA_VALUES, KEEP_LABELS), the pickers whose lists were walked whole (PICKER_LISTS), the values the
menus never offer (NOT_OFFERED), the values offered under one video system (VIDEO_SYSTEM_VALUES), the copies (COPIES,
COPY_MODES, COPY_MODES_UNKNOWN) and the switches that keep them apart (KEEPS_APART), the limits the camera keeps in
order (LIMIT_PAIRS), how far each focus frame travels (FRAME_TRAVEL), why a record cannot be proved (UNPROVED), proof
contexts in other words (CONTEXT_WORDS), the camera's menus by shooting mode (MENUS), the rows given by hand
(HAND_PLACES), row icon words (ROW_ICONS), the two-pane screens (SCREEN_PANES), checklist record names and notes
(NEW_CHECK_NAMES, DEFERRED_WRITE_NOTES), Recall Custom hold scales and live-table rules (HOLD_EV_SCALES,
CUSTOM_SHOOT_COPIES), the ISO table for index records (ISO_TABLE), OCR label and cut group-name fixes (LABEL_FIXES,
GROUP_NAMES), My Menu's row and empty slot (MY_MENU_ROW, MY_MENU_EMPTY), Shoot Mode guide records (SHOOT_MODE_RECORDS)
and grip-orientation proof patterns (ORIENTED); MENUS, HAND_PLACES, ROW_ICONS and SCREEN_PANES are read where every pass
ends (writer/fromdata.py from_data). ZONE, FRAME_STEPS, and SIDE_EFFECTS are read by provers or proof_report
(PROVERS), and ROW_NAMES every comparison of a row's name reads (EVERYWHERE, camkit.row_names). Any table listed in
NO_READER stops the plain pass (refusals), in plain words, so a mapper never believes an unread table took effect. Where
an entry cannot take effect (a setting the definition lacks, a value no setting lists) the pass says so, "not applied",
as it goes.

A value a hand table names is named, not proved: its name's source is "hand table" (a name the editor offers) only
where a proof covers it (the report's, or a hand proof with its evidence) or a NOT_OFFERED mark says the camera holds
it; any other is "counted", which the editor offers in Expert mode only (named_not_proved), and a NEW_LIKE record's
fill from its sibling is established only where the sibling's value is (like_fill_names). What the tables or the hand
evidence no longer give goes: a record NEW_RECORDS added that the table no longer holds and no row names, a hand proof
whose evidence is gone and the copies' it lent them (new_records, frame_proofs), a reason's day and a mark's evidence
(unproved, not_offered: the write is told they went on purpose), each said.

How each hand fact was proved stays the mapper's (docs/decisions/0016), and the plain pass keeps it apart structurally:
the hand evidence (private/evidence/<model>_fw<fw>.hand.json) is never put into the tables, and each piece of it is
written only into a field the definition keeps as evidence (camkit.definitions.split): a hand proof's values, run, day
and menu rows into the setting's proof, a note's evidence ("note+", "line+") and the owner's word ("allowance") into
note_evidence, a reason's day into unproved_reason's date, what shows a not-offered mark into the mark's evidence, and
Sony's In-Camera Guide text into private/help/help_<model>_fw<fw>.json. A public note is the public table's note, word
for word, whatever the evidence holds. How a picker's list was walked whole reaches no field at all: without it the list
is not cut (walked_lists)."""
import collections
import json
import re
import sys
from pathlib import Path

from camkit import definitions, grey_rules, jsonl, paths, row_names

from .labels import clean, ev_label, tick_values, value_order
from .mirror import mirror_key, mirror_of
from .notes import ALLOWANCE, add_line, apply_fix, fix_differs, split_evidence
from .proofs import box_numbers, mixed, sampled_scale
from .staging import is_staging_setting

# the tables the plain pass reads, in the order schemas/hand-tables.schema.json's description lists them
PLAIN = ("SETTING_OVERRIDES", "GREY_RULES", "NEW_RECORDS", "NEW_LIKE", "NEW_WHOLE_LABELS",
         "HAND_PROOFS", "CAROUSEL", "VALUE_FIXES", "EXTRA_VALUES", "KEEP_LABELS", "PICKER_LISTS", "NOT_OFFERED",
         "VIDEO_SYSTEM_VALUES", "COPIES", "COPY_MODES", "COPY_MODES_UNKNOWN", "KEEPS_APART", "LIMIT_PAIRS",
         "FRAME_TRAVEL", "UNPROVED", "CONTEXT_WORDS", "MENUS", "HAND_PLACES", "ROW_ICONS", "SCREEN_PANES",
         "NEW_CHECK_NAMES", "DEFERRED_WRITE_NOTES", "HOLD_EV_SCALES", "CUSTOM_SHOOT_COPIES", "CUSTOM_SHOOT_BRACKETS",
         "ISO_TABLE", "LABEL_FIXES", "GROUP_NAMES", "MY_MENU_ROW", "MY_MENU_EMPTY", "SHOOT_MODE_RECORDS", "ORIENTED",
         "VALUES_FROM")
# a table a prover, or the pass-2 report, reads for the camera it works on, which no pass of the writer reads
PROVERS = {"ZONE": "kit/provers/framepos_run.py --zone-grid",
           "FRAME_STEPS": "kit/provers/framepos_run.py: focus-frame step sizes per press",
           "SIDE_EFFECTS": "kit/proof_report.py: records a row's options move as a side effect, never credited to it",
           "WRITTEN_BY": "kit/proof_report.py: records only matching option labels may credit"}
# a table every comparison of a row's name reads on every camera, the passes' among them (camkit.row_names): nothing the
# plain pass puts on the definition itself
EVERYWHERE = {"ROW_NAMES": "an older row name and the camera's, one row wherever row names are compared"}
# every former ILCE-1M2-only table has now been generalized into PLAIN
A1_PASS_ONLY = {}
# tables with no reader yet (tests may populate temporarily to verify the refusal path)
NO_READER = {}
FIELD = re.compile(r"(global|set):0x([0-9a-f]{4})(?:@(\d+))?")  # whole record or 16-bit byte field (@offset)
LIVE = re.compile(r"global:0x([0-9a-f]{4})")                # a whole live record's key
# a hand proof's fields in the hand evidence (HAND_PROOFS), and those it must name to be written
PROOF = ("proved", "sampled", "linear", "run", "date", "menu")
NEED = ("run", "date", "menu")
# the mark a hand proof carries in the definition's evidence (never public: camkit.definitions.lean_proof drops it), so
# a later run takes it out when the hand evidence no longer gives it
BY_HAND = "by_hand"
_GREY_FIELDS = ("inactive_when", *grey_rules.FIELDS)


def _tbl(tables, canon: str, default=None):
    """Read table `canon` from a Tables object or lightweight test stub."""
    val = getattr(tables, canon, None)
    if val is not None:
        return val
    return {} if default is None else default


def refusals(tables) -> list:
    """Why the plain pass will not take the camera's hand tables as they stand, one line each, or []: a table it does
    not read filled (A1_PASS_ONLY, NO_READER), or an entry no table it reads would ever use (CUSTOM_SHOOT_BRACKETS for
    no NEW_RECORDS entry, NEW_WHOLE_LABELS for no NEW_LIKE record,
    COPY_MODES without COPIES, a COPY_MODES_UNKNOWN family COPIES lacks, a KEEPS_APART family COPIES lacks or whose
    copies' modes are not known), or a key the plain pass cannot lay a record out by (a NEW_RECORDS key that is no whole
    record or 16-bit byte field, a NEW_LIKE key that is no whole live record). `tables`: writer/hand_tables.load's."""
    out = [f"{name} ({what}): read only by the ILCE-1M2's own pass so far" for name, what in A1_PASS_ONLY.items()
           if getattr(tables, name, None)]
    out += [f"{name} ({what})" for name, what in NO_READER.items() if getattr(tables, name, None)]
    new_rec = _tbl(tables, "NEW_RECORDS")
    brackets = _tbl(tables, "CUSTOM_SHOOT_BRACKETS")
    whole = _tbl(tables, "NEW_WHOLE_LABELS", default=())
    new_like = _tbl(tables, "NEW_LIKE")
    copies = _tbl(tables, "COPIES")
    copy_modes = _tbl(tables, "COPY_MODES", default=())
    copy_unk = _tbl(tables, "COPY_MODES_UNKNOWN", default=())
    keeps_apart = _tbl(tables, "KEEPS_APART")
    out += [f"CUSTOM_SHOOT_BRACKETS's {k!r}: read only for a NEW_RECORDS entry, and NEW_RECORDS does not hold it"
            for k in sorted(brackets) if k not in new_rec]
    out += [f"NEW_WHOLE_LABELS' {k!r}: read only for a NEW_LIKE record, and NEW_LIKE does not hold it"
            for k in sorted(whole) if k not in new_like]
    if copy_modes and not copies:
        out.append("COPY_MODES: read only with COPIES' families, and COPIES holds none")
    out += [f"COPY_MODES_UNKNOWN's {k!r}: read only for a COPIES family, and COPIES does not hold it"
            for k in sorted(copy_unk) if k not in copies]
    out += [f"KEEPS_APART's {k!r}: {e['setting']!r} is no COPIES family, so it has no copies to keep apart"
            for k, es in keeps_apart.items() for e in es if e["setting"] not in copies]
    out += [f"KEEPS_APART's {k!r}: {e['setting']!r} is in COPY_MODES_UNKNOWN, so nothing says whose mode each copy is"
            for k, es in keeps_apart.items() for e in es
            if e["setting"] in copies and e["setting"] in copy_unk]
    out += [f"NEW_RECORDS' {k!r}: a record found by hand is a whole record or 16-bit byte field, \"global:0x....\", "
            "\"set:0x....\" or \"...@offset\""
            for k in new_rec if not FIELD.fullmatch(k)]
    out += [f"NEW_LIKE's {k!r}: a record laid out like a sibling is a whole live record, \"global:0x....\""
            for k in new_like if not LIVE.fullmatch(k)]
    out += [f"NEW_LIKE's {' -> '.join(c)}: a cycle, each record laid out like the next, so none of them can be laid "
            "out first" for c in like_cycles(tables)]
    return out


def like_cycles(tables) -> list:
    """Each cycle of NEW_LIKE (a record laid out like one laid out like ... the first), as its keys in order, the first
    again at the end; one per cycle."""
    out, seen = [], set()
    for k in sorted(tables.NEW_LIKE):
        chain = [k]
        while tables.NEW_LIKE[chain[-1]][0] in tables.NEW_LIKE:
            nxt = tables.NEW_LIKE[chain[-1]][0]
            if nxt in chain:
                cycle = chain[chain.index(nxt):]
                if frozenset(cycle) not in seen:
                    seen.add(frozenset(cycle))
                    out.append([*cycle, nxt])
                break
            chain.append(nxt)
    return out


def like_order(tables) -> list:
    """NEW_LIKE's records in the order a pass lays them out and judges their fill: each after the record it is laid out
    like, where that one is a NEW_LIKE record too (a chain sibling first), else in key order; so the file's order
    changes nothing. A cycle never gets here (refusals)."""
    out, done = [], set()

    def visit(k, path):
        if k in done or k not in tables.NEW_LIKE or k in path:
            return
        visit(tables.NEW_LIKE[k][0], path | {k})
        done.add(k)
        out.append(k)
    for k in sorted(tables.NEW_LIKE):
        visit(k, frozenset())
    return out


def refusal_words(camera: str, why: list) -> str:
    """The plain pass's stop for refusals(): the file, each line, and what to do."""
    from camkit import datafiles
    return (f"definition_update: nothing done. {paths.shown(datafiles.hand_tables_file(camera))} holds what the plain pass, "
            f"which writes the {camera} definition, would not use, so it would change nothing there:\n"
            + "".join(f"  {w}\n" for w in why)
            + f"Take it out of the file (the plain pass reads {', '.join(PLAIN)}; docs/DATA_CONTRACTS.md, \"The hand "
              "tables file\"), then run the command again.")


def part(ev: dict, table: str, key) -> dict:
    """The hand evidence's fields for one entry (`ev`: writer/hand_tables.load_plain's, {table: {key: fields}})."""
    got = (ev.get(table) or {}).get(str(key) if table == "NOT_OFFERED" else key)
    return got if isinstance(got, dict) else {}


def hand_proofs(ev: dict) -> dict:
    """{key: its hand proof's fields} of the HAND_PROOFS entries the hand evidence proves (values or a sample)."""
    return {k: {f: x for f, x in fields.items() if f in PROOF} for k, fields in (ev.get("HAND_PROOFS") or {}).items()
            if isinstance(fields, dict) and {"proved", "sampled"} & set(fields)}


def hand_proof_gaps(ev: dict) -> list:
    """The HAND_PROOFS entries whose hand proof (its values or sample, in the hand evidence) names no run, day or
    menu row there, each with what it lacks: the plain pass writes a hand proof only whole."""
    return [f"{k} (no {', '.join(f for f in NEED if not fp.get(f))})" for k, fp in hand_proofs(ev).items()
            if not all(fp.get(f) for f in NEED)]


def hand_proof_stop(camera: str, gaps: list) -> str:
    """Either pass's stop, before the definition is read and nothing written, on hand proofs whose run, day or menu
    row the hand evidence does not give (`gaps`, each key with what it lacks): what to add, and where."""
    from . import hand_evidence
    return (f"definition_update: nothing done. The hand evidence, {paths.shown(hand_evidence.path(camera))}, gives "
            f"hand proofs of HAND_PROOFS without what the definition's evidence keeps of each: {'; '.join(gaps)}. "
            "A hand proof names the run it was made in, its day and its menu row (\"run\", \"date\" and \"menu\" "
            "beside its \"proved\" or \"sampled\"; docs/DATA_CONTRACTS.md, \"The hand evidence file\"): add them "
            "there, then run the command again.")


def _copy(x):
    return json.loads(json.dumps(x))


def run_start(run_root: Path, run: Path) -> Path:
    """The run's newest start file, by the camera's downloads manifest (camkit.provenance.newest_start): a new record's
    size, count and memory-set presence are read from it, and like_setting's fill asks whether its value is among the
    proofs. Until the file names sorted as text chose it, an old download ("93438_before.DAT" after
    "239606_before.DAT")."""
    from camkit import provenance
    got = provenance.newest_start(run_root, under=run)
    if got is None:
        sys.exit(f"no start file of {run.name} in the camera's downloads manifest "
                 f"({paths.shown(provenance.manifest_path(run_root))}): a new record's layout is read from the run's "
                 "own start download; run a session of the run on the camera, or take its old downloads in with "
                 "kit/tools/upload_check.py --adopt")
    return got


def like_setting(key: str, by_key: dict, e: dict, r: dict, like_table: dict, whole: set, start: Path,
                 run_name: str) -> dict:
    """A proved record the schema lacked, laid out like its sibling (`like_table`, the hand tables' NEW_LIKE: key ->
    (sibling, name)): size, count and memory-set presence from the run's start file (`start`, run_start), labels from
    the proofs (axis value alone, the whole label for a record `whole`, NEW_WHOLE_LABELS, lists); none from a number
    field's or a box's numbers (box_numbers), samples whose labels would tell the camera's own setting; `run_name` the
    run its evidence names. A record the report marks "sampled_from_start" (a carousel option's fields walked each from
    what the others held: the codes proved cross at the pair held, docs/decisions/0016) takes its names from the
    sibling's list alone, never from its proofs."""
    from camkit import camset
    like, name = like_table[key]
    rid = int(key.split("0x")[1], 16)
    cs = camset.read(start)
    rec = cs.get(0, rid)
    base = by_key[like]
    s = {f: base[f] for f in ("area", "source", "tab", "group", "order", "scalar", "modes") if f in base}
    vals = {} if "[field" in e["row"] or box_numbers(e, r) or r.get("sampled_from_start") else \
        {v: clean(lab if key in whole else lab.split(":", 1)[-1].strip()) for lab, v in r["proved"].items()}
    if r.get("sampled_from_start"):
        vals = {v: lab for v, lab in base.get("values") or []}
    # the sibling's spelling of a label the proofs read the same ("ISO 160" for the box's "ISO160")
    sib = {v: lab for v, lab in base.get("values") or []}
    vals = {v: sib[v] if re.sub(r"\s+", "", str(sib.get(v, ""))).lower() == re.sub(r"\s+", "", lab).lower() else lab
            for v, lab in vals.items()}
    if vals and rec.value() not in vals:
        # the row's start value is not among the proofs: a gap there would tell the user's setting.
        # The sibling's labels fill it, as they agree with every proved one (S&Q's HD record, every
        # option proved, stores 25M as 29 where the movie one has 28, so no fill when not needed)
        for v, lab in base.get("values") or []:
            vals.setdefault(v, lab)
    # how it was found is evidence (camkit.definitions keeps note_evidence private): no note of its own
    s.update(key=key, id=rid, name=name, values=sorted([v, lab] for v, lab in vals.items()),
             note="", note_evidence=f"proved on the camera, laid out like {like} (runs/{run_name})",
             in_sets=cs.get(1, rid) is not None, size=rec.size, count=rec.count)
    return s


def by_lines_of(frame_proofs: dict) -> set:
    """The records a hand table lists values for but gives no proof (HAND_PROOFS with "values" and without "proved" or
    "sampled": the Registered AF area records, whose holds are proof lines), proved by the report
    alone: what the table once listed is in the lines, and a value it listed that no line credits goes. An entry with a
    note only (AF Frame Move Amt's) is none of them: it sets the note, and the proof the definition holds
    is merged with the report's (kept_proof), as any setting's is."""
    return {k for k, fp in frame_proofs.items() if "values" in fp and not {"proved", "sampled"} & set(fp)}


def by_lines(tables, ev: dict) -> set:
    """by_lines_of for the plain pass, whose hand proofs are the hand evidence's, apart from the tables."""
    proofs = hand_proofs(ev)
    return {k for k, fp in _tbl(tables, "HAND_PROOFS").items() if "values" in fp and k not in proofs}


def merged_values(values: list, key: str, tables) -> list:
    """A record's values as a hand table lists them whole (HAND_PROOFS', NEW_RECORDS'), with the record's VALUE_FIXES
    names and its EXTRA_VALUES added, as the steps before put them: the whole list then says the same as those steps on
    every run, so a rerun changes nothing."""
    fixes = {v: lab for (k, v), lab in tables.VALUE_FIXES.items() if k == key}
    out = [[v, fixes.get(v, lab)] for v, lab in values]
    added = [[v, lab] for (k, v), lab in _tbl(tables, "EXTRA_VALUES").items()
             if k == key and v not in {x for x, _ in values}]
    return sorted(out + added) if added else out          # extra_values sorts the list it adds to


def evidence_words(ev: dict, tables: tuple, key) -> list:
    """A note's evidence for an entry: each "note+" the hand evidence gives it in `tables`, its parentheses aside,
    each part between "; " once (note_evidence keeps its parts so, and a rerun compares them so)."""
    out = []
    for t in tables:
        w = str(part(ev, t, key).get("note+") or "").strip()
        if w.startswith("(") and w.endswith(")"):
            w = w[1:-1].strip()
        for p in (x.strip() for x in w.split("; ")):
            if p and p not in out:
                out.append(p)
    return out


def hand_note(s: dict, note: str, words: list, changed: list) -> bool:
    """The setting's public note set to a hand table's `note`, word for word, and what the hand evidence says of it
    (`words`: a note's evidence, the owner's word) into note_evidence alone, which the definition keeps private: a
    note written whole takes the evidence of the one it replaces with it, as put_note does. A rerun on the same tables
    changes nothing (the owner's allowances a proof line adds after, writer/proofs.with_allowances, aside). Whether it
    changed."""
    have = [p for p in (s.get("note_evidence") or "").split("; ") if p]
    if s.get("note") == note and all(w in have for w in words) \
            and all(p in words or ALLOWANCE.fullmatch(p) for p in have):
        return False
    s["note"] = note
    if words:
        s["note_evidence"] = "; ".join(words)
    else:
        s.pop("note_evidence", None)
    changed.append((s["key"], s["name"], "note", None, note[:60]))
    return True


def new_in_sets(info: dict, cs, rid: int) -> bool:
    """Whether a record a NEW_RECORDS entry (`info`) adds is kept in the memory sets (in_sets), both passes' one rule:
    never where the entry says "live_only" (the record of its id in a set is another setting's, the a1 II's 0x023c),
    else where set 1 of the download it is laid out from (`cs`) holds its id."""
    return not info.get("live_only") and cs.get(1, rid) is not None


def laid_in_sets(s: dict, info: dict, cs, changed: list) -> None:
    """A record a NEW_RECORDS entry (`info`) lays out, its in_sets set afresh at every write by new_in_sets from the
    download it is laid out from (`cs`), both ways: false once the entry says "live_only", and back to what set 1 holds
    once it no longer does, as the table's schema says; a change said. A live setting a memory set's own setting of
    the same id describes is kept out of the sets later in the write as before (writer/proofs.without_set_twins)."""
    m = FIELD.fullmatch(s.get("key") or "")
    want = new_in_sets(info, cs, int(m[2], 16)) if m else bool(s.get("in_sets"))
    if bool(s.get("in_sets")) != want:
        changed.append((s["key"], s["name"], "in_sets", s.get("in_sets"), want))
        s["in_sets"] = want


def live_only_refused(new_records: dict, mirrors: dict) -> list:
    """The NEW_RECORDS keys that say "live_only" though a registration was seen to copy the record into a memory set
    (`mirrors`: proof_report.registration_mirrors, by live key): the flag would hide that copy. Both passes stop on
    them before anything is written (live_only_stop)."""
    return sorted(k for k, e in new_records.items() if e.get("live_only") and k in mirrors)


def live_only_stop(camera: str, keys: list) -> str:
    """Either pass's stop for live_only_refused, in plain words: the keys, why, and what to do."""
    from camkit import datafiles
    return (f"definition_update: nothing done. {paths.shown(datafiles.hand_tables_file(camera))} says \"live_only\" for "
            f"{', '.join(keys)}, but a registration was seen to copy {'it' if len(keys) == 1 else 'each'} into a memory "
            "set (a \"registration mirror\" proof line): the flag would keep out of the memory sets a copy a proof "
            "showed. Take \"live_only\" off the entry, or the proof line if it is wrong, then run the command again.")


def _new_record_order(entries: dict) -> list[str]:
    """Order `NEW_RECORDS` keys topologically by `like` when a dependency is also in `entries`."""
    out: list[str] = []
    seen: set[str] = set()

    def visit(k: str, path: set[str]) -> None:
        if k in seen or k not in entries or k in path:
            return
        like = entries[k].get("like")
        if like in entries:
            visit(like, path | {k})
        if k not in seen:
            seen.add(k)
            out.append(k)

    for k in entries:
        visit(k, set())
    return out


def new_records(doc: dict, by_key: dict, tables, ev: dict, cs, over: dict, changed: list, reported: set,
                derived: dict = None) -> None:
    """NEW_RECORDS (with CUSTOM_SHOOT_BRACKETS' live-ordered values): a record found by
    hand, its values named by the table ("hand table", counted unless a proof covers them: named_not_proved, or
    "derived" when CUSTOM_SHOOT_BRACKETS lays them out by place from the live bracket setting). One the definition holds
    keeps the table's name, values and note (a record HAND_PROOFS fills keeps its values and note from there), its
    in_sets set afresh from the entry and `cs` (laid_in_sets); one it lacks is added, laid out like the record `like`
    names (its area, tab, group, order and modes) and from the run's newest download (`cs`: size, count, memory-set
    presence by new_in_sets), when the definition holds that record and the download holds this one; else it is said
    and left out. A note's evidence goes into note_evidence alone (hand_note). A record this step added before (its
    source "Derived", in the definition's evidence) that the table no longer holds and no row of the report names
    (`reported`: every key a row names, proved or not) is taken out, and said."""
    derived = collections.defaultdict(dict) if derived is None else derived
    for s in list(doc["settings"]):
        if s.get("source") == "Derived" and not is_staging_setting(s) and s["key"] not in tables.NEW_RECORDS \
                and s["key"] not in reported and s["key"] not in tables.NEW_LIKE:
            print(f"  new record  {s['key']} {s['name'][:40]!r}: taken out, NEW_RECORDS no longer holds it and no row "
                  "of the report names it")
            doc["settings"].remove(s)
            by_key.pop(s["key"], None)
            changed.append((s["key"], s["name"], "dropped", s["name"], "(no longer in NEW_RECORDS)"))
    brackets = _tbl(tables, "CUSTOM_SHOOT_BRACKETS")
    hp = _tbl(tables, "HAND_PROOFS")
    for k in _new_record_order(tables.NEW_RECORDS):
        info = tables.NEW_RECORDS[k]
        bracket = k in brackets
        live = brackets.get(k)
        vals = [[i, lab] for i, (_, lab) in enumerate(sorted(by_key[live].get("values") or []))] \
            if bracket and live in by_key else info["values"]
        (derived if bracket else over)[k].update(
            {v: "derived" if bracket else "hand table" for v, _ in vals})
        words = evidence_words(ev, ("NEW_RECORDS",), k)
        m = FIELD.fullmatch(k)                       # refusals() stops any other key first
        off = int(m[3]) if m and m[3] is not None else None
        if k in by_key:                              # added before: keep its words current
            want = {"name": info["name"], "values": merged_values(vals, k, tables)}
            fix = {f: _copy(want[f]) for f in ("name", "values") if fix_differs(by_key[k], {f: want[f]})
                   and not (k in hp and f == "values")}
            if fix:
                changed.append((k, by_key[k]["name"], ",".join(fix), None, info["name"]))
                apply_fix(by_key[k], fix)
            if off is not None:
                rec = cs.get(1 if m[1] == "set" else 0, int(m[2], 16))
                if rec is not None and off + 2 <= rec.size * rec.count:
                    if by_key[k].get("index") != (0x8000 | off):
                        changed.append((k, by_key[k]["name"], "index", by_key[k].get("index"), 0x8000 | off))
                        by_key[k]["index"] = 0x8000 | off
                    if by_key[k].get("scalar") is not True:
                        changed.append((k, by_key[k]["name"], "scalar", by_key[k].get("scalar"), True))
                        by_key[k]["scalar"] = True
            if k not in hp:
                hand_note(by_key[k], info["note"], words, changed)
            laid_in_sets(by_key[k], info, cs, changed)
            continue
        rec = cs.get(1 if m[1] == "set" else 0, int(m[2], 16)) if m else None
        if info["like"] not in by_key or rec is None:
            print(f"  new record  {k} {info['name'][:40]!r}: not added, "
                  + (f"the definition has no {info['like']} to lay it out like yet" if info["like"] not in by_key
                     else "the run's newest download holds no such record"))
            continue
        off = int(m[3]) if m[3] is not None else None
        if off is not None and off + 2 > rec.size * rec.count:
            print(f"  new record  {k} {info['name'][:40]!r}: not added, byte offset {off} runs past the record's "
                  f"{rec.size * rec.count} bytes")
            continue
        rid = int(m[2], 16)
        base = by_key[info["like"]]
        fields = ("area", "tab", "group", "order", "scalar", "modes") + (("range", "unit") if off is not None else ())
        s = {f: base[f] for f in fields if f in base}
        s.update(key=k, area=m[1], id=rid, name=info["name"], source="Derived", values=_copy(vals), note=info["note"],
                 in_sets=new_in_sets(info, cs, rid), size=rec.size, count=rec.count,
                 scalar="@" in k or "[" in k or rec.count == 1)
        if off is not None:
            s["index"] = 0x8000 | off
        if words and k not in hp:
            s["note_evidence"] = "; ".join(words)
        doc["settings"].append(s)
        by_key[k] = s
        changed.append((k, s["name"], "new", None, vals))


def value_fixes(by_key: dict, tables, over: dict, changed: list) -> None:
    """VALUE_FIXES: a value's name a proof cannot give, the table's ("hand table"; counted unless a proof covers it), on
    the setting where it lists the value; an entry for a setting the definition lacks, or a value it does not list,
    is said, not applied."""
    for (k, v), lab in tables.VALUE_FIXES.items():
        over[k][v] = "hand table"
        pairs = (by_key[k].get("values") or []) if k in by_key else []
        if not any(p[0] == v for p in pairs):
            print(f"  value fix  {k} {v}: not applied, " + ("the definition has no such setting yet" if k not in by_key
                                                            else "the setting lists no such value"))
        for pair in pairs:
            if pair[0] == v and pair[1] != lab:
                changed.append((k, by_key[k]["name"], v, pair[1], lab))
                pair[1] = lab


def record_fixes(by_key: dict, tables, ev: dict, changed: list) -> None:
    """SETTING_OVERRIDES and GREY_RULES: a setting's name, tab, group, range, unit, modes or note the camera proved
    wrong (SETTING_OVERRIDES), plus grey-out rules (GREY_RULES: inactive_when, null taking the definition's out,
    grey_in, inactive_if, inactive_rules, option_inactive, never overwriting name, never copying looks). Any rule no
    longer in GREY_RULES goes (grey_out)."""
    grey_sources = dict(getattr(tables, "GREY_RULES", None) or {})
    overrides = getattr(tables, "SETTING_OVERRIDES", None) or {}
    for k, fix in overrides.items():
        if k not in by_key:
            print(f"  record fix  {k} {fix['name'][:40]!r}: the definition has no such setting yet, not applied")
            continue
        pub = public_fix(fix)
        rest = {f: x for f, x in pub.items() if f != "note"}
        if fix_differs(by_key[k], rest):
            changed.append((k, by_key[k]["name"], "name", by_key[k]["name"], fix["name"]))
            apply_fix(by_key[k], _copy(rest))
        if "note" in fix:
            hand_note(by_key[k], fix["note"], evidence_words(ev, ("SETTING_OVERRIDES",), k), changed)
    for k, rule in grey_sources.items():
        if k not in by_key:
            if k not in overrides:
                label = str(rule.get("name") or k)[:40]
                print(f"  grey rule   {k} {label!r}: the definition has no such setting yet, not applied")
            continue
        grey_only = {f: x for f, x in public_fix(rule).items() if f in _GREY_FIELDS}
        if grey_only and fix_differs(by_key[k], grey_only):
            first_f = next(f for f in grey_only if fix_differs(by_key[k], {f: grey_only[f]}))
            changed.append((k, by_key[k]["name"], first_f, by_key[k].get(first_f), grey_only[first_f]))
            apply_fix(by_key[k], _copy(grey_only))
    grey_out(by_key, grey_sources, changed)


def public_fix(fix: dict) -> dict:
    """A SETTING_OVERRIDES / GREY_RULES entry as its setting takes it: without its looks (the hand evidence's, put back
    into the entry by the ILCE-1M2's pass), which never reach the definition (camkit.grey_rules)."""
    return {f: x for f, x in fix.items() if f not in grey_rules.EVIDENCE}


def grey_out(by_key: dict, fixes: dict, changed: list) -> None:
    """grey_in, inactive_if, inactive_rules and option_inactive are GREY_RULES' alone: a setting whose entry no longer
    gives one loses it, said."""
    for k, s in by_key.items():
        for f in grey_rules.FIELDS:
            if f in s and f not in (fixes.get(k) or {}):
                print(f"  grey rule   {k} {f}: taken out, GREY_RULES no longer gives it")
                changed.append((k, s["name"], f, s[f], None))
                del s[f]


def _grey_looks(ev: dict, k: str):
    return part(ev, "GREY_RULES", k).get("looks")


def unbacked_grey_rules(
    grey_rules_tbl: dict,
    *existing_pub_docs: dict | None,
    active_keys: set[str] | None = None,
) -> dict:
    """Subset of GREY_RULES holding new/modified `grey_in` or `inactive_if` rules not already identically present
    on a camera-proved setting in `existing_pub_docs`, so contributors cannot bypass look-evidence checks when
    HAND_EVIDENCE is absent."""
    proved_docs: list[dict[str, dict]] = []
    for doc in existing_pub_docs:
        if not isinstance(doc, dict):
            continue
        doc_tier = definitions.doc_evidence_tier(doc)
        proved_docs.append({
            s["key"]: s
            for s in doc.get("settings") or ()
            if isinstance(s, dict) and s.get("key") and definitions.is_camera_proved_setting(s, doc_tier)
        })
    out = {}
    for k, fix in (grey_rules_tbl or {}).items():
        if not isinstance(fix, dict):
            continue
        if active_keys is not None and k not in active_keys:
            continue
        entry = {}
        if "name" in fix:
            entry["name"] = fix["name"]
        for f in ("grey_in", "inactive_if"):
            if f in fix and fix[f] is not None:
                if any((d.get(k) or {}).get(f) == fix[f] for d in proved_docs):
                    continue
                entry[f] = fix[f]
        if "grey_in" in entry or "inactive_if" in entry:
            out[k] = entry
    return out


def grey_look_gaps(fixes: dict, ev: dict, names: list) -> list:
    """Each side of a GREY_RULES entry's grey_in or inactive_if its looks do not prove (camkit.grey_rules.
    look_problems; `ev`, the hand evidence by table and key, gives the looks; `names`, the camera's shooting modes),
    "<key> <what is missing>" each."""
    return [f"{k} {p}" for k, fix in fixes.items()
            for p in grey_rules.look_problems(fix, _grey_looks(ev, k), names)]


def camera_modes(camera: str) -> list:
    """The camera's names for its shooting modes, from its camera file (camera.live_mode); [] where it gives none."""
    from camkit import definitions
    try:
        return grey_rules.live_names(json.loads(definitions.camera_file(camera).read_text(encoding="utf-8")))
    except (OSError, ValueError):
        return []


def grey_look_stop(camera: str, gaps: list) -> str:
    """Either pass's stop, before the definition is read and nothing written, on grey_in or inactive_if entries whose
    looks the hand evidence does not give whole (`gaps`, grey_look_gaps')."""
    from . import hand_evidence
    return (f"definition_update: nothing done. The hand evidence, {paths.shown(hand_evidence.path(camera))}, does not prove "
            f"every side of these GREY_RULES entries: {'; '.join(gaps)}. Each grey_in or inactive_if rests on looks "
            "the kit made (\"looks\" in the entry's GREY_RULES part; docs/DATA_CONTRACTS.md, \"When the camera greys a "
            "row\"): add the looks that prove the missing side, or take the entry out of the tables until they exist, "
            "then run the command again.")


def state_proofs_out(by_key: dict, reasons: dict, by_hand: set, changed: list) -> list:
    """A setting the hand table says the camera keeps or computes for itself (UNPROVED, kind "state": how the camera is
    held, a flag every load flips) keeps no proof, whatever a run read there: a proof an earlier write gave it
    (a view-only readout's, which the proof runs read but never chose) is taken out, said, for its values are what the
    camera held when the run looked, which another owner's mapping would not find (docs/decisions/0016), and the reason
    is written in its place. A key the table says so of that also has a hand proof (`by_hand`, the HAND_PROOFS entries
    the hand evidence proves) stops the write, in either pass, nothing written: the two tables say opposite things of
    it, and only the mapper knows which holds. Returns the keys whose proof went."""
    clash = sorted(k for k, (kind, _day, _why) in reasons.items() if kind == "state" and k in by_hand)
    if clash:
        sys.exit(f"unproved: {', '.join(clash)}: UNPROVED says the camera keeps it for itself, HAND_PROOFS' hand "
                 "evidence proves it: take one out (docs/DATA_CONTRACTS.md, the hand tables); nothing written")
    out = []
    for k, (kind, _day, _why) in reasons.items():
        s = by_key.get(k)
        if kind == "state" and s is not None and s.get("proved") and k not in by_hand:
            print(f"  unproved  {k}: a value the camera keeps for itself (state): its proof taken out, its values are "
                  "what the camera held when a run looked")
            s.pop("proved")
            changed.append((k, s["name"], "proved", None, "(a value the camera keeps for itself: no proof)"))
            out.append(k)
    return out


def unproved(doc: dict, by_key: dict, tables, ev: dict, changed: list, taken_out: set = None) -> None:
    """UNPROVED: why no proof can reach a setting, {kind, date (the hand evidence's, kept private), why}, on each
    setting it names that has no proof (its hand proof counting as one); a setting a proof reached, or the table no
    longer names, loses an old one, and an entry for a setting the definition lacks is said. A memory set's own block of
    the memories' live copy (camera.mirrors) says the same for the sets whose live field has a reason (unproved_sets).
    A day the hand evidence no longer gives is taken out on purpose: said, and added to `taken_out` (lost_evidence's
    words), so the write does not take it for evidence read away. Nothing when the table is empty and no setting holds
    either field."""
    taken_out = set() if taken_out is None else taken_out
    if not tables.UNPROVED and not any({"unproved_reason", "unproved_sets"} & set(s) for s in doc["settings"]):
        return
    for k in tables.UNPROVED:
        if k not in by_key:
            print(f"  unproved  {k}: the definition has no such setting yet, not applied")
    proofs = hand_proofs(ev)
    state_proofs_out(by_key, tables.UNPROVED, set(proofs), changed)
    for k, r in by_key.items():
        why = None
        if not r.get("proved") and k in tables.UNPROVED and k not in proofs:
            kind, _date, text = tables.UNPROVED[k]
            date = part(ev, "UNPROVED", k).get("1")
            why = {"kind": kind, **({"date": date} if date else {}), "why": text}
        was = r.get("unproved_reason") or {}
        if why and "date" not in why and was.get("date"):
            print(f"  unproved  {k}: its day taken out, the hand evidence no longer gives one")
            taken_out.add(f"{k}: unproved_reason.date")
        if why and r.get("unproved_reason") != why:
            changed.append((k, r["name"], "unproved_reason", None, why["kind"]))
            r["unproved_reason"] = why
        elif not why and "unproved_reason" in r:
            del r["unproved_reason"]
    mirror = mirror_of(doc)
    for k, r in by_key.items():
        m = re.fullmatch(rf"set:0x{mirror['set_record']:04x}@(\d+)", k) if mirror.get("set_record") is not None else None
        if not m:
            continue
        reasons = {n: (by_key.get(mirror_key(mirror, n, int(m[1]))) or {}).get("unproved_reason")
                   for n in mirror.get("sections") or ()}
        sets = [n for n, w in reasons.items() if w]
        if sets:
            w = reasons[sets[0]]
            if not w.get("date") and (r.get("unproved_sets") or {}).get("date"):
                print(f"  unproved  {k}: the memory sets' day taken out, the hand evidence no longer gives one")
                taken_out.add(f"{k}: unproved_sets.date")
            r["unproved_sets"] = {"sets": sets, "kind": w["kind"], "why": w["why"],
                                  **({"date": w["date"]} if w.get("date") else {})}
        else:
            r.pop("unproved_sets", None)


def extra_values(by_key: dict, tables, over: dict, changed: list) -> None:
    """EXTRA_VALUES: values outside the camera's lists that its files hold, added to the setting's values ("hand table";
    counted unless a proof or a NOT_OFFERED held mark covers them); an entry for a setting the definition lacks is
    said, not applied."""
    for (k, v), lab in _tbl(tables, "EXTRA_VALUES").items():
        over[k][v] = "hand table"
        if k not in by_key:
            print(f"  extra value  {k} {v}: the definition has no such setting yet, not applied")
        elif v not in {x for x, _ in by_key[k].get("values") or []}:
            changed.append((k, by_key[k]["name"], v, None, lab))
            by_key[k]["values"] = sorted((by_key[k].get("values") or []) + [[v, lab]])


def _sampled_hand_linear(s: dict, codes) -> bool:
    """Linearity check for hand-proved scales: delegates to sampled_scale first, and also accepts settings
    whose codes span an evenly stepped value list or integer range with both endpoints proved."""
    if sampled_scale(s, codes):
        return True
    proved_set = {v for v in codes if isinstance(v, int) and not isinstance(v, bool)}
    if len(proved_set) < 3:
        return False
    vals = sorted({v for v, _ in (s.get("values") or []) if isinstance(v, int) and not isinstance(v, bool)})
    rg = s.get("range")
    if isinstance(rg, list) and len(rg) == 2 and all(isinstance(x, int) and not isinstance(x, bool) for x in rg):
        lo, hi = rg
        if lo >= hi or not ({lo, hi} <= proved_set) or any(not (lo <= v <= hi) for v in proved_set):
            return False
        if len(vals) >= 3 and vals[0] == lo and vals[-1] == hi:
            steps = {vals[i + 1] - vals[i] for i in range(len(vals) - 1)}
            if len(steps) != 1:
                return False
            step = next(iter(steps))
            if step <= 0 or any((v - lo) % step != 0 for v in proved_set):
                return False
            return len(proved_set) < len(vals)
        return len(proved_set) < (hi - lo + 1)
    if len(vals) >= 3:
        lo, hi = vals[0], vals[-1]
        steps = {vals[i + 1] - vals[i] for i in range(len(vals) - 1)}
        if len(steps) != 1:
            return False
        step = next(iter(steps))
        if step <= 0 or not ({lo, hi} <= proved_set) or any(v not in vals for v in proved_set):
            return False
        return len(proved_set) < len(vals)
    return False


def _credit_registered(k: str, s: dict, fp: dict, proof: dict, got: dict | None, allowed) -> bool:
    """Credit matching values written by a registration proof (`proof_report.mirrored_values`) into `proof`."""
    if not got or "values" not in proof:
        return False
    labels = dict((v, lab) for v, lab in fp.get("values") or s.get("values") or [])
    fits = {v for v, lab in got["values"].items() if labels.get(v) == lab}
    for v in sorted(set(got["values"]) - fits):
        print(f"  registered {k} {v}: the line calls it {got['values'][v]!r}, the table {labels.get(v)!r}; "
              "not credited")
    proof["values"] = sorted(set(proof["values"]) | fits)
    if fits and (got["date"] or "", got["run"]) > (proof["date"] or "", proof["run"] or ""):
        proof.update(run=got["run"], date=got["date"])
    if fits and got.get("allowance"):
        allowed[k].add(got["allowance"])
    return bool(fits)


def apply_values_from(by_key: dict, frame_proofs: dict, values_from: dict) -> None:
    """Populate `frame_proofs[k]['values']` from `by_key[src]['values']` per VALUES_FROM (exact key or '[' prefix)."""
    for target_pat, src_key in (values_from or {}).items():
        src_vals = (by_key.get(src_key) or {}).get("values") or []
        for k, fp in frame_proofs.items():
            if k == target_pat or (target_pat.endswith("[") and k.startswith(target_pat)):
                fp["values"] = [list(pair) for pair in src_vals]


def frame_proofs(by_key: dict, tables, ev: dict, over: dict, changed: list, registered: dict, allowed: dict) -> None:
    """HAND_PROOFS: what a record holds (its note, word for word; the note's evidence and the owner's word for a
    never-open row, from the hand evidence, into note_evidence alone, hand_note) and its values' names ("hand table",
    counted unless a proof covers them; a place on a grid losing its range); and, where the hand evidence gives one, its
    hand proof: the values or a sample, with the run, day and menu rows the evidence names (hand_proof_gaps refuses
    one without them), marked BY_HAND in the definition's evidence, the values a registration wrote there
    (`registered`, proof_report.mirrored_values) credited under the table's labels and their allowance added to
    `allowed`. A record the definition does not hold is said; a hand proof an earlier run wrote that the hand evidence
    no longer gives is taken out, and said."""
    proofs = hand_proofs(ev)
    hp_table = _tbl(tables, "HAND_PROOFS")

    def recopied(k, s):
        """A copy of a family whose copies' modes are not known yet: writer/copies.py gives it its live setting's
        proof, by_hand and all, while the live one has one."""
        live = s.get("copy_of")
        return live in tables.COPY_MODES_UNKNOWN and k in (tables.COPIES.get(live) or ())

    def retract(k, s):
        print(f"  frame proof  {k}: its hand proof taken out, the hand evidence no longer gives one")
        s.pop("proved")
        changed.append((k, s["name"], "proved", None, "(no hand proof now)"))
    stale = [
        (k, s)
        for k, s in by_key.items()
        if (s.get("proved") or {}).get(BY_HAND)
        and k not in proofs
        and not (k in hp_table and k in registered)
    ]
    for k, s in stale:
        if not recopied(k, s):
            retract(k, s)
    for k, s in stale:                  # a copy goes with its live setting's proof, once that one has none left
        if recopied(k, s) and not (by_key.get(s["copy_of"]) or {}).get("proved"):
            retract(k, s)
    for k, fp in hp_table.items():
        s = by_key.get(k)
        if s is None:
            print(f"  frame proof  {k}: the definition has no such setting (NEW_RECORDS adds a record found by hand), "
                  "not applied")
            continue
        hp = proofs.get(k) or {}
        words = evidence_words(ev, ("HAND_PROOFS",), k)
        allowance = part(ev, "HAND_PROOFS", k).get("allowance")
        hand_note(s, fp["note"], words + ([allowance] if allowance else []), changed)
        if "values" in fp:
            over[k].update({v: "hand table" for v, _ in fp["values"]})
            values = merged_values(fp["values"], k, tables)     # with the record's VALUE_FIXES and EXTRA_VALUES
            if fix_differs(s, {"values": values}):
                changed.append((k, s["name"], "values", None, str(values)[:40]))
                apply_fix(s, {"values": _copy(values)})
            if "range" in s:
                del s["range"]                     # a place on a grid, not a number
        got = registered.pop(k, None)
        if not hp:
            existing = {f: x for f, x in (s.get("proved") or {}).items() if f != "names"}
            if got and ("values" in fp or "values" in existing):
                proof = dict(existing) if "values" in existing else {
                    "run": got["run"],
                    "date": got["date"],
                    "menu": [],
                    "values": [],
                }
                if _credit_registered(k, s, fp, proof, got, allowed):
                    got_menus = sorted(got["menu"]) if isinstance(got.get("menu"), list) else (
                        [got["menu"]] if got.get("menu") else []
                    )
                    proof["menu"] = sorted(set(proof.get("menu") or ()) | set(got_menus))
                    proof[BY_HAND] = True
                    if existing != proof:
                        s["proved"] = proof
            continue                               # names and note only: the report's proof stands (by_lines)
        menu = hp["menu"]
        proof = {"run": hp["run"], "date": hp["date"], "menu": sorted(menu) if isinstance(menu, list) else [menu]}
        if "proved" in hp and hp.get("linear"):
            # a scale whose proofs lie on a line, both ends among them (sampled_scale or linear range/stepped list),
            # is sampled: its values between are inferred, and the proofs are not listed
            if _sampled_hand_linear(s, hp["proved"]):
                proof["sampled"] = {"proofs": len(hp["proved"]), "linear": True}
            else:
                print(f"  frame proofs  {k}: said to lie on a line, but its proofs do not (both ends, every proof on the "
                      "line); kept as proved values")
                proof["values"] = hp["proved"]
        else:
            proof.update({"values": hp["proved"]} if "proved" in hp else {"sampled": {"proofs": hp["sampled"], "linear": None}})
        _credit_registered(k, s, fp, proof, got, allowed)
        proof[BY_HAND] = True
        if {f: x for f, x in (s.get("proved") or {}).items() if f != "names"} != proof:
            s["proved"] = proof
    for k in sorted(registered):        # registered values no hand table's proof took in: printed, not credited
        print(f"  registered {k}: {len(registered[k]['values'])} values registered ({registered[k]['run']}), but no "
              "hand table's proof of it takes them in; not credited")


def walked_lists(doc: dict, tables, ev: dict, report: list, run: Path, sample: Path | None) -> None:
    """PICKER_LISTS: each picker's list cut to the codes its walks wrote (writer/offered.py's cut_to_walks, as the
    ILCE-1M2's pass calls it: the camera's table walk and the proof lines the report counts read where the runs hold
    them, `run` the pass-2 run; its sample's values read from `sample`, the definition's sample file; the camera's
    downloads checked after), each entry with what shows its walks went round from the hand evidence by its name (none:
    the list stays as it is, said), and a value a NOT_OFFERED mark says the camera holds kept. Nothing when the table
    is empty."""
    from runner import read_json

    from .offered import cut_to_walks
    if not tables.PICKER_LISTS:
        return
    entries = {name: dict(entry, **{f: x for f, x in part(ev, "PICKER_LISTS", name).items() if f == "evidence"})
               for name, entry in tables.PICKER_LISTS.items()}
    walk = run.parent / "kit2_tables" / "tables.json"
    cut_to_walks(doc, entries, tables.NOT_OFFERED, report, read_json(walk) if walk.exists() else {}, sample,
                 counted_proofs(run), run.parent)


def counted_proofs(run: Path) -> list | None:
    """The proof lines the report counts (proof_report.report_proofs, those a run cut short left out) of the pass-2
    run `run`; None when it has no proofs.jsonl."""
    from proof_report import has_proofs, report_proofs
    if not has_proofs(run):
        return None
    lines, skip = report_proofs(run)[:2]
    return [r for i, r in enumerate(lines) if i not in skip]


def not_offered(doc: dict, tables, ev: dict, report: list, run_root: Path, derived: dict,
                taken_out: set = None, proofs: list | None = None) -> None:
    """NOT_OFFERED: each mark written while its evidence holds (writer/offered.py's not_offered_marks, the camera's
    table walk read where the runs hold it, `proofs` the proof lines the report counts (counted_proofs), for a twin
    walk's icon places; what shows a mark, and a held value's downloads, from the hand evidence by
    the mark's place, into the mark's evidence, which the definition keeps private), and a held value named "derived"
    where the record its entry names (named_by) proved it under the mark's own label. A mark whose evidence the hand
    evidence no longer gives loses it on purpose: said, and added to `taken_out` (lost_evidence's words), so the write
    does not take it for evidence read away. Nothing when the table is empty and no setting holds a mark."""
    from runner import read_json

    from .offered import not_offered_marks
    taken_out = set() if taken_out is None else taken_out
    if not tables.NOT_OFFERED and not any("not_offered" in s for s in doc["settings"]):
        return
    had = {s["key"]: {json.dumps(m.get("value")) for m in s.get("not_offered") or [] if m.get("evidence")}
           for s in doc["settings"]}
    entries = [dict(entry, **{f: x for f, x in part(ev, "NOT_OFFERED", i).items() if f in ("evidence", "files")})
               for i, entry in enumerate(tables.NOT_OFFERED)]
    walk = run_root / "kit2_tables" / "tables.json"
    not_offered_marks(doc, entries, report, read_json(walk) if walk.exists() else {}, run_root, proofs)
    by_key = {s["key"]: s for s in doc["settings"]}
    for k, s in by_key.items():
        # each mark's part is its own (hand_evidence.plain_problems holds each part to its mark's "$key" and, where a
        # setting has several marks, "$values"), so a mark without evidence now is one whose part gives none
        gone = [m.get("value") for m in s.get("not_offered") or []
                if not m.get("evidence") and json.dumps(m.get("value")) in had.get(k, ())]
        for v in gone:
            print(f"  not offered  {k} {v}: the mark's evidence taken out, the hand evidence no longer gives it")
        if gone:
            taken_out.add(f"{k}: not_offered's evidence")
    for entry in tables.NOT_OFFERED:
        src, k = by_key.get(entry.get("named_by", "")), entry["key"]
        for m in (by_key.get(k) or {}).get("not_offered") or [] if src else []:
            if m["value"] in entry["values"] and m["value"] in ((src.get("proved") or {}).get("values") or ()) \
                    and dict((v, lab) for v, lab in src["values"]).get(m["value"]) == m["label"]:
                derived[k][m["value"]] = "derived"


def named_not_proved(doc: dict, over: dict, derived: dict | None = None) -> int:
    """A value a hand table names (over's "hand table") that no proof covers (the setting's proved values, the report's
    or a hand proof's, or any value of a scale proved by samples, whose samples name the values between, as
    writer/proofs.with_names does) and no NOT_OFFERED mark holds (a factory value the camera writes): named, not proved,
    so its name's source is "counted", which the editor offers in Expert mode only; but one a rule named from another
    setting's proof this run (`derived`: a shared list backs it) is inferred, "derived", as the rule says. Both passes
    (name_sources). Returns how many it counted."""
    from camkit import definitions

    doc_tier = definitions.doc_evidence_tier(doc)
    n = 0
    for s in doc["settings"]:
        if not definitions.is_camera_proved_setting(s, doc_tier):
            continue
        srcs = over.get(s["key"])
        if not srcs:
            continue
        p = s.get("proved") or {}
        seen = set(p.get("values") or ())
        if "sampled" in p and (p["sampled"] or {}).get("linear") is not False and not (p["sampled"] or {}).get("from_start"):
            seen |= {v for v, _ in s.get("values") or [] if not isinstance(v, (list, dict))}
        held = {m["value"] for m in s.get("not_offered") or [] if m.get("held")}
        lent = (derived or {}).get(s["key"]) or {}
        for v, src in srcs.items():
            if src == "hand table" and v not in seen and v not in held:
                srcs[v] = lent.get(v) or "counted"
                n += v not in lent
    return n


def name_sources(doc: dict, readers: dict, over: dict, derived: dict) -> int:
    """Every setting's proved.names, the one way both passes set them (docs/decisions/0025): a value a hand table alone
    names, no proof and no shared list backing it, counted (named_not_proved), then each setting's sources from this
    run's readings, tables and rules (writer/proofs.with_names), none of a rule's or a table's taken from the old proof.
    Returns how many values it counted."""
    from camkit import definitions

    from .proofs import with_names
    doc_tier = definitions.doc_evidence_tier(doc)
    n = named_not_proved(doc, over, derived)
    for s in doc["settings"]:
        if not definitions.is_camera_proved_setting(s, doc_tier):
            continue
        with_names(s, readers[s["key"]], over[s["key"]], derived[s["key"]])
    return n


def like_fill_names(doc: dict, tables) -> int:
    """A record NEW_LIKE lays out like its sibling: each value it lists that its own proofs do not cover (the sibling's
    labels filled it, like_setting) is named as the sibling's value stands: "derived" where the sibling's value is
    established (among its lean proof's values, or any value of a scale sampled on its line), "counted" where it is not,
    so a value a hand table names on the sibling, counted there, never becomes checked through the fill. A name a hand
    table gave the value on the record itself ("hand table", "counted") stays. Run after with_names. Returns how many
    values it named counted."""
    from camkit.definitions import lean_proof

    from .labels import value_order
    by_key = {s["key"]: s for s in doc["settings"]}
    n = 0
    for k in like_order(tables):                # a sibling judged before the records laid out like it
        like = tables.NEW_LIKE[k][0]
        s, sib = by_key.get(k), by_key.get(like)
        p = (s or {}).get("proved")
        if not p or sib is None or (p.get("sampled") or {}).get("linear") is True:
            continue
        sp = sib.get("proved") or {}
        est = {v for v, _ in sib.get("values") or []} if (sp.get("sampled") or {}).get("linear") is True else \
            set(lean_proof(sp).get("values") or []) if sp else set()
        seen = set(p.get("values") or ())
        names = dict(p.get("names") or {})
        listed = [v for v, _ in s.get("values") or [] if not isinstance(v, (list, dict))]
        for v in listed:
            if v in seen or names.get(str(v)) not in (None, "derived"):
                continue
            names[str(v)] = "derived" if v in est else "counted"
            n += v not in est
        order = [str(v) for v in sorted(seen | set(listed), key=value_order)]
        names = {x: names[x] for x in order if x in names} | {x: src for x, src in names.items() if x not in order}
        p.pop("names", None)
        if names:
            p["names"] = names
    return n


def not_found(by_key: dict, tables) -> None:
    """The KEEP_LABELS and VIDEO_SYSTEM_VALUES entries for a setting the definition lacks, said: not applied."""
    for k in sorted(tables.KEEP_LABELS):
        if k not in by_key:
            print(f"  kept label  {k}: the definition has no such setting yet, not applied")
    for k in tables.VIDEO_SYSTEM_VALUES:
        if k not in by_key:
            print(f"  video system  {k}: the definition has no such setting yet, not applied")


def _safe_camera(doc: dict) -> str | None:
    try:
        return definitions.key(doc)
    except (KeyError, IndexError, TypeError, ValueError):
        return None


def _insert_note_evidence(item: dict, parts: list) -> bool:
    """Ensure every part in `parts` sits in item["note_evidence"] (deduped in order, right after "note")."""
    have = [p for p in (item.get("note_evidence") or "").split("; ") if p]
    added = [p for p in parts if p and p not in have]
    if not added:
        return False
    merged = "; ".join(have + added)
    fields = [(k, v) for k, v in item.items() if k != "note_evidence"]
    item.clear()
    for k, v in fields:
        item[k] = v
        if k == "note":
            item["note_evidence"] = merged
    item.setdefault("note_evidence", merged)
    return True


def _replace_note_evidence(item: dict, evidence: str, ev_like: re.Pattern) -> bool:
    """Insert or replace the matching part of item["note_evidence"] without ever touching item["note"]."""
    ev = item.get("note_evidence") or ""
    if evidence in [p for p in ev.split("; ") if p]:
        return False
    parts = [evidence if ev_like.search(p) else p for p in ev.split("; ") if p]
    if evidence not in parts:
        parts.append(evidence)
    merged = "; ".join(dict.fromkeys(parts))
    fields = [(k, v) for k, v in item.items() if k != "note_evidence"]
    item.clear()
    for k, v in fields:
        item[k] = v
        if k == "note":
            item["note_evidence"] = merged
    item.setdefault("note_evidence", merged)
    return True


def proof_kinds(proofs: list, camera: str = None) -> dict:
    """{row path as the camera draws it: line kind} from proof lines."""
    return {" > ".join(row_names.renamed(r["path"], camera)): r["kind"] for r in proofs}


def menu_tab(menu, row: str) -> str:
    """The tab of the definition's menu row (its "menu": [{"tab", "group", "label", "order"}]) that a proof's row
    names, by its first label (the menu lists the top-level rows; a proof context in brackets aside), compared as
    page_model.key_text compares labels; "" when the menu names no such row, or names it on more than one tab."""
    from page_model import key_text
    want = key_text(re.sub(r"\s*\[[^\]]*\]", "", row).split(" > ")[0]).lower()
    tabs = {m.get("tab") for m in menu or () if isinstance(m, dict) and m.get("tab")
            and key_text(m.get("label") or "").lower() == want}
    return tabs.pop() if want and len(tabs) == 1 else ""


def checklist_setting(key: str, row: str, proved: dict, menu, tables, cs) -> dict | None:
    """A schema entry for a record proved through a checklist that the definition lacked (`cs`: the run's download),
    using NEW_CHECK_NAMES for the setting name and DEFERRED_WRITE_NOTES for the note suffix."""
    m = re.fullmatch(r"global:0x([0-9a-f]+)(?:\[(\d+)\])?", key)
    if not m:
        return None
    rid, slot = int(m.group(1), 16), (int(m.group(2)) if m.group(2) else None)
    rec = cs.get(0, rid)
    if rec is None:
        return None
    on, off = tick_values(proved)
    box = next((lab.rsplit(": ", 1)[0] for lab in proved), "")
    row_clean = row.split(" [")[0]
    if row.startswith("Reg. Custom Shoot Set"):
        if slot is None or slot > 2:
            return None
        if row_clean.count(" > ") == 1:
            name = f"{box}: registered"
            values = sorted([[on, "Registered"], [off, "Not registered"]]) if on is not None and off is not None else []
        else:
            if len(set(proved.values())) < len(proved):
                return None
            name, values = row_clean.split(" > ")[-1], sorted([v, clean(lab)] for lab, v in proved.items())
        return {"key": key, "area": "global", "id": rid, "index": slot, "name": name, "source": "Menu",
                "tab": "Shooting", "group": f"Recall Custom hold {slot + 1}", "order": 1233, "values": values,
                "note": "Reg. Custom Shoot Set", "in_sets": cs.get(1, rid) is not None, "scalar": True,
                "size": rec.size, "count": rec.count, "modes": ""}
    tab = menu_tab(menu, row) or ("" if menu else (row_clean.split(" > ")[0] if " > " in row_clean else ""))
    radio = not any(lab.endswith((": ticked", ": unticked")) for lab in proved)
    if radio:
        values = sorted([v, clean(lab)] for lab, v in proved.items())
    else:
        words = ("Included in DISP cycle", "Not included") if row.startswith("DISP") else ("Ticked", "Not ticked")
        values = sorted([[on, words[0]], [off, words[1]]]) if on is not None and off is not None else []
    notes = getattr(tables, "DEFERRED_WRITE_NOTES", None) or {}
    s = {"key": key, "area": "global", "id": rid, "name": tables.NEW_CHECK_NAMES.get(key, f"{row_clean}: {box}"),
         "source": "Menu", "tab": tab, "group": row_clean.split(" > ")[0], "order": 9000, "values": values,
         "note": "One checkbox of this menu row." + notes.get(rid, ""),
         "in_sets": cs.get(1, rid) is not None, "scalar": True, "size": rec.size, "count": rec.count, "modes": ""}
    if slot is not None:
        s["index"] = slot
    return s


def checklist_fixes(doc: dict, by_key: dict, tables, changed: list) -> None:
    """Apply NEW_CHECK_NAMES and DEFERRED_WRITE_NOTES onto existing checklist settings as well as newly created ones."""
    notes = getattr(tables, "DEFERRED_WRITE_NOTES", None) or {}
    if not tables.NEW_CHECK_NAMES and not notes:
        return
    for k, name in tables.NEW_CHECK_NAMES.items():
        s = by_key.get(k)
        if s is not None and s.get("name") != name:
            changed.append((k, s["name"], "name", s.get("name"), name))
            s["name"] = name
    for rid, suffix in notes.items():
        want = "One checkbox of this menu row." + suffix
        for s in doc["settings"]:
            if s.get("area") == "global" and s.get("id") == rid \
                    and (s.get("note") or "").startswith("One checkbox of this menu row.") and s.get("note") != want:
                changed.append((s["key"], s["name"], "note", None, want[:60]))
                s["note"] = want


def label_fixes(doc: dict, tables, changed: list) -> dict:
    """Mend OCR slips in existing schema labels (LABEL_FIXES) before comparison, returning {key: set of mended values}."""
    spelled = collections.defaultdict(set)
    if not tables.LABEL_FIXES:
        return spelled
    for x in doc["settings"]:
        for pair in x.get("values") or []:
            if pair[1] in tables.LABEL_FIXES.values():
                spelled[x["key"]].add(pair[0])
            if pair[1] in tables.LABEL_FIXES:
                changed.append((x["key"], x["name"], pair[0], pair[1], tables.LABEL_FIXES[pair[1]]))
                pair[1] = tables.LABEL_FIXES[pair[1]]
                spelled[x["key"]].add(pair[0])
    return spelled


def spelled_names(by_key: dict, spelled: dict, over: dict, derived: dict, say: bool = False) -> int:
    """What backs a name an older crawl misspelled and LABEL_FIXES mended (`spelled`: key -> values): "hand table"
    where proved, kept rule source otherwise, or "schema kept" when unproved and not derived."""
    if not spelled:
        return 0
    n = 0
    for k, vs in spelled.items():
        seen = set(((by_key.get(k) or {}).get("proved") or {}).get("values") or ())
        for v in vs:
            if v in seen:
                over[k].setdefault(v, "hand table")
            elif v not in over[k] and v not in derived[k]:
                over[k][v] = "schema kept"
                n += 1
    if say:
        print(f"spelling fixes: {sum(map(len, spelled.values()))} mended names, {n} of them on values no proof or rule "
              "names (the old schema's, mended)")
    return n


def hold_chosen(proved_now, old_values, start_only) -> set:
    """The codes a hold's proofs chose, which HOLD_EV_SCALES' hold names "hand table" (the rest "counted"): this run's
    proofs, and the definition's from before that a counted line still wrote, never a start-only value."""
    now = set(proved_now)
    return now | (set(old_values) - (set(start_only) - now))


def ev_down_from_20(by_key: dict, proved: dict, old_proved: dict, written: dict, start_only: dict,
                    tables, over: dict, changed: list) -> None:
    """HOLD_EV_SCALES: label each code by quarter stops down from 20; proved values become "hand table", others "counted"."""
    for k in sorted(set(_tbl(tables, "HOLD_EV_SCALES", default=())) & set(by_key)):
        chose = hold_chosen(proved.get(k, ()), old_proved.get(k, set()) & written.get(k, set()), start_only[k])
        for pair in by_key[k].get("values") or []:
            if not isinstance(pair[0], int):
                continue
            over[k][pair[0]] = "hand table" if pair[0] in chose else "counted"
            lab = ev_label(pair[0])
            if pair[1] != lab:
                changed.append((k, by_key[k]["name"], pair[0], pair[1], lab))
                pair[1] = lab


def reading(label) -> object:
    """A hold proof's label as a value to compare with the live setting's: a signed number for Exposure Comp. ("+4.7",
    "-0.3 EV", OCR's "‡0.0" or "I0.0" for ±0.0), else the words without case, spaces, "ISO" and a parenthesis."""
    t = str(label).strip().replace("−", "-")
    m = re.fullmatch(r"\D{0,2}?([+-]?)\s*(\d+(?:\.\d+)?)\s*(?:EV)?", t)
    if m:
        return round(float(m[2]) * (-1 if m[1] == "-" else 1), 1)
    return re.sub(r"\([^)]*\)|\biso\b|\s+", "", t.lower())


def hold_agrees(hold: dict, codes, src: dict, src_codes) -> bool:
    """Whether a Recall Custom hold's proofs fit another hold's table (`src`, value -> label, proved at `src_codes`)."""
    labs = dict((v, lab) for v, lab in hold.get("values") or [])
    code_of = {clean(str(src[v])).lower(): v for v in src_codes if v in src}
    for v in codes:
        if v not in labs:
            continue
        if v in src_codes and v in src and clean(str(labs[v])).lower() != clean(str(src[v])).lower():
            return False
        if code_of.get(clean(str(labs[v])).lower(), v) != v:
            return False
    return True


def renew_line(s: dict, line: str, ev_like: re.Pattern) -> bool:
    """`line` after the setting's note, once, keeping any evidence matching `ev_like` current."""
    plain, evidence = split_evidence(line)
    was = (s.get("note"), s.get("note_evidence"))
    note, ev = s.get("note") or "", s.get("note_evidence") or ""
    if not plain:
        parts = [evidence if ev_like.search(p) else p for p in ev.split("; ") if p]
        s["note_evidence"] = "; ".join(dict.fromkeys(parts + [evidence]))
        return (s.get("note"), s.get("note_evidence")) != was
    at = note.find(plain)
    head = (note[:at] if at >= 0 else note).rstrip()
    if head and not re.search(r"[.!?]$", head):
        s["note"] = head + "." + (" " + note[at:] if at >= 0 else "")
    if at < 0:
        add_line(s, line)
    elif ev and evidence and evidence not in ev.split("; "):
        parts = [evidence if ev_like.search(p) else p for p in ev.split("; ")]
        s["note_evidence"] = "; ".join(dict.fromkeys(parts + [evidence]))
    return (s.get("note"), s.get("note_evidence")) != was


def hold_tables(by_key: dict, proved: dict, report: list, over: dict, derived: dict, changed: list,
                rules: dict, run: Path, split_note: bool = True) -> None:
    """CUSTOM_SHOOT_COPIES: check a hold's proofs against its live setting (direct or mirrored) and derive its values once
    the live setting is proved in full."""
    if not rules:
        return
    ev_like = re.compile(r"proofs of this hold")
    for k, rule in rules.items():
        s, live = by_key.get(k), by_key.get(rule["live"])
        if s is None or live is None:
            continue
        live_labs = dict((v, lab) for v, lab in live.get("values") or [])
        code_of = {reading(lab): v for v, lab in live_labs.items()}
        seen = [(lab, v) for e in report for kk, r in e["records"].items() if kk == k and not mixed(r)
                for lab, v in r["proved"].items()]
        mirror = rule["mirror"]
        bad = [(lab, v) for lab, v in seen if code_of.get(reading(lab)) is None
               or (code_of[reading(lab)] if mirror is None else mirror - code_of[reading(lab)]) != v]
        if not seen or bad:
            if bad:
                print(f"  hold      {k}: {len(bad)} of {len(seen)} proofs do not fit {rule['live']}'s table "
                      f"({bad[:3]}), the rule not applied")
            continue
        full = {v for v in live_labs if isinstance(v, int)} <= set(proved.get(rule["live"], ()))
        live_id = rule["live"].split(":")[1]
        how = f"the code of the live setting, {live_id}, as it is" if mirror is None else \
            f"{mirror} minus the code of the live setting, {live_id}"
        ev_text = (f"every proof of this hold fits that table, {len(seen)} proofs of this hold"
                   f"{', the live table proved in full' if full else ', the live table not yet proved in full'}, "
                   f"runs/{run.name}")
        if split_note:
            plain = f"A hold stores {how}."
            note = s.get("note") or ""
            at = note.find(plain)
            head = (note[:at] if at >= 0 else note).rstrip()
            if head and not re.search(r"[.!?]$", head):
                s["note"] = head + "." + (" " + note[at:] if at >= 0 else "")
            if at < 0:
                s["note"] = f"{(s.get('note') or '').strip()} {plain}".strip()
            _replace_note_evidence(s, ev_text, ev_like)
        else:
            renew_line(s, f"A hold stores {how} ({ev_text}).", ev_like)
        if not full:
            continue
        labs = dict((v, lab) for v, lab in s.get("values") or [])
        for v in list(labs):
            src = v if mirror is None else mirror - v
            if src not in live_labs or v in proved.get(k, ()):
                continue
            if mirror is None and clean(str(labs[v])).lower() != clean(str(live_labs[src])).lower():
                over[k][v] = "hand table"
                continue
            derived[k][v] = "derived"
            if mirror is not None:
                over[k].pop(v, None)
                if labs[v] != live_labs[src]:
                    changed.append((k, s["name"], v, labs[v], live_labs[src]))
                    labs[v] = live_labs[src]
        s["values"] = [[v, lab] for v, lab in sorted(labs.items(), key=lambda kv: value_order(kv[0]))]


def hold_table_lines(by_key: dict, proved: dict, menus: dict, keep_labels, run: Path, changed: list,
                     split_note: bool = True) -> None:
    """A Reg. Custom Shoot Set item proved in full on one hold notes its agreement in sibling holds' note_evidence."""
    ev_like = re.compile(r"values proved on hold \d")
    for k in sorted(by_key):
        m = re.fullmatch(r"(global:0x[0-9a-f]+)\[([012])\]", k)
        s = by_key[k]
        codes = {v for v, _ in s.get("values") or [] if isinstance(v, int)}
        if not m or k in keep_labels or not codes or not codes <= set(proved.get(k, ())) \
                or not any(r.startswith("Reg. Custom Shoot Set") for r in menus.get(k, ())):
            continue
        src = dict((v, lab) for v, lab in s["values"])
        for i in range(3):
            o = f"{m.group(1)}[{i}]"
            if o == k or o not in by_key or by_key[o]["name"] != s["name"] \
                    or {v for v, _ in by_key[o].get("values") or []} <= set(proved.get(o, ())) \
                    or not hold_agrees(by_key[o], proved.get(o, ()), src, proved[k]):
                continue
            n = len(set(proved.get(o, ())))
            ev_text = (f"Its values are named by hold {int(m[2]) + 1}'s table, which hold {int(m[2]) + 1} proved in "
                       f"full, the proofs of this hold agreeing with it: all {len(codes)} values proved on hold "
                       f"{int(m[2]) + 1}, {n} on this one, runs/{run.name}.")
            did = _replace_note_evidence(by_key[o], ev_text, ev_like) if split_note \
                else renew_line(by_key[o], f"({ev_text})", ev_like)
            if did:
                changed.append((o, by_key[o]["name"], "note", None, f"({ev_text})"[:60]))


def iso_table(doc: dict, by_key: dict, tables, derived: dict, changed: list) -> None:
    """ISO_TABLE: copy v >= 2 of the live ISO table onto every 'ISO Range Limit*' setting as derived."""
    if not tables.ISO_TABLE:
        return
    src = by_key.get(tables.ISO_TABLE)
    if src is None:
        print(f"  iso table  {tables.ISO_TABLE}: the definition has no such setting yet, not applied")
        return
    iso = {v: lab for v, lab in src.get("values") or [] if isinstance(v, int) and v >= 2}
    want = sorted([v, lab] for v, lab in iso.items())
    for s in doc["settings"]:
        if s["name"].startswith("ISO Range Limit"):
            derived[s["key"]].update({v: "derived" for v in iso})
            if s.get("values") != want:
                changed.append((s["key"], s["name"], "table", len(s.get("values") or []), len(iso)))
                s["values"] = [list(p) for p in want]


def my_menu_meta(doc: dict) -> tuple:
    """(records, empty) from doc['camera']['my_menu'], falling back to data/<cam>/camera_<cam>.json before from_data."""
    mm = (doc.get("camera") or {}).get("my_menu")
    if not mm:
        cam = _safe_camera(doc)
        if cam:
            cam_file = definitions.camera_file(cam)
            if cam_file.exists():
                mm = (json.loads(cam_file.read_text(encoding="utf-8")).get("my_menu") or {})
    mm = mm or {}
    return list(mm.get("records") or ()), mm.get("empty")


def _norm_mm_label(text: str) -> str:
    return re.sub(r"\s+", " ", (text or "").strip().lower())


def _norm_mm_loose(text: str) -> str:
    return re.sub(r"[^a-z0-9]+", "", _norm_mm_label(text))


def _base_mm_name(text: str) -> str:
    return re.sub(r"\s*\([^)]*\)\s*$", "", text or "").strip()


def _with_menu_code(s: dict, code: int) -> None:
    """Set `menu_code` cleanly in *s*, placed right after `count` when present."""
    if "menu_code" in s or "count" not in s:
        s["menu_code"] = code
        return
    items = []
    for k, v in s.items():
        items.append((k, v))
        if k == "count":
            items.append(("menu_code", code))
    s.clear()
    s.update(items)


def my_menu_slot_names(doc: dict, records: list, changed: list | None = None) -> int:
    """Name generic `Add Item` My Menu slot settings as `<my_menu_name> <page>: item <slot>`."""
    mm_name = ((doc.get("camera") or {}).get("text") or {}).get("my_menu_name") or "My Menu"
    page_of = {rid: page for page, rid in enumerate(records, 1)}
    renamed = 0
    for s in doc.get("settings") or ():
        rid = s.get("id")
        idx = s.get("index")
        if s.get("area") != "global" or rid not in page_of or idx is None:
            continue
        old_name = (s.get("name") or "").strip()
        if old_name not in ("", "Add Item"):
            continue
        want = f"{mm_name} {page_of[rid]}: item {int(idx) + 1}"
        if changed is not None:
            changed.append((s["key"], want, "name", s.get("name"), want))
        s["name"] = want
        if s.get("tab") in ("", "My Menu Setting"):
            s["tab"] = "Setup"
        if s.get("group") in ("", "My Menu Setting"):
            s["group"] = mm_name
        renamed += 1
    return renamed


def my_menu_codes(doc: dict, records: list) -> int:
    """Link unambiguous My Menu item codes from slot value lists onto matching non-expert global settings."""
    cam = doc.get("camera") or {}
    rec_set = set(records or ())
    if not rec_set:
        return 0
    empty = (cam.get("my_menu") or {}).get("empty")
    txt = cam.get("text") or {}
    excluded = (txt.get("mymenu_excluded_tab") or "Playback").strip()
    mm_name = (txt.get("my_menu_name") or "My Menu").strip()
    fam_prefixes = tuple(f["prefix"] for f in (cam.get("families") or []) if f.get("prefix"))

    label_by_code: dict[int, str] = {}
    by_exact: dict[str, list[int]] = {}
    by_loose: dict[str, list[int]] = {}
    for s in doc.get("settings") or ():
        if s.get("area") != "global" or s.get("id") not in rec_set:
            continue
        for code, lab in s.get("values") or ():
            if code == empty or code in label_by_code or not lab:
                continue
            label_by_code[code] = lab
            by_exact.setdefault(_norm_mm_label(lab), []).append(code)
            by_loose.setdefault(_norm_mm_loose(lab), []).append(code)
    if not label_by_code:
        return 0

    skip_tabs = {excluded, mm_name, "My Menu", "My Menu Setting"}
    linked = 0
    for s in doc.get("settings") or ():
        if s.get("area") != "global" or s.get("id") in rec_set or s.get("expert") or s.get("menu_code") is not None:
            continue
        tab = (s.get("row_tab") or s.get("tab") or "").strip()
        if tab in skip_tabs:
            continue
        if fam_prefixes and (s.get("group") or "").startswith(fam_prefixes):
            continue
        name = s.get("name") or ""
        base = _base_mm_name(name)
        cands = [name] + ([base] if base and base != name else [])
        hit = None
        for cand in cands:
            codes = by_exact.get(_norm_mm_label(cand))
            if codes and len(codes) == 1:
                hit = codes[0]
                break
            codes = by_loose.get(_norm_mm_loose(cand))
            if codes and len(codes) == 1:
                hit = codes[0]
                break
        if hit is None:
            continue
        row = s.get("row") or []
        if len(row) > 1 and _norm_mm_loose(row[0]) != _norm_mm_loose(label_by_code[hit]):
            continue
        _with_menu_code(s, hit)
        linked += 1
    return linked


def my_menu_items(proofs: list, by_key: dict, records: list) -> list:
    """The items an Add Item proof wrote: [(slot key, code, name, source)]."""
    from proof_report import alike, strip_icon
    out = []
    for r in proofs:
        mm = r.get("my_menu") or {}
        if r.get("applied") is False or not mm or not r.get("label") or mm.get("code") is None:
            continue
        page, slot = int(mm.get("page") or 0), mm.get("slot")
        if not 1 <= page <= len(records) or slot is None:
            continue
        key = f"global:0x{records[page - 1]:04x}[{slot}]"
        if key not in by_key:
            continue
        name = clean(r["label"])
        lit = strip_icon(str(r.get("shown") or ""))
        out.append((key, mm["code"], name, "two readers" if lit and alike(lit, name) else "one reader"))
    return out


def my_menu_tables(doc: dict, items: list, records: list, changed: list, readers: dict, derived: dict,
                   proved: dict, my_menu_row: str, run_name: str, date: str) -> int:
    """MY_MENU_ROW: share every Add Item code name across all My Menu slots (derived on sibling slots)."""
    from proof_report import alike, glued_icon, judge
    slots = [x for x in doc["settings"] if x.get("area") == "global" and x.get("id") in records and x.get("index") is not None]
    table = dict((v, lab) for v, lab in (slots[0].get("values") if slots else []) or [])
    names = {}
    for _key, code, name, _src in items:
        old = table.get(code)
        verdict, _notes = judge({name: code}, {code: old} if old is not None else {})
        if old is not None and (verdict == "agrees" or alike(old, name)):
            names[code] = name if glued_icon(old, name) or len(name) > len(old) else old
        else:
            names[code] = name
    for x in slots:
        labs = dict((v, lab) for v, lab in x.get("values") or [])
        for code, name in names.items():
            if labs.get(code) != name:
                changed.append((x["key"], x["name"], code, labs.get(code), name))
                labs[code] = name
            derived[x["key"]][code] = "derived"
        x["values"] = [[v, lab] for v, lab in sorted(labs.items(), key=lambda kv: value_order(kv[0]))]
    by_key = {x["key"]: x for x in slots}
    for key, code, _name, src in items:
        x = by_key[key]
        readers[key][code] = src
        p = x.get("proved") or {"run": run_name, "date": date, "menu": [], "values": []}
        p["values"] = sorted(set(p.get("values") or []) | {code})
        p["menu"] = sorted(set(p.get("menu") or []) | {my_menu_row})
        x["proved"] = p
        proved.setdefault(key, set()).add(code)
    return len(names)


def my_menu_empty(doc: dict, records: list, empty, tables, ev: dict, over: dict, changed: list) -> int:
    """MY_MENU_EMPTY: name My Menu's empty place across every slot, keeping public line in note and line+ in
    note_evidence alone."""
    if not tables.MY_MENU_EMPTY or not records or empty is None:
        return 0
    line = tables.MY_MENU_EMPTY["line"].replace("{code}", str(empty))
    raw_ev = str((ev.get("MY_MENU_EMPTY") or {}).get("line+") or "").strip()
    if raw_ev.startswith("(") and raw_ev.endswith(")"):
        raw_ev = raw_ev[1:-1].strip()
    ev_parts = [p.strip() for p in raw_ev.replace("{code}", str(empty)).split("; ") if p.strip()]
    slots = [x for x in doc["settings"] if x.get("area") == "global" and x.get("id") in records and x.get("index") is not None]
    for x in slots:
        labs = dict((v, lab) for v, lab in x.get("values") or [])
        if labs.get(empty) != tables.MY_MENU_EMPTY["label"]:
            changed.append((x["key"], x["name"], empty, labs.get(empty), tables.MY_MENU_EMPTY["label"]))
            labs[empty] = tables.MY_MENU_EMPTY["label"]
            x["values"] = [[v, lab] for v, lab in sorted(labs.items(), key=lambda kv: value_order(kv[0]))]
        over[x["key"]][empty] = "hand table"
        did = False
        note = (x.get("note") or "").strip()
        if line and line not in note:
            x["note"] = f"{note} {line}".strip()
            did = True
        if _insert_note_evidence(x, ev_parts):
            did = True
        if did:
            changed.append((x["key"], x["name"], "note", None, line[:60]))
    return len(slots)


def group_names(doc: dict, group_map: dict, data_dir: Path = None) -> int:
    """GROUP_NAMES: rename cut menu groups and breadcrumb prefixes using doc['menu'] and the Help Guide list."""
    if not group_map:
        return 0
    for m in doc.get("menu") or []:
        m["group"] = group_map.get(m["group"], m["group"])
    groups, rows = collections.defaultdict(list), collections.defaultdict(dict)
    for m in sorted(doc.get("menu") or [], key=lambda m: m["order"]):
        if m["group"] not in groups[m["tab"]]:
            groups[m["tab"]].append(m["group"])
        rows[m["tab"]].setdefault(m["label"].lower(), m["group"])
    cam = _safe_camera(doc)
    if cam:
        base = (data_dir / cam) if data_dir is not None else definitions.data_dir(cam)
        guide = base / f"help_guide_menu_{cam}.jsonl"
        for r in jsonl.read(guide):
            rows[r["tab"]].setdefault(r["item"].lower(), group_map.get(r["group"], r["group"]))
    n = 0
    for st in doc["settings"]:
        tab, g = st.get("tab"), st.get("group") or ""
        head, sep, rest = g.partition(" › ")
        head = group_map.get(head, head)
        if head not in groups[tab] and head.endswith("..."):
            hits = [x for x in groups[tab] if x.startswith(head[:-3])]
            menus = (st.get("proved") or {}).get("menu") or []
            for path in [menus] if isinstance(menus, str) else menus:
                seen = [rows[tab].get(x.strip().lower()) for x in re.sub(r"\s*\[[^\]]*\]", "", path).split(" > ")]
                hits = [x for x in hits if x in seen] or hits
            head = hits[0] if len(hits) == 1 else head
        full = head + sep + rest
        if full != g:
            st["group"] = full
            n += 1
    return n


def oriented_notes(by_key: dict, report: list, tables, date: str, changed: list) -> None:
    """ORIENTED: note grip orientations on rows matching the ORIENTED pattern, with evidence in note_evidence alone."""
    if not tables.ORIENTED:
        return
    held = collections.defaultdict(set)
    for e in report:
        m = tables.ORIENTED.search(e["row"])
        if m:
            for k in e["records"]:
                held[k].add(m.group(1))
    ev_part = f"proved holding the camera each way, {date}"
    for k, ways in sorted(held.items()):
        if k not in by_key:
            continue
        plain = f"With Switch V/H AF Area on, Focus Area writes it only with the camera {' or '.join(sorted(ways))}."
        note = (by_key[k].get("note") or "").strip()
        did = False
        if plain not in note:
            by_key[k]["note"] = f"{note} {plain}".strip()
            did = True
        if _insert_note_evidence(by_key[k], [ev_part]):
            did = True
        if did:
            changed.append((k, by_key[k]["name"], "note", None, plain[:60]))
