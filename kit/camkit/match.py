"""Matching an option's reading to its label: one set of rules for every prover.

OCR slips that must still match: case and spacing, a dot dropped ("Sec" / "Sec."), "l" / "1" / "|"
and "O" / "0", Cyrillic look-alikes ("С.Temp", "120р"), the radio ring read before or after the
label ("o Standard", "4 O"), an odd letter in a long word ("Contlnuous").
Labels that must never match, each once taken for the other on the a1 II:
  "1/4000" / "1/400", "1/10000" / "1/1000"   digits are compared exactly
  "F1.1" / "F11"                             a decimal point between digits is kept
  "Cont. Shooting: Hi+" / "...: Lo"          a close reading must end on the same word
  "Lo" / "10"                                a word is not a number, whatever its look-alikes
  "Lo (E-Shutter)" / "Hi(E-Shutter)"         a short word (3 letters or fewer) is compared exactly

Row labels (`prove_run.closest_row`) and picker function names (`prove_run.closest_function`) keep
their own matchers: they pick the clearly closest of many readings, with a margin over the next.
"""
import collections
import difflib
import functools
import re

CYRILLIC = str.maketrans("аеорсухкмтвн", "aeopcyxkmtbh")    # lower case of OCR's look-alikes ("С.Temp", "120р")
# Cyrillic letters the screen readers return for Latin ones ("С.Temp./Filter"), both cases, as the camera's labels are
# mended in camkit.placement and camkit.option_tree (camkit.safety folds these and more)
LOOKALIKES = str.maketrans("СсАаЕеОоРрТтНМВКХху", "CcAaEeOoPpTtHMBKXxy")

_DEC_DOT = re.compile(r"(?<=\d)\.(?=\d)")
_WS_DOT = re.compile(r"[\s.\u2026]+")
_FOLD_TRANS = str.maketrans("l1|0", "iiio")
_DOT_DIGIT = re.compile(r"\d\.\d")
_OK_RE = re.compile(r"(?<![a-z0-9])ok(?![a-z0-9])")
_CLEAN_1 = re.compile(r"^[•·◦●○›▸▶>]\s*")
_CLEAN_2 = re.compile(r"^[oO0]\s+(?=\S)")
_CLEAN_3 = re.compile(r"^[oO](?=[\d+\-±‡])|^0(?=\d)")
_CLEAN_4 = re.compile(r"(?<=\S)\s+[oO]$")
_NORM_1 = re.compile(r"^[‡±I|]\s*(?=\d)")
_NORM_2 = re.compile(r"^1(?=0\.0+$)")
_NORM_3 = re.compile(r"^[+-]\s*(?=0(?:\.0+)?$)")
_NUM_FULL = re.compile(r"[\d\s.,/:+\-±\"']+")
_DIGIT = re.compile(r"\d")
_WORD_RE = re.compile(r"[^\W_]+\+?|\+")
_SPLIT_RE = re.compile(r"[\s:]+")


@functools.lru_cache(maxsize=8192)
def _folded(t: str) -> str:
    t = t.lower().translate(CYRILLIC).replace("″", '"').replace("”", '"').replace("“", '"').replace("''", '"')
    return _WS_DOT.sub("", t.translate(_FOLD_TRANS))


@functools.lru_cache(maxsize=8192)
def _key_str(s: str) -> str:
    return _folded(_DEC_DOT.sub("p", s))


def key(t) -> str:
    """Compared without case, spaces, dots or OCR look-alikes (a leading number is kept); the seconds mark after a
    shutter time is one character however it is drawn (2", 2″, 2”, or two apostrophes 2'': the readers differ,
    ). A decimal point between two digits stays, as norm keeps it ("p"): "F1.1" is never F11, nor 1.3" 13"
    (it merged 124 pairs of options of one setting on the a1 II's definition until the review, finding
    13). A reading that lost its point is a doubt where that point told two options apart (lost_point)."""
    return _key_str(str(t or ""))


def loose(t) -> str:
    """key without its decimal points: what a reading that lost its point folds to (key)."""
    return _folded(str(t or ""))


def lost_point(reading, options) -> bool:
    """Whether `reading`, which holds no decimal point between digits, may be an option that lost its point: two or
    more of `options` fold to its key once their points are dropped (loose), so its text cannot tell which ("13\\""
    where the list holds 1.3" and 13", "F11" beside F1.1). Such a reading is a doubt, never a match: the caller asks
    the reader or fails closed, as it did when key merged the two."""
    t = str(reading or "")
    if _DOT_DIGIT.search(t):
        return False
    k = loose(t)
    return bool(k) and sum(1 for o in options or () if loose(o) == k) > 1


def offers_ok(text) -> bool:
    """A screen's footer offers OK: the word OK in any case, its Cyrillic look-alikes folded (CYRILLIC: OCR reads "ОK"
    and "Ок") and a 0 taken for the O, never inside a word or a number ("Look", "10K")."""
    t = str(text or "").lower().translate(CYRILLIC).replace("0", "o")
    return _OK_RE.search(t) is not None


@functools.lru_cache(maxsize=8192)
def _clean_str(s: str) -> str:
    t = _CLEAN_1.sub("", s.strip())
    t = _CLEAN_2.sub("", t)
    t = _CLEAN_3.sub("", t)
    t = _CLEAN_4.sub("", t)
    return t.strip()


def clean(t) -> str:
    """An option's reading without its radio mark: a grey dot before most options, a ring before or
    after the selected one, which OCR reads as "o", "O" or a "0" glued to the label."""
    return _clean_str(str(t or ""))


@functools.lru_cache(maxsize=8192)
def _norm_str(s: str) -> str:
    t = _NORM_1.sub("", _clean_str(s))
    t = _NORM_2.sub("", t)                  # "10.0": the ± read as a one
    t = _NORM_3.sub("", t)
    return _key_str(_DEC_DOT.sub("p", t))


def norm(label) -> str:
    """The option's key: the ± before a zero reads as "‡", "I" or "+" too, and a decimal point
    between digits stays ("F1.1" against "F11")."""
    return _norm_str(str(label or ""))


@functools.lru_cache(maxsize=8192)
def _numeric_str(s: str) -> bool:
    return bool(_NUM_FULL.fullmatch(_clean_str(s))) and bool(_DIGIT.search(s))


def _numeric(t) -> bool:
    return _numeric_str(str(t or ""))


@functools.lru_cache(maxsize=8192)
def _wordy_str(s: str) -> bool:
    return not _DIGIT.search(_clean_str(s))


def _wordy(t) -> bool:
    return _wordy_str(str(t or ""))


@functools.lru_cache(maxsize=8192)
def _words_str(s: str) -> tuple:
    return tuple(_WORD_RE.findall(_key_str(_clean_str(s))))


def _words(t) -> list:
    """Words as key() spells them, split at the punctuation key() keeps ("Lo (E-Shutter)": lo, e, shutter)."""
    return list(_words_str(str(t or "")))


@functools.lru_cache(maxsize=8192)
def _last_norm_str(s: str) -> str:
    return _norm_str(_SPLIT_RE.split(_clean_str(s).strip())[-1])


def same(a, b) -> bool:
    na, nb = norm(a), norm(b)
    if na == nb:
        # "Lo" and "10" share a key: a number never matches a word
        return not ((_numeric(a) and _wordy(b)) or (_numeric(b) and _wordy(a)))
    if _DIGIT.search(str(a)) or _DIGIT.search(str(b)):
        return False
    la, lb = len(na), len(nb)
    if (2.0 * min(la, lb)) / (la + lb) < 0.85 or difflib.SequenceMatcher(None, na, nb).ratio() < 0.85:
        return False
    wa, wb = _words_str(str(a or "")), _words_str(str(b or ""))
    if len(wa) == len(wb) and any(x != y and min(len(x), len(y)) <= 3 for x, y in zip(wa, wb, strict=True)):
        return False
    ta, tb = _last_norm_str(str(a or "")), _last_norm_str(str(b or ""))
    if ta == tb:
        return True
    lta, ltb = len(ta), len(tb)
    return min(lta, ltb) >= 5 and (2.0 * min(lta, ltb)) / (lta + ltb) >= 0.8 and difflib.SequenceMatcher(None, ta, tb).ratio() >= 0.8


def index_of(options: list, reading) -> int | None:
    """The one option the reading names: exactly, else the only one it matches."""
    hits = [i for i, o in enumerate(options) if norm(o) == norm(reading) and same(o, reading)]
    if not hits:
        hits = [i for i, o in enumerate(options) if same(o, reading)]
    return hits[0] if len(hits) == 1 else None


def ending_option(options: list, reading) -> int | None:
    """The one option whose label ends the reading whole after at least one word before it (an icon's leftovers): the
    reading's last words from a word's start, joined, as index_of compares a label exactly (norm, spaces aside, and a
    number never a word), so letters and digits are compared exactly and the label never begins inside a word
    ("XAVHS XAVC HS 4K" is XAVC HS 4K, never XAVC S 4K; "XAVSI XAVC S-I HD" never XAVC S HD; 8K never 4K), while a space
    OCR lost or put inside the label is no other label ("XANCS-I XAVC S-IHD", the a1 II's lit bar on every pass of
    kit2_breadth_fmt_XAVC_SI_HDb, is XAVC S-I HD, as index_of names "XAVC S-IHD"). None where no label ends
    the reading, or two do (fail closed: "4K" and "XAVC 4K" both end "XAVES XAVC 4K")."""
    end = _ending(options, reading)
    return end[0] if end else None


def _ending(options: list, reading) -> tuple | None:
    """(the option, how many of the reading's words stand before its label) for ending_option's one option; None where
    no label or two end the reading."""
    words = clean(reading).split()
    hits = {}
    for k in range(len(words) - 1, 0, -1):          # the shortest ending first: the most words left before the label
        t = " ".join(words[k:])
        for i, o in enumerate(options):
            if i not in hits and str(o or "").strip() and norm(t) == norm(o) and same(t, o):
                hits[i] = k
    return next(iter(hits.items())) if len(hits) == 1 else None


def icon_named(options: list, reading) -> int | None:
    """The one option a list row's reading names where the row may draw an icon OCR reads as text before its label:
    the reading as index_of names it, its radio mark left out (clean); else the one option whose label ends it whole
    after the icon's leftovers (ending_option), provided the leftovers, and each part of them cut at a space, name no
    other option (index_of); else none. The a1 II's Aspect Ratio list draws a boxed ratio before each ratio, its bar read
    "3:2 3:2" (kit2_a1fin_probe_keep 00082_down.png); its Movie File Format list a two-line boxed icon
    ("XAVC S" over "HD"), read garbled before the label, "XAVES XAVC S HD" (kit2_breadth_fmt_XAVC_HS_8K 00098_down.png,
    ). Digits are compared exactly: "16:9" is never "1:1" nor "6:9", "... XAVC HS 4K" never XAVC S 4K; a
    reading no label ends names none, one whose leftovers name another option ("4:3 16:9") names none (fail closed), and
    one that names an option whole is never cut ("Auto Manual" is that option, not Manual)."""
    t = clean(reading)
    i = index_of(options, t)
    if i is not None:
        return i
    end = _ending(options, t)
    if end is None:
        return None
    i, before = end
    left = clean(t).split()[:before]                # the icon's leftovers: the words before the label
    named = {index_of(options, " ".join(part)) for k in range(1, len(left) + 1) for part in (left[:k], left[-k:])}
    return i if named <= {i, None} else None


def table_row_label(labels) -> str:
    """A setting table's row label as the cells of the row read it (kit/table_walk.py reads it for each cell from the
    screen's left edge to the cell, so a cell further right reads the values of the cells before it glued on: "File
    Format RAW" on Slot 2's cell, "Rear Dial L -- --" on My Dial 3's), an icon read as a letter or a mark before it
    ("dFile Format", "•File Format", "mFront dial"): the longest stretch every reading shares, then without a mark or
    a lone letter glued before it and without "--" after it. A row read once keeps that reading, so cleaned. The value
    a cell held is the camera's own setting (docs/decisions/0016), never part of a row's name."""
    texts = [str(t).strip() for t in dict.fromkeys(labels) if str(t or "").strip()]
    if not texts:
        return ""
    common = texts[0]
    for t in texts[1:]:
        m = difflib.SequenceMatcher(None, common, t, autojunk=False).find_longest_match(0, len(common), 0, len(t))
        common = common[m.a:m.a + m.size]
    shortest = min(texts, key=len)
    if len(re.findall(r"[^\W\d_]", common)) < 3 or 2 * len(common.strip()) < len(shortest.strip()):
        common = shortest                     # readings too far apart to share a name: the shortest, cleaned
    common = re.sub(r"(?:\s+-{2,})+\s*$", "", common.strip())
    common = re.sub(r"^[^\w(]+", "", common)
    common = re.sub(r"^[a-z](?=[A-Z][a-z])", "", common)
    return common.strip()


def table_cells(cells: list) -> dict:
    """{index into cells: its row label as the row reads it (table_row_label)}: cells is [(the row, the label read on
    that cell)], the row any value one row's cells share (their height on the screen, with the table's name)."""
    rows = collections.defaultdict(list)
    for i, (y, label) in enumerate(cells):
        rows[y].append((i, label))
    return {i: table_row_label([lab for _, lab in got]) for got in rows.values() for i, _ in got}


def walked_cell_names(t: dict) -> list:
    """The name of each cell of one screen of kit/table_walk.py's tables.json (t: that screen's entry), in the order of
    t["cells"], as kit/proving/tables.py's table_jobs names its jobs: "<row label> / <column label>", a table's row as
    all that row's cells read it (table_cells), a Fn Menu's by its section; a name that is empty or that two cells of
    the screen share (unread or repeated headers) takes the cell's place after it ("... @x,y")."""
    cells = t.get("cells") or []
    rows = table_cells([(c["pos"][1], c["row_label"]) for c in cells]) if t.get("screen") == "table" \
        else {i: c["row_label"] for i, c in enumerate(cells)}
    names = [f"{rows[i]} / {c['col_label']}".strip(" /") for i, c in enumerate(cells)]
    count = collections.Counter(names)
    return [n if n and count[n] == 1 else f"{n} @{c['pos'][0]},{c['pos'][1]}".strip() for n, c in zip(names, cells, strict=True)]


def walked_key(row: str, t: dict, page: dict, it: dict) -> tuple:
    """(its cell, its name) of one key or Dial/Wheel cell `it` on a page of a Custom Key screen of tables.json (t: that
    screen's entry, row: its key there), as kit/proving/tables.py's key_jobs names its jobs: cell [page, "key", row] or
    [page, x, y] (the grid cell's centre); the name the key's reading (a grid cell's with its column), or its page and
    place when unread, then "@<cell>" (key names repeat across pages' OCR), and for the second screen of a row the words
    that tell it apart in front ("movie: AEL Button @0.key.0")."""
    if "row" in it:
        cell, name = [page["tab"], "key", it["row"]], it.get("key") or f"page {page['tab'] + 1} key {it['row'] + 1}"
    else:
        cell = [page["tab"], *it["pos"]]
        name = " / ".join(x for x in (it.get("key"), it.get("col_label", "")) if x) or \
            f"page {page['tab'] + 1} cell {it['pos']}"
    name = f"{name} @{'.'.join(str(x) for x in cell)}"
    if t.get("nth"):
        name = f"{row[len(t['path'][0]):].strip(' ()')}: {name}"
    return cell, name


def walked_rows(tables: dict, name: str) -> dict:
    """{the report's row name: the walked cell, key or tile} of one screen of kit/table_walk.py's tables.json (`name`, its
    key there), every cell the walk saw, as kit/proving/tables.py names its jobs and kit/pass2_report.py its rows
    ("<menu path> / <cell's name>": walked_cell_names, walked_key): the way from a row of the report, whose proofs
    say which record the cell writes, to the list the walk read there. {} for a screen the file does not hold."""
    t = tables.get(name) or {}
    path = " > ".join(t.get("path") or [name])
    if t.get("screen") == "keyset":
        return {f"{path} / {walked_key(name, t, page, it)[1]}": it for page in t.get("pages") or []
                for it in page.get("items") or []}
    return {f"{path} / {n}": c for n, c in zip(walked_cell_names(t), t.get("cells") or [], strict=True)}


# a picker label's leading icon, as OCR reads it: a stray mark or letter or two before a space
# ("• S Creative Look"), non-word icon glyphs glued directly onto the name ("&ISO", "*Send", "••SteadyShot"),
# or a single icon glyph glued directly before standalone "ISO" ("BISO", "RISO", "SISO", "8IS0")
ICON = re.compile(r"^(?:\S{1,2}\s+|[^\w\s]+)*(?:[A-Za-z0-9](?=IS[O0]$))?")


def function_name(label: str) -> str:
    """A picker label without the function's icon, which OCR reads as a stray mark or letter or two
    ("• S Creative Look", "R Focus Area", "% Focus Area"), compared like an option's label (key)."""
    return key(ICON.sub("", label))


def label_numbers(label: str) -> tuple:
    """The numbers a picker label holds, its icon aside (function_name's): ("3",) for "Recall Custom hold 3"."""
    return tuple(re.findall(r"\d+", ICON.sub("", str(label or ""))))


def nearness(x, y) -> float:
    """How near two picker labels read, their icons aside (function_name): same_functions takes them for one function
    at 0.8 or more."""
    return difflib.SequenceMatcher(None, function_name(x), function_name(y)).ratio()


def turns(a: list, b: list, numbers: bool = False, free=frozenset()):
    """Each turn r of b at which a lists the same functions in the same order (same_functions): a's place i beside b's
    place (i + r) % len(b), every pair near (nearness 0.8 or more) and, with `numbers`, holding the same numbers
    (label_numbers) unless b's place is in `free` (an icon place, writer/offered.py's icon_places: there the reader
    gives an icon drawn by the function's name as differing digits). A generator; nothing when the lengths differ."""
    if len(a) != len(b):
        return
    n = len(b)
    alike = lambda x, j: nearness(x, b[j]) >= 0.8 and (not numbers or j in free or label_numbers(x) == label_numbers(b[j]))
    for r in range(n):
        if alike(a[0], r) and all(alike(a[i], (i + r) % n) for i in range(1, n)):
            yield r


def same_functions(a: list, b: list, numbers: bool = False, free=frozenset()) -> bool:
    """Two pickers list the same functions in the same order, allowing OCR's slips in each label
    (My Dial's twelve cells: "Move AF Frame +>: L" / "Move AF Frame+: L"). A walk
    starts each list at the slot's saved function, so b may be a's list turned round (Fn Menu). With `numbers`, each
    pair also holds the same numbers (label_numbers): a slip's tolerance takes "Hold 3" for "Hold 4", and a writer that
    lends one list's codes to another must not; but not at b's places in `free`, where the reader reads an icon beside
    the function's name as digits that differ from screen to screen ("8Var. Shutter", "S Var. Shutter")."""
    return next(turns(a, b, numbers, free), None) is not None


def cell_options(proofs: list, tables: dict | None) -> tuple:
    """(proof lines with each setting table cell named as the walked table names it now, {each name a cell kept by its
    own reading: why}). A line written names its cell by the reading of that cell alone ("<row
    label> / <column label>", the row label read from the screen's left edge to the cell, the values of the cells
    before it glued on: values the camera held, decision 16). tables is kit/table_walk.py's tables.json (None when
    there is none): the line takes the name of the walked cell (walked_cell_names) of its table (its path and "nth")
    whose place is the line's own "cell" [x, y], the place the guard, so two cells whose readings clean to one name are
    never one, nor is a cell another walk put elsewhere. A line no walked cell matches (no table file, or none at its
    place) keeps its own reading, cleaned (table_row_label), with its place after it ("... @x,y"): a name of its own,
    never merged with another cell's, and returned with why, for the report to say (pass2_report). A line of another
    kind, a Fn Menu tile, a key, or a cell named by its place ("... @x,y") stays as it was."""
    def cell(r):
        return r.get("kind") == "table" and r.get("screen", "table") == "table" and isinstance(r.get("option"), str) \
            and " @" not in r["option"] and isinstance(r.get("cell"), list) and len(r["cell"]) == 2

    walked = {}
    for t in (tables or {}).values():
        if t.get("screen") == "table":
            for c, name in zip(t.get("cells") or [], walked_cell_names(t), strict=True):
                walked[(tuple(t.get("path") or ()), t.get("nth", 0), tuple(c["pos"]))] = name
    out, unwalked = list(proofs), {}
    for i, r in enumerate(proofs):
        if not cell(r):
            continue
        x, y = r["cell"]
        name = walked.get((tuple(r.get("path") or ()), r.get("nth", 0), (x, y)))
        if name is None:
            row, sep, col = r["option"].rpartition(" / ")
            row, col = (row, col) if sep else (r["option"], "")
            name = f"{f'{table_row_label([row])} / {col}'.strip(' /')} @{x},{y}".strip()
            unwalked[name] = "no table file (kit/table_walk.py's tables.json)" if not tables else \
                f"no cell of the walked table {' > '.join(r.get('path') or ())} at {x},{y}"
        if name != r["option"]:
            out[i] = {**r, "option": name}
    return out, unwalked
