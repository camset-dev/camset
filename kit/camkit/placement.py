"""Where each setting sits on the camera's own menu: the row its proof went through, in the menus the kit walked
(private/evidence/<model>_fw<firmware>/menu_tree_<model>_fw<firmware>.json, the mapper's own). One placement for the two that need it: the proof
viewer (kit/tools/proof_viewer.py) hangs every record on its row with it, and kit/definition_update.py writes each
setting's place into the definition with it ("row", "row_at", "under_option", "row_tab", "row_group" and "row_mode":
docs/DATA_CONTRACTS.md), so the editor lays a group's rows out as the camera does without the tree.

A proof's menu path ("Bracket Settings > Focus Bracket Settings > Shooting Interval [Movie mode]") steps into a
row's submenu with " > ", names an option of the row with " / " (the setting is the choice the camera shows beside
that option: "Drive Mode / Continuous Shooting" is the continuous shooting speed), and ends with the proof's context
in brackets, which says nothing about the place except the shooting mode the proof was made in ("[Movie mode]"). Where
two rows under one row bear one label (the a1 II's Rec. Media Settings draws two Recording Media rows, the stills one
and the movie one), a label with "#n" names the n-th of them, from 0, in the menu's order ("Rec. Media Settings >
Recording Media#1", nth), as kit/proving/tables.py names the second of two screens of one name; a label alone names
the first, or the one written as read.

The tree's top-level "tabs" are the Stills menu; its "modes" hold the menus of the camera's other shooting modes
(Movie, S&Q), each written by kit/tools/menu_tree.py --mode. A setting the Stills menu has no row for, proved in a
mode (its context names it) or, by a path with no context, on a row only a mode's menu has, hangs on that mode's row;
the rows of a tab are numbered over the Stills menu's top rows with each mode's own rows slotted in where that mode's
menu has them (merge_tops), so one number orders them all.

Where the camera has menus of its own by shooting mode (camera.menus, its MENUS hand table), by_menu says which of them
hold each setting's row and the place where one differs (row_menus, row_places): a menu whose own tree holds the row,
or whose own mode's proofs reach it (the rows it never read taken from those paths, in the setting's own order);
with_hand places a record by a row given by hand (HAND_PLACES) instead of its proof paths, in every menu whose tree has
its top row; with_modes gives a proof whose context names no mode the mode the camera's own files say it was made in.
"""
import collections
import contextlib
import contextvars
import difflib
import functools
import re

from . import row_names
from .match import LOOKALIKES

_NON_ALNUM = re.compile(r"[^a-z0-9]+")
_WS = re.compile(r"\s+")
_BRACKET_CTX = re.compile(r"\s*\[[^\]]*\]")
_PATH_SEP = re.compile(r" > | / | › ")
_PATH_SEP_CAPTURE = re.compile(r"( > | / | › )")


@functools.lru_cache(maxsize=16384)
def _norm(s: str) -> str:
    return _NON_ALNUM.sub("", s.lower())


def norm(s) -> str:
    return _norm(s or "")


@functools.lru_cache(maxsize=16384)
def _strict(s: str) -> str:
    return _WS.sub("", s.lower())


def strict(s) -> str:
    """A label with its signs kept ("hi+(e-shutter)"), to tell apart labels norm() makes alike."""
    return _strict(s or "")


NTH = re.compile(r"(.*\S)#(\d+)")          # a label naming the n-th of the rows that bear it ("Recording Media#1")


def nth(label: str) -> tuple:
    """(the label, which of the rows bearing it under one row it names, from 0, or None): "Recording Media#1" is
    ("Recording Media", 1), the second; a label with no "#n" is itself and None."""
    m = NTH.fullmatch((label or "").strip())
    return (m[1], int(m[2])) if m else (label, None)


def item_page(group: str, tab: str) -> bool:
    """Whether a page of the menu tree is one of its tab's item pages: named as its tab and a number, however written
    ("My Menu1", "MyMenu 2", "★My Menu3", "My Menu Page 1"): My Menu's pages of the owner's own items (decision 16),
    which placement never reads (Tree) and kit/tools/menu_tree.py --add never takes in. My Menu's own setting page ("My
    Menu Setting") is none."""
    t = norm(tab)
    return bool(t) and re.fullmatch(rf"{re.escape(t)}(?:page)?\d+", norm(group)) is not None


# the camera whose definition is being placed (placing): its own ROW_NAMES rename the records' older row names, whatever
# camera the kit works on (a test's made-up one, a clone that names none); None outside: the one the kit works on
_CAMERA = contextvars.ContextVar("placement_camera", default=None)


def camera() -> str | None:
    """The camera being placed (placing), None outside: row_names' default, the one the kit works on."""
    return _CAMERA.get()


@contextlib.contextmanager
def placing(camera: str | None):
    """Place the definition of `camera` (its key) inside this block: split, steps and the tree read its ROW_NAMES
    (camkit.row_names), so one definition's places are the same on every computer (writer/fromdata.from_data)."""
    token = _CAMERA.set(camera)
    try:
        yield
    finally:
        _CAMERA.reset(token)


def split(path: str) -> list:
    """A proof's menu path as its labels, the context in brackets left out, the row as the camera draws it where the
    records name it otherwise (camkit.row_names, the ROW_NAMES of the camera being placed: placing)."""
    path = _BRACKET_CTX.sub("", row_names.renamed_name(path, _CAMERA.get()))
    return [x.strip() for x in _PATH_SEP.split(path) if x.strip()]


def steps(path: str) -> list:
    """A proof's menu path as (how it is reached, label) pairs, as split() reads its labels: "" for the first, ">"
    for a step into a submenu (" > ", " › "), "/" for an option of the row before (" / "). The row as the camera draws
    it, as split() reads it."""
    path = row_names.renamed_name(path, _CAMERA.get())
    path = _BRACKET_CTX.sub("", path)
    out, how = [], ""
    for x in _PATH_SEP_CAPTURE.split(path):
        if x in (" > ", " › "):
            how = ">"
        elif x == " / ":
            how = "/"
        elif x.strip():
            out.append((how if out else "", x.strip()))
    return out


CONTEXT_ITEM = re.compile(r"[,;]\s+")           # between a context's items ("Movie mode; PP10 Gamma: Movie")
TRAILING = re.compile(r"\s*\([^()]*\)$")        # an item's trailing parenthetical ("Movie mode (dial set with the menu)")


def context_items(text: str) -> list:
    """A proof's context as its items, the kit's one reading of it (mode_of here, kit/proof_report.py's state_items):
    split at each "," or ";" a space follows ("Movie mode; PP10 Gamma: Movie", "File Format: SLOT 1 JPEG, SLOT 2 RAW"),
    each item's trailing parenthetical left out ("Movie mode (dial set with the menu)" is "Movie mode", "S&Q mode
    (Time-lapse)" is "S&Q mode")."""
    return [w for x in CONTEXT_ITEM.split(text or "") if (w := TRAILING.sub("", x.strip()).strip())]


def context(path: str) -> list:
    """The items of a path's context in brackets ("[Movie mode, Log Shooting On]"), as context_items reads them."""
    return [w for m in re.findall(r"\[([^\]]*)\]", path or "") for w in context_items(m)]


NO_MODE = "no mode known"          # a silent proof whose base download is gone (with_modes): no menu's mode, not Stills


def no_mode_known(path: str) -> bool:
    """Whether a path is a proof of no known mode (with_modes marks it NO_MODE): it adds no menu by its mode."""
    return any(norm(w) == norm(NO_MODE) for w in context(path))


def context_free(path: str) -> bool:
    """A path whose context says nothing: none, or only that no mode is known (no_mode_known)."""
    return not context(path) or no_mode_known(path) and len(context(path)) == 1


def mode_of(path: str, modes) -> str | None:
    """The shooting mode of `modes` (the menu tree's mode names) a path's context names, an item of it (context) that is
    the mode's name, or its name and "mode": "[Movie mode]", "[movie]", "[Movie mode (dial set with the menu)]" and
    "[Movie mode; Log Shooting On]" are the mode "Movie"; None when it names none."""
    for w in context(path):
        for m in modes:
            if norm(w) and norm(w) in (norm(m), norm(m) + "mode"):
                return m
    return None


class Place:
    """Where a record sits in the camera's own menu (the schema's "menu": tab, group, row label, order): by the
    top-level row its proof went through, else by its group's name (kit/definition_update.py gives settings the
    camera's own group names; the cut breadcrumbs of older schemas, "Image Qua...", are still
    mended here). Records the menu does not
    list (Movie-only rows, SDK-only records, the memory mirrors) keep their schema group, after the camera's."""

    def __init__(self, doc):
        self.tabs = set(doc.get("tabs") or [])
        self.rows = collections.defaultdict(dict)        # tab -> row label (lower) -> menu entry
        self.groups = collections.defaultdict(list)      # tab -> groups in the camera's order
        self.display = {}                                # a group's name without the icon read as a letter
        for m in sorted(doc.get("menu") or [], key=lambda m: m["order"]):
            self.rows[m["tab"]].setdefault(m["label"].lower(), m)
            if m["group"] not in self.groups[m["tab"]]:
                self.groups[m["tab"]].append(m["group"])

    def segments(self, path: str, tab: str) -> list:
        segs = split(path)
        while segs and (segs[0] in self.tabs or segs[0] in self.groups.get(tab, ())):
            segs.pop(0)
        return segs

    def group_named(self, tab: str, name: str):
        if name in self.groups.get(tab, ()):
            return name
        cut = name.split(" › ")[0].split(" > ")[0]
        # a group icon read as a letter ("DCnct./Remote Sht." on the menu page, "Cnct./Remote Sht." in a breadcrumb)
        icon = [g for g in self.groups.get(tab, ()) if len(g) == len(cut) + 1 and g.endswith(cut)]
        if len(icon) == 1:
            self.display[icon[0]] = cut
            return icon[0]
        if cut.endswith("..."):
            hits = [g for g in self.groups.get(tab, ()) if g.startswith(cut[:-3])]
            if len(hits) == 1:
                return hits[0]
        return None

    def of(self, s, menu=None) -> dict:
        """`menu`: the setting's paths, where they are not its proof paths (proof_paths): its rows given by hand."""
        tab = s.get("tab") or "Other"
        menu = (s.get("proved") or {}).get("menu") or [] if menu is None else menu
        for path in [menu] if isinstance(menu, str) else menu:
            for seg in self.segments(path, tab)[:2]:
                m = self.rows[tab].get(nth(seg)[0].lower())
                if m:
                    return {"cg": m["group"], "cgi": self.groups[tab].index(m["group"]), "row": m["label"], "ro": m["order"]}
        g = self.group_named(tab, s.get("group") or "")
        sub = (s.get("group") or "").split(" › ")[1:] or (s.get("group") or "").split(" > ")[1:]
        if not sub:      # a submenu the proof went through ("Auto Framing Settings > Crop Level")
            segs = self.segments(menu if isinstance(menu, str) else (menu or [""])[0], tab)
            sub = segs[:1] if len(segs) > 1 else []
        if g:
            return {"cg": g, "cgi": self.groups[tab].index(g), "row": sub[0] if sub else "", "ro": 9999}
        return {"cg": s.get("group") or "", "cgi": None, "row": sub[0] if sub else "", "ro": 9999}


class Tree:
    """The camera's tabs, groups and rows (the menu tree), each group under the schema's name for it, and each row a
    node: {"id", "l" (its label), "st", "why", "opts", "walk", "kids", "recs", "subs"}, the shape the proof viewer
    draws. `walks` gives a row its pass 1 frames by its path (the viewer's; none here otherwise). `mode` names one of
    the tree's other shooting modes ("modes": Movie, S&Q) to read that mode's menu instead of the Stills menu. One of
    My Menu's item pages (item_page: the owner's own items) is never read, in any menu."""

    def __init__(self, doc, tree, walks=None, mode=None):
        walks, n = walks or {}, [0]
        self.mode = mode
        self.place = Place(doc)
        self.named = {}         # (tab, the schema menu's group) -> the tree's group: one read off the page cut or with an icon
        self.where = {}         # a row's id -> ((its tab, its group, the tree's name for it), its labels from the top row down, its "row_at")
        self.tops = collections.defaultdict(list)          # tab -> its top rows' (label, group), in the menu's order
        self.tabs = []
        menus = tree["tabs"] if mode is None else next((m["tabs"] for m in tree.get("modes") or [] if m.get("mode") == mode), [])
        for tb in menus:
            groups, tops = [], 0
            for pg in tb["pages"]:
                if item_page(pg["group"], tb["tab"]):
                    continue                # the owner's own items (decision 16): no place rests on them
                pg_clean = _clean_group_label(pg["group"])
                g = next((x for x in groups if x["name"] == pg_clean), None)
                if not g:
                    g = {"name": pg_clean, "num": len(groups) + 1, "rows": [], "extra": []}
                    groups.append(g)
                    cands = self.place.groups.get(tb["tab"], ())
                    # a group icon read as a letter in the tree's own breadcrumb ("0Cnct./Remote Sht.", a mode's scan)
                    lead = [c for c in cands if c != pg_clean and norm(pg_clean)[1:] == norm(c)]
                    same = [c for c in cands if c == pg_clean] or lead or \
                        [c for c in cands if norm(pg_clean) in norm(c) or norm(c) in norm(pg_clean)][:1]
                    for c in same:          # the name itself, else the one schema name it is cut from
                        self.named[(tb["tab"], c)] = pg_clean
                        icon = norm(c)[1:].startswith(norm(pg_clean)) and not norm(c).startswith(norm(pg_clean))
                        g["name"] = c if c in lead else c[1:] if icon else (c if len(c) >= len(pg_clean) else pg_clean)
                for r in pg["rows"]:
                    g["rows"].append(self._node(r, [], [tops], (tb["tab"], g, pg_clean), walks, n))
                    self.tops[tb["tab"]].append((g["rows"][-1]["l"], g["name"]))
                    tops += 1
            self.tabs.append({"tab": tb["tab"], "groups": groups})
        self.by_tab = {t["tab"]: t for t in self.tabs}
        self._tab_names = {
            t["tab"]: frozenset({norm(t["tab"])} | {norm(g["name"]) for g in t["groups"]})
            for t in self.tabs
        }
        self._tab_tops = {}
        self._tab_groups = {}
        for t in self.tabs:
            tab_tops: dict = {}
            tab_groups: dict = {}
            for idx, g in enumerate(t["groups"]):
                tab_groups.setdefault(g["name"], (idx, g))
                for r in g["rows"]:
                    tab_tops.setdefault(norm(r["l"]), []).append(r)
            self._tab_tops[t["tab"]] = tab_tops
            self._tab_groups[t["tab"]] = tab_groups

    def _node(self, r, path, at, group, walks, n, written=()):
        """A row of the tree as a node, its label as the camera draws it where the tree was written with an older one
        (camkit.row_names, each label renamed under the path the tree wrote: `written`)."""
        n[0] += 1
        written = (*written, r["label"])
        path = path + [row_names.renamed(written, _CAMERA.get())[-1] if r["label"] else r["label"]]
        walk = walks.get(tuple(norm(x) for x in path)) or walks.get(tuple(norm(x) for x in written), [])
        out = {"id": f"{self.mode}:n{n[0]}" if self.mode else f"n{n[0]}", "l": path[-1], "kind": r.get("kind") or "",
               "st": r.get("state") or "", "why": r.get("why") or "", "opts": r.get("options") or [], "walk": walk,
               "kids": [self._node(c, path, at + [i], group, walks, n, written) for i, c in enumerate(r.get("children") or [])],
               "recs": [], "subs": []}
        if r.get("drawn_options"):          # an option's label as the camera draws it, an icon's letters left out
            out["drawn"] = dict(r["drawn_options"])
        self.where[out["id"]] = (group, path, at)
        return out

    @staticmethod
    def nodes(rows, depth=0):
        for x in rows:
            yield x, depth
            yield from Tree.nodes(x["kids"], depth + 1)

    def locate(self, tab, segs, near=None, anywhere=True) -> tuple:
        """(the deepest row whose labels follow segs from a top row, how many of segs lead to it); else, with
        `anywhere`, a row of that label (in near's group first), the camera's menus repeating some labels (Fixed Speed
        STBY, Tracking Shift Range); else (None, 0). Labels are compared by norm(); of sibling rows that norm() alike
        ("Hi+ (E-Shutter)" and "Hi (E-Shutter)"), the one written as the label read is taken, and a label with "#n"
        (nth) takes the n-th of the rows bearing it, among a row's rows or the tab's top rows, or none."""
        t = self.by_tab.get(tab)
        if not t:
            return None, 0
        keys = [norm(nth(x)[0]) for x in segs]
        which = [nth(x)[1] for x in segs]

        def pick(same, i):
            if which[i] is not None:
                return same[which[i]] if which[i] < len(same) else None
            return next((k for k in same if strict(k["l"]) == strict(segs[i])), same[0] if same else None)

        def kid(rows, i):
            return pick([k for k in rows if norm(k["l"]) == keys[i]], i)

        best = None
        tops = self._tab_tops[tab].get(keys[0], ()) if segs else ()
        for top in tops if not segs or which[0] is None else [x for x in [pick(tops, 0)] if x]:
            cur, i = top, 1
            while i < len(segs):
                nxt = kid(cur["kids"], i)
                if not nxt:
                    break
                cur, i = nxt, i + 1
            if not best or i > best[1]:
                best = (cur, i)
        if best or not anywhere:
            return best or (None, 0)
        for seg in keys[:1]:
            for g in sorted(t["groups"], key=lambda g: g["name"] != near):
                hits = [x for x, _ in self.nodes(g["rows"]) if norm(x["l"]) == seg]
                if hits and (which[0] is None or which[0] < len(hits)):
                    return hits[which[0] or 0], 1
        return None, 0

    def find(self, tab, segs, near=None, anywhere=True):
        return self.locate(tab, segs, near, anywhere)[0]

    def segments(self, path, tab, whole=False) -> list:
        """A path's labels; the tab's and its groups' names it starts with left out, unless `whole` (a row named as
        its group: Drive Mode, White Balance), which leaves out only the tab's name it starts with (a row given by hand
        with its tab first: "Focus > Focus Area")."""
        segs = split(path)
        names = self._tab_names.get(tab, frozenset())
        while segs and norm(segs[0]) in names and not whole:
            segs.pop(0)
        if whole and len(segs) > 1 and norm(segs[0]) == norm(tab):
            segs.pop(0)
        return segs

    def group_of(self, tab, name):
        """The tree's group shown under the schema group `name` (or its name without the icon read as a letter)."""
        groups = self._tab_groups.get(tab)
        if not groups:
            return None
        gname = self.named.get((tab, name), name)
        dname = self.place.display.get(name, name)
        a, b = groups.get(gname), groups.get(dname)
        if a and b:
            return a[1] if a[0] <= b[0] else b[1]
        return (a or b)[1] if (a or b) else None

    def whole(self, tab, menus, near=None):
        """The row the first of `menus` (proof paths) leads to with all its labels from one of the tab's top rows, else
        None."""
        for path in menus:
            segs = self.segments(path, tab)
            if segs:
                node, used = self.locate(tab, segs, near, anywhere=False)
                if node is not None and used == len(segs):
                    return node
        return None

    def hang(self, tab, menus, near, name, by_name=True, anywhere=True) -> tuple:
        """Where a record hangs: (its row, None), by the first of its proof paths that leads to a row, else by its
        name in its camera group (`near`; not without `by_name`), else by a path that starts at a row named as its
        group; (None, its group) when its group is the camera's but no row is found; (None, None) when the tab or the
        group is not the camera's. A path is tried without the group's name first, as it was read before rows named
        as their group were placed, so a record placed then stays where it was. Without `anywhere` a
        path must lead from a top row (locate), as one into another tab must."""
        t = self.by_tab.get(tab)
        if not t:
            return None, None
        for i, path in enumerate(menus):
            segs = self.segments(path, tab)
            hit, used = self.locate(tab, segs, near, anywhere) if segs else (None, 0)
            if hit:
                # a path read cut short or with a slip ("Operation in Vertical Orientati") stops on the row above the
                # one it names: a later path that leads with all its labels to a row under that row wins
                if used < len(segs) and self.locate(tab, segs, near, anywhere=False)[0] is hit:
                    under = {id(x) for x, _ in self.nodes(hit["kids"])}
                    later = self.whole(tab, menus[i + 1:], near)
                    if later is not None and id(later) in under:
                        return later, None
                return hit, None
        g = self.group_of(tab, near)
        if g and by_name:
            hit = next((x for x, _ in self.nodes(g["rows"]) if not x.get("made") and norm(x["l"]) == norm(name)), None)
            if hit:
                return hit, None
        for path in menus:
            segs = self.segments(path, tab, whole=True)
            if segs != self.segments(path, tab):
                hit = self.find(tab, segs, near, anywhere)
                if hit:
                    return hit, None
        return None, g

    # ---------------------------------------------------------------- a setting's place, for its definition

    def leads(self, tab, path, node, near=None) -> bool:
        """Whether a path leads to `node`, read with or without its group's name."""
        return any(self.locate(tab, self.segments(path, tab, whole), near)[0] is node for whole in (False, True))

    def leftover(self, tab, path, node, near=None) -> str | None:
        """The one label a path names past `node` ("Continuous Shooting" in "Drive Mode / Continuous Shooting"), as
        read, when the path leads to the node and names exactly one more; else None."""
        raw = split(path)
        for whole in (False, True):
            segs = self.segments(path, tab, whole)
            got, used = self.locate(tab, segs, near) if segs else (None, 0)
            if got is node and used == len(segs) - 1:
                return raw[-1]
        return None

    def beyond(self, tab, path, node, near=None) -> list:
        """The submenu steps a path takes past `node` (" > " steps, up to its first option, " / "), as read, when the
        path leads to the node: the rows under it the tree does not know."""
        st = steps(path)
        for whole in (False, True):
            segs = self.segments(path, tab, whole)
            got, used = self.locate(tab, segs, near) if segs else (None, 0)
            if got is node:
                rest = st[len(st) - len(segs) + used:]
                out = []
                for how, label in rest:
                    if how != ">":
                        break
                    out.append(label)
                return out
        return []

    def grow(self, node, labels) -> dict:
        """The row `labels` names under `node`, made from a proof's path where the tree does not know the rows under
        a row (a submenu the walk never opened, a mode's row read off its page scan alone): each made row comes
        after its siblings, so they keep the order the definition lists the settings proved through them. A label with
        "#n" (nth) is the n-th row of its label there: one made only when it is the next of that label, never with rows
        made before it that no path names ("#5" under a row with none of that label grows nothing: the setting stays
        on the row reached)."""
        group, path, at = self.where[node["id"]]
        for said in labels:
            label, n = nth(said)
            same = [k for k in node["kids"] if norm(k["l"]) == norm(label)]
            if (n or 0) > len(same):
                break                    # a place past the next of its label: no row made, none before it either
            if (n or 0) == len(same):
                kid = {"id": f"{node['id']}.{len(node['kids'])}", "l": label, "st": "proof", "why": "", "opts": [],
                       "walk": [], "kids": [], "recs": [], "subs": [], "made": True}
                self.where[kid["id"]] = (group, path + [label], at + [len(node["kids"])])
                node["kids"].append(kid)
                same.append(kid)
            kid = same[n or 0]
            node, (group, path, at) = kid, self.where[kid["id"]]
        return node


def mode_trees(doc, tree, walks=None) -> list:
    """[(mode, its Tree)] for each of the menu tree's other shooting modes ("modes": Movie, S&Q), in the tree's order;
    walks: {mode: a row's pass 1 frames by its path} (the proof viewer's; none otherwise)."""
    return [(m["mode"], Tree(doc, tree, (walks or {}).get(m["mode"]), mode=m["mode"]))
            for m in tree.get("modes") or [] if m.get("mode")]


def reach(t: "Tree", modes: list, paths: list, tab: str, near, name: str) -> tuple:
    """(the menu, the row) a setting hangs on, by its proof paths: the Stills menu's row (`t`; by the paths, else by
    its name in its camera group `near`), else a mode's (`modes`: [(name, Tree)]) by the paths its context says were
    proved in that mode, else, in a tab the Stills menu has, by a path with no context at all, on a row only a mode's
    menu has; else, the same way, a row in another tab of the menus (the row's tab is the setting's "row_tab"): the
    Stills menu's tabs in its order, then each mode's, by a path that leads there from a top row (the Custom Key cells
    on Setup's Custom Key/Dial Set. for a setting the definition keeps in Shooting); (None, None) when none leads to a
    row. kit/definition_update.py writes a setting's place by it (settings()) and the proof viewer hangs its records by
    it (grown())."""
    node, _ = t.hang(tab, paths, near, name)
    said = [mode_of(p, [n for n, _ in modes]) for p in paths]
    if node and t.whole(tab, paths, near) is None and (node["opts"] or node["st"] == "walked"
                                                        or any(not k.get("made") for k in node["kids"])):
        # no path leads to the Stills row whole (it stops on the row above, or the setting's name found it) and the
        # walk knows that row's contents: a mode's row a path proved in that mode leads to whole wins (Breathing
        # Comp., on the Movie menu's Lens Compensation; Movie's File Settings > File Number)
        for mode, m in modes:
            mine = [p for p, w in zip(paths, said, strict=True) if w == mode]
            got = m.whole(tab, mine, near) if mine else None
            if got is not None:
                return m, got
    if node:
        return t, node
    for mode, m in modes:
        mine = [p for p, w in zip(paths, said, strict=True) if w == mode]
        if not mine and tab in t.by_tab:          # a path with no context at all, on a row only a mode's menu has
            mine = [p for p in paths if context_free(p)]
        node = m.hang(tab, mine, near, "", by_name=False)[0] if mine else None
        if node:
            return m, node
    for other in [x for x in t.by_tab if x != tab]:          # a row in another tab: the Stills menu's first
        node = t.hang(other, paths, None, "", by_name=False, anywhere=False)[0]
        if node:
            return t, node
    for mode, m in modes:
        mine = [p for p, w in zip(paths, said, strict=True) if w == mode] or [p for p in paths if context_free(p)]
        for other in [x for x in m.by_tab if x != tab and x in t.by_tab] if mine else []:
            node = m.hang(other, mine, None, "", by_name=False, anywhere=False)[0]
            if node:
                return m, node
    return None, None


def leaf_rows(menus: list) -> dict:
    """The rows whose rows under them the tree does not know, in each of `menus` (Trees) by id(): none listed, and
    not a screen the walk read (a list, a dialog, number fields), whose steps past it are its options ("Drive Mode >
    Self-timer(Cont.)"). Checklists (e.g. Playback Filter Condition) keep their own child rows grown from proofs.
    Worked out before grown() makes any row."""
    return {id(m): {x["id"] for tb in m.tabs for g in tb["groups"] for x, _ in m.nodes(g["rows"])
                    if not x["kids"] and (x.get("kind") == "checklist" or (not x["opts"] and x["st"] != "walked"))}
            for m in menus}


def grown(t: "Tree", modes: list, leaves: dict, paths: list, tab: str, near, name: str) -> tuple:
    """(the menu, the row) a setting hangs on (reach()), the row grown from its paths where the tree does not know
    the rows under the row they reach (`leaves`, leaf_rows(); a row made so grows on): the rest of the first such
    path's submenu steps are the rows (Tree.grow), in the order the settings come here. The definition's places
    (settings()) and the proof viewer's rows hang by it, so the two show the same rows for what the proof paths place;
    a row given by hand (with_hand) and the mode the camera's files give a silent proof (with_modes) are the
    definition's alone, which the viewer, drawing the proofs, does not take."""
    m, node = reach(t, modes, paths, tab, near, name)
    if not node:
        return None, None
    rtab = m.where[node["id"]][0][0]
    if node["id"] in leaves[id(m)] or node.get("made"):
        more = next((m.beyond(rtab, p, node, near) for p in paths if m.leads(rtab, p, node, near)), [])
        node = m.grow(node, more) if more else node
    return m, node


def _clean_group_label(s: str) -> str:
    """Strip leading OCR icon punctuation from a group label while preserving stars (★)."""
    return re.sub(r"^[*\[({|]+\s*", "", s or "").strip() or (s or "")


_UNWALKED_SUBMENU_ORDER = {
    "screenreader": ["screenreader", "speed", "volume", "longpresstoswitch"],
    "slideshow": ["repeat", "interval"],
    "frameratesettings": ["recframerate", "framerate"],
}


def _reindex_node(tr: "Tree", node: dict, at: list) -> None:
    group, path, _ = tr.where[node["id"]]
    tr.where[node["id"]] = (group, path, at)
    for ci, kid in enumerate(node["kids"]):
        _reindex_node(tr, kid, at + [ci])


def order_grown_children(stills: "Tree", modes: list) -> None:
    """Reorder proof-grown (`made: True`) child lists into walked checklist, other-mode, or canonical submenu order."""
    all_trees = [stills] + [m for _, m in modes]
    walked_ref: dict[tuple, list[str]] = {}
    for tr in all_trees:
        for tb in tr.tabs:
            for g in tb["groups"]:
                for node, _ in tr.nodes(g["rows"]):
                    _, path, _ = tr.where[node["id"]]
                    pk = (tb["tab"], tuple(norm(p) for p in path))
                    if node["kids"] and any(not k.get("made") for k in node["kids"]):
                        walked_ref.setdefault(pk, [norm(k["l"]) for k in node["kids"]])
                    elif node.get("opts") and pk not in walked_ref:
                        drawn = node.get("drawn") or {}
                        refs = []
                        for o in node["opts"]:
                            s_o = str(o)
                            n_d = norm(drawn.get(s_o, s_o))
                            if n_d and n_d not in refs:
                                refs.append(n_d)
                            n_o = norm(s_o)
                            if n_o and n_o not in refs:
                                refs.append(n_o)
                        if refs:
                            walked_ref[pk] = refs
    for tr in all_trees:
        for tb in tr.tabs:
            for g in tb["groups"]:
                for node, _ in tr.nodes(g["rows"]):
                    kids = node["kids"]
                    if len(kids) < 2 or not all(k.get("made") for k in kids):
                        continue
                    _, path, at = tr.where[node["id"]]
                    pk = (tb["tab"], tuple(norm(p) for p in path))
                    ref = None
                    if node.get("opts"):
                        drawn = node.get("drawn") or {}
                        ref = []
                        for o in node["opts"]:
                            s_o = str(o)
                            n_d = norm(drawn.get(s_o, s_o))
                            if n_d and n_d not in ref:
                                ref.append(n_d)
                            n_o = norm(s_o)
                            if n_o and n_o not in ref:
                                ref.append(n_o)
                    if not ref:
                        ref = walked_ref.get(pk) or _UNWALKED_SUBMENU_ORDER.get(norm(node["l"]))
                    if not ref:
                        continue
                    pos = {lab: i for i, lab in enumerate(ref)}
                    if sum(1 for k in kids if norm(k["l"]) in pos) < 2:
                        continue
                    new_kids = [k for _, k in sorted(enumerate(kids), key=lambda ik: (pos.get(norm(ik[1]["l"]), len(ref)), ik[0]))]
                    if new_kids != kids:
                        node["kids"] = new_kids
                        for ci, k in enumerate(new_kids):
                            _reindex_node(tr, k, at + [ci])


def guide_tops(line: list, tab: str, guide: list) -> list:
    """A tab's merged top rows with each group's rows turned into the Help Guide menu list's item order (`guide`,
    [{tab, group, item, modes}], its items each once in the list's order) where no one menu holds every row of the
    group: the Stills menu and a mode's menu each hold part of it (Focus Assistant's Focus Map is Movie's alone,
    Marker Display's Marker Display and Safety Zone are), so the merge can only guess between the rows one menu
    lacks, and the Guide's list is the tracked order of the group as a whole. A group one menu holds whole keeps
    that menu's order, and rows the Guide does not list (e.g. icon-stripped labels) stay between their matched
    camera neighbors via monotone interpolation rather than dropping to the end."""
    want = {}
    for e in guide or ():
        if e.get("tab") == tab and e.get("group") and e.get("item"):
            ng = norm(e["group"])
            want.setdefault(ng, [])
            raw_item = str(e["item"])
            head_item = raw_item.split(": ", 1)[0]
            for cand in (head_item, raw_item):
                nc = norm(cand)
                if nc and nc not in want[ng]:
                    want[ng].append(nc)
    if not want:
        return line
    line = list(line)
    for g in dict.fromkeys(x[3] for x in line):
        pos = [i for i, x in enumerate(line) if x[3] == g]
        if pos != list(range(pos[0], pos[0] + len(pos))):
            continue                    # the group's rows do not stand together: no page to reorder
        block = [line[i] for i in pos]
        order = want.get(g) or []
        key = {lab: i for i, lab in enumerate(order)}
        anchors = {}
        for idx, x in enumerate(block):
            lab = x[2]
            if lab in key:
                anchors[idx] = float(key[lab])
            elif len(lab) >= 12:
                hits = [i for i, glab in enumerate(order) if glab.startswith(lab)]
                if len(hits) == 1:
                    anchors[idx] = float(hits[0])
        if len(anchors) < 2 or any({x[2] for x in block} <= {x[2] for x in block if x[0] == m} for m in {x[0] for x in block}):
            continue                    # one menu holds every row of the group: its own order stands
        sort_pos = {}
        for u in range(len(block)):
            if u in anchors:
                sort_pos[u] = anchors[u]
                continue
            lo = max((i for i in range(u) if i in anchors), default=None)
            hi = min((i for i in range(u + 1, len(block)) if i in anchors and (lo is None or anchors[i] >= anchors[lo])), default=None)
            if lo is not None and hi is not None:
                if anchors[hi] > anchors[lo]:
                    sort_pos[u] = anchors[lo] + ((u - lo) / (hi - lo)) * (anchors[hi] - anchors[lo])
                else:
                    sort_pos[u] = anchors[lo] + 1e-3 * (u - lo)
            elif hi is not None:
                sort_pos[u] = anchors[hi] - (hi - u) * 0.01
            elif lo is not None:
                sort_pos[u] = anchors[lo] + (u - lo) * 0.01
            else:
                sort_pos[u] = float(u)
        block = [b for _, b in sorted(enumerate(block), key=lambda ib: (sort_pos[ib[0]], ib[0]))]
        line[pos[0]:pos[0] + len(pos)] = block
    return line


def merge_tops(stills: "Tree", modes: list, guide: list = None) -> dict:
    """Each tab's top rows numbered as one list: the Stills menu's in its order, and each mode's (`modes`: [(name,
    Tree)]) matched to them by label, its own rows slotted in where that mode's menu has them: between the rows both
    menus have around them, after the last Stills row of their own group there (before them all when their group is
    the one of the shared row before, after them all when no Stills row there is of it), in the mode's order; then,
    with `guide`, each group no one menu holds whole in the Guide's item order (guide_tops).
    {(mode or None, tab, the row's place in its own menu): its number}."""
    out = {}
    for tab in list(stills.tops) + [t for _, m in modes for t in m.tops if t not in stills.tops]:
        line = [(None, i, norm(x), norm(g)) for i, (x, g) in enumerate(stills.tops.get(tab, []))]
        same = {}
        for name, m in modes:
            theirs = [(name, j, norm(x), norm(g)) for j, (x, g) in enumerate(m.tops.get(tab, []))]
            merged = []
            ops = difflib.SequenceMatcher(None, [x[2] for x in line], [y[2] for y in theirs], autojunk=False).get_opcodes()
            for op, i1, i2, j1, j2 in ops:
                if op == "equal":
                    merged += line[i1:i2]
                    for k in range(j2 - j1):
                        same[theirs[j1 + k][:2]] = line[i1 + k][:2]
                    continue
                gap, own = line[i1:i2], theirs[j1:j2]
                before = merged[-1][3] if merged else None
                after, at = [], -1          # each mode row: the gap's Stills row it follows (-1: none), never back
                for y in own:
                    last = max((k for k, x in enumerate(gap) if x[3] == y[3]), default=None)
                    at = max(at, last if last is not None else (-1 if y[3] == before else len(gap) - 1))
                    after.append(at)
                merged += [y for y, a in zip(own, after, strict=True) if a == -1]
                for k, x in enumerate(gap):
                    merged += [x] + [y for y, a in zip(own, after, strict=True) if a == k]
            line = merged
        line = guide_tops(line, tab, guide) if guide else line
        at = {x[:2]: n for n, x in enumerate(line)}
        for x in line:
            out[(x[0], tab, x[1])] = at[x[:2]]
        for (name, j), stills_at in same.items():
            out[(name, tab, j)] = at[stills_at]
    return out


def option_label(said: str, values) -> str | None:
    """The option of `values` ([[value, label]]) a path names: the label read as it is, else the one whose label
    starts the words read or is started by them ("Self-timer(Single)" is the option "Self-timer")."""
    seg = norm(said.translate(LOOKALIKES))
    labels = [str(v[1]) for v in values or [] if isinstance(v, (list, tuple)) and len(v) > 1]
    same = [lab for lab in labels if norm(lab) == seg]
    if same or not seg:
        return same[0] if same else None
    near = [lab for lab in labels if norm(lab) and (seg.startswith(norm(lab)) or norm(lab).startswith(seg))]
    near = [lab for lab in near if len(norm(lab)) == max(len(norm(x)) for x in near)]
    return near[0] if len(set(near)) == 1 else None


# an option a proof names by its place in the row's list, as the provers that open a row's options with Right do: the
# White Balance grid ("White Balance / grid 11": C.Temp./Filter's fine-tune), a Creative Look's panel and base look
INDEXED = re.compile(r" / (?:grid|panel|base) (\d+)\b")


def _common(a: list, b: list) -> int:
    """How many labels `a` and `b` hold in one order (their longest common run, gaps allowed)."""
    row = [0] * (len(b) + 1)
    for x in a:
        prev = 0
        for j, y in enumerate(b):
            prev, row[j + 1] = row[j + 1], prev + 1 if x == y else max(row[j + 1], row[j])
    return row[-1]


def from_first(opts: list, first=None, order=None) -> list:
    """An option list as the walk read it (the tree's "options"), turned to start at `first` (the row's own setting's
    first value, the camera's first option) where it holds it, else at its first label in order (norm()): a list read
    from the option the camera held begins where the owner left it, and that must shape no place (decision 16). Where
    `first` stands in it more than once (a Creative Look's custom looks shown by their base look), the start whose
    order, each label once, keeps most of `order` (the setting's own values') is taken."""
    labels = [str(o) for o in opts or []]
    if not labels:
        return labels
    starts = [i for i, x in enumerate(labels) if first is not None and norm(x) == norm(first)]
    if not starts:
        at = min(range(len(labels)), key=lambda i: (norm(labels[i]), i))
    elif len(starts) == 1 or not order:
        at = starts[0]
    else:
        want = [norm(x) for x in order]
        at = max(starts, key=lambda i: (_common(list(dict.fromkeys(norm(x) for x in labels[i:] + labels[:i])), want), -i))
    return labels[at:] + labels[:at]


def indexed_option(path: str, opts: list, values) -> str | None:
    """The option of the row's own setting (`values`, [[value, label]]) a path names by its place in the row's list
    (INDEXED), the list being the menu tree's options (`opts`) that name a label of the setting, each once, in the
    menu's order. A place past them is an option the walk read by another's name (a custom Creative Look shows its
    base look: "ST(Standard)" again at 12): the setting's labels no option names, in order (Custom Look 1, 2, ...).
    None when the path names none."""
    m = INDEXED.search(path or "")
    if not m:
        return None
    i = int(m[1])
    firsts = [str(v[1]) for v in values or [] if isinstance(v, (list, tuple)) and len(v) > 1]
    named = [lab for lab in (option_label(str(o), values) for o in opts or []) if lab is not None]
    # the list turned to the camera's first option, never from where the walk's reading began, then each label once
    listed = list(dict.fromkeys(from_first(named, firsts[0] if firsts else None, firsts)))
    if i < len(listed):
        return listed[i]
    unnamed = [str(v[1]) for v in values or [] if isinstance(v, (list, tuple)) and len(v) > 1 and str(v[1]) not in listed]
    return unnamed[i - len(listed)] if i - len(listed) < len(unnamed) else None


def option_named(said: str, node: dict, values) -> str | None:
    """The option of a row `said` names exactly (norm(), a lookalike letter mended, a row's "#n" aside: nth): as the
    row's own setting labels it (`values`, [[value, label]]), else as the menu tree lists it (the row's "opts"); None
    when it names none."""
    seg = norm(nth(said)[0].translate(LOOKALIKES))
    if not seg:
        return None
    for lab in [str(v[1]) for v in values or [] if isinstance(v, (list, tuple)) and len(v) > 1] + [str(o) for o in node["opts"] or []]:
        if norm(lab.translate(LOOKALIKES)) == seg:
            return lab
    return None


def option_page(m: "Tree", tab: str, path: str, values_of) -> tuple | None:
    """(the row, the option, the labels past it) when a path names an option of a row and then steps below it into
    the page that option opens ("Picture Profile > PP2 > Black Gamma > Level": the option PP2 of Picture Profile,
    then the page's Black Gamma > Level): the row reached from one of the tab's top rows (locate, never by a label met
    anywhere), the next label an option of that row (option_named; `values_of(row)`, the row's own setting's values),
    and only " > " steps after it. The shortest such row is taken; None when the path names none."""
    st = steps(path)
    for whole in (False, True):
        segs = m.segments(path, tab, whole)
        for i in range(1, len(segs) - 1):
            node, used = m.locate(tab, segs[:i], anywhere=False)
            if node is None or used != i:
                continue
            opt = option_named(segs[i], node, values_of(node))
            if opt and all(how == ">" for how, _ in st[len(st) - len(segs) + i + 1:]):
                return node, opt, segs[i + 1:]
    return None


def box_orders(lines) -> dict:
    """{(the row, the option), each norm()ed with its look-alike letters in Latin: [the option's own boxes, in the order
    the camera draws them]} from the probe lines of an option that draws a row of boxes of its own ("row", "option",
    "types": {an option of its first box: [the boxes then drawn, in order]}: kit/provers/optboxes_run.py --probe), the
    latest line of each row and option. Its rows of boxes merged: the longest first, then each other's boxes it lacks
    in their order (so neither the order the probe met them in nor the box it found held orders them), each name with
    its look-alike letters in Latin ("Tyрe" read with a Cyrillic letter is "Type")."""
    out, when = {}, {}
    for x in lines:
        if not isinstance(x, dict) or not isinstance(x.get("types"), dict):
            continue
        k = tuple(norm(str(x.get(f) or "").translate(LOOKALIKES)) for f in ("row", "option"))
        t = x.get("t") if isinstance(x.get("t"), (int, float)) else 0
        if not all(k) or t < when.get(k, t):
            continue
        rows = [[str(b).translate(LOOKALIKES) for b in seq if str(b).strip()] for seq in x["types"].values()
                if isinstance(seq, list)]
        order = []
        for r in sorted(rows, key=lambda r: (-len(r), [norm(b) for b in r])):
            for b in r:
                if norm(b) not in {norm(o) for o in order}:
                    order.append(b)
        out[k], when[k] = order, t
    return out


def page_orders(doc) -> dict:
    """{(the row, the option), keyed as box_orders keys them: [the first rows of the page the option opens, in the
    order the definition's places give them (row_at)]}: the order a write placed them in (a probe's, box_orders, on the
    computer that holds it), kept where no probe is (a run elsewhere, the tests), so placing again changes nothing."""
    got = collections.defaultdict(dict)
    for s in doc.get("settings") or []:
        r, at, opt = s.get("row") or [], s.get("row_at") or [], s.get("under_option")
        if not isinstance(opt, str) or len(at) != len(r) or opt not in r[1:-1]:
            continue
        i = r.index(opt, 1)
        k = (norm(str(r[i - 1]).translate(LOOKALIKES)), norm(opt.translate(LOOKALIKES)))
        got[k].setdefault(norm(str(r[i + 1])), (at[i + 1], str(r[i + 1])))
    return {k: [lab for _, lab in sorted(v.values(), key=lambda x: (x[0], x[1]))] for k, v in got.items()}


def page_shape(m: "Tree", node: dict, options: set, shapes: dict, first: str) -> dict:
    """The page an option of a row opens where the menu tree has no child named as that option with rows under it,
    one shape for them all (each option's page has the same rows): the row's
    child the menu tree names as one of its options (`options`, norm()ed; the walk opened one, PP1), else a page made
    under the row named as the first option a path opened (`first`), its rows grown from the paths (Tree.grow)."""
    if node["id"] not in shapes:
        shapes[node["id"]] = next((k for k in node["kids"] if norm(k["l"]) in options and k["kids"]), None) \
            or m.grow(node, [first])
    return shapes[node["id"]]


def proof_paths(s) -> list:
    """A setting's proof paths (proved.menu, the mapper's evidence), as a list."""
    m = (s.get("proved") or {}).get("menu") or []
    return [m] if isinstance(m, str) else list(m)


def with_hand(hand: dict):
    """The paths settings() and by_menu() place a setting by: its rows given by hand (`hand`, {key: [row paths]}, the
    camera's HAND_PLACES table: a record a row's own function writes, or a row the walk can never read, seen on the
    camera) in place of its proof paths, else its proof paths (proof_paths)."""
    return lambda s: list(hand[s["key"]]) if s.get("key") in hand else proof_paths(s)


def menu_modes_of(doc: dict) -> dict:
    """{(a setting's key, a row's labels): {mode}}: the shooting modes the camera's own files gave the setting's proofs
    of that row whose context names none, as the writer keeps them in each proof's evidence ("menu_modes": {the row,
    its labels " > " between: [modes]}, writer/proofs.with_menu_modes; never public: camkit.definitions.lean_proof).
    with_modes takes them, so a definition is placed alike with or without the runs on the computer. {} where no
    proof has any (a definition read without its evidence)."""
    out = {}
    for s in doc.get("settings") or []:
        for row, ms in ((s.get("proved") or {}).get("menu_modes") or {}).items():
            out[(s.get("key"), tuple(split(row)))] = set(ms)
    return out


def with_modes(paths_of, modes: dict | None, every=()):
    """The paths `paths_of` gives a setting, each whose context names no mode given the shooting modes its proofs were
    made in by the camera's own files (`modes`: {(key, the row's labels): {mode}}, menu_modes_of, the setting's own
    key): the path as it is where one was the top-level menu's (TOP_MODE), and the path with "[<mode> mode]" for each
    other mode; a path whose lookup holds no mode (every silent proof of it lost its base download) marked NO_MODE,
    which adds no menu by its mode, not even the Still menu's, and still places its setting as a path with no context
    does; a path the lookup does not know stays as it is. `every`: the modes a context may name (the tree's menus and
    the camera menus'), beside those of the lookup. `paths_of` itself where there is no lookup."""
    if not modes:
        return paths_of
    every = {TOP_MODE} | set(every) | {m for ms in modes.values() for m in ms}
    normed = {(k, tuple(norm(x) for x in labels)): ms for (k, labels), ms in modes.items()}

    def paths(s):
        out = []
        for p in paths_of(s):
            labels = tuple(norm(x) for x in split(p))
            got = None if mode_of(p, sorted(every)) else normed.get((s.get("key"), labels))
            if got is not None and not got:
                out.append(f"{p} [{NO_MODE}]")          # every silent proof of it lost its base download: no mode
                continue
            if not (got or set()) - {TOP_MODE}:
                out.append(p)
                continue
            out += ([p] if TOP_MODE in got else []) + [f"{p} [{m} mode]" for m in sorted(got - {TOP_MODE})]
        return out
    return paths


def placing_paths(doc: dict, tree: dict, hand: dict = None, menus=()):
    """The paths a setting is placed by, one rule for the writer (writer.fromdata.places) and the proof viewer: its rows
    given by hand (`hand`: HAND_PLACES, {key: [row paths]}, with_hand) in place of its proof paths, each path whose
    context names no mode given the modes the camera's own files gave it (with_modes, menu_modes_of the definition's
    evidence), the modes a context may name being the menu tree's and the camera menus' (`menus`: the MENUS table)."""
    every = set(menu_modes(tree)) | {m for menu in menus or () for m in menu.get("modes") or ()}
    return with_modes(with_hand(hand or {}), menu_modes_of(doc), every)


def shown_in(s, m: "Tree", tab: str, g: dict, g_tree: str, groups: dict, t: "Tree") -> str:
    """The definition's name for the camera group `g` (of the menu `m`, named `g_tree` there) that holds a setting's
    row: its own group's (the head of "Shutter/Silent › Target Function Settings") when that is the one, else a group
    of the tab named so (or read with an icon), else the tree's. `groups`: tab -> the definition's groups; `t`: the
    Stills menu's Tree, whose Place holds the definition's menu list."""
    head = (s.get("group") or "").split(" › ")[0]
    if m.group_of(tab, head) is g or head in (g["name"], g_tree):
        return head
    have = groups[tab] | set(t.place.groups.get(tab, ()))
    for c in (g["name"], g_tree):
        if c in have:
            return c
    hits = sorted({c for c in have if norm(c) and norm(c) in (norm(g["name"]), norm(g_tree), norm(g_tree)[1:])})
    return hits[0] if len(hits) == 1 else g["name"]


def settings(doc, tree, boxes=None, paths_of=None, guide=None) -> dict:
    """Each setting's place on the camera: {key: {"row": [labels from its camera group's top row down], "row_at": [the
    top row's number in its tab (merge_tops), then each row's among its siblings], "under_option": the option of the
    row's own setting it is the choice for, "row_group": the definition's name for the camera group whose page holds
    the row, "row_tab": the tab whose menu holds it, "row_mode": the shooting mode whose menu holds it}} ("under_option"
    only when it is one, "row_tab" only when the tab is not the setting's own, "row_group" only when the group is not
    the setting's own, "row_mode" only for a row the Stills menu does not have). `paths_of`: the paths a setting is
    placed by, its proof paths unless it says otherwise (with_hand: its rows given by hand).

    A setting hangs on the row its proof paths lead to in the Stills menu, in whichever group of its tab the row is
    (a screen the definition keeps as a group of its own, Fn Menu or Recall Custom hold 1, sits on its row: Fn Menu
    Settings, Reg. Custom Shoot Set); else, by the paths its context says were proved in a mode ("[Movie mode]"), on
    that mode's row; else, by a path with no context at all, on a row only a mode's menu has, in a tab the Stills
    menu has; else, the same way, on a row in another tab (reach()).
    Where the tree does not know the rows under the row a path reaches (a submenu never walked, a mode's row read
    off its page scan alone), the rest of the path's submenu steps are the rows, in the order the definition lists
    the settings proved through them. A path that names the row's option by its place in the list (INDEXED: "White
    Balance / grid 1", "Creative Look / panel 12 / Shadows") puts the setting under that option (indexed_option).

    A path that names an option of a row and steps below it (option_page: "Picture Profile > PP2 > Black Gamma >
    Level") puts the setting on the page that option opens: "row" is the row's labels, the option, then the page's
    rows down to the setting's; "row_at" the row's, then the option's index, then each page row's among its siblings,
    so one key orders them all; "under_option" the option; "row_group" and "row_tab" as for the row, but the page is
    the setting's own group, kept (a profile's parameters stay in "Picture Profile PP2", never moved to Color/Tone).
    The option's own page is the row's child named as it, where the tree has one with rows (PP1's); else every
    option's page has one shape (page_shape), so a page the walk opened once places the rows of all. Where the option
    draws a row of boxes of its own and a probe read their order (`boxes`, box_orders), the page's rows the tree does
    not know come in that order (Zebra Level > Custom 1's Type first), not in the order the definition lists the
    settings; with no probe here, in the order the definition's places already give them
    (page_orders), so a page placed from a probe once stays so. A setting the
    tree's own rows place past the row already (a child row named as an option, with rows of its own: Recognition
    Target > Animal > Recognition Part) keeps that place.
    The option's index is the setting's column in its family (its group's place among the family's groups, PP2 at 1)
    for a family's setting, else the option's place among the row's own setting's labels (else the tree's options).
    A family's setting no path places takes the place of its record's copy in another column (the same area and id)
    that one places, under the option its own group names where the copy's group ends with the copy's option, when
    the row offers that option (its own setting's labels, else the tree's options); a column whose option the row
    never offers (PP7-PP9 on the a1 II) stays unplaced. The families' other settings are not placed, nor those whose
    paths reach no row."""
    t = Tree(doc, tree)
    modes = mode_trees(doc, tree)
    number = merge_tops(t, modes, guide)
    fams = [f["prefix"] for f in (doc.get("camera") or {}).get("families", []) if f.get("prefix")]
    groups = collections.defaultdict(set)          # tab -> the definition's groups
    for s in doc["settings"]:
        groups[s.get("tab") or "Other"].add(s.get("group") or "")
    leaves = leaf_rows([t] + [m for _, m in modes])

    paths_of = paths_of or proof_paths

    def menus(s) -> list:
        m = paths_of(s)
        if any((s.get("group") or "").startswith(p) for p in fams):
            return [x for x in m if INDEXED.search(x)]           # a family's setting: by an indexed path only
        return m

    def group_shown(s, m, tab, g, g_tree) -> str:
        return shown_in(s, m, tab, g, g_tree, groups, t)

    hung, near = {}, {}            # key -> (the menu, the row it hangs on), and the camera group its proof went through
    for s in doc["settings"]:
        tab, group = s.get("tab") or "Other", s.get("group") or ""
        if any(group.startswith(p) for p in fams) and not menus(s):
            continue
        near[s["key"]] = t.place.of(s, paths_of(s))["cg"]
        m, node = grown(t, modes, leaves, menus(s), tab, near[s["key"]], s.get("name") or "")
        if node:
            hung[s["key"]] = (m, node)
    order_grown_children(t, modes)
    past = {}                      # key -> what each path to its row names past the row, as read (None: the row itself)
    for s in doc["settings"]:
        k = s["key"]
        if k in hung:
            m, node = hung[k]
            tab = m.where[node["id"]][0][0]          # the row's tab, another than the setting's for a row there
            past[k] = {m.leftover(tab, p, node, near[k]) for p in menus(s) if m.leads(tab, p, node, near[k])}
    own = {}                       # a row's id -> its own setting: named as the row and proved on the row itself, the first
    for s in doc["settings"]:
        _, node = hung.get(s["key"], (None, None))
        if node and node["id"] not in own and norm(s.get("name")) == norm(node["l"]) and (None in past[s["key"]] or not past[s["key"]]):
            own[node["id"]] = s
    pages, shapes = {}, {}         # key -> its place on an option's page (option_page); a row's id -> its page shape
    offered = {}                   # key -> the options its row offers (norm()ed: its own setting's labels, the tree's)
    columns = {}                   # a family's group -> its column (its place among the family's groups)
    for p in fams:
        mine = sorted(dict.fromkeys(s["group"] for s in doc["settings"] if (s.get("group") or "").startswith(p)),
                      key=lambda g: min(x.get("order", 0) for x in doc["settings"] if x.get("group") == g))
        columns.update({g: i for i, g in enumerate(mine) if g not in columns})
    values_of = lambda node: (own.get(node["id"]) or {}).get("values")          # noqa: E731
    drawn = {**page_orders(doc), **(boxes or {})}          # a page's rows as placed before, else as a probe read them
    mode_names = [n for n, _ in modes]

    def _fit(m, x, p):
        got = option_page(m, x, p, values_of)
        if not got:
            return None
        # A path tagged for another mode whose option is absent from Stills' walked row belongs to that mode's row.
        if m is t and mode_of(p, mode_names) and got[0]["opts"] and \
                norm(got[1].translate(LOOKALIKES)) not in {norm(str(o).translate(LOOKALIKES)) for o in got[0]["opts"]}:
            return None
        return got

    for s in doc["settings"]:
        tab, paths = s.get("tab") or "Other", paths_of(s)
        said = [mode_of(p, mode_names) for p in paths]
        tries = [(t, x, paths) for x in [tab] + [o for o in t.by_tab if o != tab]] + \
            [(m, x, [p for p, w in zip(paths, said, strict=True) if w == mode]) for mode, m in modes for x in [tab] + [o for o in m.by_tab if o != tab]]
        hit = next(((m, x, got) for m, x, ps in tries for p in ps if (got := _fit(m, x, p))), None)
        if not hit or (s["key"] in hung and (
                (hung[s["key"]][0] is hit[0] and hung[s["key"]][1] is not hit[2][0]) or
                len(hung[s["key"]][0].where[hung[s["key"]][1]["id"]][1]) > len(hit[0].where[hit[2][0]["id"]][1]))):
            continue               # none, or the tree's own rows already place it past the row (Recognition Target)
        m, rtab, (node, opt, rest) = hit
        vals = values_of(node) or []
        # the row's own setting's values in its order, else the tree's options turned to start at their first label,
        # never from where the walk's reading began (from_first)
        names = [str(v[1]) for v in vals if isinstance(v, (list, tuple)) and len(v) > 1] or from_first(node["opts"])
        shape = next((k for k in node["kids"] if norm(k["l"]) == norm(opt) and k["kids"]), None) or \
            page_shape(m, node, {norm(x) for x in names + [str(o) for o in node["opts"]]}, shapes, opt)
        for box in drawn.get((norm(node["l"].translate(LOOKALIKES)), norm(opt.translate(LOOKALIKES))), []):
            m.grow(shape, [box])             # the page's rows in their order (drawn) before any setting grows one
        deep = m.grow(shape, rest)
        (_, g, g_tree), labels, at = m.where[node["id"]]
        if s.get("group") in columns:
            index = columns[s["group"]]
        else:
            index = next((i for i, x in enumerate(names) if norm(x) == norm(opt)), len(names))
            # Skip over any family columns (e.g. skipped PP7-PP9) placed at higher indices before this option.
            prior = [(k, columns[g_col]) for k, x in enumerate(names[:index])
                     for g_col in columns if norm(g_col) == norm(node["l"]) + norm(x)]
            if prior:
                last_k, last_col = max(prior, key=lambda pair: pair[1])
                index = max(index, last_col + (index - last_k))
        place = {"row": labels + [opt] + m.where[deep["id"]][1][len(labels) + 1:],
                 "row_at": [number.get((m.mode, rtab, at[0]), at[0])] + at[1:] + [index] + m.where[deep["id"]][2][len(at) + 1:],
                 "under_option": opt}
        if rtab != tab:
            place["row_tab"] = rtab
        shown = group_shown(s, m, rtab, g, g_tree)
        if rtab != tab and shown != (s.get("group") or ""):
            place["row_group"] = shown
        if m.mode:
            place["row_mode"] = m.mode
        pages[s["key"]] = place
        offered[s["key"]] = {norm(x) for x in names + [str(o) for o in node["opts"]]}
    by_record = collections.defaultdict(list)          # (area, id) -> the family settings placed on an option's page
    for s in doc["settings"]:
        if s["key"] in pages and s.get("group") in columns:
            by_record[(s.get("area"), s.get("id"))].append(s)
    for s in doc["settings"]:
        g = s.get("group") or ""
        if s["key"] in pages or s["key"] in hung or g not in columns:
            continue
        for c in by_record.get((s.get("area"), s.get("id")), []):
            cp, cg = pages[c["key"]], c["group"]
            head = cg[:-len(cp["under_option"])]
            if cg.endswith(cp["under_option"]) and g.startswith(head) and g != head and g.startswith(next(p for p in fams if cg.startswith(p))):
                opt, i = g[len(head):], cp["row"].index(cp["under_option"])
                if norm(opt) not in offered[c["key"]]:
                    break          # a column whose option the row never offers (PP7 on the a1 II): unplaced
                pages[s["key"]] = {**cp, "row": cp["row"][:i] + [opt] + cp["row"][i + 1:],
                                   "row_at": cp["row_at"][:i] + [columns[g]] + cp["row_at"][i + 1:], "under_option": opt}
                break
    out = dict(pages)
    for s in doc["settings"]:
        if s["key"] not in hung or s["key"] in pages:
            continue
        m, node = hung[s["key"]]
        (tab, g, g_tree), labels, at = m.where[node["id"]]
        place = {"row": labels, "row_at": [number.get((m.mode, tab, at[0]), at[0])] + at[1:]}
        mine = own.get(node["id"])
        if mine is not None and mine is not s:
            # the option every path to this row names past it, as the row's own setting labels it; none when a
            # path names none (the record is the row's too: Drive Mode's third record) or they name different ones
            said = {option_label(left, mine.get("values")) if left else None for left in past[s["key"]]}
            by_place = {indexed_option(p, node["opts"], mine.get("values")) for p in menus(s) if INDEXED.search(p)}
            if by_place:
                said = by_place
            if len(said) == 1 and None not in said:
                place["under_option"] = said.pop()
        if tab != (s.get("tab") or "Other"):
            place["row_tab"] = tab
        shown = group_shown(s, m, tab, g, g_tree)
        if shown != (s.get("group") or ""):
            place["row_group"] = shown
        if m.mode:
            place["row_mode"] = m.mode
        out[s["key"]] = place
    return out


# ---------------------------------------------------------------- each camera menu's own places (camera.menus)

TOP_MODE = "Stills"          # the shooting mode whose menu the tree's top-level "tabs" hold (kit/page_scan.py --mode
                             # Stills; schemas/menu-tree.schema.json: "The Stills menu")
PLACE_FIELDS = ("row", "row_at", "row_tab", "row_group", "under_option")          # a place, as a menu's differs


def menu_modes(tree) -> dict:
    """{a shooting mode the tree holds a menu of: that menu's key in placement's numbering (None for the top-level
    menu, TOP_MODE; the mode's name for each of "modes")}."""
    return {TOP_MODE: None, **{m["mode"]: m["mode"] for m in tree.get("modes") or [] if m.get("mode")}}


def menus_refusal(tree, menus: list) -> str | None:
    """Why the camera's menus (MENUS' entries) and its menu tree cannot be read together, in one sentence, or None: no
    menu holds the tree's top-level menu (TOP_MODE: its "tabs"), or a menu's modes match none of the tree's menus
    (menu_modes): MENUS names its modes as the camera file does, and kit/tools/menu_tree.py --mode names the tree's
    menus so; a name that matches nothing would give a menu that silently holds nothing."""
    have = list(menu_modes(tree))
    said = ", ".join(repr(m) for m in have)
    if not any(TOP_MODE in (m.get("modes") or []) for m in menus):
        return (f"no menu of MENUS holds the menu tree's top-level menu, the {TOP_MODE!r} mode's (the tree's menus: {said}; "
                f"MENUS' modes: {', '.join(repr(x) for m in menus for x in m.get('modes') or [])})")
    for m in menus:
        if not set(m.get("modes") or []) & set(have):
            return (f"MENUS' {m.get('name')!r} names the modes {', '.join(repr(x) for x in m.get('modes') or [])}, none of "
                    f"which the menu tree holds a menu of (the tree's menus: {said})")
    return None


# the crawl's outcome where Right on a row changed nothing (camkit.crawl.visit_row), which kit/tools/menu_tree.py keeps as
# the row's reason, state "unhandled": the row draws no ›, so it opens nothing in that menu (the S&Q menu's Recognition
# Target targets, kit2_crawl_sq_1120 frames 00914, 00929, 00948)
OPENS_NOTHING = "no response to Right"


def opens_nothing(node: dict) -> bool:
    """Whether a row of the tree (a Tree node) opens nothing in its menu: its walk's Right changed nothing
    (OPENS_NOTHING), so no row stands below it there."""
    return node.get("st") == "unhandled" and node.get("why") == OPENS_NOTHING and not node.get("kids")


def fewer_menus(doc, tree, menus: list, placed: dict, opened: list = None, guide: list = None) -> list:
    """[(key, tab, the top row's label, [the menus it lacks])] of every placed setting (`placed`: settings() with
    by_menu's row_menus, as writer.fromdata.places gives them; no copy) listed in fewer camera menus than the menus
    whose own tree holds its top row (the same top row by the merged numbering and its label), where that menu never
    read the rows down to the setting's (a menu that read them and has no such row lacks it truly: Breathing Comp. in
    the Still menu; so does one whose row on the way opens nothing there, opens_nothing: the S&Q menu's Recognition
    Target targets, which hold no rows of their own), and where no other record of the same row and option is listed in
    it (records of one row kept to their own modes' menus, the Help Guide's SteadyShot twins: the row is there, by its
    own record): the work a mapping has left, a row crawled or proved in those menus' modes (a mapping is not done while
    there is any). `opened`, when given, gets (key, tab, the top row's label, [the menus]) of each setting left out of a
    menu's count only because a row on its way opens nothing there, one crawl's reading, which the print says apart."""

    def unread(node, labels):
        """True: the rows under a row on the way never read; "opens nothing": one opens nothing; False: read."""
        for label in labels[1:]:
            if not node["kids"]:
                return "opens nothing" if opens_nothing(node) else True
            node = next((k for k in node["kids"] if norm(k["l"]) == norm(label)), None)
            if node is None:
                return False                 # read, and no such row
        return False
    t = Tree(doc, tree)
    modes = mode_trees(doc, tree)
    number = merge_tops(t, modes, guide)
    trees = {None: t, **dict(modes)}
    tops = {}
    for menu in menus:
        key = menu_of(menu, tree)
        if key is not False:
            tops[menu["name"]] = _nodes_at(trees[key], key, number)
    out, listed = [], collections.defaultdict(set)          # (tab, row, row_at, option) -> the menus that list it
    for s in doc["settings"]:
        p = placed.get(s["key"]) or {}
        if p.get("row") and not s.get("copy_of"):
            at = (p.get("row_tab") or s.get("tab") or "Other", tuple(p["row"]), tuple(p["row_at"]), p.get("under_option"))
            listed[at] |= set(p.get("row_menus") or ())
    for s in doc["settings"]:
        p = placed.get(s["key"]) or {}
        if s.get("copy_of") or not p.get("row") or "row_menus" not in p:
            continue
        tab = p.get("row_tab") or s.get("tab") or "Other"
        here = listed[(tab, tuple(p["row"]), tuple(p["row_at"]), p.get("under_option"))]
        lack, nothing = [], []
        for m in menus:
            node = (tops.get(m["name"]) or {}).get((tab, p["row_at"][0]))
            if m["name"] in here or node is None or norm(node["l"]) != norm(p["row"][0]):
                continue
            got = True if len(p["row"]) == 1 else unread(node, p["row"])
            if got == "opens nothing":
                nothing.append(m["name"])
            elif got:
                lack.append(m["name"])
        if lack:
            out.append((s["key"], tab, p["row"][0], lack))
        if nothing and opened is not None:
            opened.append((s["key"], tab, p["row"][0], nothing))
    return out


def twin_group(m: "Tree", tab: str, label: str):
    """The name of the group that holds the row a top-row label names in menu `m` ("label#n": the n-th of the tab's top
    rows that bear it, every group's, as locate counts them; bare: the first), where two or more of the tab's top rows
    bear it; None where one row or none does, or no n-th one stands there. A path that names that group (a ROW_ICONS
    entry, a HAND_PLACES row) is checked against it, so a page order a later scan changes fails loudly instead of
    naming another row of that label quietly."""
    t = m.by_tab.get(tab)
    base, n = nth(label)
    tops = [g["name"] for g in (t or {}).get("groups") or [] for x in g["rows"] if norm(x["l"]) == norm(base)]
    return tops[n or 0] if len(tops) > 1 and (n or 0) < len(tops) else None


def hand_group_problems(doc, tree, hand: dict) -> list:
    """What is wrong, one line each, with the HAND_PLACES rows (`hand`: {key: [row paths]}) that name their top row's
    group ("Setup > Operation Customize > Custom Key/Dial Set.#1", the tab, the group, then the labels): in a menu of the
    tree whose tab has that group, the row the path's top label names (twin_group: two or more of the tab's top rows
    bear it) stands in another group, so the page order changed and the path would name another row of that label."""
    menus = [(None, Tree(doc, tree))] + mode_trees(doc, tree) if hand else []
    out = []
    for k, paths in (hand or {}).items():
        for path in paths:
            parts = [x.strip() for x in path.split(" > ")]
            if len(parts) < 3:
                continue
            tab, group, label = parts[:3]
            for name, m in menus:
                if norm(group) not in {norm(g["name"]) for g in (m.by_tab.get(tab) or {}).get("groups") or []}:
                    continue
                got = twin_group(m, tab, label)
                if got is not None and norm(got) != norm(group):
                    out.append(f"{k}: its row {path!r} names the group {group!r}, but in the {name or 'Stills'} menu that "
                               f"row stands in {got!r}")
    return out


def icon_words(m: "Tree", icons: dict) -> dict:
    """{a row's node id: (the ROW_ICONS entry, the words its icon means)} for the rows of menu `m` the camera tells
    apart by an icon alone: of the rows that bear one label among a tab's top rows (every group's) or under one row,
    each the ROW_ICONS table (`icons`) names by its path: its tab, the group of its top row, then its labels from the top
    row down, " > " between, the n-th of a label written "label#n" (the first bare, or "#0"), as nth reads a path and
    locate counts a tab's top rows. A top row whose group is not the one the entry names is not named (twin_group: a
    page order changed), nor is a row no other row of its label stands beside (two rows reading alike is the table's
    one use)."""
    want = {}
    for k, w in (icons or {}).items():
        tab, group, *labels = [x.strip() for x in k.split(" > ")]
        want[(tab, norm(group), tuple((norm(nth(x)[0]), nth(x)[1] or 0) for x in labels))] = (k, w)
    out = {}

    def walk(tab, group, rows, above):
        counts, seen = collections.Counter(norm(x["l"]) for x in rows), collections.Counter()
        for x in rows:
            n = seen[norm(x["l"])]
            seen[norm(x["l"])] += 1
            here = above + ((norm(x["l"]), n),)
            if counts[norm(x["l"])] > 1 and (tab, group, here) in want:
                out[x["id"]] = want[(tab, group, here)]
            walk(tab, group, x["kids"], here)
    for tb in m.tabs:
        tops = [(g, x) for g in tb["groups"] for x in g["rows"]]
        counts, seen = collections.Counter(norm(x["l"]) for _, x in tops), collections.Counter()
        for g, x in tops:
            n = seen[norm(x["l"])]
            seen[norm(x["l"])] += 1
            here = ((norm(x["l"]), n),)
            if counts[norm(x["l"])] > 1 and (tb["tab"], norm(g["name"]), here) in want:
                out[x["id"]] = want[(tb["tab"], norm(g["name"]), here)]
            walk(tb["tab"], norm(g["name"]), x["kids"], here)
    return out


def with_icons(doc, tree, places: dict, icons: dict, menus: list = (), guide: list = None) -> list:
    """Each place in `places` ({key: {"row", "row_at"[, "row_tab"][, "row_mode"][, "row_places"]}}, settings()' and
    by_menu's, changed in place) with "row_icons" where a row on its way is one the camera tells apart from a row of the
    same label beside it by its icon alone (icon_words): beside "row", one item a level, the icon's words or None,
    present only where one level has words, in its own place and in each of its row_places entries that gives its own
    row (`menus`: the camera menus, camera.menus' entries). "row" keeps the camera's own labels, so every reader that
    matches a setting's row to the camera's rows reads it as before; the editor draws "label (words)" from the two. A row
    is found in the menu the place was found in, by the merged numbering of its top row, then each row's own index
    there; a row grown from a path, which that menu does not hold, ends the walk. Called once every place is found and
    every menu looked up. Returns the table's entries that named no such row in any menu: a refusal's matter."""
    if not icons:
        return []
    t = Tree(doc, tree)
    modes = mode_trees(doc, tree)
    number = merge_tops(t, modes, guide)
    trees = {None: t, **dict(modes)}
    words = {key: icon_words(m, icons) for key, m in trees.items()}
    nodes = {key: _nodes_at(m, key, number) for key, m in trees.items()}
    by_key = {s["key"]: s for s in doc["settings"]}

    def iconed(place, key, tab):
        node = nodes.get(key, {}).get((tab, (place.get("row_at") or [None])[0]))
        said = [None] * len(place.get("row") or [])
        for i, label in enumerate(place.get("row") or []):
            if i:
                kids, at = node["kids"], place["row_at"][i] if i < len(place["row_at"]) else None
                node = kids[at] if isinstance(at, int) and 0 <= at < len(kids) else None
            if node is None or norm(node["l"]) != norm(label):
                break
            if node["id"] in words.get(key, {}):
                said[i] = words[key][node["id"]][1]
        place.pop("row_icons", None)
        if any(said):
            place["row_icons"] = said
    for k, place in places.items():
        s = by_key.get(k) or {}
        tab = place.get("row_tab") or s.get("tab") or "Other"
        if place.get("row"):
            iconed(place, place.get("row_mode"), tab)
        for menu, there in (place.get("row_places") or {}).items():
            key = next((menu_of(m, tree) for m in menus or () if m.get("name") == menu), None)
            if there.get("row") and key is not False:
                iconed(there, key, there.get("row_tab") or tab)
    named = {entry for key in words for entry, _ in words[key].values()}
    return [k for k in icons if k not in named]


def menu_of(menu: dict, tree) -> object:
    """The key of the tree's menu a camera menu (camera.menus' entry) is drawn from: the first of its modes the tree holds
    a menu of (menu_modes); False when the tree holds none of its modes (the menu then holds no setting)."""
    have = menu_modes(tree)
    return next((have[m] for m in menu.get("modes") or [] if m in have), False)


def _nodes_at(m: "Tree", key, number: dict) -> dict:
    """{(tab, the top row's number in the merged numbering): the row} of the menu `m` (its key in the numbering)."""
    out = {}
    for tb in m.tabs:
        for g in tb["groups"]:
            for node in g["rows"]:
                at = m.where[node["id"]][2]
                n = number.get((key, tb["tab"], at[0]))
                if n is not None:
                    out[(tb["tab"], n)] = node
    return out


def _options_at(doc) -> dict:
    """{(tab, the owner row's labels norm()ed): the options (norm()ed) settings sit under on the pages they open}, from
    the places the definition is being given (page_orders' rule: an option named inside a setting's row)."""
    out = collections.defaultdict(set)
    for s in doc["settings"]:
        r, opt = s.get("row") or [], s.get("under_option")
        if isinstance(opt, str) and opt in r[1:-1]:
            i = r.index(opt, 1)
            out[(s.get("row_tab") or s.get("tab"), tuple(norm(x) for x in r[:i]))].add(norm(opt))
    return out


def turned(a: list, b: list) -> bool:
    """Whether the labels `a` are `b`'s turned round, in another order (a list a walk read from the row the camera
    held, wrapping round: Human ... Airplane, Auto where another walk read Auto first)."""
    return len(a) == len(b) and a != b and any(a == b[k:] + b[:k] for k in range(1, len(b)))


def option_names(node: dict, label: str) -> bool:
    """Whether a row the walk read as a list or checklist (its "opts", no rows read below it) has one option naming
    `label`: one option named so exactly, else exactly one named so as the camera draws it, where the tree has the
    evidence that its leading token is an icon's letters ("drawn": another reading of that same option gave the label
    without it, kit/tools/menu_tree.py's drawn_options: "W Rating", which the vision reader read "Rating", names
    Rating). A token is never taken for an icon by its length alone ("Shot Mark" names no "Mark", "Rear Dial" no
    "Dial"), and two options that both name it so name it no better than none: no guess."""
    opts = [str(o) for o in node.get("opts") or []]
    if node.get("kids") or not opts:
        return False
    exact = sum(norm(o) == norm(label) for o in opts)
    if exact:
        return exact == 1
    drawn = node.get("drawn") or {}
    return sum(norm(drawn.get(o, "")) == norm(label) for o in opts) == 1


def looked_up(m: "Tree", nodes: dict, s, place: dict, groups: dict, t: "Tree", options: dict,
              own: dict | None = None) -> dict | None:
    """The setting's place (`place`, the definition's) in another menu `m`, where `m`'s own rows hold it: the same top
    row (the one the merged numbering gives the same number, merge_tops), then each label of the row among the rows `m`
    read under it (of rows bearing one label, the one at the same place, else the one written alike), the page an
    option opens as `m` holds it (its row named as that option, or as another option settings sit under there, with
    rows under it). None where `m` lacks the top row, read the rows under one and the label is not among them, or never
    read them (by_menu then places it by that menu's own proofs, or not at all). Below a row the setting's own menu read
    no rows under (its place grown from its proofs, in the definition's order), the setting keeps its own place in `m`
    too: another menu's order there, turned or not, is never written as its place. At the place's last level, a row `m`
    read as a list or checklist with no rows below it holds the setting where one of its options names the label
    (option_names: Movie's Playback Filter Condition, a checklist of the items the Stills menu holds as rows), at the
    setting's own place. `own`: the top row in
    the setting's own menu; where `m`'s rows under a row are its own menu's rows turned round (turned: read from the row
    the camera held), the setting keeps its own place among them, so no place rests on where the camera stood."""
    labels, at, opt = place["row"], place["row_at"], place.get("under_option")
    tab = place.get("row_tab") or s.get("tab") or "Other"
    node = nodes.get((tab, at[0]))
    if node is None or norm(node["l"]) != norm(labels[0]):
        return None
    top, idx = node, [at[0]]
    page = isinstance(opt, str) and opt in labels[1:-1]
    mine = own if own is not None and norm(own["l"]) == norm(labels[0]) else None
    unread = False                       # the own menu read no rows at some level above: its place is the definition's
    for i in range(1, len(labels)):
        kids = node["kids"]
        theirs = mine["kids"] if mine is not None else None
        unread = unread or (theirs is not None and not theirs)
        mine = theirs[at[i]] if theirs is not None and at[i] < len(theirs) else None
        if page and i == labels.index(opt, 1):
            names = options.get((tab, tuple(norm(x) for x in labels[:i])), set()) | {norm(opt)}
            shape = next((k for k in kids if norm(k["l"]) == norm(opt) and k["kids"]), None) or \
                next((k for k in kids if norm(k["l"]) in names and k["kids"]), None)
            if shape is None:
                return None
            node = shape
            idx.append(at[i])
            continue
        same = [k for k in kids if norm(k["l"]) == norm(labels[i])] or \
            [k for k in kids if _cut_short(k["l"], labels[i])][:1]
        if not same and i == len(labels) - 1 and option_names(node, labels[i]):
            idx.append(at[i])                # an option of the list this menu read names the row: the setting's own place
            break
        if not same:
            return None
        pick = kids[at[i]] if len(same) > 1 and at[i] < len(kids) and kids[at[i]] in same else \
            next((k for k in same if strict(k["l"]) == strict(labels[i])), same[0])
        keep = unread or (theirs is not None and turned([norm(k["l"]) for k in kids], [norm(k["l"]) for k in theirs])
                          and mine is not None and norm(mine["l"]) == norm(pick["l"]))
        idx.append(at[i] if keep else kids.index(pick))
        node = pick
    out = {"row": list(labels), "row_at": idx}
    if opt is not None:
        out["under_option"] = opt
    (_, g, g_tree), _, _ = m.where[top["id"]]
    if tab != (s.get("tab") or "Other"):
        out["row_tab"] = tab
    shown = shown_in(s, m, tab, g, g_tree, groups, t)
    if shown != (s.get("group") or "") and (not page or tab != (s.get("tab") or "Other")):
        out["row_group"] = shown
    return out


CUT = 16                     # letters and digits a label read cut short keeps at least (_cut_short)


def _cut_short(a: str, b: str) -> bool:
    """Two labels of one row, one read cut short ("Operation in Vertical Orientati"): one's letters and digits begin
    the other's, the shorter keeping at least CUT of them."""
    x, y = sorted((norm(a), norm(b)), key=len)
    return len(x) >= CUT and x != y and y.startswith(x)


def read_depth(m: "Tree", nodes: dict, s, place: dict, options: dict) -> int:
    """How many of the place's labels the menu `m`'s own rows hold, from its top row down (looked_up's way; 0 where `m`
    lacks the top row): the rows below them `m` never read."""
    for n in range(len(place["row"]), 0, -1):
        part = {**place, "row": place["row"][:n], "row_at": place["row_at"][:n]}
        if part.get("under_option") not in part["row"][1:-1] and place.get("under_option") in place["row"][1:-1]:
            part.pop("under_option", None)
        if looked_up(m, nodes, s, part, collections.defaultdict(set), m, options) is not None:
            return n
    return 0


def _names_row(path: str, place: dict) -> bool:
    """Whether a path names the place's own row: its last label before any option (" / ") is the place's last."""
    labels = []
    for how, label in steps(path):
        if how == "/":
            break
        labels.append(label)
    return bool(labels) and norm(nth(labels[-1])[0]) == norm(place["row"][-1])


def guide_items(guide: list, tab: str, label: str) -> list:
    """The Help Guide menu list's items (`guide`: {tab, group, item, modes}) for a row of the tab named `label` (the item's
    last part after ": "), with each item's modes as a set of the guide's words; only where it lists that label twice or
    more under different modes, none of them empty: the camera's own items, one per mode, on one row of the menus."""
    got = [h for h in guide or [] if h.get("tab") == tab and norm(str(h.get("item") or "").split(": ")[-1]) == norm(label)]
    sets = [frozenset(w.strip() for w in str(h.get("modes") or "").split(",") if w.strip()) for h in got]
    if len(set(sets)) < 2 or not all(sets):
        return []
    return [{**h, "words": s} for h, s in zip(got, sets, strict=True)]


def proof_modes(paths: list, place: dict, every) -> set:
    """The shooting modes a setting's proofs of its own row were made in: for each path naming the row (_names_row), the
    mode its context names, else TOP_MODE (a path whose context names no mode was proved in the top-level menu, as
    by_menu's own paths take it), so a record proved from both rows has both; {TOP_MODE} where no path names the row."""
    return {mode_of(p, sorted(every)) or TOP_MODE for p in paths if _names_row(p, place) and not no_mode_known(p)} or {TOP_MODE}


def split_by_guide(doc, top: dict, out: dict, menus: list, guide: list, paths_of, every) -> int:
    """Records that differ by mode but share one camera row (the Help Guide lists the row's label as one item per set of
    modes: the a1 II's SteadyShot, its "still image" item and its "movie, slow&quick motion" one): each record of such a
    row is kept in the menus of the one item whose modes cover the modes its proofs of the row were made in (proof_modes;
    a menu's guide words: camera.menus' "guide" in the MENUS table), its row_menus and row_places cut to them; a record no
    item, or more than one, covers keeps its menus. How many settings it cut."""
    words = {m["name"]: set(m.get("guide") or ()) for m in menus}
    modes = {m["name"]: set(m.get("modes") or ()) for m in menus}
    n = 0
    for s in doc["settings"]:
        k = s["key"]
        if k not in out or k not in top:
            continue
        place = top[k]
        items = guide_items(guide, place.get("row_tab") or s.get("tab") or "Other", place["row"][-1])
        if not items:
            continue
        mine = proof_modes(paths_of(s), place, every)
        fits = []
        for it in items:
            held = {name for name in words if words[name] & it["words"]}
            if mine <= set().union(*(modes[name] for name in held)) if held else False:
                fits.append(held)
        if len(fits) != 1:
            continue
        keep = [m for m in out[k]["row_menus"] if m in fits[0]]
        if keep and keep != out[k]["row_menus"]:
            out[k]["row_menus"] = keep
            for m in list(out[k].get("row_places") or {}):
                if m not in keep:
                    del out[k]["row_places"][m]
            if "row_places" in out[k] and not out[k]["row_places"]:
                del out[k]["row_places"]
            n += 1
    return n


def split_by_proofs(doc, top: dict, out: dict, menus: list, paths_of, every) -> int:
    """One setting kept in several records on one row (one name, one place, no copy among them: the editor's linked
    records) whose proofs of that row were made in modes no two of them share (proof_modes: Stills moved one, Movie the
    other), every menu that holds them named by one of those modes: each record is kept in the menus of its own proofs'
    modes, so their menus are apart. Records that moved together in each mode, whose proofs share a mode, or that a menu
    no proof names holds (nothing tells them apart there), keep their menus, one row: linked records' row_menus are
    equal or apart, never overlapping (a menu would show the row twice). How many settings it cut."""
    modes = {m["name"]: set(m.get("modes") or ()) for m in menus}
    groups = collections.defaultdict(list)
    for s in doc["settings"]:
        k, place = s["key"], top.get(s["key"])
        if place and k in out and not s.get("copy_of"):
            groups[(s.get("name"), tuple(place["row"]), tuple(place["row_at"]), place.get("row_mode"))].append(s)
    n = 0
    for ss in groups.values():
        if len(ss) < 2:
            continue
        sets = [proof_modes(paths_of(s), top[s["key"]], every) for s in ss]
        if any(a & b for i, a in enumerate(sets) for b in sets[i + 1:]):
            continue
        named = set().union(*sets)
        held = {m for s in ss for m in out[s["key"]]["row_menus"]}
        if any(not modes[m] & named for m in held):
            continue                     # a menu no proof names: nothing tells the records apart there
        for s, mine in zip(ss, sets, strict=True):
            keep = [m for m in out[s["key"]]["row_menus"] if modes[m] & mine]
            if keep and keep != out[s["key"]]["row_menus"]:
                out[s["key"]]["row_menus"] = keep
                for m in list(out[s["key"]].get("row_places") or {}):
                    if m not in keep:
                        del out[s["key"]]["row_places"][m]
                if "row_places" in out[s["key"]] and not out[s["key"]]["row_places"]:
                    del out[s["key"]]["row_places"]
                n += 1
    return n


def place_differs(own: dict, got: dict, s) -> dict:
    """A menu's place written as what differs from the setting's own (`own`), {} where nothing does: its row and
    row_at always (the definition's schema and the editor's reader take the pair), then row_tab, row_group,
    under_option where they differ, the setting's own tab or group given where the menu's place is in its own and the
    setting's own place is not, and "under_option": None where the setting's own place is under an option and the
    menu's is under none (a field left out keeps the setting's own, so leaving it out would keep the option)."""
    out = {}
    for f, mine in (("row_tab", s.get("tab")), ("row_group", s.get("group"))):
        if got.get(f) != own.get(f):
            out[f] = got.get(f) or mine
    if got.get("under_option") != own.get("under_option"):
        out["under_option"] = got.get("under_option")
    if out or got.get("row") != own.get("row") or got.get("row_at") != own.get("row_at"):
        out = {"row": got["row"], "row_at": got["row_at"], **out}
    return out


def by_menu(doc, tree, menus: list, boxes=None, hand=None, top=None, guide=None, modes=None) -> dict:
    """Each placed setting's camera menus (camera.menus, `menus`): {key: {"row_menus": [the menus, in their order, whose
    own rows hold its row], "row_places": {menu: its place there}}}, "row_places" only for a menu whose place differs from
    the setting's own (`top`, settings()'s: "row", "row_at", "row_tab", "row_group", "under_option"; the merged
    numbering kept, so a row the menus share has one number), and only when there is one. A copy (copy_of) has none: it
    follows its setting.

    A setting is in the menu its place was found in (its "row_mode"'s, else the top-level menu's); in any other menu only
    where that menu's own rows hold it: its place looked up there (looked_up), else placed by that menu's own paths alone,
    the paths proved in one of its modes (a context naming it; for the top-level menu a path with no context too) and
    those of the setting's copies for its modes (copy_for), or its rows given by hand (`hand`, every menu that has the row),
    where such a path names the row it lands on (settings() on that menu's tree alone, the rows it does not know grown
    from those paths only, their order below what that menu read the setting's own). A menu drawn from no menu of the
    tree holds nothing (menu_of). Records that differ by mode but share one row are then kept to their own mode's menus by
    the Help Guide's items (`guide`, split_by_guide), and one setting's records proved in modes none of them shares by
    their proofs (split_by_proofs). A menu's place is written as what differs from the setting's own
    (place_differs). `modes`: the modes the camera's own files give the proofs whose context names none (with_modes),
    so such a proof is its mode's own path."""
    hand = hand or {}
    every = set(menu_modes(tree)) | {m for menu in menus for m in menu.get("modes") or []}
    proved = with_modes(proof_paths, modes, every)
    paths_of = with_modes(with_hand(hand), modes, every)
    top = settings(doc, tree, boxes, paths_of, guide) if top is None else top
    t = Tree(doc, tree)
    modes = mode_trees(doc, tree)
    number = merge_tops(t, modes, guide)
    trees = {None: t, **dict(modes)}
    groups = collections.defaultdict(set)
    for s in doc["settings"]:
        groups[s.get("tab") or "Other"].add(s.get("group") or "")
    by_key = {s["key"]: s for s in doc["settings"]}
    options = _options_at({"settings": [{**s, **top.get(s["key"], {})} for s in doc["settings"]]})
    out, owns = {}, {}                  # owns: each menu's top rows by number (_nodes_at), the settings' own menus'
    for menu in menus:
        key = menu_of(menu, tree)
        if key is False:
            continue
        m = trees[key]
        nodes = _nodes_at(m, key, number)
        mode_top_remap = {}
        if key is not None:
            for tb in m.tabs:
                for g in tb["groups"]:
                    raw_nums = [number.get((key, tb["tab"], m.where[r["id"]][2][0])) for r in g["rows"]]
                    if len(raw_nums) >= 2 and all(n is not None for n in raw_nums):
                        want_nums = sorted(raw_nums)
                        if raw_nums != want_nums:
                            for old_n, new_n in zip(raw_nums, want_nums, strict=True):
                                if old_n != new_n:
                                    mode_top_remap[(tb["tab"], old_n)] = new_n
        own_modes = set(menu.get("modes") or [])

        def own(s, own_modes=own_modes, key=key):
            if s["key"] in hand:
                return list(hand[s["key"]])
            mine = [p for p in proved(s) if not no_mode_known(p)]          # a proof of no known mode adds no menu
            for c in s.get("copies") or []:
                if own_modes & set((by_key.get(c) or {}).get("copy_for") or ()):
                    mine += [p for p in proved(by_key[c]) if not no_mode_known(p)]
            said = [mode_of(p, sorted(every)) for p in mine]
            return [p for p, w in zip(mine, said, strict=True) if w in own_modes or (w is None and key is None)]
        alone = {"tabs": tree["tabs"] if key is None else next(x["tabs"] for x in tree["modes"] if x.get("mode") == key)}
        theirs = settings(doc, alone, boxes, own)          # this menu's own paths on its own rows alone
        for s in doc["settings"]:
            k = s["key"]
            if k not in top or s.get("copy_of"):
                continue
            place = top[k]
            if place.get("row_mode", None) == key:
                got = {f: place[f] for f in PLACE_FIELDS if f in place}
            else:
                mk = place.get("row_mode")
                own_nodes = owns.setdefault(mk, _nodes_at(trees[mk], mk, number) if mk in trees else {})
                own_top = own_nodes.get((place.get("row_tab") or s.get("tab") or "Other", place["row_at"][0]))
                got = looked_up(m, nodes, s, place, groups, t, options, own_top)
                mine = theirs.get(k)
                if got is None and mine is not None and any(_names_row(p, mine) for p in own(s)):
                    tab = mine.get("row_tab") or s.get("tab") or "Other"
                    got = {f: mine[f] for f in PLACE_FIELDS if f in mine}
                    got["row_at"] = [number.get((key, tab, mine["row_at"][0]), mine["row_at"][0])] + mine["row_at"][1:]
                    if [norm(x) for x in got["row"]] == [norm(x) for x in place["row"]]:
                        # the same row the menu's own paths reach, through rows this menu never read: their order, and
                        # whether the walk read a page as rows or as an option's, are not this menu's to give, so the
                        # setting's own place (the camera's, read in the menu it was found in) stands below what it read
                        d = read_depth(m, nodes, s, place, options)
                        # the rows it did read in its own order, but where that order is the own menu's turned round
                        # (looked_up with the own top row: a list read from the row the camera held)
                        part = {**place, "row": place["row"][:d], "row_at": place["row_at"][:d]}
                        if place.get("under_option") not in part["row"][1:-1]:
                            part.pop("under_option", None)
                        read = looked_up(m, nodes, s, part, collections.defaultdict(set), m, options, own_top) if d else None
                        head = read["row_at"] if read is not None else got["row_at"][:d]
                        got = {**{f: place[f] for f in PLACE_FIELDS if f in place}, "row_at": head + place["row_at"][d:]}
            if got is None:
                continue
            if mode_top_remap and got.get("row_at"):
                tab_here = got.get("row_tab") or s.get("tab") or "Other"
                new_at0 = mode_top_remap.get((tab_here, got["row_at"][0]))
                if new_at0 is not None:
                    got = {**got, "row_at": [new_at0, *got["row_at"][1:]]}
            entry = out.setdefault(k, {"row_menus": []})
            entry["row_menus"].append(menu["name"])
            differs = place_differs({f: place[f] for f in PLACE_FIELDS if f in place}, got, s)
            if differs:
                entry.setdefault("row_places", {})[menu["name"]] = differs
    if guide:
        split_by_guide(doc, top, out, menus, guide, paths_of, every)
    split_by_proofs(doc, top, out, menus, paths_of, every)
    return out
