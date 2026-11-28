"""Network decisions, look-lap rules, identity-screen detection, and withheld screen fields."""
import re
import sys

from .inputs import (
    canonical_input,
    fold,
)
from .rows import (
    LIFT_ADDRESS,
    LIFT_IDENTITY,
    MOTION,
    NETWORK_LIFT,
    _ACTION_RE,
    _ACTION_WORD_RE,
    _ADDRESS_SCREENS,
    _CARDS,
    _CREDENTIALS,
    _CREDENTIALS_RE,
    _IDENTITY,
    _NOT_LIFTED_WHY,
    _Rx,
    _agreed,
    _named_otherwise,
    _pairs,
    _read_otherwise,
    _sources,
    _valid_day,
    address_screen,
    clean_label,
    deslip,
    lift_class,
    never_choose,
    never_lifted,
    never_open,
    one_apart,
    plain_view,
    question_mark,
    readings,
)

def _pkg():
    return sys.modules[__package__]


# What a name a network decision gives must be judged alike as written and with its words run together or split
# (_read_otherwise): its class (lift_class), and whether no option of it is chosen (never_choose)
NETWORK_JUDGES = (("its class", lift_class, True), ("whether no option of it is chosen", never_choose, False))


def network_refused(row) -> str | None:
    """Why a network decision cannot name `row`, or None: the row must be one label as the camera writes it (no path),
    of a class a network decision lifts (lift_class: a Wi-Fi or Bluetooth setting, an address screen, or an identity,
    connection or region row of _IDENTITY_LIFTABLE) and of nothing else. Credentials, the cards, Initialize, Reset
    Network Set., an action (SSID/PW Reset, WPS Push, Pairing, Reset Transfer Status), the identity rows that stay
    closed (_IDENTITY_FIXED: the serial number among them, and the rows whose opening may start or end a connection or
    act, _NOT_LIFTED_WHY saying why), anything that reads as another class too, and a name the list does not know or
    that names a group ("Wi-Fi") are refused. So is a name that reads otherwise once its words are run together or
    split than as written, in its class or in whether no option of it is chosen ("USBConnection Mode", "Wake OnLAN",
    "Wi-Fi Conn ect": _read_otherwise): a decision names the row as the camera writes it, as the definition and the page
    model write it (2026-11-14, a review: such a name got past never_choose's word boundaries)."""
    if not isinstance(row, str) or not row.strip():
        return "a row is named by its label, as the camera writes it"
    if ">" in row:
        return "a row is named by its own label, not a path"
    cls = lift_class(row)
    what = _read_otherwise(row, NETWORK_JUDGES) if cls else ""
    if what:
        return _named_otherwise(row, what, "the definition and the page model")
    if cls:
        return None
    for rx, why in _NOT_LIFTED_WHY:
        if any(rx.search(r) for r in readings(row)):
            return f"{why}: no decision opens it (docs/decisions/0008)"
    hard = never_lifted(row)
    if hard:
        return hard
    why = never_open(row)
    if not why:
        return ("not a row the never-open list names that a decision may open: a group's or an unknown name opens "
                "nothing")
    return f"{why}: no decision opens that"


def plain(text) -> str:
    """A label, an option or a value as the network checks compare them: folded (fold), the signs at either end that an
    icon, a radio button or a stop reads as left out (a + or - sign kept), spacing one space, case folded. No short
    first word is dropped (clean_label drops one for the other guards, an icon OCR reads as letters): the whole text is
    compared, so "No Wi-Fi Connect" is never "Wi-Fi Connect"."""
    t = re.sub(r"^[^0-9A-Za-z(+\-±]+|[^0-9A-Za-z)+\-±%]+$", "", fold(text).strip())
    return " ".join(t.split()).casefold()


# The words a button or a key says (an OK, a Cancel, a keyboard's Done), which no decision names as an option: Enter on
# one commits or cancels, whatever the decision meant (option_refused)
BUTTON_WORDS = frozenset({"ok", "enter", "execute", "yes", "no", "cancel", "set", "done", "return", "stop", "start",
                          "resume", "retry", "later", "abort", "quit", "not now"})


def option_refused(option) -> str:
    """Why a network decision may not name `option` as one the kit chooses, or "": an option is a row's own value as
    the list writes it ("On", "Off", "Enable", "5GHz"), compared folded (plain). Refused: no text, one character (a
    keyboard's key, a lone digit), a button's word (BUTTON_WORDS: OK, Execute, Cancel, Done...), and anything the
    never-open list names (never_open: credentials, an action, an identity or connection row) or that names identity or
    credentials on a screen (identity_screen: a password, an SSID, a PIN, a pairing)."""
    seen = _pkg().plain(option) if isinstance(option, str) else ""
    if not seen:
        return "an option is named by its text, as the list writes it"
    if len(seen) == 1:
        return "one character is a keyboard's key or a digit, never an option a decision names"
    if seen in BUTTON_WORDS:
        return "a button's word, which commits or cancels, never an option a decision names"
    why = never_open(option) or identity_screen(option)
    return f"it reads as what no decision lets the kit choose ({why})" if why else ""


def _network_decisions(scope) -> tuple:
    """(rows {row: date}, options {row: [options a decision lets the kit choose]}, refusals) of a reviewed scope's
    network decisions: network_decided's reading, with each decision's "options"."""
    rows, options, refusals = {}, {}, []
    decisions = scope.get("decisions") if isinstance(scope, dict) else None
    for i, d in enumerate(decisions if isinstance(decisions, list) else []):
        if not isinstance(d, dict) or d.get("lifts") != NETWORK_LIFT:
            continue
        where, day = f"decision {i + 1}", d.get("date")
        if not _valid_day(day):
            refusals.append(f"{where}: its date {day!r} is not a day written YYYY-MM-DD, today or before, so it lifts "
                            "nothing")
            continue
        if not isinstance(d.get("why"), str) or not d["why"].strip():
            refusals.append(f"{where} ({day}): it says no why, so it lifts nothing")
            continue
        # what only an owner decision may say: a network decision opens its rows to look and to choose named options,
        # never to confirm, to lose the link or to keep values (2026-11-13, a review)
        owned = [k for k in _pkg().OWNER_ONLY_KEYS if k in d]
        if owned:
            refusals.append(f"{where} ({day}): it says {', '.join(map(repr, owned))}, which only an owner decision "
                            "(\"lifts\": \"owner\") may say, so it lifts nothing")
            continue
        named = d.get("rows")
        if not isinstance(named, list) or not named:
            refusals.append(f"{where} ({day}): it names no rows")
            continue
        accepted = []
        for row in named:
            why = network_refused(row)
            if why:
                refusals.append(f"{where} ({day}) names {row!r}: {why}")
            else:
                rows.setdefault(row.strip(), day)
                accepted.append(row.strip())
        chosen = d.get("options")
        if chosen is None:
            continue
        if not isinstance(chosen, dict):
            refusals.append(f"{where} ({day}): its \"options\" is not an object naming, for a row it names, the options "
                            "the kit may choose ({\"<row>\": [\"<option>\", ...]})")
            continue
        listed = {r.strip() for r in named if isinstance(r, str)}
        for row, opts in chosen.items():
            if not isinstance(row, str) or row.strip() not in listed:
                refusals.append(f"{where} ({day}): its \"options\" name {row!r}, a row it does not name in \"rows\"")
            elif not isinstance(opts, list) or not opts or not all(isinstance(o, str) and _pkg().plain(o) for o in opts):
                refusals.append(f"{where} ({day}): its \"options\" for {row!r} are not a list of option names")
            elif any(option_refused(o) for o in opts):
                bad = next(o for o in opts if option_refused(o))
                refusals.append(f"{where} ({day}): its \"options\" for {row!r} name {bad!r}: {option_refused(bad)}")
            elif address_screen(row):
                refusals.append(f"{where} ({day}): its \"options\" name {row!r}, an address screen, which has no "
                                "option to choose")
            elif never_choose(row):
                refusals.append(f"{where} ({day}): its \"options\" name {row!r}: {never_choose(row)} (the choice drops "
                                "the link, starts a connection or a pairing, or changes what no file puts back)")
            elif row.strip() in accepted:
                have = options.setdefault(row.strip(), [])
                have += [o.strip() for o in opts if _pkg().plain(o) not in {_pkg().plain(x) for x in have}]
    return rows, options, refusals


def network_decided(scope) -> tuple[dict, list]:
    """({row: the decision's date}, [why each other thing is refused]) of a reviewed scope's dated owner decisions that
    open Wi-Fi and Bluetooth rows: {"lifts": "network", "date": "YYYY-MM-DD", "rows": [labels], "why": "...", and,
    to let the kit choose some options, "options": {"<row>": ["<option>", ...]}} under "decisions" (decision 8). A
    decision without "lifts": "network" counts for nothing here (a motion decision, or one that names a row to keep it
    by hand, as the a1 II's owner's of 2026-10-30 named Bluetooth Rmt Ctrl); one with it but no valid date (a day today
    or before), no why or no rows is refused whole; each row it names that network_refused refuses (credentials,
    identity, an action, the serial number, a vague name) is refused alone, and so is an "options" that is no object, or
    names a row the decision does not name, an address screen, no list of options or an option option_refused refuses
    (one character, a button's word, a name of the never-open list or of identity). A row named twice keeps its first
    date. The options are network_options'."""
    rows, _, refusals = _network_decisions(scope)
    return rows, refusals


def network_options(scope) -> dict:
    """{row: [the options a dated owner decision lets the kit choose in it]} for the rows network_decided accepts. A
    row with none is opened to look only: its options are read, and none is chosen (look_refused)."""
    return _network_decisions(scope)[1]


def row_read_as(row: str, texts) -> bool:
    """Whether `texts`, every reading the page model keeps of one menu row (its label and each reader's reading of it),
    stand for the decided row `row`: one reading of it is `row` exactly once folded (plain), and every reading of it is
    of `row`'s own class (lift_class, the same for each: none names an action, credentials, the cards, Initialize, an
    identity row that stays closed, sound, light or motion, or another class, and none names nothing the list holds). A
    reader that read the row right then vouches for the readings beside it ("LANIP Address Setting", OCR's reading of
    the Wired LAN page's icon glued to "IP Address Setting", with the vision reader's "IP Address Setting"), and no
    reading of the row widens the class the row is judged by. Each class is judged in both views and holds only where
    they agree (_agreed): a reading of the class only once its spaces are taken out ("IPAddress Setting") vouches for
    nothing, as before 2026-11-14."""
    cls, want = _agreed(lift_class, row), _pkg().plain(row)
    texts = [t for t in texts or () if isinstance(t, str) and t.strip()]
    if cls is None or not want or want not in {_pkg().plain(t) for t in texts}:
        return False
    return all(_agreed(lift_class, t) == cls for t in texts)


# What OCR reads a row's icon as, glued to the front of its label: the a1 II's Wired LAN page draws a LAN icon, read as
# "LAN" in "LANIP Address Setting" (2026-11-13). At most this many letters or digits, with no space after them
ICON_MAX = 4


def group_words(group) -> set:
    """The words of a menu group's name (its letters and digits, folded: "Wired LAN" is wired and lan)."""
    return set(re.findall(r"[0-9a-z]+", _pkg().plain(group or "")))


def glued_icon(prefix: str, row: str, group) -> str | None:
    """Why `prefix`, read glued to the front of the decided row `row`'s label on a page of the menu group `group`, is no
    icon of that page, or None when it may be one: it must be a word of the group's own name (group_words: "lan" of
    "Wired LAN"), at most ICON_MAX letters and digits; never_open must name nothing in it alone and identity_screen
    nothing either (a WPS, a PW, a PIN glued on is no icon: their word-boundary patterns never fire on glued text); and
    the label read with it set apart must stay of `row`'s class (lift_class). A word read in front of a label ("No",
    "Off", "Del") is no icon of the page, and stays another label."""
    p = fold(prefix).casefold()                     # as read, a space after it kept: "lan " is no glued icon
    if not p or len(p) > ICON_MAX or p not in group_words(group):
        return f"{p!r} is no word of the page's group {group!r} of at most {ICON_MAX} letters"
    why = never_open(p) or identity_screen(p)
    if why:
        return f"{p!r} reads as what the never-open list or identity holds ({why})"
    cls = _agreed(lift_class, row)
    if cls is None or _agreed(lift_class, f"{p} {row}") != cls:
        return f"{row!r} read with {p!r} before it is of another class"
    return None


def lifted_readings(row: str, readings=None) -> set:
    """The texts (plain) a lit bar may start with to name the decided row `row`: `row` itself, and each reading of an
    entry of `readings` ({row: [{"group": the page's group name, "readings": [texts]}]}, runner.network_readings: every
    reading the page model keeps of one menu row, and the group of the page it is on) that stands for it (row_read_as)
    and is `row` with an icon of that page read as letters glued to its front (glued_icon). Two readers agreeing, never
    one alone: a reading lifts nothing unless another reader of the same row read it as `row` exactly, every reading of
    the row is of `row`'s class, and what it adds is a word of the page's own group name, glued on. An entry naming no
    group (a list of readings alone) adds nothing."""
    want = _pkg().plain(row)
    out = {want} - {""}
    for entry in (readings or {}).get(row, ()) or ():
        texts = entry.get("readings") if isinstance(entry, dict) else None
        if not isinstance(texts, (list, tuple)) or not row_read_as(row, texts):
            continue
        for t in texts:
            seen = _pkg().plain(t) if isinstance(t, str) else ""
            if want and seen.endswith(want) and seen != want \
                    and glued_icon(seen[:-len(want)], row, entry.get("group")) is None:
                out.add(seen)
    return out


# What a lit bar reads such an icon as, live: on the a1 II's Wired LAN page the page model's readings of IP Address
# Setting (read off the page with another row lit) show its icon as letters, glued on in one reading and set apart in
# another, and the lit bar, read on the camera with the row lit, shows the same icon with a letter misread or dropped,
# set apart by a space or glued on (2026-11-14, the third look at the network rows). An icon of at least this many
# letters may be read so on the bar (icon_slip)
ICON_SLIP_MIN = 3


def row_icons(row: str, readings=None) -> set:
    """The icons (plain) the page model's readings show glued to the decided row `row`'s label: the letters before the
    label in each reading lifted_readings takes (a word of the page's own group name, glued on, in an entry of
    `readings` that stands for the row: row_read_as, glued_icon)."""
    want = _pkg().plain(row)
    return {w[:-len(want)] for w in lifted_readings(row, readings) if want and w != want and w.endswith(want)}


def icon_slip(prefix: str, row: str, icons) -> bool:
    """Whether `prefix` (plain), what a lit bar shows before the decided row `row`'s label, glued on or set apart by one
    space, is one of the row's own icons (`icons`, row_icons: each a word of its page's group the page model read glued
    on) read with at most one letter misread, dropped or put in (one_apart): only an icon of at least ICON_SLIP_MIN
    letters, the prefix two letters or digits or more and nothing else, naming nothing never_open or identity_screen
    holds, and the label read with it, set apart or glued on, of `row`'s own class (lift_class). A word the page model
    never read glued to that row ("No" before "Wi-Fi Connect") is no icon of it."""
    if not re.fullmatch(r"[0-9a-z]{2,}", prefix or ""):
        return False
    if not any(len(c) >= ICON_SLIP_MIN and one_apart(prefix, c) for c in icons or ()):
        return False
    if never_open(prefix) or identity_screen(prefix):
        return False
    cls = _agreed(lift_class, row)
    return cls is not None and _agreed(lift_class, f"{prefix} {row}") == cls \
        and _agreed(lift_class, f"{prefix}{row}") == cls


def bar_heads(seen: str, row: str, readings=None, labels=None) -> list:
    """Where, in a lit bar's text (`seen`, plain), the decided row `row`'s name ends, each place followed by nothing
    alphanumeric (its value may follow): after a text lifted_readings takes that the bar starts with (the row's label,
    or the page model's reading of it with its page's icon glued on), longest first; then, only where the kit's known
    labels are given (`labels`, runner.label_readings), after the label preceded by one of the row's own icons as the
    bar shows it live (icon_slip: a letter misread, glued on or set apart by one space), where the bar forms no other
    label the kit knows (other_label, the row's own readings left out). [] where the bar is not on the row."""
    want = _pkg().plain(row)
    out = [len(w) for w in sorted(lifted_readings(row, readings), key=len, reverse=True)
           if w and seen.startswith(w) and not seen[len(w):len(w) + 1].isalnum()]
    icons = row_icons(row, readings)
    if not want or not icons or labels is None:
        return out
    k = seen.find(want, 1)
    while k > 0:
        end = k + len(want)
        head = seen[:k][:-1] if seen[k - 1] == " " else seen[:k]
        if not seen[end:end + 1].isalnum() and icon_slip(head, row, icons) \
                and not other_label(seen, labels, own_readings(row, readings), row):
            out.append(end)
        k = seen.find(want, k + 1)
    return out


def bar_on_row(lit, row: str, readings=None, labels=None) -> bool:
    """Whether a lit bar, as read (`lit`), is on the decided row `row`: it starts with the row's label, or with a reading
    of it lifted_readings takes (the row's icon glued on), or, where the kit's known labels are given (`labels`), with
    the label after one of the row's icons as the bar shows it live (bar_heads, icon_slip), followed by nothing
    alphanumeric (its value may follow). A network row's lock ends on its page only with the bar on the row itself
    (camkit.live and kit/drive.py network_left)."""
    return bool(bar_heads(_pkg().plain(lit or ""), row, readings, labels))


def network_lifted_row(lit: str, decided, screens: bool = False, values=None, readings=None,
                       labels=None) -> str | None:
    """The row of `decided` (a network decision's rows) that opens the row whose text, as read, is `lit`, or None.
    The text must be of a class a network decision lifts and of nothing else (lift_class: a Wi-Fi or Bluetooth setting
    or an address screen, never_lifted naming nothing; or an identity, connection or region row of _IDENTITY_LIFTABLE,
    identity_liftable); the text, compared whole (plain: no first word dropped), must start with a row the decision
    names (each one a decision may name: network_refused), or with a reading of the same menu row that another reader
    read as that row exactly, an icon of its page glued on (`readings`, {row: [entries]}: lifted_readings, row_read_as,
    glued_icon; its class the row's, every reading of it judged), and what follows the label must be nothing or one of
    that row's own values (`values`, {row: [values]} as the page model and the definition know them: a menu row's bar
    carries its value after its label); with no value known for the row at all, only a short tail that names nothing
    (unknown_tail: at most two words, nothing the never-open list or identity holds, no address) and makes of the lit
    bar no other label the kit knows, nor the start of one (`labels`, runner.label_readings: other_label; without them,
    no such tail). So "Wi-Fi Connect On"
    opens Wi-Fi Connect where On is one of its values, and "No Wi-Fi Connect" never does, nor "Wi-Fi Connect Settings"
    where the row's values are known; "LANIP Address Setting" opens IP Address Setting only where the page model's row
    on the Wired LAN page holds both readings, and so does that icon read on the live bar with a letter misread, glued on
    or set apart, where `labels` are given and the bar forms no other label (bar_heads, icon_slip). An address screen
    only where the caller looks at one (`screens`: kit/drive.py alone), never for the walker or the provers. The lit
    text's class is judged in both views and holds only where they agree (_agreed: a bar of the class only once its
    spaces are taken out, or of another class so, opens nothing)."""
    cls = _agreed(lift_class, lit) if decided else None
    if cls is None or (cls == LIFT_ADDRESS and not screens):
        return None
    seen = _pkg().plain(lit)
    for row in decided:
        if network_refused(row) or (not screens and address_screen(row)):
            continue
        known = {_pkg().plain(v) for v in (values or {}).get(row, ()) if _pkg().plain(v)}
        for end in bar_heads(seen, row, readings, labels):
            rest = _pkg().plain(seen[end:])
            if not rest or rest in known:
                return row
            if not known and labels is not None and unknown_tail(rest) \
                    and not other_label(seen, labels, own_readings(row, readings), row):
                return row
    return None


def own_readings(row: str, readings=None) -> set:
    """The decided row `row`'s own names (plain): its label, and every reading the page model keeps of the menu rows that
    hold it (`readings`, runner.network_readings' entries), which are no other label than the row's."""
    out = {_pkg().plain(row)}
    for entry in (readings or {}).get(row, ()) or ():
        texts = entry.get("readings") if isinstance(entry, dict) else None
        out |= {_pkg().plain(t) for t in texts or () if isinstance(t, str)}
    return out - {""}


def other_label(seen, labels, own=(), row: str = "") -> str | None:
    """The known label (`labels`: runner.label_readings, the definition's row labels and every label and reading of the
    page model) other than the decided row's own (`own`, own_readings) that a lit bar read as `seen` is, is the start of
    ("Wi-Fi Connect Sett" starts "Wi-Fi Connect Settings"), or begins with where that label is longer than the decided
    row's (`row`) and what follows it is no letter or digit of a longer word ("Wi-Fi Connect Settings On" begins with
    Wi-Fi Connect Settings, a value after it), compared plain; None when it is none: a tail the kit knows no value for is
    then no other row's label, nor another row's label and its value (unknown_tail, 2026-11-14, a review)."""
    seen, want = _pkg().plain(seen), _pkg().plain(row)
    own = {_pkg().plain(x) for x in own or ()}
    for x in labels or ():
        other = _pkg().plain(x) if isinstance(x, str) else ""
        if not other or other in own:
            continue
        if other.startswith(seen):
            return x
        if want and len(other) > len(want) and seen.startswith(other) and not seen[len(other):len(other) + 1].isalnum():
            return x
    return None


# a number joined to another by a stop or a colon: an address, a time, a version (unknown_tail)
_ADDRESS_SHAPE = re.compile(r"\d\s?[.:]\s?\d|[0-9a-f]{2}[:-][0-9a-f]{2}", re.I)
TAIL_WORDS = 2              # the most words a lit bar may carry after a decided row's label whose values none knows


def unknown_tail(rest) -> bool:
    """Whether `rest`, what a lit bar carries after a decided row's label when the kit knows no value for that row at all
    (neither the definition nor the page model gives one: IP Address Setting on the a1 II, its shown value filed under
    the page model's other reading, 2026-11-14), may be taken for the row's value: at most TAIL_WORDS words, naming
    nothing the never-open list holds (never_open: an action, credentials, identity, another network row) and nothing
    of identity or credentials (identity_screen), with no address shape (two numbers joined by a stop or a colon, two
    hex pairs by a colon or a hyphen). Anything else refuses, as a row whose values are known refuses what is none of
    them."""
    seen = _pkg().plain(rest)
    if not seen or len(seen.split()) > TAIL_WORDS:
        return False
    return not (never_open(seen) or identity_screen(seen) or _ADDRESS_SHAPE.search(seen))


def network_lifted(lit: str, decided, screens: bool = False, values=None, readings=None, labels=None) -> bool:
    """Whether a network decision opens the row whose text is `lit` (network_lifted_row)."""
    return network_lifted_row(lit, decided, screens, values, readings, labels) is not None


def network_allowance(decided, options=None) -> str:
    """The words a proof line carries for the rows a network decision opened ("" when none): {row: date}, and the
    options it lets the kit choose ({row: [options]})."""
    def chosen(row) -> str:
        opts = (options or {}).get(row)
        return f" and choose {', '.join(opts)}" if opts else ", to look only"
    return "; ".join(f"the owner decided on {day} that the kit may open {row} remotely{chosen(row)}"
                     for row, day in decided.items())


# The look lap (docs/decisions/0024): a run given --network (kit/crawl_run.py, kit/drive.py) may open every menu row to
# look at, no decision naming it, but what OWNER_NEVER names, never (owner_never_listed: a firmware update and Version,
# what loads, the sensor's, shutter's and lens's motion, Initialize; sound, light and the other motion rows it does open),
# and the short destructive list (look_destructive: Format, Delete, any reset), whose first open on a body is the owner's
# own run (kit/drive.py --owner with a dated decision): once this body's own records show the row seen opened
# (camkit.first_open.Seen), a look lap opens it like any other row. Inside, it is looked at as a row a network decision
# opened with no option named. Ordinary runs and the provers judge as before
LOOK_OWNER_RUN = ("its first open on this body is the owner's own run (kit/drive.py --owner with a dated owner decision "
                  "naming it); a look lap opens it once this body's records show it opened (docs/decisions/0024)")
LOOK_ACTS = ("every opening of it acts (it sends, connects, pairs or writes), so it is opened only by the owner's own run "
             "(kit/drive.py --owner with a dated owner decision naming it), each time (docs/decisions/0024)")
# the Screen Reader keeps decision 3's own route (headphones in, its volume at the lowest, the owner's word each time): a
# look lap never opens its row (2026-11-15, the maintainer)
_SCREEN_READER_RE = _Rx([r"screen\s?reader", r"accessib"])
# OCR reads an i or an l as a 1 ("In1tialize", "C1ean1ng Mode"): the look lap's predicate reads each 1 of a label on
# its own as 1, i or l, every combination, for a label with at most this many 1s, and refuses one with more as not read
# (2026-11-15, the maintainer); never_open and deslip are as they were for every other run
LOOK_ONES = 5


def _look_texts(label) -> list | None:
    """The texts the look lap's predicate judges for `label`: each 1 in it read on its own as 1, i or l, every
    combination (the label as read among them); each judge takes every reading of each (readings, _pairs). None where
    the label holds more than LOOK_ONES 1s: it is not read."""
    import itertools
    text = str(label or "")
    parts = text.split("1")
    if len(parts) - 1 > LOOK_ONES:
        return None
    out = []
    for picks in itertools.product("1il", repeat=len(parts) - 1):
        out.append(parts[0] + "".join(p + rest for p, rest in zip(picks, parts[1:], strict=True)))
    return list(dict.fromkeys(out))


def look_destructive(label) -> str | None:
    """The words that put `label` on the look lap's short destructive list, or None: a row never_open names (one main
    never opens: "File Format" and "Delete confirm." are ordinary rows) whose name holds a format, a delete or a reset, in
    any reading never_open judges (_pairs: as read, folded, slips undone, words run together or split, its icon cleaned
    off or not, its breadcrumb's last part): Format or Delete at a word's start (_CARDS), the word "reset" as never_open's
    action class matches it (_ACTION_WORD_RE: Setting Reset, Camera Settings Reset, Reset Network Set., SSID/PW Reset,
    Forced File Number Reset...), or a whole label of the list's actions that names one, its words run together
    ("resetnetworkset.")."""
    if not never_open(label):
        return None
    for text, raw in _pairs(label):
        last = clean_label(text.rsplit(">", 1)[-1])
        for t in (text, raw, last):
            m = re.search(_CARDS, t) or _ACTION_WORD_RE.search(t)
            if m:
                return m.group(0)
            m = _ACTION_RE.search(t)
            if m and re.search(r"reset|format|delete", m.group(m.lastindex or 0)):
                return m.group(m.lastindex or 0)
    return None


def look_lap_refused(label, seen: bool) -> str | None:
    """Why a look lap (a run given --network) may not open the row read as `label`, or None (docs/decisions/0024), in
    this order: what OWNER_NEVER names (owner_never_listed: a firmware update or the Version screen, what loads a file or
    settings, Cleaning Mode, Pixel Mapping, Anti-dust, Preset Focus/Zoom, Initialize), never, whatever never_open says of
    the row, and the Screen Reader, which keeps decision 3's route; a row whose opening acts (acts_on_open: WPS, Pairing,
    Access Point Set., Select on Cam & Send, the smartphone, cloud, streaming, tethering and FTP rows, Send, Create New
    Folder, IP Address Setting), opened only by the owner's own run, each time, seen or not; a row of the short
    destructive list (look_destructive) while this body's records have not shown it opened (`seen`:
    camkit.first_open.Seen.seen), its first open being the owner's own run. Each judges every reading of the label and of
    it with a 1 between letters read as an i (_look_texts), and a refusal in any of them wins. Every other row, whatever
    class never_open puts it in, sound, light and motion among them, a look lap opens, to look at only, under the
    first-open procedure where this body has not been seen to open it (camkit.first_open)."""
    texts = _look_texts(label)
    if texts is None:
        return (f"it holds more than {LOOK_ONES} 1s, each of which may be an i or an l, so a look lap does not read it "
                "(docs/decisions/0024)")
    for t in texts:
        why = _pkg().owner_never_listed(t)
        if why:
            return why
        m = _pkg()._first(_SCREEN_READER_RE, t)
        if m:
            return (f"the Screen Reader ({m!r}) keeps its own route, headphones in and its volume at the lowest first, "
                    "with the owner's word each time (docs/decisions/0003)")
    for t in texts:
        m = _pkg().acts_on_open(t)
        if m:
            return f"a row whose opening acts ({m!r}): {LOOK_ACTS}"
    if not seen:
        for t in texts:
            words = look_destructive(t)
            if words:
                return f"a format, a delete or a reset ({words!r}): {LOOK_OWNER_RUN}"
    return None


def look_blank(label) -> str | None:
    """Why the row read as `label` is one whose frames a look lap saves black from its opening, as an --owner run saves
    the rows it blanks, or None, whatever any decision says of values ("values": "logged" is an --owner run's alone): a
    class the owner route blanks (BLANKED: credentials, the serial number screen, a closed identity row such as an SSID,
    WPS or a pairing; owner_class), or credentials or what the owner route takes for a credentials, connection or pairing
    screen (_CREDENTIALS, _SECRET_SCREEN) in any reading never_open judges."""
    for t in _look_texts(label) or [str(label or "")]:
        cls = _pkg().owner_class(t)
        if cls in _pkg().BLANKED:
            return cls
        for text, raw in _pairs(t):
            for rx in (_CREDENTIALS_RE, _SECRET_SCREEN_RE):
                m = rx.search(text) or rx.search(raw)
                if m:
                    return m.group(0)
    return None


def look_class(label) -> str:
    """The class a look lap opens the row read as `label` as, no decision naming it: a network decision's (lift_class),
    else an owner decision's (owner_class: a serial number screen, an action or a card action, credentials, a closed
    identity row), else sound, light or motion (MOTION) where owner_never names it, else a closed identity row
    (LIFT_FIXED), the strictest. camkit.crawl writes it as the row's "network", so the tools that read its frames later
    treat it as an identity row's unless it is a Wi-Fi or Bluetooth setting."""
    return lift_class(label) or _pkg().owner_class(label) or (MOTION if _pkg().owner_never(label) else _pkg().LIFT_FIXED)


# Inside a row a network decision opened (its list, its panel, whatever it led to), the keys that read its options or
# close it; every other key can choose or commit an option (Enter, a carousel's or a panel's Right, a dial)
LOOK_KEYS = frozenset({"up", "down", "ms_up", "ms_down", "menu"})


def look_refused(key, lit, row: str, options=()) -> str:
    """Why `key` may not go out while the row `row` a network decision opened is open, or "": up, down and MENU
    (LOOK_KEYS) read its options or close it; Enter (or the multi-selector's centre) chooses only an option the decision
    names for the row (`options`), the lit text (`lit`, as read now) being that option once folded (plain): an
    unreadable or misread one refuses. Every other key (Right, Left, a dial, C4...) can commit a carousel's or a
    panel's option and is refused. A row with no option named is opened to look only."""
    k = canonical_input(key)
    if k in LOOK_KEYS:
        return ""
    if k in ("enter", "ms_enter"):
        if never_choose(row):
            return f"inside {row!r}: {never_choose(row)} (docs/decisions/0008)"
        if not options:
            return (f"the owner's decision opens {row!r} to look only: no option of it is chosen unless the decision names "
                    "it (\"options\", docs/decisions/0008)")
        if not _pkg().plain(lit):
            return f"the lit option inside {row!r} cannot be read, so nothing is chosen"
        if _pkg().plain(lit) not in {_pkg().plain(o) for o in options}:
            return f"the lit option {str(lit).strip()!r} is not one the decision lets the kit choose in {row!r}"
        return ""
    return (f"{key!r} could choose or commit an option inside {row!r}, which a decision opens to look at its options: "
            "only up, down, MENU and Enter on an option the decision names go out there (docs/decisions/0008)")


# What a screen met inside a row a network decision opened may hold that names the camera's identity, a connection or
# credentials: a pairing screen ("Pairing", "Searching..."), a connecting notice naming an SSID, an access point or a
# device's name, an address. Every pattern of _IDENTITY, _CREDENTIALS and _ADDRESS_SCREENS, and these words besides
_IDENTITY_SCREEN = [r"pairing", r"paired", r"ssid", r"access point", r"device name", r"dev[il1|!]ce\s?addr",
                    r"mac\s?addr", r"ip\s?addr", r"password", r"pass\s?key", r"\bpw\b", r"\bwps\b", r"\bpin\b",
                    r"searching", r"awaiting\s?connect", r"connecting", r"connected to", r"connect\s?to\b", r"user\s?name",
                    r"account", r"server"]
_IDENTITY_SCREEN_RE = _Rx(_IDENTITY_SCREEN + _IDENTITY + _CREDENTIALS + _ADDRESS_SCREENS)
# What, on a screen met inside an identity or connection row a decision opened, gets MENU alone and nothing of its text
# kept: credentials, and a connection, a pairing or a network list in the making (an SSID list, an access point, a
# pass key or PIN, "Searching...", "Connecting...")
_SECRET_SCREEN = [r"ssid", r"access point", r"password", r"pass\s?key", r"\bpw\b", r"\bpin\b", r"pairing",
                  r"searching", r"awaiting\s?connect", r"connecting", r"connected to", r"connect\s?to\b", r"\bwps\b",
                  r"wps push", r"wps pin"]
_SECRET_SCREEN_RE = _Rx(_SECRET_SCREEN + _CREDENTIALS)
# the kinds of screen whose text may be shown inside such a row when it holds no such word: the row's own list or
# carousel, a notice, and the menu pages around it; any other kind (unknown above all) is shown as its field names
SHOWN_KINDS = frozenset({"list", "dialog", "sidelist", "checklist", "notice", "menu", "submenu", "tiles", "shooting"})
# the kinds of screen a row's first open on a body (kit/drive.py, the opening Right alone, then its own MENU and the
# settings check) reads as one it can judge after the Right: SHOWN_KINDS, and the other option screens camkit.screen
# names that MENU leaves (a slider, number fields, a check grid, a picker, a table, a keyset, the Fn menu, the white
# balance grid, a look panel, boxed options alone: "buttons", 2026-11-16, which takes no Enter by its kind, ENTER_KINDS).
# Only there: the owner route's armed presses keep SHOWN_KINDS, and a screen of no known kind, a guide or a help popup
# stays one no first open reads
FIRST_OPEN_KINDS = SHOWN_KINDS | frozenset({"slider", "fields", "checkgrid", "picker", "table", "keyset", "fnmenu",
                                            "wbgrid", "look", "buttons", "form"})


def identity_screen(text) -> str | None:
    """Why a screen's whole text names the camera's identity, a connection or credentials (any reading:
    _IDENTITY_SCREEN), or None. Inside a row a network decision opened, such a screen gets MENU alone, no reader, and
    its text is shown and kept as its field names only (network_withheld)."""
    for r in readings(text):
        m = _IDENTITY_SCREEN_RE.search(r)
        if m:
            return f"identity or credentials: {m.group(0)}"
    return None


# The notices the kit knows a greyed row answers Right with (camkit.crawl keeps one for a Wi-Fi or Bluetooth setting a
# network decision opened: notice_kept), each its whole text once folded, spacing as one space and the OK button left
# out: the camera's "This function is currently disabled." (kit/schema_update.py DISABLED_RE) and "This operation or
# setting not available."; and the blocker form (_NOTICE_FOLLOWS), "... not available as follows" and, after it, the
# setting that blocks it with its value (kit/proving/screens.py refuse_or_fail), of whose part after "as follows" only
# the row label is kept, where it is a row label the kit knows, alone or with a value it knows for that row
# (blocker_known): never the value, which is the blocking row's current state
_NOTICE_SHAPES = [re.compile(p) for p in (
    r"this function is currently disabled\.?",
    r"this operation or setting (?:is )?not available\.?",
)]
_NOTICE_FOLLOWS = re.compile(r"(this operation or setting (?:is )?not available as follows)\b\W*([^?]{0,80})", re.I)
_NOTICE_OK = re.compile(r"[\s•●]*\bok\b[\s•●.]*$", re.I)
# Beside them, the words of a notice that refuses for want of equipment (Sony's wording, every body's), each with the
# equipment it wants, and of one that refuses while a remote session is open: the coverage ledger's blocker as a rule
# (camkit.coverage.blocker_of), never the state the camera stood in
NOTICE_EQUIPMENT = ((re.compile(r"attach a supported lens|function ring", re.I), "a lens with a function ring"),
                    (re.compile(r"invalid with this lens|power\s?zoom", re.I), "a power-zoom lens"),
                    (re.compile(r"shoe|audio accessory|microphone", re.I), "a shoe audio accessory"),
                    (re.compile(r"raw (?:recorder|output)|recorder", re.I), "a RAW recorder"),
                    (re.compile(r"\bflash\b", re.I), "a flash"),
                    (re.compile(r"\blens\b", re.I), "a lens"))
NOTICE_REMOTE = re.compile(r"remote shooting|cannot be executed|remote session", re.I)


def notice_refuses(text) -> bool:
    """Whether a notice's words are a refusal the kit knows: a notice of _NOTICE_SHAPES, the blocker form
    (_NOTICE_FOLLOWS) or one refusing while a remote session is open (NOTICE_REMOTE)."""
    t = _NOTICE_OK.sub("", " ".join(fold(text).split())).strip()
    return bool(t) and (any(rx.fullmatch(t.lower()) for rx in _NOTICE_SHAPES) or bool(_NOTICE_FOLLOWS.search(t))
                        or bool(NOTICE_REMOTE.search(t)))


def blocker_known(tail, labels=(), values=None) -> str | None:
    """The row label, as `labels` writes it, that what a blocker notice names after "as follows" (`tail`) is: a row label
    the kit knows (`labels`: runner.known_labels), alone or followed by one of the values it knows for that row
    (`values`, {label: [values]}: runner.row_values), all compared as plain ("Airplane Mode On" is Airplane Mode); None
    for an address, a device's name, an SSID or anything else the kit does not know as a label. The value is never
    returned: it is the blocking row's current state (2026-11-14, a review)."""
    seen = _pkg().plain(tail)
    known = {_pkg().plain(x): x for x in labels or () if isinstance(x, str) and _pkg().plain(x)}
    told = {_pkg().plain(k): {_pkg().plain(v) for v in vs if isinstance(v, str) and _pkg().plain(v)}
            for k, vs in (values or {}).items() if isinstance(k, str)}
    if not seen:
        return None
    if seen in known:
        return known[seen]
    return next((x for k, x in known.items() if seen.startswith(k + " ") and _pkg().plain(seen[len(k):]) in told.get(k, ())),
                None)


def notice_kept(text, labels=(), values=None) -> str:
    """The text of a notice as the kit keeps it for a Wi-Fi or Bluetooth setting a network decision opened, or "": its
    whole text (folded, spacing as one space, the OK button left out) when it is one of the notices the kit knows
    (_NOTICE_SHAPES); for the blocker form (_NOTICE_FOLLOWS), its fixed sentence, and the row label it names after "as
    follows" where that is a row label the kit knows, alone or with one of that row's known values (blocker_known,
    `labels` and `values` as runner.known_labels and runner.row_values give them), never the value (the blocking row's
    current state: "... as follows Airplane Mode"), else the fixed sentence alone. Nothing at all where
    the text holds a question, reads as a confirmation anywhere (confirmation_refused, its words run together too, on
    the whole text and on what follows "as follows"), names identity or credentials (identity_screen: an SSID, a
    device's name, a pairing, an address, a connection) or anything no allowance opens (never_lifted), or is of no shape
    the kit knows: then the frame is the evidence, as before 2026-11-13."""
    t = _NOTICE_OK.sub("", " ".join(fold(text).split())).strip()
    m = _NOTICE_FOLLOWS.fullmatch(t)
    tail = t[m.start(2):].strip() if m else ""
    if not t or question_mark(t) or _pkg().confirmation_refused(t) or _pkg().confirmation_refused(tail) or identity_screen(t) \
            or never_lifted(t):
        return ""
    if any(rx.fullmatch(t.lower()) for rx in _NOTICE_SHAPES):
        return t
    if not m:
        return ""
    head = t[:len(m.group(1))]
    label = blocker_known(tail, labels, values) if tail else None
    return f"{head} {label}" if label else head


_QUOTED_TEXT = re.compile(r"'(?:[^'\\]|\\.)*'|\"(?:[^\"\\]|\\.)*\"")


def quoted_withheld(message) -> str:
    """A message with every quoted text in it withheld: what a run prints or keeps of a refusal or an error inside a
    network row, or on an address run, whose quoted parts can be a screen's or a row's text."""
    return _QUOTED_TEXT.sub("'(withheld)'", str(message))


def inside_menu_only(cls: str, kind, text, row: str = "") -> str | None:
    """Why only MENU may go out on a screen met inside a row a network decision opened from class `cls` (lift_class),
    or None, its kind and whole text as read: an address screen always; inside an identity, connection or region row,
    a screen of a kind whose text is not shown (SHOWN_KINDS: a keyboard, an address entry read as no known kind) or one
    naming credentials or a connection or network list in the making (_SECRET_SCREEN); inside a Wi-Fi or Bluetooth
    setting, a screen naming identity or credentials at all (identity_screen); and inside any of them a screen that
    reads as no known kind ("unknown": an information screen such as Display FTP Result's, a keyboard, a pairing list,
    or the row's own screen read as the shooting screen right after it opened, camkit.live and kit/drive.py), which no
    rule of the reader can say is the row's own list; boxed options alone ("buttons", 2026-11-16: until then read as no
    known kind) too. Then no reader is asked either, and nothing of the text is kept but its field names and whole row
    labels. Inside a row a look lap opened of another class (look_class: an action,
    credentials, the serial number, a closed identity row; `row` its label), what the owner route's check takes alone
    (owner_menu_only) and a screen naming identity or credentials at all (docs/decisions/0024)."""
    if cls == LIFT_ADDRESS:
        return "an address screen"
    if kind in ("unknown", "buttons"):
        return "a screen of no known kind inside the row (an information screen, a keyboard or an entry screen)"
    if cls not in _pkg().NARROW:
        return _pkg().owner_menu_only(cls, kind, text, row) or identity_screen(text)
    if cls == LIFT_IDENTITY:
        if kind not in SHOWN_KINDS:
            return f"a {kind!r} screen inside an identity row (a keyboard or an entry screen)"
        for r in readings(text):
            m = _SECRET_SCREEN_RE.search(r)
            if m:
                return f"credentials or a connection: {m.group(0)}"
        return None
    return identity_screen(text)


def network_withheld(kind, text) -> str | None:
    """Why a screen met inside a row a network decision opened is shown and kept as its field names alone
    (address_fields), never as read, or None when its text may be: a kind not in SHOWN_KINDS, or a text naming identity
    or credentials (identity_screen)."""
    if kind not in SHOWN_KINDS:
        return f"the screen reads as {kind!r}, no kind whose text is shown inside a network row"
    return identity_screen(text)


# The field names an address screen shows (Display Wi-Fi Info., Display Wired LAN Info., Disp Device Address), each
# with the readings a reader gives it: kit/drive.py shows and keeps these alone, never a value (address_fields)
ADDRESS_FIELDS = {
    "MAC Address": r"mac\s?addr(?:ess|\.)?",
    "IP Address": r"ip\s?addr(?:ess|\.)?",
    "Subnet Mask": r"subnet\s?mask",
    "Default Gateway": r"default\s?gateway",
    "Primary DNS Server": r"primary\s?dns(?:\s?server)?",
    "Secondary DNS Server": r"secondary\s?dns(?:\s?server)?",
    "IPv6 Link-local Address": r"ipv6\s?link\s?-?\s?local\s?addr(?:ess|\.)?",
    "IPv6 Address": r"ipv6\s?addr(?:ess|\.)?",
    "Link-local Address": r"link\s?-?\s?local\s?addr(?:ess|\.)?",
    "Device Address": r"dev[il1|!]ce\s?addr(?:ess|\.)?",
    "SSID": r"ssid",
    "Device Name": r"dev[il1|!]ce\s?name",
    "User Name": r"user\s?name",
    "Server": r"server",
    # the field names a credentials screen shows (Access Authen. Info, 2026-11-14: its screen kept "fields []"): the
    # name, never what follows it on its line (decision 9)
    "Password": r"pass\s?word",
    "Fingerprint": r"finger\s?print",
    "Access Authen.": r"access\s?authen(?:tication|\.)?",
}
_FIELD_RES = [(name, re.compile(rx + r"(?![a-z0-9])")) for name, rx in ADDRESS_FIELDS.items()]


def address_fields(lines, values=()) -> tuple[list, int]:
    """(the field names, each once and in order, the count of lines withheld) of an address screen's OCR lines (each a
    camkit.ocr Line or a text): a line that starts with a field name ADDRESS_FIELDS knows gives that name, as the list
    writes it, never as the line reads; any other line (a value: an address, an SSID, a device name), a field name
    with anything after it on its line, and a line that is wholly one of `values` (the values the definition and the
    page model know for the menu's rows: runner.known_values), counts as withheld. Never a value: what a run shows of
    such a screen. A field name is told in a line's readings spaced as read alone (_spaced_sources): a line that names
    one only once its spaces are taken out ("Ser ver") is withheld, as before 2026-11-14."""
    told = {_pkg().plain(v) for v in values or () if isinstance(v, str) and _pkg().plain(v)}
    names, withheld = [], 0
    for ln in lines or ():
        text = str(getattr(ln, "text", ln) or "")
        if not text.strip():
            continue
        if _pkg().plain(text) in told:
            withheld += 1
            continue
        found, whole = None, False
        for s in _spaced_sources(text):
            for r in (s.lower(), deslip(s.lower())):
                r = re.sub(r"^[^a-z0-9]+", "", r)
                for name, rx in _FIELD_RES:
                    m = rx.match(r)
                    if m:
                        found, whole = name, bool(re.fullmatch(r"[\s.:;]*", r[m.end():]))
                        break
                if found:
                    break
            if found:
                break
        if found and found not in names:
            names.append(found)
        withheld += not (found and whole)
    return names, withheld


def _spaced_sources(text) -> list:
    """The readings of the plain view (_sources in plain_view): as read, folded, and with OCR's capital I as an l."""
    return plain_view(_sources, text)


# A line this short (once plain) is as often an icon or a value read as letters as a row's label: the definition has
# rows labelled one letter (Picture Profile > Color Depth's "B"), and a withheld screen kept a "B" as a field name on a
# page that has no such row (2026-11-14). screen_fields keeps one only where it is a row label of the very page shown
SHORT_LINE = 2


def screen_fields(lines, labels=(), values=(), page=()) -> tuple[list, int]:
    """address_fields, keeping besides each line that is wholly one of `labels` (the menu's row labels, as the page model
    and the definition know them: a row's label is no value) as that label is written there, never as the line reads:
    what a --network run shows and keeps of a screen whose text it withholds. A row's value beside its label ("IP
    Address Setting  Manual") is no whole label, and is withheld with it; a line that is wholly one of `values` (the
    values the definition and the page model know for the menu's rows, runner.known_values: "Auto", an option's name)
    is withheld whatever `labels` hold, so a value that is also some row's or some path's label is never kept. A line of
    SHORT_LINE characters or fewer is kept only where it is also a row label of the page the kit is on (`page`: the page
    model's row labels of the scan page the screen is, compared plain; none, as on a screen inside a row, keeps none),
    never for a label the definition has somewhere else."""
    told = {_pkg().plain(v) for v in values or () if isinstance(v, str) and _pkg().plain(v)}
    known = {_pkg().plain(x): x for x in labels or () if isinstance(x, str) and _pkg().plain(x)}
    here = {_pkg().plain(x) for x in page or () if isinstance(x, str) and _pkg().plain(x)}
    names, withheld = [], 0
    for ln in lines or ():
        text = str(getattr(ln, "text", ln) or "")
        if not text.strip():
            continue
        if _pkg().plain(text) in told:
            withheld += 1
            continue
        label = known.get(_pkg().plain(text))
        if label and len(_pkg().plain(text)) <= SHORT_LINE and _pkg().plain(text) not in here:
            withheld += 1           # a letter or two: a label of another page, an icon or a value read as one
            continue
        if label:
            names += [label] if label not in names else []
            continue
        got, hidden = address_fields([text])
        names += [n for n in got if n not in names]
        withheld += hidden
    return names, withheld


# The option lists whose option names a withholding run may show (kept_screen): a list, a checklist. Never a carousel
# ("dialog"), which draws the lit option's name alone, the very value withheld, nor a side list, a window centred on it
OPTION_KINDS = frozenset({"list", "checklist"})


def kept_screen(kind, lines, labels=(), values=(), options=(), by_row=None, page=()) -> dict:
    """What a run that withholds every screen's text keeps of one screen ({"fields", "withheld", and "options" or
    "notice" where there are any}): every --network run and every --owner run (kit/drive.py, kit/crawl_run.py,
    kit/prove_run.py; docs/decisions/0008 and 0009), from its start to its end, never a line as read. `lines`: the
    screen's OCR lines (camkit.ocr Lines or texts). Kept: the screen's kind (the caller's); the whole row labels and the
    field names (screen_fields, `labels` and `values` as runner.known_labels and runner.known_values give them: never a
    line that is a known value; a line of a letter or two only where it is a row label of the page shown, `page`, the
    page model's labels of that scan page); on an option list (OPTION_KINDS) the row's option names (`options`: the
    definition's for that row, runner.defined_values) only where the names on the screen are that whole set, never which
    one is lit, current or saved (a set short of one, OCR missing the lit line, or a window of a longer list would tell
    it), else their count alone ("option_count"); on a notice, what notice_kept keeps of it (`by_row`:
    runner.row_values); and the count of lines withheld. The shooting screen is kept as its kind alone: its status line
    is the owner's shooting values."""
    texts = [t for t in (str(getattr(ln, "text", ln) or "") for ln in lines or ()) if t.strip()]
    if kind == "shooting":
        return {"fields": [], "withheld": len(texts)}
    names, withheld, out = [], 0, {}
    known = {_pkg().plain(o): o for o in options or () if isinstance(o, str) and _pkg().plain(o)}
    shown = list(dict.fromkeys(known[_pkg().plain(t)] for t in texts if _pkg().plain(t) in known)) if kind in OPTION_KINDS else []
    if shown and len(shown) == len(known):
        out["options"] = shown                  # the row's whole set: which one is lit is never kept
    elif shown:
        out["option_count"] = len(shown)        # part of it: the names would tell what is missing
    notice = notice_kept(" ".join(texts), labels, by_row) if kind == "notice" else ""
    if notice:
        out["notice"] = notice
    said = _pkg().plain(notice)
    for t in texts:
        if "options" in out and _pkg().plain(t) in known:
            continue
        if notice and _pkg().plain(t) and re.search(r"(?<![0-9a-z])" + re.escape(_pkg().plain(t)) + r"(?![0-9a-z])", said):
            continue                # a line the kept notice holds whole, word for word
        got, hidden = screen_fields([t], labels, values, page)
        names += [n for n in got if n not in names]
        withheld += hidden
    return {"fields": names, **out, "withheld": withheld}


def kept_said(kept: dict) -> str:
    """What the console shows of a screen kept_screen kept (or one blanked, {"blanked": True}): its field names and row
    labels, its options and its notice where kept, and the count of lines withheld; never a line as read."""
    if kept.get("blanked"):
        return "screen withheld: its frame saved black, never read"
    said = f"fields {kept.get('fields', [])}"
    if kept.get("options"):
        said += f", options {kept['options']}"
    elif kept.get("option_count"):
        said += f", {kept['option_count']} options"
    if kept.get("notice"):
        said += f", notice {kept['notice']!r}"
    return f"{said}, {kept.get('withheld', 0)} lines withheld"

