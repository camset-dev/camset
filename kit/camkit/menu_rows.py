"""The editor's Menu "As on the camera", from a definition alone: a copy of editor/src/menu_rows.rs (a group's rows,
from each setting's place in its definition: row, row_at, under_option, row_tab, row_group and row_mode, which
camkit.placement writes) and of the parts of editor/src/pages/menu.rs that choose the Menu's entries and a tab's groups
(menu_tabs, entry_of, off_menu_in, tab_groups, and group_key from menu_rows.rs), and, where the definition lists the
camera's menus (camera.menus), what one of them lists (listed: row_menus, row_places, a row's record and title). The
definition viewer
(kit/tools/proof_viewer.py --public) draws its menu with it, so a page built from public files alone shows the tabs,
groups and rows the editor shows. The editor is the reference: a change to its layout is made here too
(kit/tests/test_menu_rows.py holds its own cases, copied, and compares the a1 II's default Menu with the one a test of
editor/src/pages/menu.rs writes, editor/tests/data/menu_ILCE-1M2_fw4.00.json).

Which settings are laid out is the caller's (shown): the editor's Menu by default lists the live settings without the
Expert ones; the viewer's Expert switch lists every setting, the memory sets' too.
"""
import collections
import functools
import re

OTHER_TAB = "Other"          # the editor's entry for the tabs a definition does not list (pages/menu.rs)
MORE = "More settings in this group"
ALSO_KEPT = "Saved AF box & tracking positions"  # a screen's section for the records no pane claims (also_kept)


def also_kept_label(doc: dict | None) -> str:
    """The definition's label for a two-pane screen's also-kept section (`camera.ui.also_kept_label`), else ALSO_KEPT."""
    label = (((doc or {}).get("camera") or {}).get("ui") or {}).get("also_kept_label")
    return label.strip() if isinstance(label, str) and label.strip() else ALSO_KEPT
CAMERA_ONLY = "Camera only"          # the chip a ("no_record", ...) line carries (menu_rows::CAMERA_ONLY)
NO_RECORD_HOVER = ("The camera's menu has this row, but a settings file does not hold it. Shown so the menu reads "
                   "as the camera draws it; nothing on it is saved, changed or compared.")


def drawn(label: str) -> str:
    """A row's label as the camera draws it, without the `#n` that tells two rows of one label apart (menu_rows::drawn)."""
    head, sep, n = (label or "").rpartition("#")
    return head if sep and head and n.isascii() and n.isdigit() else label


def row_words(s, level: int) -> str | None:
    """The words for label `level` of the setting's row (row_icons), trimmed; None where it has none: a missing item,
    null or empty (Setting::row_words)."""
    icons = s.get("row_icons") or []
    w = (icons[level] or "").strip() if level < len(icons) else ""
    return w or None


def with_words(label: str, words: str | None) -> str:
    """A row's label as drawn with its words: without its `#n`, then the words in brackets where there are any
    ("Custom Key/Dial Set. (Still)"), as the camera tells such rows apart by an icon (menu_rows::with_words)."""
    w = (words or "").strip()
    return f"{drawn(label)} ({w})" if w else drawn(label)


def drawn_row(s) -> str:
    """The setting's row as drawn, from its top label down, each with its words (menu_rows::drawn_row)."""
    return " > ".join(with_words(label, row_words(s, i)) for i, label in enumerate(s.get("row") or []))


def leaf_label(s) -> str:
    """The title of a leaf of the camera-layout tree (menu_rows::leaf_label): a leaf that is a row of the camera's
    menu of its own (placed, with no option above it) is titled as the camera draws it, its row's last label with its
    words ("Tracking Shift Range", "Custom Key/Dial Set. (Still)"); a leaf that is no row of the camera's own keeps
    the internal name, which stays unique: an option's sub-choice, where the row's last label is the owner's row and
    not the leaf's, and a setting the definition does not place. The flat list, Search, Compare and the exports draw
    the internal name alone."""
    if placed(s) and s.get("under_option") is None:
        title = with_words(s["row"][-1], row_words(s, len(s["row"]) - 1))
        if title:
            return title
    return s.get("name") or ""


_NON_ALNUM = re.compile(r"[^a-z0-9]+")


@functools.lru_cache(maxsize=8192)
def _norm_str(s: str) -> str:
    return _NON_ALNUM.sub("", s.lower())


def norm(s) -> str:
    """Lower-case letters and digits only, as the editor compares menu labels (menu_rows::norm)."""
    return _norm_str(s or "")


# ---------------------------------------------------------------- a setting's place (editor/src/schema.rs, Setting)

def placed(s) -> bool:
    """Whether the definition places the setting on a row of the camera's menu (row, with a sort key as long)."""
    return bool(s.get("row")) and len(s["row"]) == len(s.get("row_at") or [])


def place_in(s, menu: str) -> dict:
    """The setting as camera menu `menu` lays it out (Setting::place_in): row_places[menu] before the top-level place,
    field by field (an under_option given as null: no option above it there), no other mode's menu named (row_mode),
    that menu alone in row_menus, marked shown_in."""
    if s.get("shown_in") == menu:
        return dict(s)
    p = dict(s)
    entry = (s.get("row_places") or {}).get(menu) or {}
    for k, v in entry.items():
        if k in ("row", "row_at", "row_tab", "row_group") and v is not None or k == "under_option":
            p[k] = v
    # its own row, with its own words or none
    if entry.get("row") is not None:
        p["row_icons"] = entry.get("row_icons") or []
    p.pop("row_mode", None)
    p.update(row_menus=[menu], row_places={}, shown_in=menu)
    return p


def _entry_placed(s, entry: dict) -> bool:
    row = entry.get("row") if entry.get("row") is not None else s.get("row")
    row_at = entry.get("row_at") if entry.get("row_at") is not None else s.get("row_at")
    return bool(row) and len(row) == len(row_at or ())


def placed_anywhere(s) -> bool:
    """Placed on a row of any of the camera's menus: its own row, or one of row_places (Setting::placed_anywhere)."""
    return placed(s) or any(_entry_placed(s, entry or {}) for entry in (s.get("row_places") or {}).values())


def menu_list(doc: dict) -> list:
    """The camera's menus the editor shows one at a time (Camera::menu_list): all where the definition lists two or
    more, none otherwise."""
    menus = (doc.get("camera") or {}).get("menus") or []
    return list(menus) if len(menus) >= 2 else []


def menus_of(doc: dict, s) -> list:
    """The menus whose rows hold the setting (Camera::menus_of): its row_menus that name one, else row_mode's menu,
    else the first; and those its row_places place it in; in the menus' order. None placed nowhere, or without menus."""
    names = [m["name"] for m in menu_list(doc)]
    if not names or not placed_anywhere(s):
        return []
    out = [n for n in s.get("row_menus") or [] if n in names]
    if not out and placed(s):
        out = [s["row_mode"]] if s.get("row_mode") in names else [names[0]]
    out += [m for m, entry in (s.get("row_places") or {}).items() if m in names and _entry_placed(s, entry or {}) and m not in out]
    return [n for n in names if n in out]


def page_prefix(s) -> int | None:
    """How many of row's labels lead to the page an option of its owner's row opens, when the setting is on one."""
    opt = s.get("under_option")
    if opt is None or not placed(s):
        return None
    return next((p + 1 for p in range(1, len(s["row"]) - 1) if s["row"][p] == opt), None)


def on_page(s) -> bool:
    return page_prefix(s) is not None


def same_row(a, b) -> bool:
    """On the same row of the camera's menu, in the same mode's menu (Setting::same_row); which menus name the records
    is compared only inside one menu, where both are laid out (shown_in): what an edit writes together never depends on
    row_menus or row_places."""
    inside = a.get("shown_in") is None or b.get("shown_in") is None or (
        a.get("shown_in") == b.get("shown_in") and (a.get("row_menus") or []) == (b.get("row_menus") or [])
        and (a.get("row_places") or {}) == (b.get("row_places") or {}))
    return (a.get("row") or []) == (b.get("row") or []) and (a.get("row_at") or []) == (b.get("row_at") or []) \
        and a.get("row_mode") == b.get("row_mode") and inside


def links_with(a, b) -> bool:
    """One setting kept in several records: the same name in the same place, never a copy with its setting."""
    return a["key"] == b["key"] or (a.get("name") == b.get("name") and same_row(a, b) and a.get("under_option") == b.get("under_option")
                                    and a.get("copy_of") is None and b.get("copy_of") is None)


def option_tree(s) -> list | None:
    """The options as the camera nests them, when option_tree fits the values (Setting::option_tree); else None."""
    tree = s.get("option_tree") or []
    nest = lambda n: bool(n.get("options"))          # noqa: E731
    if not any(nest(n) for n in tree) or any((n.get("value") is not None) == nest(n) or len(n.get("options") or []) == 1 for n in tree):
        return None
    held = [v for n in tree for v in ([n["value"]] if n.get("value") is not None else []) + [o[0] for o in n.get("options") or []]]
    return tree if len(set(held)) == len(held) and sorted(set(held)) == sorted({v for v, _ in s.get("values") or []}) else None


def nests_option(s, option: str) -> bool:
    """Whether the option tree shows option's choices itself (a setting under that option is then no choice beside it)."""
    labels = {}
    for v, lab in s.get("values") or []:
        labels.setdefault(v, lab)          # the first label of a value, as Setting::label_for finds it
    return any(n.get("options") and (n.get("label") == option or any(labels.get(v) == option for v, _ in n["options"]))
               for n in option_tree(s) or [])


def _row_bucket(s) -> tuple:
    """Hashable place key matching same_row() for O(1) bucket lookup before full equality check."""
    return (tuple(s.get("row") or ()), tuple(s.get("row_at") or ()), s.get("row_mode"))


def is_own(s) -> bool:
    """Its row's own setting: placed, named as the row, and not the sub-choice of an option."""
    return (
        placed(s)
        and s.get("under_option") is None
        and norm(s["row"][-1]) == norm(s.get("name"))
        and s["row"][-1].count("★") == (s.get("name") or "").count("★")
    )


def _owner_indexed(own_by_row: dict, s):
    """Return the row's own setting from a bucketed index if `s` has `under_option`."""
    if s.get("under_option") is None:
        return None
    bucket = own_by_row.get(_row_bucket(s))
    return next((o for o in bucket if same_row(o, s)), None) if bucket else None


def owner(firsts, s):
    """The row's own setting among firsts that s is a sub-choice of, when there is one."""
    if s.get("under_option") is None:
        return None
    return next((o for o in firsts if is_own(o) and same_row(o, s)), None)


def beside_owner(firsts, s, own_by_row=None):
    """The own setting that shows s beside its option, so that s is no row of its own (menu_rows::beside_owner)."""
    opt = s.get("under_option")
    o = (_owner_indexed(own_by_row, s) if own_by_row is not None else owner(firsts, s)) if opt is not None else None
    return o if o is not None and any(lab == opt for _, lab in o.get("values") or []) and not nests_option(o, opt) else None


def sub_choices(own, among) -> list:
    """[(setting, option)]: the settings of among shown beside own's options, in the order own lists them, an option's
    several by their order in the definition, then name; one setting kept in several records once."""
    if not is_own(own):
        return []
    labels = [lab for _, lab in own.get("values") or []]
    out = []
    for s in among:
        opt = s.get("under_option")
        if not same_row(s, own) or s["key"] == own["key"] or on_page(s) or opt is None or nests_option(own, opt) or opt not in labels:
            continue
        out.append((labels.index(opt), s, opt))
    out.sort(key=lambda x: (x[0], x[1].get("order", 0)))
    seen, kept = [], []
    for _, s, opt in out:
        if not any(links_with(o, s) for o in seen):
            kept.append((s, opt))
        seen.append(s)
    return kept


def row_of(s) -> str:
    """The setting a page's row stands for (menu_rows::row_of): a copy the camera keeps of a setting's value (copy_of)
    stands for that setting, so the copies of a page's parameter are one row of it, never by their names."""
    return s.get("copy_of") or s["key"]


def opener_group(s, among) -> str | None:
    """The camera group of the row whose option opens the page `s` is on, among `among` (menu_rows::opener_group): the
    group the page's rows are shown in as on the camera, which reaches them from that row (Picture Profile's row in
    Color/Tone for a profile's parameters). None where `s` is on no page: a row of the camera's own, a sub-choice
    beside its owner's option (a look's parameters, which the definition places on the look's row itself, carry the
    row's group as their row_group), and a setting the definition places on no row."""
    n = page_prefix(s)
    if n is None:
        return None
    owner = next((o for o in among if placed(o) and (o.get("row") or []) == s["row"][:n - 1]
                  and (o.get("row_at") or []) == s["row_at"][:n - 1]), None)
    return camera_group(owner) if owner is not None else None


# ---------------------------------------------------------------- a group's rows (menu_rows::lay_out)

def _key(rows: list, firsts: list, i: int, own_by_row=None) -> list:
    s = rows[i][0]
    k = list(s["row_at"])
    if is_own(s):
        k += [-3, 0]
    elif s.get("under_option") is not None:
        o = _owner_indexed(own_by_row, s) if own_by_row is not None else owner(firsts, s)
        labels = [lab for _, lab in (o or {}).get("values") or []]
        k += [-2, labels.index(s["under_option"]) if s["under_option"] in labels else 2 ** 63 - 1]
    else:
        k += [-1, 0]
    return k + [i]


def _screens(rows: list, placed_rows: list) -> tuple:
    """(masters, members) of the two-pane screens among the placed rows (menu_rows::screens_of): a master is a row
    whose first setting says "screen" and whose option_tree fits its values (a rail to draw); the rows on its camera
    row are the screen's members, which its ("screen", ...) line stands for (screen_panes, also_kept reach them)."""
    masters, members = set(), set()
    for i in placed_rows:
        s = rows[i][0]
        if s.get("screen") and option_tree(s) is not None:
            masters.add(i)
            members |= {j for j in placed_rows if j != i and j not in masters and same_row(rows[j][0], s)}
    return masters, members


def _nest(rows: list, firsts: list, placed_rows: list, mode, strip, screens: tuple, lines: list, own_by_row=None) -> None:
    masters, members = screens
    placements = []
    for i in placed_rows:
        if i in members:
            continue                    # a screen's record: its ("screen", ...) line stands for it
        s = rows[i][0]
        k = strip(s)
        placements.append((i, s.get("row") or [], s.get("row_at") or [], s.get("row_icons") or [], k, False))
        if i not in masters:
            for ar in s.get("also_rows") or ():
                arow = ar.get("row") or []
                arat = ar.get("row_at") or []
                if len(arow) == len(arat) and len(arow) > k:
                    placements.append((i, arow, arat, ar.get("row_icons") or [], k, True))

    def node_at(row, ra, k, n):
        return tuple(ra[k:k + n]), tuple(row[k:k + n])
    here, deeper = collections.defaultdict(set), set()
    words, unset = {}, object()
    for i, row, ra, ics, k, is_also in placements:
        s = rows[i][0]
        row_len = len(row) - k
        here[node_at(row, ra, k, row_len)].add(row_of(s) if on_page(s) else s["key"])
        for n in range(1, row_len):
            deeper.add(node_at(row, ra, k, n))
        for n in range(1, row_len + 1):
            nd = node_at(row, ra, k, n)
            if is_also:
                idx = k + n - 1
                raw = ics[idx] if idx < len(ics) else None
                w = raw.strip() if isinstance(raw, str) and raw.strip() else None
                prev = words.get(nd, unset)
                words[nd] = w if prev is unset or prev == w else None
            else:
                for linked in rows[i]:
                    w = row_words(linked, k + n - 1)
                    prev = words.get(nd, unset)
                    words[nd] = w if prev is unset or prev == w else None

    def pkey(p):
        i, row, ra, _, k, is_also = p
        s = rows[i][0]
        own_here = bool(row and norm(drawn(s.get("name") or "")) == norm(drawn(row[-1]))) if is_also else is_own(s)
        out_k = list(ra[k:])
        if own_here:
            out_k += [-3, 0]
        elif s.get("under_option") is not None:
            o = _owner_indexed(own_by_row, s) if own_by_row is not None else owner(firsts, s)
            labels = [lab for _, lab in (o or {}).get("values") or []]
            out_k += [-2, labels.index(s["under_option"]) if s["under_option"] in labels else 2 ** 63 - 1]
        else:
            out_k += [-1, 0]
        return out_k + [i]

    opened, row_here = [], None
    for i, row, ra, _, k, is_also in sorted(placements, key=pkey):
        s = rows[i][0]
        path = list(zip(ra[k:], row[k:], strict=True))
        common = 0
        while common < min(len(opened), len(path)) and opened[common] == path[common]:
            common += 1
        del opened[common:]
        if common == len(path):
            lines.append(("row", i, len(path) - 1 if row_here == path else len(path)))
            continue
        row_here = None
        own_here = bool(row and norm(drawn(s.get("name") or "")) == norm(drawn(row[-1]))) if is_also else is_own(s)
        for level in range(common, len(path)):
            mine = node_at(row, ra, k, level + 1)
            label = with_words(path[level][1], words.get(mine))
            labels = ([mode] if mode else []) + [p[1] for p in path[:level + 1]]
            opened.append(path[level])
            if level + 1 < len(path):
                lines.append(("heading", label, level, labels))
            elif not is_also and i in masters:
                lines.append(("screen", i, level))
            elif own_here or ((s.get("under_option") is None or on_page(s)) and len(here.get(mine, ())) == 1 and mine not in deeper):
                lines.append(("row", i, level))          # its own setting, or one alone on it with no rows under it
                if on_page(s):
                    row_here = list(path)
            else:
                lines.append(("heading", label, level, labels))
                lines.append(("row", i, level + 1))


def lay_out(rows: list, menu=(), show_no_record: bool = True) -> list:
    """A group's rows (each a list of linked settings, the first leading) as the camera lists them, as lines:
    ("heading", label, depth, labels), ("row", index, depth), ("screen", index, depth) for a two-pane screen's row
    (the master record's row, whose pane members and also-kept records are no lines of their own: screen_panes,
    also_kept), ("mode", name) over the rows only another shooting mode's menu has, and ("more",) over the rows the
    definition does not place; a group that places none is the flat list.

    `menu` is the group's camera menu rows (the definition's "menu" array, Schema::menu, filtered by the caller to
    the group's tab and camera group; empty for a definition without one): with `show_no_record`, a row of it no
    placed setting of the group claims (none whose row[0] is its label, compared as the kit compares menu labels:
    norm(drawn(...))) becomes a ("no_record", label, depth, at) line in the camera's order, interleaved with the
    Stills rows by the label sequence (_with_no_record; an order and a row_at are different numeric spaces and are
    never compared), the mode sections and ("more",) staying after them as they were. Without `show_no_record`, or
    with no `menu`, the lines are exactly the file's rows' (menu_rows::lay_out)."""
    firsts = [r[0] for r in rows]
    every_placed = [i for i in range(len(rows)) if placed(rows[i][0])]
    if not every_placed:
        if show_no_record and menu:
            top_menu = [m for m in sorted(menu, key=lambda m: m["order"]) if len(m.get("path") or ()) < 2]
            out = [("no_record", m["label"], 0, m["order"]) for m in top_menu]
            if rows:
                out.append(("more",))
                out += [("row", i, 0) for i in range(len(rows))]
            return out
        return [("row", i, 0) for i in range(len(rows))]
    own_by_row = collections.defaultdict(list)
    for o in firsts:
        if is_own(o):
            own_by_row[_row_bucket(o)].append(o)
    placed_rows = [i for i in every_placed if beside_owner(firsts, rows[i][0], own_by_row) is None]
    lead = []
    for i in placed_rows:
        s, n = rows[i][0], page_prefix(rows[i][0])
        if n and (s["row"][:n], s["row_at"][:n]) not in lead:
            lead.append((s["row"][:n], s["row_at"][:n]))
    one = len(lead) == 1
    # a page whose owner's row is a row of this group keeps its whole path, so that its rows nest under that row, as
    # the camera reaches them from it (Picture Profile's row over its profiles' parameters, Zebra Level's over its
    # Custom boxes); a group that is the page alone has no row of its owner's to nest under
    own_at = [rows[i][0]["row_at"] for i in placed_rows if is_own(rows[i][0])]
    nested = [at[:len(at) - 1] for _, at in lead if at[:len(at) - 1] in own_at]

    def strip(s):
        n = page_prefix(s)
        if n is None:
            return 0
        return 0 if s["row_at"][:n - 1] in nested else n if one else n - 1
    screens = _screens(rows, placed_rows)
    lines = []
    _nest(rows, firsts, [i for i in placed_rows if rows[i][0].get("row_mode") is None], None, strip, screens, lines, own_by_row)
    modes = {}
    for i in placed_rows:
        m = rows[i][0].get("row_mode")
        if m:
            modes[m] = min(modes.get(m, rows[i][0]["row_at"][0]), rows[i][0]["row_at"][0])
    for m in sorted(modes, key=lambda m: (modes[m], m)):
        lines.append(("mode", m))
        _nest(rows, firsts, [i for i in placed_rows if rows[i][0].get("row_mode") == m], m, strip, screens, lines, own_by_row)
    rest = [i for i in range(len(rows)) if not placed(rows[i][0])]
    if rest:
        lines.append(("more",))
        lines += [("row", i, 0) for i in rest]
    if show_no_record and menu:
        lines = _with_no_record(rows, every_placed, list(menu), lines)
    return lines


def page_lines(lines, rows, page=()):
    """One flush level of a group's laid-out tree (`lay_out` builds the whole): the lines sitting at the level of the
    path `page` (empty: the group's top rows), rebased to depth 0 (menu_rows::page_lines). The golden Menu captures the
    group's resting level this way - every opener folded, the camera's flush rows; the window draws the whole tree and
    folds it inline instead. A setting the definition places on no row has no camera row - it is the off-menu entry's
    (drawn flat by the caller), not a line of a camera group's resting level. Mode/More headings and the no-record rows
    belong to the group's top level only."""
    level = len(page)
    out = []
    for x in lines:
        kind = x[0]
        if kind in ("mode", "more"):
            if level == 0:
                out.append(x)
            continue
        if kind == "no_record":
            if level == 0 and x[2] == 0:
                out.append(x)
            continue
        if kind == "heading":
            depth, path = x[2], x[3]
        elif kind in ("row", "screen"):
            depth, path = x[2], (rows[x[1]][0].get("row") or [])
        else:
            continue
        if depth != level or not path or len(path) != level + 1:
            continue
        if any(a != b for a, b in zip(page, path, strict=False)):
            continue
        out.append(("heading", x[1], 0, x[3]) if kind == "heading" else (kind, x[1], 0))
    return out


def _line_depth(line) -> int:
    return line[2] if line[0] in ("heading", "row", "screen", "no_record") else 0


def _child_top_label(block, hpath, rows) -> str:
    first = block[0]
    if first[0] == "heading":
        return (first[3] or [""])[-1]
    if first[0] in ("row", "screen"):
        row = rows[first[1]][0].get("row") or []
        if len(row) > len(hpath):
            return row[len(hpath)]
        for i in range(len(row) - 1):
            if norm(drawn(row[i])) == norm(drawn(hpath[-1])):
                return row[i + 1]
        return row[-1] if row else ""
    return ""


def _fill_sub_no_records(seq: list, sub_by_parent: dict, claimed_counts: dict, rows) -> list:
    out, i = [], 0
    while i < len(seq):
        l = seq[i]
        if l[0] != "heading":
            out.append(l)
            i += 1
            continue
        hdepth, hpath = l[2], l[3]
        out.append(l)
        end = i + 1
        while end < len(seq) and _line_depth(seq[end]) > hdepth:
            end += 1
        body = seq[i + 1:end]
        child_blocks = []
        for x in body:
            if _line_depth(x) <= hdepth + 1 or not child_blocks:
                child_blocks.append([x])
            else:
                child_blocks[-1].append(x)
        child_blocks = [_fill_sub_no_records(b, sub_by_parent, claimed_counts, rows) for b in child_blocks]
        pkey = tuple(norm(drawn(x)) for x in hpath)
        subs = sub_by_parent.get(pkey)
        if not subs:
            for b in child_blocks:
                out.extend(b)
        else:
            block_keys = [norm(drawn(_child_top_label(b, hpath, rows))) for b in child_blocks]
            block_counts = collections.Counter(block_keys)
            hidden_claims = {}
            want_keys = []
            for m in subs:
                want_full = tuple(norm(drawn(x)) for x in m["path"])
                want = want_full[-1]
                if want_full in claimed_counts and want not in hidden_claims:
                    hidden_claims[want] = max(0, claimed_counts[want_full] - block_counts[want])
                want_keys.append(want)
            used = [False] * len(child_blocks)
            for wi, m in enumerate(subs):
                want = want_keys[wi]
                j = next((k for k in range(len(child_blocks)) if not used[k] and block_keys[k] == want), None)
                if j is not None:
                    future_wants = set(want_keys[wi + 1:])
                    for k in range(j):
                        if not used[k] and block_keys[k] not in future_wants:
                            out.extend(child_blocks[k])
                            used[k] = True
                    out.extend(child_blocks[j])
                    used[j] = True
                elif hidden_claims.get(want, 0) > 0:
                    hidden_claims[want] -= 1
                else:
                    out.append(("no_record", m["label"], hdepth + 1, m["order"]))
            for k, b in enumerate(child_blocks):
                if not used[k]:
                    out.extend(b)
        i = end
    return out


def _with_no_record(rows, placed_rows, menu, lines):
    """The camera's menu rows `menu` no row of the group claims interleaved among `lines` as ("no_record", label,
    depth, at) (menu_rows::with_no_record): depth-0 rows interleave in the stills section, and depth-1+ rows
    (m["path"]) interleave inside their matching open heading block."""
    top_menu = [m for m in menu if len(m.get("path") or ()) < 2]
    sub_menu = [m for m in menu if len(m.get("path") or ()) >= 2]
    split = next((n for n, l in enumerate(lines) if l[0] in ("mode", "more")), len(lines))
    head, tail = lines[:split], lines[split:]
    blocks = []
    for l in head:
        depth = _line_depth(l)
        if depth == 0 or not blocks:
            blocks.append([l])
        else:
            blocks[-1].append(l)

    def top(b):
        # a block's top label: a heading's labels begin at the camera's top one, a row's is its first setting's row[0]
        l = b[0]
        if l[0] == "heading":
            return (l[3] or [""])[0]
        if l[0] in ("row", "screen"):
            row = rows[l[1]][0].get("row") or []
            return row[0] if row else ""
        return ""

    walk = sorted(top_menu, key=lambda m: m["order"])
    block_keys = [norm(drawn(top(b))) for b in blocks]
    block_counts = collections.Counter(block_keys)
    placed_slots = collections.defaultdict(set)
    for i in placed_rows:
        s = rows[i][0]
        for prow, prat, pics in [(s["row"], s.get("row_at") or [], s.get("row_icons") or [])] + [
            (ar["row"], ar["row_at"], ar.get("row_icons") or []) for ar in s.get("also_rows") or ()
            if len(ar.get("row") or ()) == len(ar.get("row_at") or ())
        ]:
            if not prow:
                continue
            lbl = norm(drawn(prow[0]))
            ic = pics[0] if pics else None
            placed_slots[lbl].add((prat[0] if prat else None, ic, s.get("row_mode")))
    hidden_claims = {lbl: max(0, len(slots) - block_counts[lbl]) for lbl, slots in placed_slots.items()}
    want_keys = [norm(drawn(m["label"])) for m in walk]
    used = [False] * len(blocks)
    out = []
    for wi, m in enumerate(walk):
        want = want_keys[wi]
        j = next((k for k in range(len(blocks)) if not used[k] and block_keys[k] == want), None)
        if j is not None:
            future_wants = set(want_keys[wi + 1:])
            for k in range(j):
                if not used[k] and block_keys[k] not in future_wants:
                    out += blocks[k]
                    used[k] = True
            out += blocks[j]
            used[j] = True
        elif hidden_claims.get(want, 0) > 0:
            hidden_claims[want] -= 1
        else:
            out.append(("no_record", m["label"], 0, m["order"]))
    for k, b in enumerate(blocks):
        if not used[k]:
            out += b
    if sub_menu:
        claimed_slots = collections.defaultdict(set)
        for i in placed_rows:
            s = rows[i][0]
            for r, ra, ics in [(s.get("row") or (), s.get("row_at") or (), s.get("row_icons") or ())] + [
                (ar["row"], ar["row_at"], ar.get("row_icons") or ()) for ar in s.get("also_rows") or ()
                if len(ar.get("row") or ()) == len(ar.get("row_at") or ())
            ]:
                for k in range(1, len(r) + 1):
                    p = tuple(norm(drawn(x)) for x in r[:k])
                    ic = ics[k - 1] if k - 1 < len(ics) else None
                    claimed_slots[p].add((tuple(ra[:min(k, len(ra))]), ic, s.get("row_mode")))
        claimed_counts = {p: len(st) for p, st in claimed_slots.items()}
        sub_by_parent = collections.defaultdict(list)
        for m in sorted(sub_menu, key=lambda m: m["order"]):
            pkey = tuple(norm(drawn(x)) for x in m["path"][:-1])
            sub_by_parent[pkey].append(m)
        out = _fill_sub_no_records(out, sub_by_parent, claimed_counts, rows)
    return out + tail


# ---------------------------------------------------------------- the split view's sections and folds (menu_rows.rs)

def screen_panes(master, rows: list) -> list:
    """[(label, [row indexes])]: the panes of the screen whose master record is `master`, one per rail entry (a
    top-level option_tree node) in the rail's order, empty panes included (the rail is the tree's own): each holding
    the indexes of the rows whose first setting's pane names it. [] where master is no screen, or its option_tree
    does not fit its values (no rail to draw: its row lays out as any other). A pane label no rail entry bears holds
    no row here; also_kept keeps the record (menu_rows::screen_panes)."""
    tree = option_tree(master) if master.get("screen") else None
    if tree is None:
        return []
    return [(n["label"], [i for i, r in enumerate(rows) if r[0].get("pane") == n["label"]]) for n in tree]


def also_kept(master, rows: list) -> list:
    """The indexes of the rows on the screen's camera row that no pane claims: the "Also kept on this screen"
    section, the master's own row left out (its ("screen", ...) line is that row). A pane label no rail entry bears
    is never lost: its row is here. [] where master is no screen with a rail to draw (menu_rows::also_kept)."""
    tree = option_tree(master) if master.get("screen") else None
    if tree is None:
        return []
    rail = {n["label"] for n in tree}
    return [i for i, r in enumerate(rows)
            if r[0]["key"] != master["key"] and same_row(r[0], master) and r[0].get("pane") not in rail]


def fold_id(path: list, at: list) -> list:
    """What names a heading for folding (menu_rows::fold_id): each of its labels with its place (row_at), a mode's
    name (no place of its own) before them, so two rows of one label (told apart on the camera by an icon alone)
    fold apart."""
    lead = len(path) - len(at)
    return [f"{lab}@{at[i - lead]}" if i >= lead else lab for i, lab in enumerate(path)]


def own_row_fold_id(lines: list, rows: list, at: int):
    """What an own row of the camera's menu with the records it stores under it folds by, where line `at` is one
    (AF Area Registration and the registered areas): fold_id of its labels and places, a mode's name first under a
    ("mode", ...) line, so it folds apart from the Stills row of the same labels. None for any other line: a screen's
    line (its also-kept section is the viewer's own, folded by default), a sub-row, and an own row alone
    (menu_rows::own_row_fold_id)."""
    if at >= len(lines) or lines[at][0] != "row":
        return None
    _, i, depth = lines[at]
    s = rows[i][0]
    if not is_own(s):
        return None
    nxt = lines[at + 1] if at + 1 < len(lines) else None
    if nxt is None or nxt[0] not in ("row", "heading") or nxt[2] <= depth:
        return None
    labels = ([s["row_mode"]] if s.get("row_mode") else []) + list(s["row"])
    return fold_id(labels, s["row_at"])


def _heading_fold_id(lines: list, rows: list, at: int):
    """The fold id of the ("heading", ...) line at `at`: its labels, with the places of the first row under it (the
    heading line carries no row_at of its own; the rows under it name the heading's labels as their own)."""
    labels, depth = lines[at][3], lines[at][2]
    for l in lines[at + 1:]:
        if l[0] in ("mode", "more") or (l[0] == "heading" and l[2] <= depth):
            return None
        if l[0] in ("row", "screen") and l[2] > depth:
            s = rows[l[1]][0]
            lead = 1 if labels and labels[0] == s.get("row_mode") else 0
            n = len(labels) - lead
            if n <= 0:
                return fold_id(labels, [])
            want = labels[lead:]
            cands = [(s.get("row") or [], s.get("row_at") or [])] + [
                (ar["row"], ar["row_at"]) for ar in s.get("also_rows") or ()
                if len(ar.get("row") or ()) == len(ar.get("row_at") or ())
            ]
            for row, ra in cands:
                start = next((k for k in range(len(row) - n + 1) if row[k:k + n] == want), None)
                if start is not None:
                    return fold_id(labels, ra[start:start + n])
            return fold_id(labels, [])
    return None


def hidden(lines: list, rows: list, folded) -> list:
    """Which lines a folded heading hides: folded(id) says whether the heading of that fold id (fold_id: its labels
    and their places) is folded. Each line's flag, True when one of the headings above it is folded. An own row of
    the camera's menu with the records it stores under it folds as a heading does (own_row_fold_id)
    (menu_rows::hidden)."""
    out, under = [], None
    for a, l in enumerate(lines):
        kind = l[0]
        depth = l[2] if kind in ("heading", "row", "screen", "no_record") else 0
        if (under is not None and depth <= under) or kind in ("mode", "more"):
            under = None
        out.append(under is not None)
        if under is None:
            i = _heading_fold_id(lines, rows, a) if kind == "heading" else own_row_fold_id(lines, rows, a) if kind == "row" else None
            if i is not None and folded(i):
                under = depth
    return out


# ---------------------------------------------------------------- the Menu's entries and a tab's groups (pages/menu.rs)

def shown(doc: dict, expert: bool = False) -> list:
    """The settings the editor's Menu lists for the live settings (pages/menu.rs, settings_in with target 0): those of
    area global, but the Expert ones (a derived working copy, a flag, an alternate numbering); with expert, every
    setting of the definition (the viewer's Expert switch: the memory sets' too)."""
    return list(doc["settings"]) if expert else [s for s in doc["settings"] if s.get("area") == "global" and not s.get("expert")]


def camera_tab(s) -> str:
    return s["row_tab"] if s.get("row_tab") and placed(s) else s.get("tab") or ""


def camera_group(s) -> str:
    return s["row_group"] if s.get("row_group") and placed(s) else s.get("group") or ""


def group_key(order: int, name: str, settings: list) -> tuple:
    """A tab's groups as on the camera: the ones it places rows of by their first row, a page an option opens after
    its owner's row's group, then the others by their place in the definition, each by name last."""
    page = min((s["row_at"][n - 1] for s in settings for n in [page_prefix(s)] if n), default=-1)
    at = min((s["row_at"][0] for s in settings if placed(s)), default=None)
    return (False, at, page, name) if at is not None else (True, order, page, name)


class Menu:
    """The Menu of one definition as the editor lays it out on the camera's rows.

    `expert` is the editor's Expert mode, which lists every setting: with it - and in the editor's flat list, which
    the viewer has none of - a family's settings are also its side-by-side table (`family_table`). The viewer's
    Expert switch builds its tree without it (kit/tools/proof_viewer.py's public_menu asks for no table), so its
    Expert tree holds every record on the camera's rows and none in a table."""

    def __init__(self, doc: dict, expert: bool = False, show_no_record: bool = True):
        cam = doc.get("camera") or {}
        text = cam.get("text") or {}
        self.doc, self.tabs = doc, list(doc.get("tabs") or [])
        self.show_no_record = show_no_record
        self.families = [f for f in cam.get("families") or [] if f.get("prefix")]
        self.my_menu = text.get("my_menu_name") or "My Menu"
        self.has_my_menu = bool((cam.get("my_menu") or {}).get("records"))
        self.my_menu_records = set((cam.get("my_menu") or {}).get("records") or [])
        self.off = text.get("off_menu_name") or "Not in the menus"
        # the editor's camera_layout(): rows as on the camera when the definition places any setting (the viewer has
        # no flat list to ask for); a definition that places none keeps every setting in its own tab and group, and the
        # entry for what the menus do not hold is not there
        self.camera = any(placed(s) for s in doc["settings"])
        # a family's table is the flat list's alone (`App::family_table`): as on the camera a family's settings
        # live under their picker row inside their hosting group, even in Expert mode (without duplicating groups in the sidebar)
        self.expert, self.family_table = expert, not self.camera
        self.placed_groups = collections.defaultdict(set)
        for s in doc["settings"]:
            # its own place, and each one menu gives it (row_places)
            for p in [s] + [place_in(s, m) for m in s.get("row_places") or {}]:
                if placed(p):
                    self.placed_groups[camera_tab(p)].add(camera_group(p))
        # the camera's menus, shown one at a time (App::menus): as on the camera only
        self.menus = menu_list(doc) if self.camera else []
        self.by_key = {s["key"]: s for s in doc["settings"]}
        self._groups = {}
        self._home, self._fam_group = {}, {}          # the family look-ups' memos, by a family's group name

    def family(self, s):
        return next((f for f in self.families if (s.get("group") or "").startswith(f["prefix"])), None)

    def family_home(self, prefix: str) -> str | None:
        """The group the camera reaches a family's settings from, by the family's prefix: the group of the row that
        opens the pages of the family's settings the definition places (`layout_group`), which the ones it places on
        no row join. None where the definition places none of them, and so names no row that opens them
        (App::family_home)."""
        if prefix not in self._home:
            s = next((x for x in self.doc["settings"] if placed(x) and (x.get("group") or "").startswith(prefix)), None)
            self._home[prefix] = None if s is None else (opener_group(s, self.doc["settings"]) or camera_group(s))
        return self._home[prefix]

    def row_group_of(self, s) -> str:
        """The group that tells two records of one camera row apart (App::row_group_of): as on the camera the camera
        group, never the group the camera reaches a family's setting from - two records of one row are on one row, so
        it is one for both, and its look-up walks the definition; in the flat list, the group each is listed in. A
        setting the definition places on no row keeps its own group here, so a profile the camera's menu does not
        offer is never one row with another of the same name (PP7's and PP8's "Saturation" are two records)."""
        return camera_group(s) if self.camera else s.get("group") or ""

    def layout_group_memo(self, s) -> str:
        """`layout_group` with the family look-up made once per family group, for the loops that lay a whole entry
        out (App::camera_group_memo): `groups`, which the viewer's page is built by."""
        f = self.family(s)
        if f is None:
            return camera_group(s)
        g = s.get("group") or ""
        if g not in self._fam_group:
            self._fam_group[g] = (opener_group(s, self.doc["settings"]) or camera_group(s)) if placed(s) \
                else (self.family_home(f["prefix"]) or g)
        return self._fam_group[g]

    def is_my_menu_place(self, s) -> bool:
        """One of My Menu's places while My Menu has its page (App::is_mymenu_place): its page's, under no tab."""
        return self.has_my_menu and s.get("area") == "global" and s.get("id") in self.my_menu_records

    def off_menu(self, s) -> bool:
        """A setting of a tab the definition lists on no row of the camera (in none of its menus), whose group has
        none on one either; not one of My Menu's places, which its page shows."""
        return (self.camera and not placed_anywhere(s) and s.get("tab") in self.tabs and not (self.has_my_menu and s.get("tab") == self.my_menu)
                and not self.is_my_menu_place(s)
                and self.family(s) is None and (s.get("group") or "") not in self.placed_groups.get(s.get("tab"), ()))

    # ------------------------------------------------------------ one of the camera's menus (pages/menu.rs, listed)

    def main_of(self, s):
        """The setting a copy copies (copy_of), when the definition names it."""
        return self.by_key.get(s.get("copy_of")) if s.get("copy_of") else None

    def copy_for_menu(self, s, menu: str):
        """The setting's one copy whose copy_for meets the menu's modes (App::copy_for_menu); None for none or two."""
        m = next((x for x in self.menus if x["name"] == menu), None)
        if m is None:
            return None
        hits = [self.by_key[k] for k in s.get("copies") or [] if k in self.by_key and set(self.by_key[k].get("copy_for") or []) & set(m.get("modes") or [])]
        return hits[0] if len(hits) == 1 else None

    def row_record(self, s, menu: str, mode: str | None):
        """The record s's row shows in the menu for a set saved in `mode` (App::row_record, Bind::Set): the setting
        itself where the mode is one of the menu's or not known, else its copy for the menu; itself without one."""
        c = self.copy_for_menu(s, menu)
        m = next((x for x in self.menus if x["name"] == menu), {})
        return c if c is not None and mode is not None and mode not in (m.get("modes") or []) else s

    def menu_groups(self, menu: str) -> set:
        """The (tab, group) of every row the menu places a setting on, as on the camera and the setting's own."""
        if menu not in self._groups:
            out = set()
            for s in self.doc["settings"]:
                if s.get("copy_of") is None and placed_anywhere(s) and menu in menus_of(self.doc, s):
                    p = place_in(s, menu)
                    if placed(p):
                        out |= {(camera_tab(p), camera_group(p)), (s.get("tab"), s.get("group"))}
            self._groups[menu] = out
        return self._groups[menu]

    def menus_listing(self, s) -> list:
        """The menus that list the setting (App::menus_of): placed, the menus that place it; a copy, its setting's;
        placed nowhere, the menus whose rows hold a setting of its group, else every menu."""
        if not self.menus:
            return []
        s = self.main_of(s) or s
        if placed_anywhere(s):
            return menus_of(self.doc, s)
        holding = [m["name"] for m in self.menus if (s.get("tab"), s.get("group")) in self.menu_groups(m["name"])]
        return holding or [m["name"] for m in self.menus]

    def listed(self, menu: str, mode: str | None = None, expert: bool = False) -> list:
        """Every setting the menu lists, as it lays each out (App::listed with Bind::Set(mode), mode being the shooting
        mode the live settings were saved in): a setting the camera keeps a copy of per mode as the record its row
        shows, at the setting's place under its name, and but in Expert mode none of those copies as rows of their own;
        but in Expert mode a row alone on its place (of its area, but the choices of its options and Expert mode's)
        titled by its place's last label. The definition's order; the caller filters what the Menu lists (shown)."""
        rows = []
        for s in self.doc["settings"]:
            if menu not in self.menus_listing(s):
                continue
            main = self.main_of(s)
            if main is not None and not expert and self.copy_for_menu(main, menu) is not None:
                continue
            p = place_in(s, menu)
            rec = s if expert else self.row_record(s, menu, mode)
            if rec is not s:
                b = place_in(rec, menu)
                # the copy at its setting's place, in its tab and group, under its name
                for k in ("name", "tab", "group", "row", "row_at", "row_icons", "row_tab", "row_group", "under_option"):
                    if p.get(k) is None:
                        b.pop(k, None)
                    else:
                        b[k] = p[k]
                if p.get("screen"):
                    b["screen"] = True
                if not b.get("pane") and p.get("pane") is not None:
                    b["pane"] = p["pane"]
                if not b.get("option_tree") and p.get("option_tree"):
                    b["option_tree"] = p["option_tree"]
                p = b
            rows.append(p)
        if not expert:
            def key(s):
                return (s.get("area"), tuple(s["row"]), tuple(s["row_at"]), camera_tab(s), camera_group(s))

            def head(s):
                return (s.get("area"), camera_tab(s), camera_group(s), tuple(s["row"][:-1]), tuple(s["row_at"][:len(s["row"]) - 1]))
            alone = [s for s in rows if placed(s) and s.get("under_option") is None and not s.get("expert")]
            count = collections.Counter(key(s) for s in alone)
            # titled as the camera draws the row (leaf_label), unless another row under the same heading would then be
            # titled alike
            titles = [leaf_label(s) if not on_page(s) and count[key(s)] == 1 else None for s in alone]
            alike = collections.Counter((head(s), t or s["name"]) for s, t in zip(alone, titles, strict=True))
            for s, t in zip(alone, titles, strict=True):
                if t and alike[(head(s), t)] == 1:
                    s["name"] = t
        return rows

    def layout_tab(self, s) -> str:
        # a family's setting follows the row the camera reaches it from, in that row's tab, as in layout_group
        return camera_tab(s) if self.camera else s.get("tab") or ""

    def layout_group(self, s) -> str:
        """The group `s` is listed in (App::layout_group): as on the camera, a family's setting in the group of the row
        whose option opens its page (a profile's parameters under Color/Tone's Picture Profile row), or, where it is
        on no page of its own, the camera group the definition gives it (a look's parameters sit on the look's row
        itself, as the choices beside its option), and one the definition places on no row in its family's home
        (`family_home`), under "More settings in this group". In the flat list every setting keeps its own group, so
        the family's table holds them all and counts them once."""
        return self.layout_group_memo(s) if self.camera else s.get("group") or ""

    def beside(self, own, settings: list) -> list:
        """[(setting, option)] shown beside own's options in the editor's detail panel (pages/detail.rs, beside): the
        sub-choices among `settings` (the ones the Menu lists) of own's tab as shown whose camera group is own's, a
        family's too (a Creative Look's parameters beside its row's looks)."""
        if not is_own(own):
            return []
        tab, group = self.layout_tab(own), camera_group(own)
        return sub_choices(own, [s for s in settings if self.layout_tab(s) == tab and camera_group(s) == group])

    def entry_of(self, s) -> str:
        if self.is_my_menu_place(s):
            return self.my_menu
        if self.off_menu(s):
            return self.off
        tab = self.layout_tab(s)
        return tab if (self.has_my_menu and tab == self.my_menu) or tab in self.tabs or tab == self.off else OTHER_TAB

    def entries(self, settings: list = None, in_menu: bool = False) -> list:
        """[(entry, its settings)]: the Menu's entries in order, for `settings` (shown(); by default every setting of the
        definition): the definition's tabs (My Menu's left out when it has a page of its own), Other, the entry for
        what the menus do not hold (as on the camera only), then My Menu's own tab; each only when it holds a setting,
        but the definition's tabs, which in one of the camera's menus (`in_menu`, settings from `listed`) too."""
        mine = collections.defaultdict(list)
        for s in self.doc["settings"] if settings is None else settings:
            mine[self.entry_of(s)].append(s)
        names = [t for t in self.tabs if not (self.has_my_menu and t == self.my_menu) and t not in (OTHER_TAB, self.off) and (not in_menu or mine.get(t))]
        names += [t for t in (OTHER_TAB, self.off) + ((self.my_menu,) if self.has_my_menu else ()) if mine.get(t)]
        return [(t, mine.get(t, [])) for t in names]

    def groups(self, entry: str, settings: list, menu: str | None = None) -> list:
        """[(group, family or None, rows)]: a tab's groups as tab_groups orders them, each a list of rows of linked
        settings; where a family's table is shown (`family_table`: the flat list's and Expert mode's), the family's
        settings first, all in one row (its table), and no group of the family's own beside it; then the camera's
        groups in the camera's order, a family's settings among them in the group the camera reaches them from
        (`layout_group`), its page's rows under the row that opens it (`lay_out`)."""
        off = entry == self.off
        # a family's table first, where one is shown: its settings by the definition's groups, which are its columns,
        # before the layout's grouping takes them, so the table is the same in the flat list and in Expert mode
        table = not off and self.family_table
        out = []
        if table:
            for f in self.families:
                fam = self.family_settings(settings, f["prefix"])
                if fam:
                    out.append((f.get("title") or f["prefix"], f, [fam]))
        groups = {}
        for s in settings:
            g = f"{s.get('tab')} > {s.get('group')}" if off else self.layout_group(s)
            groups.setdefault(g, [s.get("order", 0), []])[1].append(s)
        if table:
            groups = {g: v for g, v in groups.items() if not any(g.startswith(f["prefix"]) for f in self.families)}
        at = {t: i for i, t in enumerate(self.tabs)}
        order = (lambda kv: (at.get(kv[1][1][0].get("tab"), len(at)), kv[1][0], kv[0])) if off else \
            (lambda kv: group_key(kv[1][0], kv[0], kv[1][1])) if self.camera else (lambda kv: (kv[1][0], kv[0]))
        for g, (_, items) in sorted(groups.items(), key=order):
            rows = []
            by_key_idx = {}
            by_place = collections.defaultdict(list)
            for s in items:
                # one setting kept in several records: the same name in the same place on the camera, as the window
                # has it (App::same_row, whose group this bucket answers for, and which keeps a record the definition
                # places on no row apart from another of its name in another group)
                tab, grp = self.layout_tab(s), self.row_group_of(s)
                hit_key = by_key_idx.get((s["key"], tab, grp))
                hit_place = None
                if s.get("copy_of") is None:
                    place_k = (s.get("name"), _row_bucket(s), s.get("under_option"), tab, grp)
                    hit_place = next(((idx, r) for idx, r in by_place.get(place_k, ()) if same_row(r[0], s)), None)
                match = min((c for c in (hit_key, hit_place) if c is not None), key=lambda c: c[0], default=None)
                if match is None:
                    row_idx = len(rows)
                    new_row = [s]
                    rows.append(new_row)
                    by_key_idx.setdefault((s["key"], tab, grp), (row_idx, new_row))
                    if s.get("copy_of") is None:
                        place_k = (s.get("name"), _row_bucket(s), s.get("under_option"), tab, grp)
                        by_place[place_k].append((row_idx, new_row))
                else:
                    match[1].append(s)
            out.append((g, None, rows))
        raw_menu = self.doc.get("menu") or []
        if not off and self.camera and self.show_no_record and entry in self.tabs and raw_menu:
            menu_min = {}
            for m in raw_menu:
                if menu is not None and m.get("menus") and menu not in m["menus"]:
                    continue
                if m.get("tab") == entry and m.get("group"):
                    mg = m["group"]
                    menu_min[mg] = min(menu_min.get(mg, m["order"]), m["order"])
            first_menu_name = self.menus[0]["name"] if self.menus else None
            group_menus = collections.defaultdict(set)
            if menu is not None and menu != first_menu_name:
                for s in self.doc["settings"]:
                    if s.get("copy_of") is None and placed_anywhere(s):
                        ms = set(menus_of(self.doc, s))
                        for p in [s] + [place_in(s, mm) for mm in s.get("row_places") or {}]:
                            if placed(p) and camera_tab(p) == entry:
                                group_menus[camera_group(p)] |= ms
            excluded_other_mode = {
                mg for mg, ms in group_menus.items()
                if menu is not None and menu != first_menu_name and ms and menu not in ms
            }
            missing = sorted((ord_v, mg) for mg, ord_v in menu_min.items() if mg not in groups and mg not in excluded_other_mode)
            if missing:
                def _anchor(item):
                    g_name, fam, rows = item
                    if fam is not None:
                        return None
                    lead = next((r[0] for r in rows if placed(r[0])), None)
                    if lead is not None:
                        ct, cg = camera_tab(lead), camera_group(lead)
                        if ct == entry and cg in menu_min:
                            return menu_min[cg]
                    return menu_min.get(g_name)

                anchors = [_anchor(it) for it in out]
                for ord_v, mg in missing:
                    fallback = next((i + 1 for i in range(len(anchors) - 1, -1, -1) if anchors[i] is not None),
                                    next((i for i, (_, fam, _) in enumerate(out) if not fam), len(out)))
                    pos = next((k for k, a in enumerate(anchors) if a is not None and a > ord_v), fallback)
                    out.insert(pos, (mg, None, []))
                    anchors.insert(pos, ord_v)
        return out

    @staticmethod
    def family_settings(settings: list, prefix: str) -> list:
        """The settings of the family `prefix` among `settings`, as its table holds them (App::family_settings): by
        the definition's groups, which are the table's columns, in the flat list's order - a group by its place in
        the definition, then by its name - each group's settings as `settings` holds them."""
        buckets = {}
        for s in settings:
            g = s.get("group") or ""
            if g.startswith(prefix):
                buckets.setdefault(g, [s.get("order", 0), []])[1].append(s)
        return [x for _, (_, v) in sorted(buckets.items(), key=lambda kv: (kv[1][0], kv[0])) for x in v]
