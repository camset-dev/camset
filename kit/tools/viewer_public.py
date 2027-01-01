"""Public definition viewer (--public) exporters for kit/tools/proof_viewer.py."""
import base64
import collections
import gzip
import json
import os
import re
import sys
import tempfile
from pathlib import Path

from camkit import ROOT, definitions, menu_rows, paths
from viewer_pack import page_json, size_text

VIEWER_GLOBAL = "CAMSET_VIEWER_DATA"          # what each camera's data script fills: window[VIEWER_GLOBAL][<model>_fw<fw>]
VIEWER_STRINGS_GLOBAL = "CAMSET_VIEWER_STRINGS"  # shared string pool for --single builds
VIEWER_DATA = "data/"                         # the cameras' data scripts, beside the page (data/<model>_fw<fw>.js)
SINGLE_NAME = "camset-viewer.html"            # what --single is called in the help and the docs


def _read_umask() -> int:
    if os.name == "nt":
        return 0
    mask = os.umask(0)
    os.umask(mask)
    return mask


_UMASK = _read_umask()


def _pv():
    pv = sys.modules.get("proof_viewer") or sys.modules.get("tools.proof_viewer")
    if pv is None:
        import importlib.util
        pv_path = Path(__file__).resolve().with_name("proof_viewer.py")
        spec = importlib.util.spec_from_file_location("proof_viewer", pv_path)
        if spec and spec.loader:
            pv = importlib.util.module_from_spec(spec)
            sys.modules[spec.name] = pv
            spec.loader.exec_module(pv)
    return pv


def _attr(name: str, default=None):
    pv = _pv()
    return getattr(pv, name, default) if pv is not None else default


def only(d, keys) -> dict | None:
    """The fields `keys` of a definition's part, None when it is not one."""
    return {k: d[k] for k in keys if k in d} if isinstance(d, dict) else None


VIEWER_UI_KEYS = (
    "tab_icons",
    "movie_menus",
    "also_kept_label",
    "memory_menu_rows",
    "memories_hud",
    "drive_mode",
    "image_quality",
    "codec_groups",
)
VIEWER_TEXT_KEYS = ("main_title", "my_menu_name", "off_menu_name")


def viewer_ui(cam: dict | None) -> dict:
    """Lean subset of `camera.ui` consumed by proof_viewer.html (public and local builds)."""
    ui = (cam or {}).get("ui") or {}
    out = {}
    for k in VIEWER_UI_KEYS:
        val = ui.get(k)
        if not val:
            continue
        if k == "codec_groups":
            out[k] = [
                {
                    **{ck: cv for ck, cv in cg.items() if ck not in ("formats", "capture_fps_by_value", "interval_sec_by_value")},
                    "formats": [
                        {fk: fv for fk, fv in fmt.items() if fk not in ("rate_buckets_by_value", "fps_by_value")}
                        for fmt in cg.get("formats") or []
                    ],
                }
                for cg in val
            ]
        elif k == "memories_hud":
            out[k] = {
                hk: (
                    [
                        {ik: iv for ik, iv in item.items() if ik != "tile_captions"}
                        for item in hv
                    ]
                    if hk in ("stills_items", "video_items")
                    else {
                        mk: [
                            {ik: iv for ik, iv in item.items() if ik != "tile_captions"}
                            for item in mv
                        ]
                        for mk, mv in hv.items()
                    }
                    if hk == "by_mode" and isinstance(hv, dict)
                    else hv
                )
                for hk, hv in val.items()
            }
        else:
            out[k] = val
    return out


def viewer_text(cam: dict | None) -> dict:
    """Lean subset of `camera.text` consumed by proof_viewer.html."""
    txt = (cam or {}).get("text") or {}
    return {k: txt[k] for k in VIEWER_TEXT_KEYS if txt.get(k)}


def _is_unverified(doc: dict, s: dict | None = None) -> bool:
    """Whether `doc` (or setting `s`'s proof within `doc`) is firmware-extracted unverified (`Draft`)."""
    doc_tier = (doc.get("provenance") or {}).get("evidence_tier")
    if s is None:
        return doc_tier == "unverified"
    p = s.get("proved")
    tier = (p.get("evidence_tier") if isinstance(p, dict) else None) or doc_tier
    return bool(p) and tier == "unverified"


def public_records(doc) -> list:
    """Each setting of the public definition as the page's records: its name, group and values; its proof as the lean
    definition says it (which values a proof checked, or that a sampled scale lies on one line: never a run, a day or a
    menu path, docs/decisions/0016); why no proof can reach it (kind and words, no date); its note; the project's own
    help words, the definition's help fields (never the camera's In-Camera Guide, decision 13). No value of anyone's
    camera (no "cur"), no evidence ("ev" empty/omitted), and only non-empty fields the page reads."""
    doc_unverified = _is_unverified(doc)
    out = []
    for s in doc["settings"]:
        p = s.get("proved") or {}
        unverified = _is_unverified(doc, s)
        is_proved = bool(p) and not unverified
        r = {"k": s["key"]}
        if name := s.get("name"):
            r["n"] = name
        if group := s.get("group"):
            r["g"] = group
        vals = s.get("values") or []
        if vals:
            r["vals"] = vals
        if is_proved:
            r["proved"] = True
            pv = p.get("values")
            if pv is not None:
                r["pv"] = True if vals and pv == [v for v, _ in vals] else pv
            if p.get("sampled"):
                r["sampled"] = True
        elif unverified and not doc_unverified:
            r["draft"] = True
        if why := only(s.get("unproved_reason"), ("kind", "why")):
            r["why"] = why
        if us := only(s.get("unproved_sets"), ("kind", "why", "sets")):
            r["us"] = us
        if s.get("in_sets"):
            r["is"] = True
        if note := s.get("note"):
            r["note"] = note
        if help_text := s.get("help"):
            r["help"] = help_text
            r["hs"] = "own"
        if guide_text := s.get("guide"):
            r["guide"] = guide_text
        if affects_text := s.get("affects"):
            r["affects"] = affects_text
        opts = {v: t for v, t in s.get("option_help") or [] if t}
        if opts:
            r["oh"] = [[v, opts[v], [], "own"] for v in sorted(opts)]
        if s.get("shown_as"):
            r["sa"] = s["shown_as"]
        if nf := s.get("number_format"):
            r["nf"] = nf
        if sl := s.get("short_labels"):
            r["sl"] = sl
        if dl := s.get("display_labels"):
            r["dl"] = dl
        if s.get("range"):
            r["rg"], r["u"] = True, s.get("unit") or ""          # a number's unit, as the editor writes one (the Main tiles)
        elif s.get("unit"):
            r["u"] = s["unit"]
        if s.get("video_system_values"):
            r["vsv"] = s["video_system_values"]
        if s.get("text"):
            r["txt"] = True
        if s.get("expert"):
            r["x"] = True          # internal/hidden by default (a working copy, a flag, an alternate numbering)
        out.append(r)
    return out


def _collect_menu_nodes(tabs: list):
    """Fallback traversal matching proof_viewer.menu_nodes when imported standalone."""
    def walk(nodes, depth):
        for x in nodes:
            yield x, depth
            if x.get("kids"):
                yield from walk(x["kids"], depth + 1)
    for t in tabs:
        for g in t.get("groups") or []:
            yield from walk(g.get("rows") or [], 0)


def public_menu(doc, expert: bool = False, cam_menu: dict = None) -> list:
    """The page's menu from the definition alone, as the editor lays it out "As on the camera" (camkit.menu_rows: its
    entries, a tab's groups in the camera's order, a group's rows from each setting's place, the same entries, groups
    and rows, which kit/tests/test_menu_rows.py checks against the editor's own), for the settings its Menu lists by
    default (the live settings without the Expert ones), or with `expert` for every setting (the page's Expert switch).
    In the page's shape: each camera row a node with the records on it, a submenu's rows its kids, a setting alone on
    its row that row under its own name, a row of the camera's that is a two-pane screen (Focus Area) marked with the
    index menu_rows.lay_out laid it out at ("screen", index, depth) and holding its rail's panes and its also-kept
    records under it, a row only another shooting mode's menu has marked with that mode (the Expert
    set alone holds every menu's rows at once: decision 28 gives each menu a set of its own, which carries no such
    mark), and the settings the definition does not place in the group's
    "extra" (the page's "More settings in this group"). Where the editor shows a setting's sub-choices beside its
    options in its detail panel (Drive Mode's continuous speed, a Creative Look's parameters: menu_rows.Menu.beside),
    the page has them under that setting's own row, a heading per option over its choices. A family's settings (Picture Profiles, Creative Looks) are one
    group first in their tab, as the editor's table, each profile or look a subsection; a profile's page an option
    opens is its own group too, as in the editor. No numbers (the editor shows none), no walk frames and no row states
    (the camera's runs have them, not the definition); a node carries only what it has (the page gives the rest its
    empty value). Every setting listed is on at least one row. Where the definition lists the camera's menus
    (camera.menus, menu_rows.menu_list), `cam_menu` names the one to lay out and the default is the first of them (the
    a1 II's Still menu, first_menu), as the editor lays it out for the live settings saved in its first mode
    (menu_rows.Menu.listed, a row titled as the camera draws it); the Expert one stays every menu's rows at once.
    Both trees hold the camera's menu rows a settings file does not hold (menu_rows.lay_out's ("no_record", ...)
    lines, each a record-less node badged "Camera only"), as the editor's golden Menu, the parity tests'
    reference, lays them out (decision 28)."""
    menu, n = menu_rows.Menu(doc), [0]
    if cam_menu is not None:
        raw = menu.listed(cam_menu["name"], live_mode(doc))
        listed = raw if expert else [s for s in raw if s.get("area") == "global" and not s.get("expert")]
        in_menu = True
    elif expert:
        listed, in_menu = menu_rows.shown(doc, True), False
    else:
        first = first_menu(doc)
        if first is None:
            listed, in_menu = menu_rows.shown(doc, False), False
        else:
            listed = [s for s in menu.listed(first["name"], live_mode(doc)) if s.get("area") == "global"
                      and not s.get("expert")]
            in_menu = True
    near = collections.defaultdict(list)          # (tab as shown, camera group) -> the settings listed there: beside()'s
    near_row = collections.defaultdict(list)
    near_key = collections.defaultdict(list)
    for o in listed:
        tg = (menu.layout_tab(o), menu_rows.camera_group(o))
        near[tg].append(o)
        near_row[(tg, menu_rows._row_bucket(o))].append(o)
        near_key[(tg, o["key"])].append(o)

    def node(label, keys=(), mode=None) -> dict:
        n[0] += 1
        x = {"id": f"p{n[0]}", "l": label}
        if keys:
            x["recs"] = list(keys)
        if mode:
            x["mode"] = mode
        return x
    nodes_fn = _attr("menu_nodes", _collect_menu_nodes)
    tabs = []
    active_menu = cam_menu["name"] if cam_menu is not None else (first_menu(doc)["name"] if in_menu and first_menu(doc) is not None else None)
    by_key_pub = {s["key"]: s for s in doc.get("settings") or []}

    def _is_hidden_rec(k: str) -> bool:
        s = by_key_pub.get(k)
        return bool(s and (s.get("expert") or s.get("area") != "global"))

    def _all_hidden(x: dict) -> bool:
        own = list(x.get("recs") or ()) + [k for sub in x.get("subs") or () for k in sub.get("keys") or ()]
        kids = x.get("kids") or ()
        if not own and not kids:
            return False
        return all(_is_hidden_rec(k) for k in own) and all(_all_hidden(c) for c in kids)

    def _mark_cam_only(nodes: list, gm_paths: set, prefix: tuple = ()) -> None:
        for x in nodes:
            p = prefix + (menu_rows.norm(menu_rows.drawn(x["l"])),)
            if p in gm_paths and _all_hidden(x):
                x["cam"] = 1
            if x.get("kids"):
                _mark_cam_only(x["kids"], gm_paths, p)

    for entry, settings in menu.entries(listed, in_menu=in_menu):
        t = {"tab": entry, "groups": [], "others": []}
        for name, fam, rows in menu.groups(entry, settings, menu=active_menu):
            g = {"name": name, "num": "", "rows": [], "extra": []}
            t["groups"].append(g)
            if fam:          # its profiles or looks as subsections, in the definition's order of them
                cut = fam["prefix"].rfind(" ") + 1
                subs = collections.defaultdict(list)
                for s in sorted(rows[0], key=lambda s: s.get("order", 0)):
                    subs[s.get("group", "")[cut:] or s.get("group", "")].append(s["key"])
                head = node(fam["prefix"][:cut].strip() or name)
                head["subs"] = [{"name": k, "keys": v} for k, v in subs.items()]
                g["rows"].append(head)
                continue
            stack, mode, more = [], None, False
            # the group's camera menu rows (the definition's "menu" array, Schema::menu): its rows no placed
            # setting claims come out as ("no_record", ...) lines, in the default tree as in the Expert one, as
            # the editor's golden Menu the parity tests hold this page to lays them out (its golden_entries pass
            # the same rows, and kit/tests/test_menu_rows.py's golden_shape regenerates them; decision 28).
            lead = next((r[0] for r in rows if menu_rows.placed(r[0])), None)
            gm = [m for m in doc.get("menu") or []
                  if m.get("tab") == (menu_rows.camera_tab(lead) if lead is not None else entry)
                  and m.get("group") == (menu_rows.camera_group(lead) if lead is not None else name)
                  and (active_menu is None or not m.get("menus") or active_menu in m["menus"])]
            for line in menu_rows.lay_out(rows, menu=gm):
                if line[0] == "no_record":
                    # a row of the camera's menu a settings file does not hold: a node with no records, so the page
                    # opens nothing on it and edits nothing (its label badged with the words the page already draws
                    # beside a node's, "Camera only"; menu_rows.CAMERA_ONLY, the editor's chip)
                    x, depth = node(line[1]), line[2]
                    x["icon"] = menu_rows.CAMERA_ONLY
                    target_list = stack[depth - 1].setdefault("kids", []) if 0 < depth <= len(stack) else g["rows"]
                    target_list.append(x)
                    del stack[depth:]
                    continue
                if line[0] == "mode":
                    mode = line[1]
                    continue
                if line[0] == "more" or more:
                    more = True
                    g["extra"] += [s["key"] for s in rows[line[1]]] if line[0] == "row" else []
                    continue
                if line[0] == "heading":
                    x, depth = node(line[1], (), mode), line[2]
                elif line[0] == "screen":
                    # a two-pane screen of the camera (menu_rows.lay_out): the master record's row, its rail's panes
                    # and its also-kept section under it as kids, so every record of the row stays reachable. The row
                    # keeps the index lay_out gave it (its ("screen", index, depth) line: the editor is the reference,
                    # decision 28), so the page tells a screen's row from an ordinary one and draws it master-detail,
                    # and the row set reads as the editor's own layout of the same rows does
                    (s, *_), depth = rows[line[1]], line[2]
                    row_path = s.get("row") or []
                    icons = s.get("row_icons") or []
                    icon_word = icons[depth] if depth < len(icons) else None
                    label = (
                        menu_rows.with_words(row_path[depth], icon_word)
                        if len(row_path) > depth and row_path[depth]
                        else (s.get("name") or "")
                    )
                    x = node(label, [y["key"] for y in rows[line[1]]], mode)
                    x["screen"] = line[1]
                    for label, idxs in menu_rows.screen_panes(s, rows):
                        if not idxs:
                            continue
                        pane = node(label, (), mode)
                        pane["kids"] = [node(rows[i][0].get("name") or "", [y["key"] for y in rows[i]], mode)
                                        for i in idxs]
                        x.setdefault("kids", []).append(pane)
                    kept = menu_rows.also_kept(s, rows)
                    if kept:
                        head = node(f"{menu_rows.also_kept_label(doc)} ({len(kept)})", (), mode)
                        head["kids"] = [node(rows[i][0].get("name") or "", [y["key"] for y in rows[i]], mode)
                                        for i in kept]
                        x.setdefault("kids", []).append(head)
                    if x.get("kids"):
                        x["single"] = True
                else:
                    (s, *_), depth = rows[line[1]], line[2]
                    x = node(s.get("name") or "", [y["key"] for y in rows[line[1]]], mode)
                    # beside its options in the editor's detail panel (menu_rows.Menu.beside, its candidates found once
                    # above): here a heading per option, its choices under it
                    tg = (menu.layout_tab(s), menu_rows.camera_group(s))
                    peers = near_row[(tg, menu_rows._row_bucket(s))]
                    subs = menu_rows.sub_choices(s, peers) if menu_rows.is_own(s) else []
                    for opt in dict.fromkeys(o for _, o in subs):
                        head = node(opt, (), mode)
                        head["kids"] = [
                            node(
                                sub.get("name") or "",
                                [y["key"] for y in (peers if len(near_key[(tg, sub["key"])]) <= 1 else near[tg])
                                 if menu_rows.links_with(y, sub)],
                                mode,
                            )
                            for sub, o in subs if o == opt
                        ]
                        x.setdefault("kids", []).append(head)
                    if x.get("kids"):
                        x["single"] = True
                (stack[depth - 1].setdefault("kids", []) if depth else g["rows"]).append(x)
                del stack[depth:]
                stack.append(x)
            for x, _ in nodes_fn([{"groups": [g]}]):
                if x.get("recs") and x.get("kids"):
                    x["single"] = True
            shown = {k for x, _ in nodes_fn([{"groups": [g]}]) for k in x.get("recs", ())} | set(g["extra"])
            g["extra"] += [s["key"] for r in rows for s in r if s["key"] not in shown]          # none, as the editor lays it out
            if expert and gm:
                gm_paths = {
                    tuple(menu_rows.norm(menu_rows.drawn(seg)) for seg in (m["path"] if m.get("path") else [m["label"]]))
                    for m in gm if m.get("path") or m.get("label")
                }
                _mark_cam_only(g["rows"], gm_paths)
        tabs.append(t)
    return tabs


def first_menu(doc) -> dict | None:
    """The camera's menu the definition viewer shows by default: the first the definition lists (camera.menus, where it
    lists two or more: menu_rows.menu_list), None where it lists none. The page names it over its Menu column."""
    menus = menu_rows.menu_list(doc)
    return menus[0] if menus else None


def live_mode(doc) -> str | None:
    """The shooting mode the live settings the page shows were saved in, as the editor's bind_for takes it from the
    file it holds (pages/menu.rs): a menu whose modes do not hold it shows each setting's copy for that menu
    (menu_rows.Menu.row_record), as the editor does. The page's row sets are built once, from the definition alone, so
    it takes the first mode the camera's first menu serves ("Stills" on the a1 II), the mode a sample is saved in
    (make_sample.py) and the mode the editor's own menu was written for."""
    first = first_menu(doc)
    return (first.get("modes") or [None])[0] if first else None


def public_data(doc, where: Path) -> dict:
    """One camera's data for the definition viewer, from its public definition (`doc`, read from `where` with
    definitions.load_public) and its sample, when the definition names one beside it (a file the camera wrote after
    Initialize, its personal text removed: make_sample.py; the only settings file check_public.py lets be published):
    the page shows the sample's values until a file is opened, one row set per camera menu where the definition lists
    them ("menus", the page's switcher, decision 28) plus "menu_expert" for the All view, or "menu" when the body
    lists fewer than two menus. Shared option lists are pooled into "val_pool". Nothing of a camera's runs, the
    mapper's evidence, the help read off the camera or private/ (docs/decisions/0013, 0016, 0018)."""
    pv = _pv()
    if pv is not None:
        pv.RUN_ROOT = None          # no camera's runs: My Menu and the Main page from the definition alone
    recs = public_records(doc)
    # Pool identical value / short_label / display_label lists shared by >= 2 settings to shrink the public JSON bundle.
    pool_fields = ("vals", "sl", "dl")
    val_sigs = [
        (r, fld, json.dumps(r[fld], ensure_ascii=False, separators=(",", ":")))
        for r in recs
        for fld in pool_fields
        if r.get(fld) and isinstance(r.get(fld), list)
    ]
    pool_counts = collections.Counter(sig for _, _, sig in val_sigs)
    val_pool, pool_idx = [], {}
    for r, fld, sig in val_sigs:
        if pool_counts[sig] >= 2:
            if sig not in pool_idx:
                pool_idx[sig] = len(val_pool)
                val_pool.append(r[fld])
            r[fld] = pool_idx[sig]
    cam = doc.get("camera") or {}
    sample = public_sample(doc, where)
    main = pv.main_page(doc, where.parent) if pv is not None else None
    for m in (main or {}).get("modes") or []:
        m.pop("run", None)          # no page scan's run: a mode's frames stay empty
    helps = sum(1 for r in recs if r.get("help"))
    menu_block = pv.menu_block if pv is not None else (lambda m, t: {"name": m["name"], "tabs": t})
    # One row set per camera menu (including hidden/internal items so "Show hidden (+N)" reveals them in place),
    # plus "menu_expert" for All; omit duplicate "menu" when "menus" is present.
    menus = [menu_block(m, public_menu(doc, expert=True, cam_menu=m)) for m in menu_rows.menu_list(doc)]
    mem_sets = cam.get("memory_sets") or {}
    data = {"public": True, "model": doc.get("model"), "camera": public_key(doc, where), "pictures": 0,
            "file": {"name": sample.name, "b64": base64.b64encode(sample.read_bytes()).decode()} if sample else None,
            "values": sample.name if sample else "",
            "colors": cam.get("tab_colors") or {}, "format": cam.get("file"),
            "memory_names": mem_sets.get("names") or {},
            "memory_modes": mem_sets.get("modes") or {},
            "records": {r["k"]: r for r in recs},
            "menu_name": (first_menu(doc) or {}).get("name"), "menu_names": [m["name"] for m in menu_rows.menu_list(doc)],
            "my_menu": pv.my_menu(doc, where.parent) if pv is not None else None,
            "main": main, "guides": [], "help_source": {"own": helps} if helps else {}}
    if ui := viewer_ui(cam):
        data["ui"] = ui
    if text := viewer_text(cam):
        data["text"] = text
    if section_counts := cam.get("section_counts"):
        data["section_counts"] = section_counts
    if short_names := mem_sets.get("short_names"):
        data["memory_short"] = short_names
    if "dial" in mem_sets:
        data["memory_dial"] = mem_sets["dial"]
    if val_pool:
        data["val_pool"] = val_pool
    if _is_unverified(doc):
        data["draft"] = True
    if menus:
        data["menus"] = menus          # the page's switcher over the camera's menus (decision 28)
        data["menu_expert"] = public_menu(doc, expert=True)
    else:
        data["menu"] = public_menu(doc, expert=True)
    if cam.get("live_mode"):
        lm = dict(cam["live_mode"])
        default = live_mode(doc)
        if default:
            lm["default"] = default
            menu_defs = menu_rows.menu_list(doc)
            alt_modes = sorted(set((lm.get("modes") or {}).values()) - {default})
            if menu_defs and alt_modes:
                menu_obj = menu_rows.Menu(doc)
                swaps = {}
                for md in alt_modes:
                    by_m = {}
                    for m in menu_defs:
                        base = menu_obj.listed(m["name"], default)
                        alt = menu_obj.listed(m["name"], md)
                        diff = {b["key"]: a["key"] for b, a in zip(base, alt, strict=False) if b["key"] != a["key"]}
                        if diff:
                            by_m[m["name"]] = diff
                    swaps[md] = by_m
                lm["swaps"] = swaps
        data["live_mode"] = lm
    return data


def public_sample(doc, where: Path) -> Path | None:
    """The definition's sample, a file beside it that its camera section names by a bare file name (as the editor
    takes one, Definitions::samples), else None when it names none or the file is not there. A name that reaches out
    of the definition's folder ("../x", a folder, an absolute path) is refused: the page publishes the file."""
    name = (doc.get("camera") or {}).get("sample")
    if not name:
        return None
    p = Path(where).parent / str(name)
    if Path(str(name)).name != name or p.resolve().parent != Path(where).parent.resolve():
        raise SystemExit(f"{Path(where).name}: its camera section names its sample {name!r}, which is not a file beside it: a "
                         "definition names its sample by a bare file name in its own folder (kit/tools/make_sample.py). "
                         "Nothing was written.")
    return p if p.is_file() else None


def public_key(doc, where: Path) -> str:
    """The camera a definition is (<model>_fw<fw> of its layouts), checked to be a camera's key: it names the camera's
    data script."""
    try:
        return paths.checked(definitions.key(doc), f"{Path(where).name} (its layouts' model and firmware)")
    except paths.NoCamera as e:
        raise SystemExit(f"{e}. Nothing was written.") from None


def viewer_camera(doc, data) -> dict:
    """What the viewer's page knows of a camera before its data is loaded: its key, model, firmware and name, and its
    container block, with which a file opened finds its definition (as the editor's Definitions::open)."""
    cam = doc.get("camera") or {}
    model = doc.get("model") or ""
    return {"key": data["camera"], "model": model, "firmware": ((doc.get("layouts") or [{}])[0]).get("firmware") or "",
            "name": f"{model} · {cam['display_name']}" if cam.get("display_name") else model,
            "file": cam.get("file"), "sample": bool(data["file"]), "draft": bool(data.get("draft"))}


def site_url() -> str:
    """The docs site's address (mkdocs.yml's site_url): the page links how a camera gets mapped there."""
    root = _attr("ROOT", ROOT)
    m = re.search(r"^site_url:\s*(\S+)\s*$", (root / "mkdocs.yml").read_text(encoding="utf-8"), re.M)
    return m.group(1) if m else ""


def _strip_tree_ids(tabs: list | None) -> list | None:
    """Return a copy of menu `tabs` with pre-order sequential node IDs omitted (restored by proof_viewer.html)."""
    if not tabs:
        return tabs
    def strip_node(x: dict) -> dict:
        out = {k: v for k, v in x.items() if k != "id"}
        if x.get("kids"):
            out["kids"] = [strip_node(k) for k in x["kids"]]
        return out
    return [
        {**t, "groups": [{**g, "rows": [strip_node(x) for x in g.get("rows") or []]} for g in t.get("groups") or []]}
        for t in tabs
    ]


def _compact_for_gzip(data):
    """Strip regenerable pre-order node IDs before gzip so shifted IDs across mode menus do not break LZ77."""
    if not isinstance(data, dict):
        return data
    out = dict(data)
    if out.get("menus"):
        out["menus"] = [{**b, "tabs": _strip_tree_ids(b.get("tabs"))} for b in out["menus"]]
    if out.get("menu_expert"):
        out["menu_expert"] = _strip_tree_ids(out["menu_expert"])
    if out.get("menu"):
        out["menu"] = _strip_tree_ids(out["menu"])
    return out


def data_script(key: str, data, *, compress: bool = False) -> str:
    """A camera's data as a script that fills window[VIEWER_GLOBAL], which the page loads with a <script> tag (from a
    site or from disk alike) or holds inline (--single, gzip-compressed for compact single-file distribution)."""
    if compress:
        raw_bytes = page_json(_compact_for_gzip(data)).encode("utf-8")
        gz_b64 = base64.b64encode(gzip.compress(raw_bytes, compresslevel=9, mtime=0)).decode("ascii")
        payload = page_json({"gz": gz_b64})
    else:
        payload = page_json(data)
    return (f"window.{VIEWER_GLOBAL} = window.{VIEWER_GLOBAL} || {{}};\n"
            f"window.{VIEWER_GLOBAL}[{page_json(key)}] = {payload};\n")


def _call_data_script(fn, key: str, data, *, compress: bool = False) -> str:
    try:
        return fn(key, data, compress=compress)
    except TypeError:
        return fn(key, data)


_POOL_RECORD_FIELDS = ("n", "help", "guide", "affects", "g", "note")


def _pool_inline_strings(inline: dict) -> tuple[list[str], dict]:
    """Deduplicate repeated string fields across cameras into one shared pool for --single builds."""
    counts: collections.Counter[str] = collections.Counter()
    order: list[str] = []
    seen: set[str] = set()

    def count_str(v) -> None:
        if isinstance(v, str) and v:
            counts[v] += 1
            if v not in seen:
                seen.add(v)
                order.append(v)

    pair_fields = ("vals", "sl", "dl")
    for d in inline.values():
        if not isinstance(d, dict):
            continue
        for entry in d.get("val_pool") or []:
            if isinstance(entry, list):
                for p in entry:
                    if isinstance(p, (list, tuple)) and len(p) >= 2:
                        count_str(p[1])
        recs = d.get("records")
        if not isinstance(recs, dict):
            continue
        for r in recs.values():
            if not isinstance(r, dict):
                continue
            for fld in _POOL_RECORD_FIELDS:
                count_str(r.get(fld))
            for fld in pair_fields:
                arr = r.get(fld)
                if isinstance(arr, list):
                    for p in arr:
                        if isinstance(p, (list, tuple)) and len(p) >= 2:
                            count_str(p[1])
            for o in r.get("oh") or []:
                if isinstance(o, (list, tuple)) and len(o) >= 2:
                    count_str(o[1])

    pool = [s for s in order if counts[s] >= 2]
    if not pool:
        return [], inline
    idx = {s: i for i, s in enumerate(pool)}

    def _pool_pairs(arr):
        return [
            [p[0], idx[p[1]], *p[2:]]
            if isinstance(p, (list, tuple)) and len(p) >= 2 and isinstance(p[1], str) and p[1] in idx
            else p
            for p in arr
        ]

    pooled_inline = {}
    for k, d in inline.items():
        if not isinstance(d, dict) or not isinstance(d.get("records"), dict):
            pooled_inline[k] = d
            continue
        new_recs = {}
        for rk, r in d["records"].items():
            if not isinstance(r, dict):
                new_recs[rk] = r
                continue
            nr = dict(r)
            for fld in _POOL_RECORD_FIELDS:
                v = nr.get(fld)
                if isinstance(v, str) and v in idx:
                    nr[fld] = idx[v]
            for fld in pair_fields:
                arr = nr.get(fld)
                if isinstance(arr, list) and arr:
                    nr[fld] = _pool_pairs(arr)
            oh = nr.get("oh")
            if isinstance(oh, list) and oh:
                nr["oh"] = _pool_pairs(oh)
            new_recs[rk] = nr
        nd = {**d, "records": new_recs}
        if isinstance(d.get("val_pool"), list) and d["val_pool"]:
            nd["val_pool"] = [_pool_pairs(e) if isinstance(e, list) else e for e in d["val_pool"]]
        pooled_inline[k] = nd
    return pool, pooled_inline


def viewer_page(cams: list, inline: dict = None) -> str:
    """The definition viewer's page: the template with the cameras it knows and, for --single, every camera's data in
    the page, before its script."""
    page = (Path(__file__).with_name("proof_viewer.html").read_text(encoding="utf-8")
            .replace("<title>Proof Viewer</title>", "<title>Definition viewer</title>", 1)
            .replace("<h1>Proof Viewer</h1>", "<h1>Definition viewer</h1>", 1)
            .replace("/*DATA*/null", page_json({"viewer": {"cameras": cams, "docs": site_url(), "global": VIEWER_GLOBAL,
                                                           "data": VIEWER_DATA}}), 1))
    if inline:
        at = page.index('<script type="module">')
        script_fn = _attr("data_script", data_script)
        shared_pool, pooled_inline = _pool_inline_strings(inline)
        chunks = []
        if shared_pool:
            pool_bytes = page_json(shared_pool).encode("utf-8")
            pool_gz_b64 = base64.b64encode(gzip.compress(pool_bytes, compresslevel=9, mtime=0)).decode("ascii")
            chunks.append(f"<script>\nwindow.{VIEWER_STRINGS_GLOBAL} = {page_json({'gz': pool_gz_b64})};\n</script>\n")
        chunks.extend(
            f"<script>\n{_call_data_script(script_fn, k, d, compress=True)}</script>\n" for k, d in pooled_inline.items()
        )
        page = page[:at] + "".join(chunks) + page[at:]
    return page


def write_new(path: Path, text: str) -> None:
    """A file written whole: into a new file beside it, then moved over it, so a reader never sees half a page, and a
    link at its place is replaced, never followed to a file elsewhere."""
    fd, tmp = tempfile.mkstemp(dir=path.parent, prefix=f".{path.name}.", suffix=".part")
    try:
        with os.fdopen(fd, "w", encoding="utf-8", newline="\n") as f:
            f.write(text)
        if os.name != "nt":
            os.chmod(tmp, 0o666 & ~_UMASK)          # as a file written the usual way (mkstemp's is the owner's alone): a site serves it
        os.replace(tmp, path)
    except BaseException:
        Path(tmp).unlink(missing_ok=True)
        raise


def out_refused(out: str, single: bool) -> str | None:
    """Why --out cannot take the definition viewer, in words, or None: a file where a folder goes or a folder where
    the single file goes; the repository itself or a place in it but under site/ (the docs site's build, git-ignored),
    so a build never writes into the clone's own data/ or removes a file there; site/ itself (the docs site's own
    page). A place outside the clone is fine. Folders are told apart by what they are on disk, not by how a path spells
    them (another case on a disk that ignores it, a link to the clone, macOS's /System/Volumes/Data/ spelling): from
    the first folder of the path that is there, each folder up to the disk's top is compared with the clone and its
    site/ (os.path.samefile); the rest of the path, not made yet, by its names, "site" exactly as .gitignore spells
    it. site/ is the exception only where it is a folder of its own: a site/ that is a link into the clone (to data/,
    to the clone itself) is the folder it points at, and a link out of the clone is a place outside it."""
    p = Path(out)
    if not single and p.exists() and not p.is_dir():
        return f"--out {out} is a file: --public writes a folder (the page and its data/); with --single, one file"
    if single and p.is_dir():
        return f"--out {out} is a folder: --single writes one file ({SINGLE_NAME}); without --single, a folder"

    def same(a: Path, b: Path) -> bool:
        try:
            return os.path.samefile(a, b)
        except OSError:
            return False

    def first_there(at: Path) -> Path:
        while not at.exists() and at != at.parent:
            at = at.parent
        return at

    root = _attr("ROOT", ROOT)

    def in_clone(at: Path) -> bool:
        there = first_there(at)
        return any(same(folder, root) for folder in [there, *there.parents])
    site = root / "site"
    # the docs site's folder, where it is one of the clone's own (not a link back into the clone)
    site_ok = site.exists() and not (site.is_symlink() and in_clone(site.resolve()))
    at = p.resolve()
    there = first_there(at)
    rest = at.relative_to(there).parts
    site_itself = (f"--out {out} is the docs site's own folder: give a folder inside site/, such as site/viewer (or "
                   f"site/{SINGLE_NAME} with --single)")
    inside = (f"--out {out} is inside the repository: write the viewer under site/ (site/viewer, site/{SINGLE_NAME}: "
              "git-ignored), or anywhere outside the clone")
    for i, folder in enumerate([there, *there.parents]):
        if site_ok and same(folder, site):
            return site_itself if i == 0 and not rest else None
        if same(folder, root):
            if i == 0 and rest and rest[0] == "site" and not site.exists() and not site.is_symlink():          # site/ not made yet
                return None if len(rest) > 1 else site_itself
            if i == 0 and rest and rest[0].casefold() == "site" and rest[0] != "site":
                return f"{inside}: spell it site/, in lower case, as .gitignore does"
            return inside
    return None


def _default_format_table(headers: tuple, rows: list[tuple]) -> str:
    widths = [max([len(h), *(len(r[i]) for r in rows)]) for i, h in enumerate(headers)]
    return "\n".join([
        "  " + "  ".join(h.ljust(w) if i == len(headers) - 1 else h.rjust(w) for i, (h, w) in enumerate(zip(headers, widths, strict=True))),
        "  " + "  ".join("-" * w for w in widths),
        *("  " + "  ".join(r[i].ljust(w) if i == len(headers) - 1 else r[i].rjust(w) for i, w in enumerate(widths)) for r in rows),
    ])


def public_main(out: str, single: bool) -> None:
    """--public: the definition viewer, every definition in editor/definitions/ read alone (definitions.every with
    evidence=False), each camera's data beside the page in out/data/ (out/index.html), or with --single all in the one
    page `out`. Reads no camera, no runs/ and nothing in private/; the same files give the same bytes. A data script of
    a camera no longer among the definitions is removed from out/data/ (only files named as the build names them)."""
    found = definitions.every(evidence=False)
    if not found:
        raise SystemExit(f"no definition in {paths.shown(definitions.DIR)}: nothing to show")
    datas, cams = {}, []
    for p, doc in found:
        data = _attr("public_data", public_data)(doc, p)
        if data["camera"] in datas:
            raise SystemExit(f"two definitions are of {data['camera']} ({p.name} and another): keep one. Nothing was written.")
        datas[data["camera"]] = data
        cams.append(_attr("viewer_camera", viewer_camera)(doc, data))
    out = Path(out)
    if single:
        out.parent.mkdir(parents=True, exist_ok=True)
        write_new(out, _attr("viewer_page", viewer_page)(cams, datas))
        page, sizes = out, {}
    else:
        folder = out / VIEWER_DATA
        if folder.is_symlink():
            raise SystemExit(f"{paths.shown(folder)} is a link: the viewer's data goes in a folder of its own there. Nothing was written.")
        folder.mkdir(parents=True, exist_ok=True)
        sizes = {}
        for key, data in datas.items():
            write_new(folder / f"{key}.js", _attr("data_script", data_script)(key, data))
            sizes[key] = (folder / f"{key}.js").stat().st_size
        for f in folder.glob("*.js"):          # a camera no longer among the definitions: its file, or a link, alone
            if f.stem not in datas and paths.KEY.match(f.stem) and (f.is_symlink() or f.is_file()):
                f.unlink()
        page = out / "index.html"
        write_new(page, _attr("viewer_page", viewer_page)(cams))
    table_rows = []
    for c in cams:
        recs = list(datas[c["key"]]["records"].values())
        parts = ["sample" if c["sample"] else "no sample"]
        if c.get("draft"):
            parts.append("draft")
        if c["key"] in sizes:
            parts.append(f"data {size_text(sizes[c['key']])}")
        table_rows.append((f"{sum(1 for r in recs if r.get('proved')):,}", f"{len(recs):,}", f"{c['key']} ({', '.join(parts)})"))
    format_table = _attr("format_table", _default_format_table)
    print(f"Definition viewer: {len(cams)} camera(s), page {size_text(page.stat().st_size)}")
    print(format_table(("Proved", "Total", "Camera"), table_rows))
    print(page.resolve())          # always the last line, as the proof viewer's
