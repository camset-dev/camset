"""Help-text attachment and stale-evidence reporting shared by definition_update.py and writer/generic.py."""
import collections
import re
from pathlib import Path

from camkit import definitions, jsonl, paths, placement, row_names
from camkit.match import LOOKALIKES
from proof_report import has_proofs, report_proofs, row_name

from .labels import MODE_LETTERS

DISABLED_RE = re.compile(r"\s*This function is currently disabled\.?\s*$", re.I)


def menu_place(m: str) -> tuple:
    """A proof's menu row ("ISO > ISO AUTO Maximum [Movie mode]") as (mode, path keys)."""
    from page_model import key_text
    ctx = "Movie mode" if placement.mode_of(m, ["Movie", "S&Q"]) else "Stills mode"
    path = re.sub(r" \[[^\]]*\]", "", m).split(" / ")[0].split(" @")[0]
    return ctx, tuple(key_text(x).lower() for x in path.split(" > "))


def proved_rows(proofs) -> dict:
    """{record key: the rows (proof_report.row_name) its proofs went through}, of the proofs given: the report's
    counted ones (attach_help, and kit/tools/proof_viewer.py by counted_proofs)."""
    went = collections.defaultdict(set)
    for r in proofs:
        if r.get("applied") is False and r.get("kind") != "fields":
            continue
        for c in r.get("changes") or []:
            went[c["key"]].add(row_name(r))
    return went


def counted_proofs(run: Path) -> list:
    """The proofs the report counts (proof_report.report_proofs over the camera's proof runs, the unfinished left out)."""
    if not (has_proofs(Path(run)) and (Path(run) / "report.json").exists()):
        return []
    proofs, cut_short = report_proofs(Path(run))[:2]
    return [r for i, r in enumerate(proofs) if i not in cut_short]


def help_rows(s: dict, went: dict) -> list:
    """The menu rows (menu_place: mode, path keys) a setting's help may be the guide of."""
    menus = [m for m in (s.get("proved") or {}).get("menu") or [] if isinstance(m, str)]
    return [menu_place(m) for m in [*menus, *sorted(went.get(s.get("key"), ()))]]


def attach_help(doc, report, proofs=(), frame_proofs=None, help_dir=None, shoot_mode_records=None,
                hand_facts_mod=None) -> tuple:
    """Attach In-Camera Guide help text read in `help_dir` to matching settings and option values in `doc`."""
    from . import hand_facts
    hf = hand_facts if hand_facts_mod is None else hand_facts_mod
    hdir = Path(help_dir)
    smr = {} if shoot_mode_records is None else shoot_mode_records
    fp_table = {} if frame_proofs is None else frame_proofs
    cam = hf._safe_camera(doc)
    from page_model import key_text
    rows, opts = {}, {}
    reads = {}
    for x in jsonl.read(hdir / "help_reads.jsonl"):
        reads[x["frame"]] = x["text"]
    for name in ("help.jsonl", "option_help.jsonl", "drive_help.jsonl"):
        for r in jsonl.read(hdir / name):
            if not r.get("text"):
                continue
            r["text"] = reads.get((r.get("frames") or [None])[0], r["text"])
            r["text"] = DISABLED_RE.sub("", r["text"])
            ctx = r.get("context") or "Stills mode"
            path = tuple(key_text(x).lower() for x in row_names.renamed(r.get("path") or [r["label"]], cam))
            if r.get("index", -1) >= 0:
                opts[(ctx, path, key_text(r["label"].translate(LOOKALIKES)).lower())] = r["text"]
            else:
                rows[(ctx, path)] = r["text"]

    def find(table, ctx, *key):
        return table.get((ctx, *key)) or next((t for k, t in table.items() if k[1:] == key), None)

    by_key = {s["key"]: s for s in doc["settings"]}
    went = proved_rows(proofs)
    for s in doc["settings"]:
        menus = (s.get("proved") or {}).get("menu") or []
        had = s.get("help")
        if had and any(find(rows, *place) == had for place in help_rows(s, went)):
            continue
        for m in menus:
            text = find(rows, *menu_place(m))
            if text:
                s["help"] = text
                break
    fields = {}
    if (hdir / "field_help.jsonl").exists():
        for r in jsonl.read(hdir / "field_help.jsonl"):
            text = reads.get(r["frames"][0], r["text"])
            fields[(r["context"], tuple(key_text(x).lower() for x in row_names.renamed(r["path"], cam)), r["field"])] = \
                f"{r['label']}: {text}"
    for e in report:
        m = re.search(r" \[field (\d+)\]", e["row"])
        text = m and find(fields, *menu_place(e["row"]), int(m.group(1)))
        for k, r in e["records"].items() if text else ():
            s = by_key.get(k)
            if s and s.get("help") and r["verdict"] not in ("new", "readout") and text not in s["help"]:
                s["help"] += " " + text
    fresh = collections.defaultdict(dict)

    def option_text(ctx, path, lab):
        key = key_text(lab.translate(LOOKALIKES)).lower()
        text = find(opts, ctx, path, key)
        if text:
            return text
        alnum = lambda t: re.sub(r"[^a-z0-9]", "", t)  # noqa: E731
        inside = {k[2] for k in opts if k[1] == path and len(alnum(k[2])) >= 4 and alnum(k[2]) in alnum(key)
                  and set(alnum(key).replace(alnum(k[2]), "", 1)) <= set(alnum(k[2]))}
        best = [k for k in inside if len(k) == max(map(len, inside))] if inside else []
        return find(opts, ctx, path, best[0]) if len(best) == 1 else None

    texts = collections.defaultdict(set)
    for e in report:
        ctx, path = menu_place(e["row"])
        for k, r in e["records"].items():
            if k not in by_key or r["verdict"] in ("new", "readout"):
                continue
            for lab, v in r["proved"].items():
                text = option_text(ctx, path, lab)
                if text and isinstance(v, int):
                    texts[(k, v)].add(text)
    for k, fp in fp_table.items():
        if k not in by_key or not fp.get("menu") or not fp.get("values"):
            continue
        for menu in fp["menu"] if isinstance(fp["menu"], list) else [fp["menu"]]:
            ctx, path = menu_place(menu)
            for v, lab in fp["values"]:
                text = v in fp.get("proved", []) and option_text(ctx, path, lab)
                if text:
                    texts[(k, v)].add(text)
    for (k, v), have in texts.items():
        if len(have) == 1:
            fresh[k][v] = next(iter(have))
    if (hdir / "carousel_help.jsonl").exists():
        for r in jsonl.read(hdir / "carousel_help.jsonl"):
            text = reads.get(r["frames"][0], r["text"])
            for k in smr.get(r["family"], ()):
                for v, lab in (by_key.get(k) or {}).get("values") or []:
                    if lab in (r["label"], MODE_LETTERS.get(r["label"])):
                        fresh[k].setdefault(v, text)
    for k, have in fresh.items():
        by_key[k]["option_help"] = sorted([v, t] for v, t in have.items())
    return sum(1 for s in doc["settings"] if s.get("help")), sum(1 for s in doc["settings"] if s.get("option_help"))


def proof_shapes(proofs: list) -> tuple:
    """(kinds, pickers, axes) of the proof lines the report read, each by its row as the report names it."""
    kinds, pickers, axes = {}, set(), set()
    for r in proofs:
        row = " > ".join(row_names.renamed(r["path"]))
        kinds[row] = r["kind"]
        if r["kind"] == "axis" and r.get("option"):
            axes.add((row, r["option"]))
        if r.get("opens") == "picker":
            pickers.add(row + f" / {r['option']}")
    return kinds, pickers, axes


def drop_stale(target: Path, write: bool) -> None:
    """List (and with `write`, remove) the evidence file's stale section for `target`."""
    ev = definitions.evidence_path(target)
    got = definitions.drop_stale(target, write)
    if not got:
        print(f"{paths.shown(ev)}: no \"stale\" section, nothing to drop")
        return
    print(f"{paths.shown(ev)}: the \"stale\" section holds {len(got)} pieces of evidence that no longer fit the "
          "definition:")
    for part, what, f in got:
        print(f"  {'layout ' if part == 'layouts' else ''}{what}: {f}")
    print("removed from the evidence file" if write else
          "nothing removed: kit/definition_update.py --drop-stale --write removes it")
