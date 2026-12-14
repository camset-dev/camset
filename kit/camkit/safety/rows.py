"""Label normalization, never-open checks, profile reset, confirmation, and Enter shape guards."""
import contextvars
import functools
import re
import sys

from .inputs import (
    canonical_input,
    fold,
)

def _pkg():
    return sys.modules[__package__]

# Rows whose label IS one of these (after icon noise is stripped): actions and editors.
_ACTIONS = [
    r"format", r"deleter", r"recover image db", r"protect", r"rating", r"delete", r"delete all",
    r"delete item", r"delete page", r"delete slot ?1/2", r"crop", r"rotate", r"photo capture",
    r"create still image", r"create new folder", r"setting reset", r"camera settings reset",
    r"initialize", r"factory reset", r"reset network set\.?", r"series counter reset",
    r"reset transfer status", r"ssid/pw reset", r"save/load settings", r"camera set\. memory",
    r"recall camera setting", r"reg\. custom shoot set", r"del\. regist\. af area", r"focus magnifier",
    r"enlarge image", r"enlarge screen", r"slide show", r"image index", r"add item", r"sort item",
    r"face memory", r"preset focus/zoom", r"lock operation parts", r"cleaning mode", r"sensor cleaning",
    r"pixel mapping", r"auto pixel mapping", r"anti-dust function", r"version",
    r"select rec folder", r"update", r"firmware update",
    r"forced file number reset", r"send",
    r"clip flag", r"disp specified time img\.?",
    r"ftp transfer", r"save/load ftp settings",
    r"cont\. play for interval",
    r"import", r"import\s*/\s*delete", r"load settings",
]
# Rows containing any of these: by hand only. The first part, the camera's identity, its connections and its region
# (USB, language, area and date, network identity: decision 8, and what a person types about themselves),
# is _IDENTITY: no allowance lets a run open or set one of them (identity_row, which never_lifted, allow_refused and
# screen_refused take in, so drive.py's, card_actions.py's and every prover's --allow and path_refused refuse them
# too); the rest a dated owner's word may open
# "Wi-Fi" as a reader returns it, in lower case as the guards judge it: spaced round its hyphen, without one, run into
# the next word ("Wi-FiConnect"), its last i read as l, 1, | or ! ("Wi-Fl", "Wi-F1"); the word after it follows
# (a review)
_WIFI = r"wi\s?-?\s?f[il1|!]\s?"
# A cloud service's row wherever "cloud" stands in it, run together or split too ("Cloud Connection", "CloudConnect",
# "Clo ud Connection", "Creators' Cloud", another body's "Cloud Upload" or "C3 Portal/cloud"), but never White
# Balance's "Cloudy": the lit row "White Balance Cloudy", its value beside its name, was refused as a cloud row on the
# a1 II. "Cloudy" is let through only where it ends its word in a reading, run together too
# ("WhiteBalanceCloudy"), or comes before "Weather" with the space taken out ("cloudyweather"; with the space, "cloudy"
# ends its word). With every space taken out a "y" and a letter after "cloud" may be a cloud row split by OCR and the
# next word ("Creators' Clo ud Yes" is "creators'cloudyes"), so Cloudy with a word that starts with a letter after it
# stays refused ("White Balance Cloudy A1"), and so does "Cloudyconnect". _CLOUD_SPLIT, its own entry beside _CLOUD
# wherever _CLOUD is (runner._never_open_words then still reads _CLOUD as "cloud"): "cloud" split or slipped with a "y"
# after it ("C loud Y", "Clo ud Y1", "C 1oud y"), which run together reads "cloudy" and would pass; White Balance's
# Cloudy read so ("C loudy") is refused with it. What no pattern tells from Cloudy passes: a "y" OCR puts in after a
# cloud row's "Cloud" before a sign or the end ("Creators' Cloudy", "Cloudy-Connection"), as a letter read for another
# does ("Creators' Clond"); the group column still refuses the a1 II's Creators' Cloudy, one letter from its group's
# name (group_refused)
_CLOUD = r"cloud(?!y(?![a-z])|yweather)"
_CLOUD_SPLIT = r"(?!cloud)c\s?[l1|]\s?[o0]\s?u\s?d\s?y"
_IDENTITY = [
    # identity, connection, region
    r"date/time", r"^area/", r"language", r"usb connection", r"usb cnct", r"usb[\s-]?lan",
    r"usb\s?streaming", r"output\s?res\s?/\s?frame\s?rate", r"movie\s?rec\s?during\s?streaming",
    r"wired lan connect", r"ip address", r"ssid", r"\bwps\b", r"wps push", r"wps pin",
    r"access point", r"access authen", r"pairing", r"paired",
    r"smartphone regist", r"send to smartphone", r"change title",
    _CLOUD, _CLOUD_SPLIT, r"network\s?streaming", r"tether", r"device name", r"root certif",
    # FTP server/login/transfer stay closed; FTP Function is gated by active transport
    r"ftp function", r"server setting", r"save/load ftp",
    r"remote shoot function", r"(?:pc remote (?:function|cnct)|^pc remote$)", r"cnct\. (?:while|during)",
    r"set\s?photog(?:rapher)?", r"set\s?copyright",
    r"reg(?:ister|\.)?\s?[il1|]ptc",
]
# Of those, the identity and connection rows a dated owner decision naming the row may open to look at (decision 8, the
# a1 II's owner's: "you have my full permission to open any menu and map items"), still never by --allow
# and never without --network: identity_liftable. Only rows SEEN to open and close over the link without harm, each
# entry naming when (kit/tests/test_network_rows.py pins the list to that record): IP Address Setting, listed here
# unseen, dropped the wired LAN link the run was on when opened and left with MENU. What stays never opened
# whatever is decided (_IDENTITY_FIXED), with credentials and every action (never_open's other classes): IP Address
# Setting, and USB Connection Mode, Language and Area/Date/Time, which
# nobody has seen opened over the link (_NOT_LIFTED_WHY); the SSID, WPS, access point,
# access authentication and pairing rows, Import Root Certificate, Save/Load FTP Settings, Set Photographer / Set Copyright / Disp. Copyright Info / Register & Display IPTC Info,
# Select on Cam & Send and Display Serial Number; and the rows whose opening may itself start or end a connection or act,
# which nobody has yet seen Right do on the camera (a review: look-only governs the presses after the
# opening, never the opening): Smartphone Connection, Cloud Connection and Cloud Information, Network Streaming,
# Tethering Connection and Tethering Disconnection, FTP Function; and Server Setting, behind which the FTP
# login sits (credentials, decision 9), and Edit Device Name, whose opening shows a keyboard and the device's name, and
# which no settings file holds (USB Streaming is refused when connected over USB or when transport is unknown, and
# lifted only when connected over LAN/Wi-Fi; Wi-Fi Frequency Band, USB LUN Setting, USB Power Supply, Write IPTC Info,
# and Write Copyright Info are allowed remotely)
_IDENTITY_LIFTABLE = [
    r"wired lan connect",
    r"remote shoot function",
    r"cnct\. (?:while|during)",
    r"paired",
]
_IDENTITY_FIXED = [p for p in _IDENTITY if p not in _IDENTITY_LIFTABLE]
_NOT_LIFTED_WHY = [(re.compile(rx), why) for rx, why in (
    (_CLOUD + "|" + _CLOUD_SPLIT + r"|network ?streaming|tether|usb[\s-]?lan|ftp ?function|smartphone ?regist|send ?to ?smartphone",
     "its opening may itself start or end a connection or act, and nobody has yet seen on the camera what Right does "
     "there"),
    (r"server ?setting", "the FTP server's login sits behind it (credentials, docs/decisions/0009)"),
    (r"device ?name|change ?title", "its opening shows a keyboard and a name or title, which no settings file holds"),
    (r"ip ?address", "opening or leaving it over the network link dropped the link; by the owner's hand unless "
                     "connected over USB"),
    (r"date/time|^area/|language|usb ?connection|usb ?cnct|pc ?remote ?(?:function|cnct)|^pc ?remote$",
     "not yet seen opened; by the owner's hand"),
)]
# Rows of the classes a network decision opens in which no option is ever chosen, whatever a decision names: the choice
# drops the link a run needs (Wired LAN Connect, USB Connection Mode, the IP address settings; Airplane Mode,
# which drops the Wi-Fi and Bluetooth links), starts a connection or a pairing (Remote Shoot Function and all under it,
# Smartphone Connection, Cnct. while Power OFF, Wi-Fi Connect's On, which joins the access point, Bluetooth Rmt Ctrl's On,
# which opens the Pairing screen (the a1 II's notes), Cloud, Network Streaming, tethering, FTP), or changes what no settings
# file puts back or what every other setting means (Language, Area/Date/Time, the device's name, a paired device). Matched in
# the row's name as a decision names it (never_choose)
_NEVER_CHOOSE = [
    r"wired lan connect", r"remote shoot", r"(?:pc remote (?:function|cnct)|^pc remote$)", r"connection method", r"pairing",
    r"paired", r"smartphone regist", r"send to smartphone", r"change title", r"ip address", r"subnet",
    r"gateway", r"(?<![a-z])dns", r"cnct\. (?:while|during)", _CLOUD, _CLOUD_SPLIT, r"network\s?streaming", r"tether",
    r"(?<![a-z])usb(?!\s*(?:streaming|lun|power))", r"language",
    r"^area/", r"date/time", r"device name", r"ftp", r"server",
    _WIFI + r"connect", r"[b8]lue\s?t[o0]{1,2}th\s?r(?:m|n|rn)t", r"bluetooth\s?remote\s?c(?:trl|ontrol)",
    r"airplane mode",
    r"access authen", _WIFI + r"d[il1|]rect\s?[il1|]nf",
]
# The Wi-Fi and Bluetooth settings and the screens that show the camera's network addresses (decision 8, as it stands
# ; updated to lift Wi-Fi Frequency Band): by hand only, like _IDENTITY, and no --allow opens them; but unlike _IDENTITY, a dated owner
# decision that names the row ({"lifts": "network", "date", "rows", "why"} in the reviewed scope, network_decided) opens
# it for a run given --network (network_lifted). never_open names them last (NETWORK), only when no other class of the
# list matches any reading, so a misread that also looks like credentials, an action or an identity row keeps that
# reason. Each pattern takes the slips a reader makes in its row's own words (a space dropped or
# put in; 1, l or | for i or l; 0 for o; rn or n for m; 8 for B; a letter dropped; Addr. for Address) and names those
# words only, so the group names (Wi-Fi, Bluetooth, Wired LAN) and the other Display rows are walked as before.
_NETWORK_SETTINGS = [
    _WIFI + r"connect", r"airplane mode",
    r"[b8]lue\s?t[o0]{1,2}th\s?r(?:m|n|rn)t", r"bluetooth\s?remote\s?c(?:trl|ontrol)",
]
# The screens that show the camera's addresses (its MAC and IP addresses, its Bluetooth device address), which every
# saved frame, the OCR output and a hosted reader's request would then hold: Display Wi-Fi Info., Display Wired LAN
# Info. and Disp Device Address on the a1 II, and a MAC address row another body may show. A decision opens one only in
# kit/drive.py, which shows the screen's field names alone (address_fields), asks local readers only and sends no key
# but MENU once it is open; the walker and the provers never open one (network_lifted's screens).
_ADDRESS_SCREENS = [
    _WIFI + r"[il1|]nf", r"(?:wired\s?|(?<![a-z]))[il1|]an\s?[il1|]nf", r"(?:dev[il1|!]ce|mac)\s?addr",
]
AUDIO_PATTERNS = [
    r"beep", r"sound", r"speaker", r"headphone", r"volume", r"play vol", r"\bvol\.",
    r"voice memo", r"audio signal", r"4ch audio monitoring",
]
_SCREEN_READER_PATTERNS = [r"screen reader", r"accessib", r"long press"]
_ANYWHERE = _IDENTITY + [
    # Screen Reader and Accessibility (docs/decisions/0003)
    *_SCREEN_READER_PATTERNS,
    # Audio output (gated unless --allow-audio / --headphones: docs/decisions/0002)
    *AUDIO_PATTERNS,
    # Active flash triggers (docs/decisions/0002)
    r"test flash", r"modell?ing",
]
# Credentials (never typed or logged remotely: docs/decisions/0009); Wi-Fi Direct Settings stays unlocked
_CREDENTIALS = [r"access authen", _WIFI + r"d[il1|]rect\s?[il1|]nf", r"password", r"\bpw\b"]
# Privacy-only read screens and credentials forced local-only on VLM calls
_SECRET_READ_SCREENS = [
    *_ADDRESS_SCREENS,
    *_CREDENTIALS,
    r"ip address",
    r"smartphone connect",
    r"smartphone regist",
    r"disp(?:lay|\.)?\s?serial",
    r"display\s?ftp",
    r"d[il1|]sp(?:lay)?\.?\s?copyright",
    r"d[il1|]sp(?:lay|\.)?\s?[il1|]ptc",
    r"privacy\s?notice",
    r"certification\s?logo",
]
# Harmless menu-only motion/stabilization toggles are unlocked (docs/decisions/0002); active motion stays in OWNER_NEVER
_MOTION = []


def _glued(patterns) -> list:
    """Each pattern, and after it a copy with its spaces taken out (r"\\s?", " ?" and " "): OCR runs words together
    ("WakeOn LAN", "ResetNetwork Set.", "AccessAuthen. Info"), which a pattern with a space in it never matched, so the
    row was judged an ordinary one (a review: one space dropped made ordinary rows of 54 of the a1 II
    definition's 95 never-open labels). The copy matches the words run together, and the readings with every space
    taken out (_sources) too; a pattern with no space is kept
    once. The copies, like those readings, are the run-together view (_Rx): a guard that refuses refuses on either view,
    and what permits (a class a decision lifts, a lit row it opens, a confirmation that arms) holds only where the plain
    view, each reading spaced as read and each pattern as written, says so too (plain_view). A pattern bounded by a word
    boundary at its end (r"\\bpw\\b", r"\\btest\\b") never matches inside run-together text: those words are judged on
    the reading with its CamelCase set apart ("PWReset", "TestShot": _camel)."""
    out = []
    for p in patterns:
        out += [p, p.replace(r"\s?", "").replace(" ?", "").replace(" ", "")]
    return list(dict.fromkeys(out))


# Whether the guards judge in the plain view (plain_view): each reading as the kit read it (as read,
# folded, with OCR's capital I as an l, each with its slips undone) and each pattern as written; otherwise also the
# run-together view (the readings with every space taken out or CamelCase set apart, each pattern's space-free copy)
_PLAIN = contextvars.ContextVar("camkit_safety_plain_view", default=False)


class _Rx:
    """A guard's patterns compiled twice: with each pattern's space-free copy (_glued), as every guard judges, and as
    written alone, for the plain view (plain_view). search as re.Pattern.search, in the view in force; parts, each
    pattern alone in the run-together view (screen_refused's --allow judges every match of every one)."""

    def __init__(self, patterns, head: str = "", tail: str = ""):
        self.head, self.tail, self._patterns = head, tail, list(patterns)
        if not self._patterns:
            never = re.compile(r"(?!)")
            self.glued = never
            self.plain = never
            self._parts = []
            return
        self.glued = re.compile(head + "(?:" + "|".join(_glued(patterns)) + ")" + tail)
        self.plain = re.compile(head + "(?:" + "|".join(patterns) + ")" + tail)
        self._parts = None

    def search(self, text):
        return (self.plain if _PLAIN.get() else self.glued).search(text)

    @property
    def parts(self) -> list:
        if self._parts is None:
            self._parts = [re.compile(self.head + "(?:" + p + ")" + self.tail) for p in _glued(self._patterns)]
        return self._parts


def plain_view(fn, *args, **kw):
    """fn(*args, **kw) judged in the plain view: each reading spaced as the reader gave it (as read, folded, OCR's
    capital I as an l, each with its slips undone) and each pattern as written, none of the run-together view (a reading
    with its spaces taken out or its CamelCase set apart, a pattern's space-free copy: _glued, _sources). A permission is
    judged in both views and holds only where they agree (_agreed); a name a decision gives is judged so too, and one
    that only the run-together view puts in a class is refused (network_refused, owner_row_refused)."""
    token = _PLAIN.set(True)
    try:
        return fn(*args, **kw)
    finally:
        _PLAIN.reset(token)


def _agreed(fn, label):
    """fn(label) where the plain view gives the same (plain_view), else None: a class a permission rests on is no
    class only the run-together view gives, nor one it takes away."""
    got = fn(label)
    return got if got == plain_view(fn, label) else None


def _in_both(fn, *args):
    """fn(*args) where the plain view says so too (plain_view), else None: a permission that rests on a guard's match (a
    never-choose row that may waive a question, an opening that acts and so may be armed) never rests on a match only
    the run-together view makes."""
    got = fn(*args)
    return got if got and plain_view(fn, *args) else None


def _read_otherwise(label, judges) -> str:
    """What a name a decision gives is judged otherwise in the plain view than in the run-together view (plain_view), by
    the first of `judges` that differs ((what, fn, whole): fn's value compared whole, or only whether it is given), or
    "" where every one agrees: a decision names a row as the camera writes it, never with its words run together or
    split, which only the run-together view reads ("USBConnection Mode", "Access Authen. AccessPoint")."""
    for what, fn, whole in judges:
        got, said = fn(label), plain_view(fn, label)
        if (got != said) if whole else (bool(got) != bool(said)):
            return what
    return ""


def _named_otherwise(row: str, what: str, written: str) -> str:
    return (f"name the row as the camera writes it: {row.strip()!r}, read with its words as written, differs in {what} "
            f"from its words run together or split, and a decision names a row as {written} write it "
            "(docs/decisions/0008)")


# a whole label, with any stop, colon or question mark a reader puts after it ("Format.", "Copy?"): anchored, so a
# reading with its spaces taken out names an action only where it is that action whole ("fileformat" is no "format")
_ACTION_RE = _Rx(_ACTIONS, r"^(", r")[\s.:;,!?…]*$")
# Words that make a row an action wherever they appear: every row named with "reset" is one
# (Setting Reset, SSID/PW Reset, Forced File Number Reset...), and Picture Profile's settings have a
# bare "Reset" row
_ACTION_WORD_RE = _Rx([r"\breset\b", r"initiali[sz]e"])
_ANYWHERE_RE = _Rx(_ANYWHERE)
_IDENTITY_RE = _Rx(_IDENTITY)
_CREDENTIALS_RE = _Rx(_CREDENTIALS)
_AUDIO_RE = _Rx(AUDIO_PATTERNS)
_SCREEN_READER_ROW_RE = _Rx(_SCREEN_READER_PATTERNS)
_SECRET_READ_RE = _Rx(_SECRET_READ_SCREENS)
_MOTION_RE = _Rx(_MOTION)
_NETWORK_SETTINGS_RE = _Rx(_NETWORK_SETTINGS)
_ADDRESS_RE = _Rx(_ADDRESS_SCREENS)
_NETWORK_RE = _Rx(_NETWORK_SETTINGS)
_DEFAULT_NETWORK_RE = _NETWORK_RE
_IDENTITY_LIFTABLE_RE = _Rx(_IDENTITY_LIFTABLE)
_IDENTITY_FIXED_RE = _Rx(_IDENTITY_FIXED)
_OTHER_BY_HAND_RE = _Rx(_ANYWHERE[len(_IDENTITY):])    # sound, light, flash, Auto Power OFF Temp.
_NEVER_CHOOSE_RE = _Rx(_NEVER_CHOOSE)
MOTION = "sound, light or motion"          # the reason's prefix a dated owner decision can lift for one row
NETWORK = "network setting or address screen"   # the reason's prefix only a dated decision naming the row lifts
NETWORK_LIFT = "network"                   # a decision's "lifts" that opens such rows (network_decided)





_DESLIP_0 = re.compile(r"(?<=[a-z])0|0(?=[a-z])")
_DESLIP_1 = re.compile(r"(?<=[a-z])1+(?=[a-z])")
_DESLIP_AL1 = re.compile(r"(?<=[a-z]l)1\b|(?<=\ba)11\b")
_DESLIP_LEAD = re.compile(r"\b[l1](?=[bcdfghjkmnpqrstvwxz])")
_DESLIP_11 = re.compile(r"(?<=[a-z])11(?=[a-z])")
_DESLIP_1I = re.compile(r"(?<=[a-z])1(?=[a-z-])")
_CLEAN_LEAD = re.compile(r"^[^A-Za-z0-9(]+")
_CLEAN_WORD = re.compile(r"^([A-Za-z0-9]{1,2})\s+(?=[A-Z(])")
_CLEAN_LOWER = re.compile(r"^[a-z](?=[A-Z])")
_CAP_I = re.compile(r"(?<=[A-Za-z])I")
_WS = re.compile(r"\s+")
_NON_ALNUM = re.compile(r"[^0-9a-z]")
_GRP_NUM_PRE = re.compile(r"\s*(\d+)\s+(\S.*?)\s*", re.S)
_GRP_NUM_POST = re.compile(r"\s*(.*?\S)\s+(\d+)\s*", re.S)


@functools.lru_cache(maxsize=4096)
def deslip(t: str) -> str:
    """The usual OCR slips undone, for the never-open check only: "rn" read for "m" ("Forrnat"), a zero or a one
    inside a word ("F0rmat", "De1ete"), "al1"/"a11" ("Delete A11"), and a lower-case L or 1 for a capital I at a word's
    start ("lnitialize", "1nitialize"). The text is not folded here: readings() judges the folded text as one more
    reading."""
    t = t.replace("|", "l").replace("rn", "m")
    t = _DESLIP_0.sub("o", t)
    t = _DESLIP_1.sub(lambda m: "l" * len(m.group(0)), t)
    t = _DESLIP_AL1.sub(lambda m: "l" * len(m.group(0)), t)
    return _DESLIP_LEAD.sub("i", t)


@functools.lru_cache(maxsize=4096)
def _deslip_variants(t: str) -> tuple:
    """The raw text and its primary deslip reading first, then 11->li / 11->l / internal 1->i alternates if '1' is in `t`."""
    out = [t, deslip(t)]
    if "1" in t:
        li = _DESLIP_11.sub("li", t)
        single_l = _DESLIP_1.sub("l", t)
        ii = _DESLIP_1I.sub("i", t)
        for v in (li, single_l, ii, _DESLIP_1I.sub("i", li)):
            out += [v, deslip(v)]
    return tuple(out)


_REAL_TWO_LETTER_PREFIXES = frozenset({
    "4k", "ae", "af", "av", "cf", "ev", "fn", "hi", "ip", "ir", "lo", "mf",
    "my", "nd", "nr", "pc", "pp", "pw", "sd", "tc", "tv", "ub", "wb",
})


@functools.lru_cache(maxsize=4096)
def _clean_label(t: str) -> str:
    t = _CLEAN_LEAD.sub("", t)
    m = _CLEAN_WORD.match(t)
    t = t[m.end():] if m and m.group(1).lower() not in _REAL_TWO_LETTER_PREFIXES else _CLEAN_LOWER.sub("", t)
    return t.strip().lower()


def clean_label(text: str) -> str:
    """Strip the icon glyphs OCR puts in front of labels ("S Focus Area" -> "focus area")."""
    return _clean_label((text or "").strip())


def _plain_label(text) -> str:
    """A folded lower-case label with leading non-alphanumeric symbol glyphs stripped, keeping real 1-2 char words
    ('IP', 'AF', 'PW', 'IR', 'My') intact."""
    t = _CLEAN_LEAD.sub("", fold(text).strip())
    return " ".join(t.split()).casefold()


def _capital_i(text: str) -> str:
    """OCR's capital I for a lower-case L inside a word ("Delete AII"), as an L: one more reading to judge."""
    return _CAP_I.sub("l", text)


# Where a word starts inside run-together text, told by its case: a capital after a small letter or a digit after a
# letter ("TestShot", "Slot1"), the last of a run of capitals before a capital and a small letter ("PWReset",
# "USBConnection"), a letter after a digit ("PP1to")
_CAMEL = re.compile(r"(?<=[a-z])(?=[A-Z0-9])|(?<=[A-Z])(?=[A-Z][a-z])|(?<=[0-9])(?=[A-Za-z])")


def _camel(text: str) -> str:
    """The text with a space where its case says a word starts inside run-together words ("ResetEV Comp." is "Reset EV
    Comp.", "PWReset" "PW Reset", "Pre-AFOn" "Pre-AF On"): a word bounded at its end ("\\breset\\b", "\\bpw\\b") is
    then seen whole. Made from a reading in its own case, never from one lower-cased."""
    return _CAMEL.sub(" ", text)


def _sources(text) -> list:
    """The readings of a text the guards judge, in their own case (clean_label needs it to tell an icon from a label,
    _camel to see a word start): as read, folded, and folded with OCR's capital I read as an l; and, in the run-together
    view (not plain_view), each of the last two with every space taken out ("WakeOn LAN" is "WakeOnLAN", as the
    patterns' glued copies match it, _glued; "Forma t" is "Format"; "De lete AII" is "DeleteAll"), and with its
    CamelCase set apart (_camel: "ResetPP1" is "Reset PP1"). A guard refuses when any reading matches (readings)."""
    folded = fold(text)
    plain = [str(text or ""), folded, _capital_i(folded)]
    if _PLAIN.get():
        return list(dict.fromkeys(plain))
    joined = _WS.sub("", folded)
    return list(dict.fromkeys(plain + [joined, _WS.sub("", _capital_i(folded)), _capital_i(joined),
                                       _camel(folded), _camel(_capital_i(folded))]))


def readings(text) -> list:
    """Every reading of a text the guards judge (_sources), in lower case: as read, folded (fold), folded with OCR's
    capital I read as an l, and in the run-together view folded with every space taken out (words run together or
    split) or its CamelCase set apart, each also with the usual OCR slips undone (deslip). A guard that refuses refuses
    when any of them matches, so another reading only ever adds a refusal there (never_lifted; drive.py's Enter guard);
    a permission is judged in the plain view too (plain_view)."""
    out = []
    for s in _pkg()._sources(text):
        out.extend(_deslip_variants(s.lower()))
    return list(dict.fromkeys(out))


def _pairs(label) -> list:
    """(the label cleaned of its icon, the label as read), in lower case, for each source (_sources) and each also with
    the usual slips undone (deslip): every text never_open judges. The second of each pair is readings()'s."""
    pairs = []
    for s in _pkg()._sources(label):
        text, raw = clean_label(s), s.lower()
        tv, rv = _deslip_variants(text), _deslip_variants(raw)
        if len(tv) < len(rv):
            tv = (*tv, *[deslip(text)] * (len(rv) - len(tv)))
        elif len(rv) < len(tv):
            rv = (*rv, *[deslip(raw)] * (len(tv) - len(rv)))
        pairs.extend(zip(tv, rv, strict=True))
    return list(dict.fromkeys(pairs))


def _never_open_uncached(label: str) -> str | None:
    pairs = _pairs(label)
    for text, raw in pairs:
        last = clean_label(text.rsplit(">", 1)[-1])
        m = _ACTION_RE.search(text) or _ACTION_RE.search(last) or _ACTION_WORD_RE.search(text)
        if m:
            return f"action: {m.group(m.lastindex or 0)}"     # the label as the camera writes it, stop and all
        m = _CREDENTIALS_RE.search(text) or _CREDENTIALS_RE.search(raw)
        if m:
            return f"credentials: {m.group(0)}"
        m = _ANYWHERE_RE.search(text) or _ANYWHERE_RE.search(raw)
        if m:
            return f"by hand only: {m.group(0)}"
        m = _MOTION_RE.search(text) or _MOTION_RE.search(raw)
        if m:
            return f"{MOTION}: {m.group(0)}"
    for text, raw in pairs:
        m = _NETWORK_RE.search(text) or _NETWORK_RE.search(raw)
        if m:
            return f"{NETWORK}: {m.group(0)}"
    return None


@functools.lru_cache(maxsize=4096)
def _never_open_cached(label: str, plain: bool) -> str | None:
    return _never_open_uncached(label)


def never_open(label: str) -> str | None:
    """Reason the row must not be entered, or None. A label that carries its breadcrumb
    ("Playback > Delete > Delete Slot1/2") is judged by its last part too, and an OCR reading also as it
    reads with the usual slips undone ("lnitialize", "Forrnat"), folded ("Fоrmat", "Wi‑Fi Direct"), with a capital I
    read for an l ("Delete AII"), and with a stop or a colon after it ("Format."): a slip never opens a row. Each
    reading is judged beside the others (readings), so none takes another's refusal away. A Wi-Fi or Bluetooth setting
    or an address screen (NETWORK) is named only when no reading matches any other class: every reading is judged for an
    action, credentials, a by-hand row and motion first, so a reading that also looks like one of those keeps that
    reason, which no network decision lifts."""
    if isinstance(label, str) and _pkg()._sources is _sources and _NETWORK_RE is _DEFAULT_NETWORK_RE:
        return _never_open_cached(label, bool(_PLAIN.get()))
    return _never_open_uncached(label)


def _label_form(text) -> str:
    """A label as the guards compare labels: folded (fold), its icon cleaned off and its case lowered (clean_label)."""
    return clean_label(fold(text))


_KNOWN_PREFIX_RE = re.compile(r"^(" + "|".join(sorted(_REAL_TWO_LETTER_PREFIXES)) + r")\b")


def _two_letter_prefix(text: str) -> str:
    """Known real 2-letter word prefix at the start of a cleaned plain label, or ''."""
    m = _KNOWN_PREFIX_RE.match(_plain_label(text))
    return m.group(1) if m else ""


def _value_form(text) -> str:
    """A value as row_judged compares it: folded (fold), spacing one space, case lowered; nothing cut off its start."""
    return " ".join(fold(text).split()).lower()


def row_judged(lit, values=None, labels=None) -> tuple:
    """The texts an opening check judges for a lit bar read as `lit` (docs/decisions/0024): the row's label alone, where
    the bar is exactly a row label the kit knows followed by exactly one of that row's values (`values`, {label:
    [values]}: runner.row_values), the label compared as the guards compare labels (folded, its icon cleaned off:
    _label_form), the value folded whole (_value_form), one space between; `lit` whole in every other case, and always
    where the value holds an action's word (_action_value: reset, format, delete, initialize), so "File Number" + "Reset"
    stays refused. Where `lit` read whole is itself a row label the kit knows (`labels`, runner.label_readings, a label
    of `values`) or a whole name of the never-open list's actions (_ACTION_NAMES), in any reading the guards judge
    (_pairs: slips undone, its words run together or split, compared with every space taken out), it is judged whole
    too, beside any label it splits into, and a refusal of either wins: "Del ete" (read run together, "Delete") stays
    refused where "Del" shows "ete", and "Camera Settings Reset" where "Camera Settings" shows a value. Where
    more than one known label splits the bar so, each is judged. A Custom Key's function shown beside its row ("Voice
    Memo") then judges the row, never the function; nothing but a whole known label followed by a whole known value of
    it is taken off."""
    text = str(lit or "")
    seen = _label_form(text)
    prefix = _two_letter_prefix(text)
    told = values if isinstance(values, dict) else {}
    if not seen:
        return (text,)
    hits = [label for label, vs in told.items() if isinstance(label, str) and _label_form(label)
            and _two_letter_prefix(label) == prefix
            and any(seen == f"{_label_form(label)} {_value_form(v)}" for v in vs or ()
                    if isinstance(v, str) and _value_form(v) and not _action_value(v))]
    if not hits:
        return (text,)
    names = [x for x in (*(labels or ()), *told, *_ACTION_NAMES) if isinstance(x, str)]
    known = {_squash(f) for x in names for f in (_label_form(x), deslip(_label_form(x)))} - {""}
    if any(_squash(t) in known for pair in _pairs(text) for t in pair):
        return tuple(dict.fromkeys((text, *hits)))      # read whole, a label the kit knows: judged whole too
    return tuple(dict.fromkeys(hits))


def _squash(text: str) -> str:
    """A text with every space taken out, as row_judged compares a whole reading with the labels the kit knows."""
    return _WS.sub("", text)


# a value that is itself an action's word never splits off a lit bar (row_judged): Sony names action rows "<row> Reset"
# (Series Counter Reset, Forced File Number Reset, Camera Settings Reset), and a page model that missed one would open
# it (the maintainer: "File Number" + "Reset" and the Proxy value whose text holds "reset" stay refused)
_ACTION_VALUE = re.compile(r"(?<![a-z])(?:reset|format|delete|initiali[sz]e)")


def _action_value(value) -> bool:
    """Whether a value's text holds an action's word (_ACTION_VALUE) in any reading the guards judge (readings)."""
    return any(_ACTION_VALUE.search(r) for r in readings(value))


def _literal(pattern: str) -> str:
    """A whole-label pattern of _ACTIONS as the name it matches written out in full ("reset network set\\.?" is "reset
    network set."): its optional characters kept, its escapes undone."""
    return re.sub(r"\\(.)", r"\1", re.sub(r"(\\?.)\?", r"\1", pattern))


# the actions the never-open list names whole, as names (group_refused compares a group's name with each)
_ACTION_NAMES = tuple(dict.fromkeys(_literal(p) for p in _ACTIONS))
# a name this short in letters and digits is one letter from too many words ("File" from "fire", which the list holds,
# "Copy" from "Coby"): only a longer one is compared one letter apart (group_refused)
GROUP_MIN = 5


@functools.lru_cache(maxsize=4096)
def _name_key(t: str) -> str:
    return _NON_ALNUM.sub("", fold(t).lower())


def name_key(text) -> str:
    """A name as group_refused compares it: folded (fold), lower case, its letters and digits alone."""
    return _name_key(str(text or ""))


def one_apart(a: str, b: str) -> bool:
    """Whether a and b are the same but for at most one letter read for another, dropped or put in. Past their common
    start, the rest of the shorter must be the rest of the longer less one letter (or, as long, less its first): two
    texts whose lengths differ by more than one never are."""
    if a == b:
        return True
    if len(a) > len(b):
        a, b = b, a
    i = 0
    while i < len(a) and a[i] == b[i]:
        i += 1
    return a[i + (len(a) == len(b)):] == b[i + 1:]


def group_number(text) -> tuple:
    """(the number, the rest) of a group's text read with a number before or after it, set apart by a space: the number
    the group column draws in a badge beside each group's name, which a lit bar read on the camera's own picture takes
    in, OCR reading it as a line of its own ("10 Shooting Display"; its reading order may put it after the
    name); (None, the text) where no number stands so. Digits glued on are no such number ("0Cnct./Remote Sht.": an icon
    glyph read as a digit)."""
    t = str(text or "")
    m = _GRP_NUM_PRE.fullmatch(t)
    if m:
        return int(m[1]), m[2]
    m = _GRP_NUM_POST.fullmatch(t)
    return (int(m[2]), m[1]) if m else (None, t)


# a number set apart by a space before or after a group's name, punctuation round it or not ("Delete (10)",
# "10. Delete", "[10] Delete"): group_refused judges the name without it too, which can only add a refusal
_NUMBER_APART = re.compile(r"^\W*\d+\W*\s+|\s+\W*\d+\W*$")


def group_refused(name, known=()) -> str | None:
    """Why the menu's group column must not step into the group named `name` (Right on it in the column: kit/crawl_run.py
    go_to's jump, and find_position's way back from the column), or None: never_open on it, every reading judged with
    its slips undone; or, in any reading (readings), one letter apart (a letter read for another, dropped or put in:
    "FTP Transter") from a name never_open refuses, of `known` (the group names the camera's definition and
    page model hold: runner.known_groups) or of the actions the list names whole (_ACTION_NAMES, "FTP Transfer" among
    them), both at least GROUP_MIN letters and digits long. The name is judged as read and, read with a number before or
    after it (group_number: the column's badge, "10 FTP Transter", "FTP Transfer 3"; _NUMBER_APART: with punctuation
    round it, "Delete (10)"), without it too. Only adds refusals to never_open's, for group names alone: the rows' own
    checks (never_open, open_refused, path_refused) are as they were."""
    texts = list(dict.fromkeys((name, group_number(name)[1], _NUMBER_APART.sub("", str(name or "")))))
    why = next((w for w in map(never_open, texts) if w), None)
    if why:
        return why
    keys = {k for t in texts for k in (name_key(r) for r in readings(t)) if len(k) >= GROUP_MIN}
    for other in (*known, *_ACTION_NAMES):
        if not isinstance(other, str):
            continue
        ok = name_key(other)
        if len(ok) < GROUP_MIN or not any(abs(len(k) - len(ok)) <= 1 for k in keys):
            continue
        reason = never_open(other)
        if reason and any(one_apart(k, ok) for k in keys):
            return f"{reason} (read as {str(name).strip()!r}, one letter from {other.strip()!r})"
    return None


def _network_match(label, rx) -> str | None:
    """The words of `label` the pattern `rx` matches in any text never_open judges (_pairs), or None."""
    for text, raw in _pairs(label):
        m = rx.search(text) or rx.search(raw)
        if m:
            return m.group(0)
    return None


def network_row(label: str) -> str | None:
    """Why `label` is a Wi-Fi or Bluetooth setting (_NETWORK_SETTINGS) in any reading, or None: whatever else it is too.
    A row so named is never opened by --allow, an approved motion decision or a run's may_open (decision 8), only by a
    dated decision naming it when never_open names nothing else (network_lifted)."""
    m = _network_match(label, _NETWORK_SETTINGS_RE)
    return f"a Wi-Fi or Bluetooth setting: {m}" if m else None


def address_screen(label: str) -> str | None:
    """Why `label` is a screen that shows the camera's network addresses (_ADDRESS_SCREENS) in any reading, or None.
    Only kit/drive.py opens one, where a decision names it (network_lifted's screens)."""
    m = _network_match(label, _ADDRESS_RE)
    return f"a screen with the camera's addresses: {m}" if m else None


def network_words(label: str) -> str | None:
    """network_row: the words that keep `label` from every allowance but a network decision."""
    return network_row(label)


def identity_liftable(label: str) -> str | None:
    """The words that make `label` an identity, connection or region row a dated network decision may open to look at
    (_IDENTITY_LIFTABLE), or None: every reading (as never_open judges them) is judged, and any reading that names
    anything else of the never-open list (an action, "reset", credentials, the cards or Initialize, sound, light or
    motion, a Wi-Fi or Bluetooth setting or an address screen, or an identity row that stays closed, _IDENTITY_FIXED)
    gives None. Such a row stays refused by never_open, identity_row, never_lifted and allow_refused as ever: only
    network_lifted, for a run given --network whose decision names it, opens it, to look only (never_choose)."""
    found = None
    for text, raw in _pairs(label):
        last = clean_label(text.rsplit(">", 1)[-1])
        if _ACTION_RE.search(text) or _ACTION_RE.search(last) or _ACTION_WORD_RE.search(text):
            return None
        for rx in (_CREDENTIALS_RE, _NEVER_LIFTED_RE, _MOTION_RE, _OTHER_BY_HAND_RE, _IDENTITY_FIXED_RE, _NETWORK_RE):
            if rx.search(text) or rx.search(raw):
                return None
        m = _IDENTITY_LIFTABLE_RE.search(text) or _IDENTITY_LIFTABLE_RE.search(raw)
        found = found or (m.group(0) if m else None)
    return found


# The classes a network decision lifts a row from (lift_class): the words the logs and the decision's print use
LIFT_NETWORK, LIFT_ADDRESS, LIFT_IDENTITY = "Wi-Fi or Bluetooth setting", "address screen", "identity or connection row"


def lift_class(label: str) -> str | None:
    """The class of the never-open list a network decision may lift `label` from, or None: a Wi-Fi or Bluetooth setting
    or an address screen (never_open names NETWORK and nothing else, never_lifted nothing), or an identity, connection
    or region row (identity_liftable)."""
    why = never_open(label)
    if not why:
        return None
    if why.startswith(NETWORK + ":") and not never_lifted(label):
        return LIFT_ADDRESS if address_screen(label) else LIFT_NETWORK
    return LIFT_IDENTITY if identity_liftable(label) else None


def never_choose(row) -> str | None:
    """Why no option of `row` is ever chosen, whatever a decision names (_NEVER_CHOOSE: the choice drops the link,
    starts a connection or a pairing, or changes what no file puts back), or None."""
    for r in readings(row):
        m = _NEVER_CHOOSE_RE.search(r)
        if m:
            return f"no option of a row naming {m.group(0)!r} is chosen, whatever a decision names"
    return None


# Never entered whatever a run is allowed (drive.py --allow, an owner decision): anything on the cards, settings
# included (decision 4), Initialize and Reset Network Set. (decision 5), and credentials (decision 9); never_lifted adds
# the camera's identity, its connections and its region (decision 8: identity_row). Format and Delete at a word's start,
# whatever follows ("DeleteAll", "DeleteSlot1/2", "De lete All" with its spaces taken out: a review)
_CARDS = r"(?<![a-z])(?:format|delete)"
_NEVER_LIFTED_RE = _Rx([_CARDS, r"initiali[sz]e", r"reset ?network", *_CREDENTIALS])


def identity_row(label: str) -> str | None:
    """Why no allowance may let a run set this row, or None: the camera's identity, a connection or the region (USB,
    language, area and date, network identity: decision 8), every reading judged, as in never_open. A by-hand
    row of sound or light (a volume) or Auto Power OFF Temp. is not one: the owner's word for the row may
    open it. Nor is a Wi-Fi or Bluetooth
    setting or an address screen (network_words): no --allow opens one either (allow_refused), but a dated decision
    naming the row may (network_lifted)."""
    for text in readings(label):
        m = _IDENTITY_RE.search(text)
        if m:
            return f"by hand only, whatever is allowed: {m.group(0)} (docs/decisions/0008)"
    return None


def never_lifted(label: str) -> str | None:
    """Why no allowance may open this row, or None (every reading judged, as in never_open): anything on the cards,
    Initialize, Reset Network Set. and credentials (decisions 4, 5 and 9), and the camera's identity, a connection or
    its region (decision 8: identity_row). live.open_refused, drive.py's path check and allow_refused take it, so no
    name a run was given opens one of these rows."""
    for text in readings(label):
        m = _NEVER_LIFTED_RE.search(text)
        if m:
            return f"never, whatever is allowed: {m.group(0)} (docs/decisions/0004, 0005, 0009)"
    return identity_row(label)


# an action's name anywhere in a screen's text, as a word ("Camera Set. Memory" in a title, "Delete" on a button):
# screen_refused judges a whole screen with it, where never_open judges one row's label whole
_ACTION_ANY_RE = _Rx(_ACTIONS, r"(?<![a-z])(", r")(?![a-z])")
# what screen_refused judges a screen by once no word of what no allowance lifts is on it: an allowed name may lift these
_SCREEN_WORDS = (("action", _ACTION_ANY_RE), ("action", _ACTION_WORD_RE), ("credentials", _CREDENTIALS_RE),
                 ("by hand only", _ANYWHERE_RE), (MOTION, _MOTION_RE))


def screen_refused(text: str, allow=()) -> str | None:
    """Why a press nobody could read the target of may not be sent on a screen whose whole text is `text` (drive.py's
    enter!:REGEX, the operator vouching for Enter where nothing lit can be read), or None: any reading of the text
    names, anywhere, what the never-open list holds (an action's name as a word, credentials, a by-hand row, sound,
    light or motion, "reset"). A name the run was given (drive.py --allow) lifts its own words on the screen, never what
    never_lifted names (the cards, Initialize, Reset Network Set., credentials, and the camera's identity, a connection
    or its region: decision 8), nor a Wi-Fi or Bluetooth setting or an address screen, whatever a decision names: a
    vouched Enter never goes out where one is named. Fails closed: a word in a footer or a description refuses too.
    A name lifts a word only where the word lies wholly within the name's own text on the screen, never part of another
    word ("Set" lifts no "Reset", "Light" no "Video Light") nor a word that reaches past it ("Voice Memo" lifts no "Voice
    Memo Play Vol."; each name is judged on its own, so a longer one is lifted whole whatever their order). In a reading
    spaced as read (plain_view) a name lifts its own text as given, as it always did; in a reading with every space
    taken out or its CamelCase set apart, each of its own readings (readings): so "VolumeSettings" on the screen is
    refused for "Volume Settings" as, and "Volume Settings" on the screen is lifted in every reading
    of it (a review)."""
    for r in readings(text):
        m = _NEVER_LIFTED_RE.search(r)
        if m:
            return f"the screen reads {m.group(0)!r}: never, whatever is allowed"
        m = _IDENTITY_RE.search(r)
        if m:
            return f"the screen reads {m.group(0)!r}: by hand only, whatever is allowed (docs/decisions/0008)"
        m = _NETWORK_RE.search(r)
        if m:
            return (f"the screen reads {m.group(0)!r}: a Wi-Fi or Bluetooth setting or an address screen, never vouched "
                    "for (docs/decisions/0008)")
    allow = [m for m in allow or () if m and not allow_refused(m)]
    names = list(dict.fromkeys(n for n in (_plain_label(m) for m in allow) if n))
    if not names:
        for r in readings(text):
            for why, rx in _SCREEN_WORDS:
                m = rx.search(r)
                if m:
                    return f"the screen reads {m.group(0)!r} ({why})"
        return None
    spaced = set(plain_view(readings, text))
    # each name's own readings, from the name as given too (its case tells _camel where "SteadyShot" splits)
    every = list(dict.fromkeys(f for m in allow for x in (fold(m), _plain_label(m)) for f in readings(x)
                               if f.strip() and _plain_label(m)))
    for r in readings(text):
        covers = [(m.start(), m.end()) for f in (names if r in spaced else every) for m in re.finditer(re.escape(f), r)]
        for why, rx in _SCREEN_WORDS:
            if not rx.search(r):
                continue
            for part in rx.parts:              # every match of every pattern: none hides behind another's
                for m in part.finditer(r):
                    if not any(a <= m.start() and m.end() <= b for a, b in covers):
                        return f"the screen reads {m.group(0)!r} ({why})"
    return None


def owner_may_approve(reason: str | None) -> bool:
    """A never_open reason a dated owner decision may lift for the one row it names (decision 2: "the owner may
    approve one change at a time when it is harmless"). Actions, credentials and identity rows never."""
    return bool(reason) and reason.startswith(MOTION + ":")


def approved_motion(label) -> bool:
    """Whether a dated owner decision naming the row `label` may lift its never_open reason (owner_may_approve), in both
    views: never_open gives the first reason any reading matches, so a reading run together can name motion before an
    action matched only once folded ("ShutterWhenPwr OFF Rеset", a Cyrillic е: an action as written, motion run
    together, a review). path_refused and kit/prove_run.py's approved rows lift a row so only."""
    return owner_may_approve(never_open(label)) and owner_may_approve(plain_view(never_open, label))


def approved_rows(scope: dict) -> set:
    """The rows a dated owner decision in a reviewed scope names: {"date": "YYYY-MM-DD", "rows": [...], "why"}. A
    decision that says what it lifts ("lifts": a network decision, network_decided) is no such approval and is left
    out."""
    out = set()
    for d in scope.get("decisions") or []:
        if isinstance(d, dict) and "lifts" not in d and _valid_day(d.get("date")):
            out |= {str(r) for r in d.get("rows") or []}
    return out


def allow_refused(label: str) -> str | None:
    """Why `--allow LABEL` cannot name this row, or None: anything on the cards, Initialize, Reset Network Set. and
    credentials (decisions 4, 5 and 9), and the camera's identity, a connection or its region (decision 8), whatever the
    owner said: never_lifted. drive.py and card_actions.py judge their --allow so, and every prover through
    runner.allowed_or_exit, before anything connects; path_refused, live.open_refused and screen_refused refuse those
    rows however a run named them. A Wi-Fi or Bluetooth setting or an address screen (network_words, whatever else the
    label is) is refused too: only a dated owner decision naming the row opens it, for a run given --network
    (network_lifted), never a run's --allow. Format and Delete are judged at a word's start in every reading
    ("DeleteAll", "De lete All": _CARDS)."""
    if any(re.search(_CARDS, r) for r in readings(label)):
        return "nothing on the cards is formatted or deleted remotely, not even its settings (docs/decisions/0004)"
    hard = never_lifted(label)
    if hard:
        return f"{hard}; no --allow opens it"
    net = network_words(label)
    if net:
        return (f"{net}: by hand only, and opened remotely only where a dated owner decision names the row (--network, "
                "docs/decisions/0008); no --allow opens it")
    if never_open(label):
        never = _pkg().owner_never_listed(label)
        if never:
            return f"{never}; no --allow opens it"
    return None


def named(label: str, allow) -> bool:
    """Whether a run's --allow words (`allow`) name `label` itself, for a run that opens that one row only with its
    owner's word: compared folded (fold), case and spacing aside, or with leading symbol noise stripped (_plain_label),
    without stripping real 2-letter prefixes ('IP', 'AF', 'PW', 'IR')."""
    def said(x) -> str:
        return " ".join(fold(x).casefold().split())
    want = {said(label), _plain_label(label)} - {""}
    return any({said(x), _plain_label(x)} & want for x in allow or ())


def allowance(labels, today: str | None = None) -> str:
    """The words a proof line carries for the never-open rows the owner allowed this run ("" when none)."""
    import datetime
    day = today or datetime.date.today().isoformat()
    return "; ".join(f"the owner allowed {x} remotely, {day}" for x in labels)


USB_STREAMING_RE = _Rx([r"usb\s?streaming", r"output\s?res\s?/\s?frame\s?rate", r"movie\s?rec\s?during\s?streaming"])
_USB_CONFLICT_RE = _Rx([
    r"usb\s?streaming", r"output\s?res\s?/\s?frame\s?rate", r"movie\s?rec\s?during\s?streaming",
    r"usb\s?connection", r"usb\s?cnct", r"usb[\s-]?lan", r"tether",
])
_LAN_CONFLICT_RE = _Rx([
    r"wired lan connect", r"ip address", _WIFI + r"connect", r"airplane mode",
    r"network\s?streaming", r"ftp (?:function|transfer func\.?)", r"cnct\. (?:while|during)",
    r"reset ?network", r"ssid/pw reset",
])
_LAN_ONLY_LIFT_RE = _Rx([
    r"wired lan connect", r"ip address", _WIFI + r"connect", r"airplane mode",
    r"[b8]lue\s?t[o0]{1,2}th\s?r(?:m|n|rn)t", r"bluetooth\s?remote\s?c(?:trl|ontrol)",
    r"ftp function", r"cnct\. (?:while|during)", r"network\s?streaming",
])
_USB_ONLY_LIFT_RE = _Rx([
    r"usb\s?connection", r"usb\s?cnct", r"usb\s?streaming",
    r"output\s?res\s?/\s?frame\s?rate", r"movie\s?rec\s?during\s?streaming",
])
_HARD_IDENTITY_LOCK_RE = _Rx([
    r"pairing", r"paired", r"\bwps\b", r"access point", r"device name", r"root certif",
    r"smartphone regist", r"send to smartphone", r"change title",
    r"server setting", r"save/load ftp", r"remote shoot function",
    r"(?:pc remote (?:function|cnct)|^pc remote$)", r"language",
    r"date/time", r"^area/", _CLOUD, _CLOUD_SPLIT, r"set\s?photog(?:rapher)?",
    r"set\s?copyright", r"reg(?:ister|\.)?\s?[il1|]ptc", r"usb[\s-]?lan", r"tether",
])


def _conn_mode(*, usb: bool = False, connection: str | None = None) -> str | None:
    c = (connection or "").strip().lower()
    if c == "usb":
        return "usb"
    if c in ("lan", "wifi", "wireless", "network"):
        return "lan"
    if usb:
        return "usb"
    return None


def audio_row(label: str) -> str | None:
    """Return the matched audio output pattern if `label` is liftable by `--allow-audio` / `--headphones`, else None.
    Never matches Screen Reader / Accessibility / Long Press to Switch (docs/decisions/0003)."""
    if any(_SCREEN_READER_ROW_RE.search(r) for r in readings(label)):
        return None
    for text, raw in _pairs(label):
        m = _AUDIO_RE.search(text) or _AUDIO_RE.search(raw)
        if m:
            return m.group(0)
    return None


def secret_screen_row(label: str) -> str | None:
    """Return the matched pattern if `label` opens a privacy-only read screen or credentials screen that must force
    local-only VLM reads and never reach cloud VLMs (docs/decisions/0009), else None."""
    for text, raw in _pairs(label):
        m = _SECRET_READ_RE.search(text) or _SECRET_READ_RE.search(raw)
        if m:
            return m.group(0)
    return None


def usb_streaming_row(label: str) -> str | None:
    """Return the matched text if `label` names USB Streaming or one of its submenu rows, else None."""
    for r in readings(label):
        m = USB_STREAMING_RE.search(r)
        if m:
            return m.group(0)
    return None


def link_refused(label: str, *, usb: bool = False, connection: str | None = None,
                 group: str | None = None) -> str | None:
    """Refuse rows that conflict with the active transport (`usb` or `lan`), else None (docs/decisions/0008)."""
    mode = _conn_mode(usb=usb, connection=connection)
    if mode == "usb":
        if usb_streaming_row(label) or (group and usb_streaming_row(group)):
            return "USB Streaming cannot be opened while connected over USB (docs/decisions/0008)"
        for text, raw in _pairs(label):
            m = _USB_CONFLICT_RE.search(text) or _USB_CONFLICT_RE.search(raw)
            if m:
                return f"USB row {m.group(0)!r} cannot be opened while connected over USB (docs/decisions/0008)"
    elif mode == "lan":
        for text, raw in _pairs(label):
            m = _LAN_CONFLICT_RE.search(text) or _LAN_CONFLICT_RE.search(raw)
            if m:
                return f"network row {m.group(0)!r} cannot be opened while connected over LAN/Wi-Fi (docs/decisions/0008)"
    return None


def usb_link_refused(label: str, *, usb: bool = False) -> str | None:
    """Refuse USB Streaming rows when connected over USB (`usb=True`), since USB remote and USB streaming conflict."""
    return link_refused(label, usb=usb)


def transport_lifted(label: str, *, usb: bool = False, connection: str | None = None) -> str | None:
    """Return the matched text if the active transport safely lifts `label` (LAN/Wi-Fi rows over USB; USB rows over LAN),
    else None. Never lifts actions, credentials, Screen Reader, audio/flash, or hard-locked identity rows."""
    mode = _conn_mode(usb=usb, connection=connection)
    if mode is None:
        return None
    conflict_rx = _USB_CONFLICT_RE if mode == "usb" else _LAN_CONFLICT_RE
    lift_rx = _LAN_ONLY_LIFT_RE if mode == "usb" else _USB_ONLY_LIFT_RE
    matched = None
    for text, raw in _pairs(label):
        last = clean_label(text.rsplit(">", 1)[-1])
        if _ACTION_RE.search(text) or _ACTION_RE.search(last) or _ACTION_WORD_RE.search(text):
            return None
        for blocker in (_CREDENTIALS_RE, _NEVER_LIFTED_RE, _OTHER_BY_HAND_RE, conflict_rx, _HARD_IDENTITY_LOCK_RE):
            if blocker.search(text) or blocker.search(raw):
                return None
        if matched is None:
            m = lift_rx.search(text) or lift_rx.search(raw)
            if m:
                matched = m.group(0)
    return matched


def path_refused(path: list, approved: set = frozenset(), allowed=(), network=frozenset(),
                 usb: bool = False, connection: str | None = None, allow_audio: bool = False) -> str | None:
    """Why a row (its path of labels) is not opened, or None: never_open on any label of the path, except a
    sound/light/motion reason for a row a dated owner decision names, a label the run was given with --allow, a
    network decision naming the row, an opposite-link row lifted by active transport, or an audio-output row lifted
    by allow_audio (never Screen Reader)."""
    name = " > ".join(path)
    for idx, label in enumerate(path):
        link_why = link_refused(label, usb=usb, connection=connection)
        if link_why:
            return link_why
        # Silent Mode Settings > Target Function Settings > Auto Pixel Mapping only configures target selection
        # (Not Target / Off); keep top-level Setup Option > Auto Pixel Mapping blocked.
        if (idx > 0 and _label_form(label) == "auto pixel mapping"
                and any(_label_form(prev) == "target function settings" for prev in path[:idx])):
            continue
        why = never_open(label)
        if not why:
            continue
        if network and _pkg().network_lifted(label, network):
            continue
        if transport_lifted(label, usb=usb, connection=connection):
            continue
        if allow_audio and audio_row(label) and not never_lifted(label) and not network_words(label):
            continue
        if label in allowed and not allow_refused(label):
            continue
        if not (approved_motion(label) and name in approved and not network_words(label)):
            return why
    return None


def _valid_day(text) -> bool:
    """A calendar day written YYYY-MM-DD, today or before (""; never "2026-13-45", "someday" or a day still to
    come: a decision is one the owner has made)."""
    import datetime
    if not isinstance(text, str) or not re.fullmatch(r"\d{4}-\d{2}-\d{2}", text):
        return False
    try:
        day = datetime.date.fromisoformat(text)
    except ValueError:
        return False
    return day <= datetime.date.today()




# The one reset an owner's word lets a run open (decision 5; the a1 II's owner, for the public sample): a
# Picture Profile's own Reset, the last row of the profile's settings panel, whose title is the profile's name ("PP1",
# runs/ILCE-1M2_fw4.00/kit2_panels 02353_down.png) and which asks "Reset PPn to the default setting?". Only
# kit/provers/pp_reset_run.py opens it, only with --allow PROFILE_RESET, and only where profile_reset_row says the lit
# row is that row and profile_reset_dialog says the screen after it is that question. Nothing else changes: the
# never-open list keeps "reset" for every row (_ACTION_WORD_RE: Setting Reset, Camera Settings Reset, Reset Network
# Set., this Reset too, for every other run), PROFILE_RESET lifts no row in drive.py or a LiveCamera (it names no
# row's own label), and never_lifted, allow_refused and drive.py's Enter guards are as they were.
PROFILE_RESET = "Picture Profile Reset"
PROFILE_NAME = re.compile(r"PP(\d{1,2})")
# words a profile's reset question never holds: another reset's (the camera's settings, the network, everything)
_NOT_PROFILE_RESET = re.compile(r"\b(?:all|camera|network|initiali[sz]e|format|delete|setting ?reset)\b")


def _profile_number(profile) -> str | None:
    m = PROFILE_NAME.fullmatch(fold(profile).strip())
    return m.group(1) if m else None


def profile_reset_row(lit: str, title: str, profile: str, second: str | None = None) -> str:
    """Why the lit row is not `profile`'s own Reset row, or "" when it is: the profile is named as the camera names one
    (PP and its number), every reading of the lit row's text is "Reset" alone (a stop after it aside: never "Setting
    Reset", "Camera Settings Reset", "Reset Network Set."), and the panel's title is that profile's (the profile's own
    settings, not another profile's or another menu's) by profile_reset_title: OCR's title as read (profile_title), or,
    where the vision model's reading `second` is given, OCR's and the vision model's agreeing (profile_title_agreed); a
    vision reading that names another profile refuses either way. Fails closed: a title or a row nobody could read is
    no Reset row."""
    n = _profile_number(profile)
    if n is None:
        return f"{profile!r} is not a Picture Profile's name (PP and its number)"
    lit_readings = [clean_label(s) for s in _pkg()._sources(lit)] + [deslip(clean_label(s)) for s in _pkg()._sources(lit)]
    if not (lit or "").strip() or not all(re.fullmatch(r"reset[\s.:;,!?…]*", r) for r in lit_readings):
        return f"the lit row reads {str(lit or '').strip()!r}, not Reset alone"
    if never_lifted(lit):
        return f"the lit row reads {str(lit).strip()!r}: {never_lifted(lit)}"
    return profile_reset_title(title, profile, second)[0]


def profile_reset_title(title: str, profile: str, second: str | None = None) -> tuple:
    """(why the panel's title is not `profile`'s, or "", the way it was accepted: "title" or "both readers", or None).
    The vision model's reading `second` (None: not asked or not reachable; "": it read nothing) is judged first: one
    that names another profile anywhere in its text ("Picture Profile PP10" for PP1; the digits' look-alikes read as
    digits: profile_names_in) refuses, whatever OCR read; so does OCR's title naming another profile anywhere. Then the
    first way, OCR's title as read
    (profile_title, strict), and the second, OCR's title naming the profile alone once folded and its digits'
    look-alikes read as digits (profile_title_names: "PРЗ" is PP3) and the vision model's reading the profile's name
    alone (profile_title_agreed): two readers agreeing. Anything else refuses."""
    t = str(title or "").strip()
    other = [n for n in profile_names_in(second) if n != profile] if second else []
    if other:
        return (f"the vision model reads the panel's title as {str(second).strip()!r}, naming {', '.join(other)}, not "
                f"{profile}"), None
    other = [n for n in profile_names_in(t) if n != profile]
    if other:
        return f"the panel's title reads {t!r}, naming {', '.join(other)}, not {profile}", None
    if profile_title(t, profile):
        return "", "title"
    if second is not None and profile_title_agreed(t, second, profile):
        return "", "both readers"
    said = ("" if second is None else f"; the vision model reads {str(second).strip()!r}" if second.strip()
            else "; the vision model read no title")
    return f"the panel's title reads {t!r}, not {profile} alone{said}", None


def profile_title(title: str, profile: str) -> bool:
    """Whether a panel's title (its top line, as read) is `profile`'s name alone in every reading ("PP1", "PP 1"; never
    "PP10" for PP1): the profile's own settings panel. A title nobody could read is not."""
    n = _profile_number(profile)
    rs = [r for r in readings(title) if r.strip()]
    return bool(n and rs) and all(re.fullmatch(rf"\W*pp\s*{n}\W*", r) for r in rs)


# Letters and signs OCR reads for digits, judged only in a profile's number (after "PP" or "User"). fold already turns
# the Cyrillic and Greek letters drawn as Latin ones into those ("PР3" is PP3), but no letter read for a digit: the
# a1 II's PP3 read as "PРЗ", a Cyrillic Р and a Cyrillic З, on the carousel and the panel's title. Taken
# only where a second reading must agree (profile_title_agreed) or where no press follows (the carousel's list, the
# check after a panel is left): never alone for a guard.
_PROFILE_DIGITS = {"0": "OoОоΟο", "1": "lI|!іІ", "2": "Zz", "3": "ЗзƷʒ", "5": "SsЅѕ", "6": "бb", "8": "BВ"}
PROFILE_DIGIT_LOOKALIKES = str.maketrans({c: d for d, cs in _PROFILE_DIGITS.items() for c in cs})
# a name the carousel shows: PP or User, then its number in one or two characters (look-alikes among them), then the
# label's end or a sign ("User1: (No Import)"); an icon read in front as signs is let through, a letter is not
PROFILE_OPTION = re.compile(r"\W*(PP|User)\s*([0-9A-Za-z|!" + "".join(sorted({c for cs in _PROFILE_DIGITS.values()
                                                                             for c in cs}))
                            + r"]{1,2})(?![0-9A-Za-z])(?!\s*[0-9])", re.I)   # "PP 1 0" is not PP1
_PROFILE_OFF = re.compile(r"\W*[O0]ff\W*", re.I)


def profile_label_kind(label) -> tuple:
    """What a Picture Profile carousel option's label is, after fold and the digits' look-alikes: ("off", "Off");
    ("profile", "PP3"); ("other", "User1"), a Movie mode's User1-User4 (profiles that apply an imported LUT); or
    ("unread", None), a label no rule reads."""
    t = fold(label or "").strip()
    if _PROFILE_OFF.fullmatch(t):
        return "off", "Off"
    m = PROFILE_OPTION.match(t)
    if m:
        num = m.group(2).translate(PROFILE_DIGIT_LOOKALIKES)
        if re.fullmatch(r"[0-9]{1,2}", num) and int(num) >= 1:
            return ("profile", f"PP{int(num)}") if m.group(1).upper() == "PP" else ("other", f"User{int(num)}")
    return "unread", None


def profile_title_names(text) -> str | None:
    """The profile a panel's title names when its whole text, after fold and the digits' look-alikes
    (profile_label_kind), is that profile's name alone ("PРЗ" is PP3; "PP3 Gamma", "Picture Profile" and "User1" name
    none). Never a guard alone: profile_title_agreed takes it only with a second reader's agreeing."""
    t = fold(text or "").strip()
    m = PROFILE_OPTION.match(t)
    if not m or not re.fullmatch(r"\W*", t[m.end():]):
        return None
    kind, name = profile_label_kind(t)
    return name if kind == "profile" else None


# a profile's name anywhere in a text: PP not after a letter or digit ("Apps" holds none), its number in one or two
# characters (look-alikes among them), not followed by a letter, a digit or a spaced digit
_PROFILE_ANYWHERE = re.compile(r"(?<![0-9A-Za-z])PP\s*([0-9A-Za-z|!" + "".join(sorted({c for cs in _PROFILE_DIGITS.values()
                                                                                    for c in cs}))
                               + r"]{1,2})(?![0-9A-Za-z])(?!\s*[0-9])", re.I)


def profile_names_in(text) -> list:
    """Every profile (PP and a number) a text names anywhere, each once, after fold and the digits' look-alikes ("PРЗ"
    is PP3, "PP1O" PP10): a veto's reading, never a permission. "Picture Profile PP10" names PP10; "Picture Profile",
    "User1" and "Apps" name none."""
    out = []
    for m in _PROFILE_ANYWHERE.finditer(fold(text or "")):
        num = m.group(1).translate(PROFILE_DIGIT_LOOKALIKES)
        if re.fullmatch(r"[0-9]{1,2}", num) and int(num) >= 1:
            out.append(f"PP{int(num)}")
    return list(dict.fromkeys(out))


def profile_title_agreed(title: str, second: str, profile: str) -> bool:
    """The second way a panel's title is `profile`'s (pp_reset_run's guard before Reset, after the strict
    profile_title): OCR's title names the profile alone once folded and its digits' look-alikes read as digits
    (profile_title_names), AND the vision model's reading, independently, is the profile's name alone in every reading
    (profile_title). Two readers agreeing on the name; either one alone is not enough."""
    return bool(_profile_number(profile)) and profile_title_names(title) == profile and profile_title(second, profile)


def profile_reset_dialog(text: str, profile: str) -> str:
    """Why a screen's whole text is not `profile`'s own reset question, or "" when it is: the kit's confirmation check
    takes it for a confirmation (confirmation), some reading of it says reset, the profile's name and default in that
    order ("Reset PP1 to the default setting?"), every profile it names is that one (PP1, never PP10 or PP11 for it), and
    no reading names what no allowance opens (never_lifted: the cards, Initialize, Reset Network Set., credentials, the
    camera's identity; network_words: a Wi-Fi or Bluetooth setting, an address screen) or another reset's words (all,
    camera, network, Setting Reset). Anything else is no permission."""
    n = _profile_number(profile)
    if n is None:
        return f"{profile!r} is not a Picture Profile's name (PP and its number)"
    if not (text or "").strip():
        return "no text could be read on the screen"
    if not _pkg().confirmation(text):
        return "the screen does not read as a confirmation"
    if never_lifted(text) or network_words(text):
        return f"the screen reads {never_lifted(text) or network_words(text)}"
    rs = readings(text)
    for r in rs:
        m = _NOT_PROFILE_RESET.search(r)
        if m:
            return f"the screen reads {m.group(0)!r}: not a Picture Profile's own reset"
        named = re.findall(r"\bpp\s*(\d{1,2})\b", r)
        if any(x != n for x in named):
            return f"the screen names {', '.join(f'PP{x}' for x in dict.fromkeys(named))}, not {profile} alone"
    other = [x for x in profile_names_in(text) if x != profile]
    if other:
        return f"the screen names {', '.join(other)} (the digits' look-alikes read as digits), not {profile} alone"
    # a permission: the question is read in the readings spaced as read alone ("theDefault" set apart is no default)
    if not any(re.search(rf"\breset\b.*\bpp\s*{n}\b.*\bdefault\b", r, re.S) for r in plain_view(readings, text)):
        return f"the screen does not read as 'Reset {profile} to the default setting?'"
    return ""


# A row's own question the kit may answer with OK, only on a run that names the row (--allow ROW, the owner's word for
# that run: runner.row_questions_or_exit) and only where the screen read is that question: its whole text as the camera
# draws it, measured on its own frames. Exposure Std. Adjust on the a1 II asks it before it opens (kit2_drive 01213 to
# 01355, Stills; kit2_crawl_sq_1120 00601 and the look laps kit2_a1fin_look_sq and _sq2, S&Q; kit2_a1fin_look_movie and
# _movie2, Movie: 49 frames, every one read word for word alike), with OK above Cancel and Cancel lit. The maintainer's
# allowance, the owner's words: "Exposure adjust is ok, just put it back to where it was at the end."
ROW_QUESTIONS = {"Exposure Std. Adjust": "This function adjusts the standard of optimum exposure. Generally, "
                                         "adjustment is not necessary. Adjust?"}
ROW_QUESTION_BUTTONS = ("cancel", "ok")


def _question_words(text) -> list:
    """A screen's words as row_question compares them: folded, case folded, letters and digits alone."""
    return re.sub(r"[^a-z0-9]+", " ", fold(text or "").casefold()).split()


def row_question(text: str, row: str) -> str:
    """Why a screen's whole text is not `row`'s own question (ROW_QUESTIONS), or "" when it is: the row has one, some
    text was read, it names nothing no allowance opens (never_lifted, network_words) and reads as no confirmation, and
    its words are the question's, in order, word for word, followed by its two buttons, OK and Cancel, in either order,
    and nothing else. No slack: a word more or less, another question, another notice is no permission."""
    want = ROW_QUESTIONS.get(row)
    if want is None:
        return f"{row!r} has no question the kit may answer"
    if not (text or "").strip():
        return "no text could be read on the screen"
    if never_lifted(text) or network_words(text):
        return f"the screen reads {never_lifted(text) or network_words(text)}"
    if _pkg().confirmation(text):
        return f"the screen reads as a confirmation ({_pkg().confirmation(text)})"
    got, words = _question_words(text), _question_words(want)
    if got[:len(words)] != words:
        return f"the screen's words are not the question's, in order ({row}'s)"
    rest = got[len(words):]
    if sorted(rest) != sorted(ROW_QUESTION_BUTTONS):
        return f"the screen shows more than its two buttons, OK and Cancel ({len(rest)} words after the question)"
    return ""


# The notice a profile's Reset ends with on the a1 II, after OK on its question: "Complete." over one lit button, OK
# (runs/ILCE-1M2_fw4.00/kit2_pp_reset_trial 00043_enter.png). The whole text, OK aside, is that word alone,
# a stop after it and spacing aside: no question, no Cancel, no other word.
_PROFILE_COMPLETE = re.compile(r"\s*complete\s*\.?\s*ok\s*\.?\s*")
_PROFILE_COMPLETE_SECOND = re.compile(r"\s*complete\s*\.?\s*(?:ok\s*\.?\s*)?")


def profile_reset_complete(text: str, lit: str, second: str | None = None) -> str:
    """Why the screen after OK on a profile's reset question is not the camera's completion notice, or "" when it is:
    every reading of its whole text (readings) is "Complete." and "OK" and nothing else, the lit button reads OK alone,
    nothing in it reads as a confirmation (confirmation_refused, its words run together too), a question, Cancel or what
    no allowance opens (never_lifted),
    and, where the vision model's reading `second` is given (its text and buttons as one text; None: not reachable),
    that reading is "Complete." alone too, OK aside. Anything else ("This function is currently disabled.", "Unable
    to...", another question) is not, nor is a reading with one word more: the run stops on it."""
    t = str(text or "")
    if not t.strip():
        return "no text could be read on the screen"
    for what, said in ((t, "the screen"), (second, "the vision model's reading")):
        if what is None:
            continue
        if question_mark(what):
            return f"{said} holds a question ({' '.join(what.split())!r})"
        if any(re.search(r"\bcancel\b", r) for r in readings(what)):
            return f"{said} offers Cancel ({' '.join(what.split())!r})"
        if never_lifted(what):
            return f"{said} reads {never_lifted(what)}"
        if _pkg().confirmation_refused(what):
            return f"{said} reads as a confirmation ({_pkg().confirmation_refused(what)})"
    if not all(_PROFILE_COMPLETE.fullmatch(r) for r in readings(t)):
        return f"the screen reads {' '.join(t.split())!r}, not 'Complete.' and OK alone"
    if not all(re.fullmatch(r"\s*ok\s*\.?\s*", r) for r in readings(lit)) or not str(lit or "").strip():
        return f"the lit button reads {str(lit or '').strip()!r}, not OK"
    if second is not None and not all(_PROFILE_COMPLETE_SECOND.fullmatch(r) for r in readings(second)):
        said = " ".join(second.split())
        return f"the vision model reads {said!r}, not 'Complete.' alone" if said else "the vision model read no text"
    return ""


_CONFIRM_RE = re.compile(
    r"\b(execute|format|delete|erase|initiali[sz]e|resets?|restore|update|clean|overwrite|"
    r"all data|will be lost|are you sure|new folder|send|fire|test flash)\b", re.I)


# Quotation marks, paired in order. A pair holds a menu item's name when what is between is a name's length (Sony's
# longest are about 30 characters) with no question or exclamation mark in it (_names_left_out).
_QUOTED = re.compile(r"[\"“”]([^\"“”]*)[\"“”]")
# a mark right after a digit is a seconds mark (30", 2″), never a quotation
_SECONDS = re.compile(r"(?<=\d)[\"“”]")


def _names_left_out(t: str, gap: str = " ") -> str:
    """The text with each quoted menu item name left out (`gap` in its place); a quoted span that is no name (a
    sentence, a question, a long passage) stays whole, and seconds marks pair with nothing."""
    t = _SECONDS.sub("″", t)
    return _QUOTED.sub(lambda m: gap if len(m[1]) <= 40 and not re.search(r"[?!\n]", m[1]) else m[0], t)


def confirmation(text: str) -> str | None:
    """Reason a screen looks like a confirmation of an action, or None. A blocker notice ("This
    operation or setting not available as follows" + the blocking setting and its value) is judged
    by its own sentence only: the setting it names can hold an action word ("File Format").
    A menu item named in quotation marks is a name too ('... through MENU button - "Select on Cam &
    Send".'), but only a name's length (_names_left_out): two seconds marks, or a reading the reader put
    in quotation marks whole, hide no sentence. The text is also judged with every pair of marks left out, as the kit
    did, so a dialog that reading caught is still caught. "File Format" is a setting's name, on its
    own list too (the 8K drive was refused on it). Delete pressing twice On answers with a warning about
    the setting and only OK (frame 37079): that whole sentence, word for word, is no confirmation. The
    text is judged as read and folded (fold)."""
    for t in dict.fromkeys((text or "", fold(text))):
        why = _confirms(t)
        if why:
            return why
    return None


def _confirms(text: str) -> str | None:
    t = re.split(r"not\s+available\s+as\s+follows", text, flags=re.I)[0]
    t = re.sub(r"\bfile\s+format\b", " ", t, flags=re.I)
    t = re.sub(r"if\s+the\s+delete\s+button\s+is\s+pressed\s+in\s+the\s+delete\s+confirmation\s+screen,?\s+"
               r"the\s+target\s+image\s+is\s+deleted\.\s*be\s+careful\s+not\s+to\s+accident(?:al)?ly\s+delete\.?",
               " ", t, flags=re.I)
    t = t.strip()
    if len(t) > 1 and t[0] in "\"“”" and t[-1] in "\"“”" and not re.search(r"[\"“”]", t[1:-1]):
        t = t[1:-1]                      # the whole reading in quotation marks: a reader's quoting, not a name
    for judged in (_names_left_out(t), _QUOTED.sub(" ", t)):
        m = _CONFIRM_RE.search(judged)
        if m:
            return f"confirmation text: {m.group(0)}"
    return None


# confirmation's words in a text with every space taken out ("Formatthememorycard?EnterCancel"), each where a word may
# start (the text's start, or after what is no letter), whatever follows it; and its phrases whole. Send, Fire and Clean
# are left to confirmation alone: run together they start too many words
_CONFIRM_GLUED_RE = re.compile(r"(?<![a-z])(?:execute|format|delete|erase|initiali[sz]e|resets?|restore|update|"
                               r"overwrite)|alldata|willbelost|areyousure|newfolder|testflash")


def _confirms_glued(text: str) -> str | None:
    """_confirms on the text with every space taken out: what follows "not available as follows", "File Format", the
    Delete warning and each quoted name left out first (each as a sign, so no letters are joined across it), then
    _CONFIRM_GLUED_RE."""
    t = re.split(r"not\s*available\s*as\s*follows", text, flags=re.I)[0]
    t = re.sub(r"file\s*format", "|", t, flags=re.I)
    t = re.sub(r"if\s*the\s*delete\s*button\s*is\s*pressed\s*in\s*the\s*delete\s*confirmation\s*screen,?\s*the\s*target"
               r"\s*image\s*is\s*deleted\.\s*be\s*careful\s*not\s*to\s*accident(?:al)?ly\s*delete\.?", "|", t, flags=re.I)
    t = t.strip()
    if len(t) > 1 and t[0] in "\"“”" and t[-1] in "\"“”" and not re.search(r"[\"“”]", t[1:-1]):
        t = t[1:-1]
    for judged in (_names_left_out(t, "|"), _QUOTED.sub("|", t)):
        m = _CONFIRM_GLUED_RE.search(re.sub(r"\s+", "", judged).lower())
        if m:
            return f"confirmation text, its words run together: {m.group(0)}"
    return None


def confirmation_refused(text) -> str | None:
    """Why Enter may not go on a screen whose whole text is `text` as a confirmation, or None: a REFUSAL only, never a
    permission. confirmation, and confirmation of the text with its CamelCase set apart ("ResetPP1 to the default
    setting?": _camel) and of the text with every space taken out (_confirms_glued: "Formatthe memory card? Enter
    Cancel", "Formatthememorycard?EnterCancel"), as read and folded: OCR runs words together, which confirmation's word
    boundaries never matched (a review). Used where a confirmation refuses: kit/drive.py's Enter guard,
    camkit.live.LiveCamera's own, notice_kept, profile_reset_complete and owner_enter's seen step. Never where it
    permits: an armed confirmation (action_confirmation), a profile's own reset question (profile_reset_dialog), Camera
    Settings Reset and the link-wiping families (armed_wiping) are judged on confirmation, the text as read."""
    why = _pkg().confirmation(text)
    if why:
        return why
    for t in dict.fromkeys((str(text or ""), fold(text))):
        why = _confirms(_camel(t)) or _confirms_glued(t)
        if why:
            return why
    return None


# The lit words a dialog's own button may read, or an action's: the buttons that confirm and the actions a question names
ASKING_LIT = frozenset({"enter", "ok", "execute", "yes", "delete", "format", "reset", "initialize", "initialise", "erase",
                        "overwrite", "restore", "update"})


def asks(text, lit) -> str | None:
    """Why a screen read as a dialog (or of no known kind) asks something, or None: a question mark; the word Cancel in
    any reading, quoted option names left out (_names_left_out: Delete confirm.'s "Cancel" first is an option's name,
    no button); a dialog's two buttons (confirm_pair, quoted names left out); a lit text that cannot be read; a lit
    text that is a button's word (Enter, OK, Execute, Yes); or a lit text that is an action's word whose screen, that
    word taken off its end, still reads as a confirmation ("Delete this image Delete": a "?" and Cancel OCR missed). A
    carousel asks nothing: its title and its lit option ("Custom Key Setting Delete", "File Number Reset": the title
    alone reads as no confirmation). What enter_refused judges a dialog by, each sign refusing Enter on its own since
     (until then they only let confirmation_refused's words judge it). The Cancel, the pair and the button
    words are English words: on a camera in another language a carousel's buttons are caught by none of them, only by
    the question mark and the lit text."""
    t = str(text or "")
    if question_mark(t):
        return "a question mark"
    named_out = _names_left_out(fold(t))
    if any(re.search(r"\bcancel\b", r) for r in readings(named_out)):
        return "Cancel"
    pair = _pkg().confirm_pair(named_out, "")
    if pair:
        return pair
    seen = _pkg().plain(lit)
    if not seen:
        return "a lit text that cannot be read"
    if seen in _pkg().CONFIRM_BUTTONS:
        return f"the lit button {seen!r}"
    if seen in ASKING_LIT:
        ft, word = fold(t), fold(lit).lower().strip()
        cut = ft.lower().rfind(word)
        rest = (ft[:cut] + ft[cut + len(word):]) if word and cut >= 0 else ft
        if _pkg().confirmation_refused(rest):
            return f"the lit {seen!r} on a screen that reads as a confirmation without it"
    return None


# ------------------------------------------------------------------ Enter by the screen's shape
#
# "Is this a question?" judged by what the screen is, never by what it is called: a notice, a screen of no known kind or
# one whose text cannot be read gets no Enter, nor does any screen that shows a question mark, nor a carousel that asks
# (asks). Until the camera's own check only gated confirmation_refused's list of English words, so "Clear
# registered faces? OK Cancel", or any question on a camera not set to English, passed every Enter check (the guards
# inventory, step C1). The word list stays beside it, a second and stricter check that is never the only one.

# The screens on which Enter chooses an option, applies an editor's own setting or opens a row (camkit.screen's kinds):
# no question by their kind. A notice, a screen of no known kind, and a kind not listed here (one camkit.screen adds
# later among them) take no Enter but by one of the explicit ways past (enter_refused)
ENTER_KINDS = frozenset({"menu", "submenu", "tiles", "shooting", "list", "dialog", "sidelist", "checklist", "checkgrid",
                         "fields", "picker", "table", "keyset", "fnmenu", "look", "slider", "wbgrid", "guide", "helppop"})
# The keys that answer what a screen asks: the control wheel's centre and the multi-selector's, and the trash button,
# which confirms the Delete confirmation screen ("If the delete button is pressed in the delete confirmation screen,
# the target image is deleted", the a1 II's own help: _confirms). The trash button is C4 on the a1 II, and the SDK's
# Delete key
ENTER_KEYS = frozenset({"enter", "ms_enter"})
TRASH_KEYS = frozenset({"c4", "delete"})
# A question mark in any script the kit may meet: ASCII, full-width, inverted (Spanish), Arabic
QUESTION_MARKS = "?？¿؟"
# A line of a notice that is a button's word alone, its dot or bullet aside (lone_ok's words, a refusal only)
_BUTTON_LINE = re.compile(r"[\s•●.:]*(?:ok|enter|execute|yes|no|cancel|set|done|back|close|exit|apply|return|stop|"
                          r"start|resume|retry|later|abort|quit|not\s*now|agree|disagree|confirm|continue|proceed|"
                          r"skip|keep|discard|save|change)[\s•●.:]*")
# Solo button words (whole line only) such as Next that may appear at the end of wrapped English prose ("...in the next")
_BUTTON_LINE_SOLO = re.compile(r"[\s•●.:>›]*(?:next)[\s•●.:>›]*")
# Cancel as OCR may give it, in any reading, words run together included ("Cance1", "Canc el", "Cancelar"): a refusal
# only (button_line, lone_ok); prose that holds it ("you can celebrate") fails closed
CANCEL_SEEN = re.compile(r"cance[l1i|!]")
# how far above the lit button's top a line's middle may lie and still sit on its band (proving.screens.OK_BAND's)
LONE_BAND = 4


def button_line(t) -> bool:
    """Whether an OCR line reads as a button (lone_ok's word rule, a refusal only): in any reading the whole line is a
    button's word (_BUTTON_LINE), as read, folded, its slips undone or run together ("OK", "Retry", "Not now", "Can
    cel"); or so is its last word, or its last two, on their own (a button OCR merged onto the right end of a prose
    line: "... Yes", "... Execute No", "... Not now"); or any reading, words run together included, holds Cancel as OCR
    may give it (CANCEL_SEEN: "Back to the menu Cance1", "Use this setting now Can cel", "Cancelar y volver atras"). A
    sentence is no button by the other letters it holds: "In the next setting screen, you can check" ("...youcancheck")
    passes (the a1 II's Custom Key/Dial Set. first-time screen was refused on "canc", its only way past),
    and prose that holds a Cancel ("you can celebrate") fails closed."""
    words = str(t or "").split()
    if any(_BUTTON_LINE_SOLO.fullmatch(r) for r in readings(t)):
        return True
    for part in (t, " ".join(words[-1:]), " ".join(words[-2:])):
        if part and any(_BUTTON_LINE.fullmatch(r) for r in readings(part)):
            return True
    return any(CANCEL_SEEN.search(r) for r in readings(t))


# a "Don't show this again." box, as a first-time screen draws it above its OK
DONT_SHOW = re.compile(r"\bdon.?t\s+show\s+this\s+again\b", re.I)


def first_time_screen(kind, text) -> bool:
    """A screen the camera explains once before a row opens, read as no known kind (it draws no notice's frame lines)
    and holding a "Don't show this again." box (Custom Key/Dial Set.'s on the a1 II): judged as a notice is
    (enter_refused's notice rules, its OK only by a way past), never as a screen whose Enter is unknown and goes."""
    return kind == "unknown" and bool(DONT_SHOW.search(fold(text or "")))


def question_mark(text) -> bool:
    """Whether a question mark (QUESTION_MARKS) stands in the text, as read or folded. No word is read."""
    return any(m in t for t in (str(text or ""), fold(text)) for m in QUESTION_MARKS)


def lone_ok(lit, lines, box) -> str:
    """Why a notice's lit button is not plainly its only one, or "" when it is: the check that a notice that has just
    refused MENU, or one --info-ok names, must pass before Enter (enter_refused's `lone`). lines: the screen's OCR lines
    as (text, x, y, w, h); box: the lit button's (x0, y0, x1, y1) as camkit.live finds the orange cursor, or None.
    By layout first, no word read: a lit button found and its text read, and no other line whose middle lies on, beside
    or below the lit button's band (LONE_BAND: a second button stands beside the lit one or under it). Then by words, a
    refusal only: no other line that reads as a button (button_line: the whole line a button's word in any reading, or
    its last word or two, or a Cancel as OCR may give it anywhere in it), and no Cancel in the lines above the OK read
    joined (a button's word split across two OCR lines: "...Can" / "cel"); a sentence is never taken for one by its
    other letters. What neither catches: a second button drawn above the lit one whose word is none of those (a camera
    in another language): the layout rule is calibrated on the a1 II's notices, whose buttons sit at the bottom. And a
    notice whose OK is drawn only as the footer's key hint ("(dot) OK", the a1 II's "not available as follows"), no lit
    button at all, is never lone here: it stays refused, fail closed (decided on the camera's frame)."""
    if box is None:
        return "no lit button can be found on it"
    if not str(lit or "").strip():
        return "its lit button cannot be read"
    x0, y0, x1, y1 = box
    others = []
    for t, x, y, w, h in lines or ():
        mx, my = x + w / 2, y + h / 2
        if x0 <= mx <= x1 and y0 <= my <= y1:
            continue                    # the lit button's own text
        if my >= y0 - LONE_BAND:
            return f"a line ({str(t).strip()[:40]!r}) sits beside or below its lit button: a second button may"
        others.append(str(t))
    for t in others:
        if button_line(t):
            return f"another line reads as a button ({t.strip()[:40]!r})"
    if any(CANCEL_SEEN.search(r) for r in readings(" ".join(others))):
        return "the lines above its lit button read, joined, as a Cancel (a button's word split across two lines)"
    return ""


def enter_refused(kind, text, lit, body=None, passed: str = "", lone=None, key: str = "enter") -> str:
    """Why `key` (Enter or the multi-selector's centre, ENTER_KEYS; the trash button, TRASH_KEYS) may not go on a screen
    read as `kind`, whose whole text is `text` (None: its reading failed), its text above the footer `body` (the whole
    text when None) and its lit text `lit`, or "" when it may: by the screen's shape, never by what it is called.
    Refused, whatever the words say:
    - a screen of a kind not in ENTER_KINDS ("unknown" among them; a notice below): what Enter does there is not known;
    - a screen whose text cannot be read, or reads nothing (the shooting screen aside, where a key goes only as the run
      names it for that press: shooting_refused): whether it asks cannot be told;
    - a question mark in its text above the footer (question_mark; the footer is left out, where camkit.screen's help
      glyph draws one on every menu and option screen);
    - a notice, unless the caller names a way past (`passed`: the notice --info-ok names, judged by
      proving.screens.pass_named_notice; the notice that has just refused MENU, camkit.live.LiveCamera), its lit
      button is plainly its only one (`lone`, lone_ok's verdict, "" when it is; None, not judged, refuses) and that
      button reads OK (`lit`, plain: a lone "Recover" or "Ausführen" acts, and a camera whose OK reads otherwise stops
      there, fail closed);
    - a carousel (a dialog) that asks as asks() reads it: Cancel outside quoted option names, a pair of buttons, a lit
      text that is a button's word or cannot be read, a lit action's word on a screen that reads as a confirmation
      without it;
    and a notice passed whose text reads as a confirmation (confirmation_refused). Here the word list judges only a
    notice let through; on an option screen that passes the shape (a carousel titled "Delete confirm.") no word is
    judged. The trash button meets the first three alone: its own guard (c4_refused) keeps it to menu and option
    screens, and Focus Area's SET and a Creative Look panel's Reset draw buttons by design.
    How name-free each is: the kinds come from camkit.screen's pixel rules (calibrated on the a1 II); the question mark
    and an unreadable text read no word; lone_ok's layout reads none, its button words are a refusal only; asks()'s
    Cancel, button pair and button words, and a notice's OK, are English words. What lifts it is the caller's
    explicit way past (camkit.live.LiveCamera's confirm_once and permit, the owner route's; answer_once, which keeps
    the word list)."""
    trash = canonical_input(key) in TRASH_KEYS
    if kind not in ENTER_KINDS and kind != "notice":
        return f"the screen reads as {kind or 'no known kind'!r}, not one whose Enter chooses or opens: what it does is not known"
    if text is None:
        return f"the {kind} screen's text cannot be read, so whether it asks cannot be told"
    t = str(text)
    if not t.strip() and kind != "shooting":
        # the shooting screen's readouts may read nothing over HDMI: a key goes there only as the run names it for that
        # press (shooting_refused, decision 21), which judges it
        return f"nothing on the {kind} screen can be read, so whether it asks cannot be told"
    if question_mark(t if body is None or kind == "notice" else body):
        return f"the {kind} screen holds a question mark: it asks"
    if trash:
        return "" if kind != "notice" else "the screen is a notice"
    if kind == "notice":
        if not passed:
            return ("the screen is a notice, which may ask: Enter goes on one only where --info-ok names it, or where it "
                    "has just refused MENU and OK is its only button")
        if lone is None or lone:
            return f"the notice ({passed}) does not show its lit button as its only one ({lone or 'not judged'})"
        if _pkg().plain(lit) != "ok":
            # a lone lit button that is no OK ("Recover", "Execute", "Ausführen") acts: never pressed as a way out. On a
            # camera whose OK reads otherwise the kit stops on the notice (fail closed)
            return f"the notice's ({passed}) lit button reads {str(lit or '').strip()!r}, not OK"
        said = _pkg().confirmation_refused(t)
        return f"the notice ({passed}) reads as a confirmation ({said})" if said else ""
    if kind == "dialog":
        why = asks(t if body is None else body, lit)
        if why:
            return f"the dialog asks ({why})"
    return ""


