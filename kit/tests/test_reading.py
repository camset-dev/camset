"""camkit.reading, the one rule for when OCR alone is trusted and when the reader is asked (docs/decisions/0022): the
one cleaning (canonical) and, table by table, where it differs from each look-alike table the kit kept before; the
doubts and the agreement by kind; read() through the eyes fixture; kit/tools/reader_census.py; and the modules that
still read the screen by themselves, a list that only gets shorter.

Letters outside ASCII are written as escapes with their Unicode names beside them, so that no reader of this file
takes one for its Latin twin."""
import io
import itertools
import json
import re
import sys
import unicodedata
import urllib.error
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from camkit import ROOT, match, reading, safety, vlm  # noqa: E402
from camkit.reading import CAROUSEL, agree, canonical, code_same, doubts, number_key  # noqa: E402

CYR_ES_CAP = "\u0421"        # CYRILLIC CAPITAL LETTER ES
CYR_ER_CAP = "\u0420"        # CYRILLIC CAPITAL LETTER ER
CYR_ER = "\u0440"            # CYRILLIC SMALL LETTER ER
CYR_ZE_CAP = "\u0417"        # CYRILLIC CAPITAL LETTER ZE
CYR_ZE = "\u0437"            # CYRILLIC SMALL LETTER ZE
CYR_EM = "\u043C"            # CYRILLIC SMALL LETTER EM
CYR_O_CAP = "\u041E"         # CYRILLIC CAPITAL LETTER O
CYR_O = "\u043E"             # CYRILLIC SMALL LETTER O
CYR_KA_CAP = "\u041A"        # CYRILLIC CAPITAL LETTER KA
CYR_HA_CAP = "\u0425"        # CYRILLIC CAPITAL LETTER HA
CYR_U_CAP = "\u0423"         # CYRILLIC CAPITAL LETTER U
GREEK_IOTA_CAP = "\u0399"    # GREEK CAPITAL LETTER IOTA
I_CIRCUMFLEX = "\u00EE"      # LATIN SMALL LETTER I WITH CIRCUMFLEX
SHARP_S = "\u00DF"           # LATIN SMALL LETTER SHARP S
CJK = "\u4E2D"              # CJK UNIFIED IDEOGRAPH-4E2D
NB_HYPHEN = "\u2011"         # NON-BREAKING HYPHEN
EN_DASH = "\u2013"           # EN DASH
MINUS = "\u2212"             # MINUS SIGN
FULLWIDTH_HYPHEN = "\uFF0D"  # FULLWIDTH HYPHEN-MINUS
FULLWIDTH_FORMAT = "\uFF26\uFF2F\uFF32\uFF2D\uFF21\uFF34"   # FULLWIDTH LATIN CAPITAL LETTERS F O R M A T
FULLWIDTH_TWO = "\uFF12"     # FULLWIDTH DIGIT TWO
ZWSP = "\u200B"              # ZERO WIDTH SPACE
NBSP = chr(0xA0)        # NO-BREAK SPACE
DOUBLE_PRIME = "\u2033"      # DOUBLE PRIME
RDQUO = "\u201D"             # RIGHT DOUBLE QUOTATION MARK
RSQUO = "\u2019"             # RIGHT SINGLE QUOTATION MARK
RSAQUO = "\u203A"            # SINGLE RIGHT-POINTING ANGLE QUOTATION MARK
RARROW = "\u2192"            # RIGHTWARDS ARROW
PLUS_MINUS = "\u00B1"        # PLUS-MINUS SIGN
DOUBLE_DAGGER = "\u2021"     # DOUBLE DAGGER (OCR's plus-minus)
STAR = "\u2605"              # BLACK STAR
CIRCLED_ONE = "\u2460"       # CIRCLED DIGIT ONE
CIRCLED_M = chr(0x24C2)      # CIRCLED LATIN CAPITAL LETTER M
CYR_IE = chr(0x0435)         # CYRILLIC SMALL LETTER IE
NUMERO = chr(0x2116)         # NUMERO SIGN
COMBINING_TILDE = chr(0x0303)   # COMBINING TILDE
ACUTE = chr(0x00B4)          # ACUTE ACCENT (a spacing accent)
DIAERESIS = chr(0x00A8)      # DIAERESIS (a spacing accent)
LR_ARROW = chr(0x2194)       # LEFT RIGHT ARROW
UD_ARROW = chr(0x2195)       # UP DOWN ARROW


# ---------------------------------------------------------------------------------------------- the one cleaning

CLEANED = [
    (f"{CYR_ES_CAP}.Temp./Filter", "C.Temp./Filter"),
    (f"120{CYR_ER}", "120p"),
    (f"21{CYR_EM} M", "21m M"),
    (f"  Wi{NB_HYPHEN}Fi{NBSP} Direct ", "Wi-Fi Direct"),
    (FULLWIDTH_FORMAT, "FORMAT"),
    (f"For{ZWSP}mat", "Format"),
    (f"2{DOUBLE_PRIME}", '2"'), ("2''", '2"'), (f"2{RDQUO}", '2"'), ("It''s", "It''s"),   # '' after a number only
    (f"Don{ACUTE}t show", "Don't show"), (f"Don{DIAERESIS}t", "Dont"),          # a spacing accent: never a space
    (f"Shooting {RSAQUO} Menu", "Shooting > Menu"), (f"Don{RSQUO}t show", "Don't show"),
    (f"{I_CIRCUMFLEX} Fixed Speed STBY", "i Fixed Speed STBY"),
    (f"{MINUS}1", "-1"), (f"Pre{EN_DASH}AF", "Pre-AF"), (f"{FULLWIDTH_HYPHEN}3", "-3"),
    (f"{GREEK_IOTA_CAP}SO", "ISO"), (f"{CYR_U_CAP}es", "Yes"),
    (f"P{CYR_ER_CAP}{CYR_ZE_CAP}", f"PP{CYR_ZE_CAP}"),      # a ZE has no Latin twin: kept (a code reads it as a 3)
    (f"Custom{SHARP_S} 7", f"Custom{SHARP_S} 7"),
    ("Cont. Shooting: Hi+", "Cont. Shooting: Hi+"),
    (f"-{RARROW}0{RARROW}+", f"-{RARROW}0{RARROW}+"),       # the camera's own signs stay
    (f"Add Rating ({STAR}{STAR})", f"Add Rating ({STAR}{STAR})"),
    (f"{PLUS_MINUS}0", f"{PLUS_MINUS}0"),
    (None, ""), ("", ""), ("   ", ""),
]


def test_canonical_cleans_a_reading_one_way_and_keeps_its_case():
    for raw, want in CLEANED:
        assert canonical(raw) == want, raw


def old_tables() -> dict:
    """The look-alike tables the kit kept before camkit.reading, by where they live."""
    import boxes_run
    import pass2_report
    from proving import screens
    from writer import labels
    return {"camkit.match.CYRILLIC": match.CYRILLIC, "camkit.match.LOOKALIKES": match.LOOKALIKES,
            "camkit.safety (the guards)": safety._GUARD_LOOKALIKES, "writer.labels.LATIN": labels.LATIN,
            "pass2_report.LOOKALIKE": pass2_report.LOOKALIKE, "provers.boxes_run.LOOKALIKE": boxes_run.LOOKALIKE,
            "proving.screens.CELL_LOOKALIKES": screens.CELL_LOOKALIKES}


# Where canonical does not do what an old table does, table by table, and why; it does every other entry alike
DIFFERS = {
    "pass2_report.LOOKALIKE": {RARROW: "the camera's own arrow is a sign and stays (pass2_report.norm drops it after)"},
    "proving.screens.CELL_LOOKALIKES": {CYR_ZE_CAP: "a digit's look-alike: taken in a code (code_same), never by canonical",
                                        CYR_ZE: "a digit's look-alike: taken in a code (code_same), never by canonical",
                                        "(": "a sign read for a code's C: taken in a code (code_same)"},
}
CASELESS = {"proving.screens.CELL_LOOKALIKES"}      # it upper-cases after (screens.cell_text_code)


def samples() -> list:
    """Readings to try the tables on: every character of every old table, CLEANED's, and a few whole labels."""
    chars = {chr(k) for t in old_tables().values() for k in t}
    return sorted(chars) + [raw for raw, _ in CLEANED if raw] + [
        f"F{CYR_O}rmat", f"Wi{NB_HYPHEN}Fi Direct", "Lo (E-Shutter)", f"{CYR_O_CAP}{CYR_KA_CAP}"]


def test_canonical_folds_every_letter_each_old_table_folds_but_where_it_says():
    for name, table in old_tables().items():
        for k, v in table.items():
            c, want = chr(k), (v if isinstance(v, str) else chr(v))
            got = canonical(c)
            if c in DIFFERS.get(name, {}):
                assert got == c and got != want, (name, f"U+{k:04X}")
                if name == "proving.screens.CELL_LOOKALIKES":
                    assert code_same(c, want), (name, f"U+{k:04X}")      # a code takes it
                continue
            assert (got.upper() == want.upper() if name in CASELESS else got == want), (name, f"U+{k:04X}", got, want)


def test_after_canonical_no_old_table_finds_anything_left_to_fold():
    """canonical is a superset of each table: the table applied after it changes nothing (its DIFFERS apart)."""
    for name, table in old_tables().items():
        rest = {k: v for k, v in table.items() if chr(k) not in DIFFERS.get(name, {})}
        for t in samples():
            c = canonical(t).lower() if name == "camkit.match.CYRILLIC" else canonical(t)    # match.key lowers first
            assert c.translate(rest) == c, (name, t)


def test_canonical_does_all_the_guards_fold_does_and_is_done_once():
    for t in samples():
        assert safety.fold(canonical(t)) == canonical(t), t
        assert canonical(canonical(t)) == canonical(t), t
    for k in safety._GUARD_LOOKALIKES:
        assert canonical(chr(k)) == safety.fold(chr(k)), f"U+{k:04X}"


def test_where_canonical_goes_further_than_the_guards_fold():
    """Accents, the letters marked "added" in camkit.reading, the quotation marks and primes, and the ends' spacing:
    each folds by canonical and not by safety.fold. A guard that takes canonical as one more reading gains these."""
    for raw in (I_CIRCUMFLEX, CYR_U_CAP, f"{RSQUO}", f"2{DOUBLE_PRIME}", RSAQUO, " Format ", f"Don{ACUTE}t"):
        assert canonical(raw) != safety.fold(raw), raw


def test_a_guard_takes_canonical_beside_the_reading_never_instead():
    """As safety.fold, canonical can hide a slip: a circled one before "De1ete" becomes a digit glued to the D,
    so a guard judges canonical beside the raw reading (it can only add a refusal), never in its place; and every
    never-open label that is refused as read is refused cleaned too, the slip apart. "1lnitialize" is refused in both
    forms now that initialize is matched in any word position."""
    init_raw = f"{CIRCLED_ONE}lnitialize"
    assert safety.never_open(init_raw) and canonical(init_raw) == "1lnitialize" and safety.never_open("1lnitialize")
    raw = f"{CIRCLED_ONE}De1ete"
    assert safety.never_open(raw) and canonical(raw) == "1De1ete" and not safety.never_open(canonical(raw))
    for t in (f"F{CYR_O}rmat", FULLWIDTH_FORMAT, f"Wi{NB_HYPHEN}Fi Direct Info.", f"For{ZWSP}mat",
              f"{GREEK_IOTA_CAP}nitialize", "Forrnat", "Delete AII", "Format.", f"Anti{EN_DASH}dust Function"):
        assert safety.never_open(t) and safety.never_open(canonical(t)), t


def test_what_match_key_will_change_once_it_takes_canonical():
    """camkit.match.key (option labels, find_row, enter_pp) folds a few look-alikes itself. Repointed at canonical
    (the next step, after the census), these readings key as their Latin spelling, where today they do not; the
    first list keys alike already."""
    for t in (f"{CYR_ES_CAP}.Temp./Filter", f"120{CYR_ER}", f"{CYR_U_CAP}es", f"2{DOUBLE_PRIME}", "2''", f"2{RDQUO}",
              "Lo (E-Shutter)"):
        assert match.key(canonical(t)) == match.key(t), t
    changes = {f"{GREEK_IOTA_CAP}SO": "ISO", f"{I_CIRCUMFLEX}Auto": "iAuto", f"Pre{EN_DASH}AF": "Pre-AF",
               FULLWIDTH_FORMAT: "FORMAT", f"A {RSAQUO} B": "A > B", f"Don{RSQUO}t": "Don't"}
    for t, latin in changes.items():
        assert match.key(t) != match.key(latin) and match.key(canonical(t)) == match.key(latin), t


def test_what_page_model_key_text_will_change_once_it_takes_canonical():
    """page_model.key_text (at_label, closest_row, the page model's vote, pass-1 agreement) folds no look-alike letter
    at all; it mends the angle quote and the apostrophe. Repointed at canonical, a Cyrillic or Greek letter keys as
    its Latin twin."""
    import page_model
    # every dash is a hyphen to key_text since 2026-11-18 (a minus read as a dash keeps its sign: review, finding 13)
    for t in (f"Shooting {RSAQUO} Menu", f"Don{RSQUO}t show", "SAF Frame Move Amt", f"Pre{EN_DASH}AF"):
        assert page_model.key_text(canonical(t)) == page_model.key_text(t), t
    changes = {f"{CYR_ES_CAP}.Temp./Filter": "C.Temp./Filter", f"F{CYR_O}cus Area": "Focus Area",
               f"{GREEK_IOTA_CAP}SO AUTO": "ISO AUTO", FULLWIDTH_FORMAT: "FORMAT"}
    for t, latin in changes.items():
        assert page_model.key_text(t) != page_model.key_text(latin), t
        assert page_model.key_text(canonical(t)) == page_model.key_text(latin), t


def test_every_look_alike_is_one_canonical_sees():
    """A table entry that NFKC changes would never be met (canonical takes NFKC first): none is."""
    for c, latin in reading._LETTERS.items():
        assert not c.isascii() and unicodedata.normalize("NFKC", c) == c, f"U+{ord(c):04X}"
        assert len(latin) == 1 and latin.isascii() and latin.isalpha() and canonical(c) == latin, f"U+{ord(c):04X}"


def test_the_rule_and_its_census_hold_no_character_a_reader_could_take_for_another():
    for p in ("kit/camkit/reading.py", "kit/tools/reader_census.py", "kit/tests/test_reading.py"):
        assert (ROOT / p).read_text(encoding="utf-8").isascii(), p


# ---------------------------------------------------------------------------------------------- doubts and agreement

DOUBTS = [
    ("Golden Ratio Grid", "label", ["Off", "Golden Ratio Grid"], []),
    ("XAVC S 4K", "label", ["XAVC S 4K", "XAVC HS 4K"], []),
    ("1/250", "number", ["1/250", "1/4000"], []),
    (f"{CYR_ES_CAP}.Temp./Filter", "label", ["Auto", "C.Temp./Filter"], ["lookalike: CYRILLIC CAPITAL LETTER ES"]),
    (f"P{CYR_ER_CAP}{CYR_ZE_CAP}", "code", ["PP1", "PP2", "PP3"],
     ["lookalike: CYRILLIC CAPITAL LETTER ER", "foreign: CYRILLIC CAPITAL LETTER ZE", "short: 3"]),
    (f"Custom{SHARP_S} 7", "label", [], ["foreign: LATIN SMALL LETTER SHARP S"]),
    (f"{CJK} Auto", "label", [], ["foreign: CJK UNIFIED IDEOGRAPH-4E2D"]),
    (f"{I_CIRCUMFLEX} Fixed Speed STBY", "label", [], ["lookalike: LATIN SMALL LETTER I WITH CIRCUMFLEX"]),
    ("8", "number", ["7", "8", "9"], ["short: 1"]),
    ('10"', "number", [], ["short: 3"]),
    ("Off", "label", ["Off", "On"], ["short word: 3"]),
    ("Minimum", "number", [], ["no number"]),
    ("PP1O", "code", ["PP1", "PP10"], ["letter by digit: 1O"]),
    ("F2.o", "label", ["F2.8", "F4.0"], ["letter by digit: 2.o", "no option"]),
    ("Fixed Speed SBY", "label", ["Fixed Speed STBY", "Fixed Speed REC"], ["no option"]),
    ("Contimuous Shooting", "label", ["Continuous Shooting", "Single Shooting"], ["loose"]),
    ("Standard", "label", ["Standard", "Standard"], ["several options: 2"]),
    ("You can perform detailed settings", "text", [], []),
    ("OK", "text", [], []),
    # a character the cleaning changes is a doubt even where it makes no letter Latin: a symbol spelled out in letters,
    # a combining mark on its own, an invisible character; dashes, quotation marks and spacing are not
    (f"{CIRCLED_M}ode Dial", "label", [], ["cleaned: CIRCLED LATIN CAPITAL LETTER M"]),
    (f"{NUMERO} Setting", "label", [], ["cleaned: NUMERO SIGN"]),
    (f"For{ZWSP}mat", "label", [], ["cleaned: ZERO WIDTH SPACE"]),
    (f"{COMBINING_TILDE}Square Grid", "label", [], ["cleaned: COMBINING TILDE"]),
    (f"{FULLWIDTH_FORMAT[0]}ormat", "label", [], ["lookalike: FULLWIDTH LATIN CAPITAL LETTER F"]),
    (f"Wi{NB_HYPHEN}Fi{NBSP}Direct", "label", [], []),
    (f"Don{RSQUO}t show this again", "text", [], []),
    (f"Add Rating ({STAR}{STAR})", "label", [], []),
    (f"{MINUS}{PLUS_MINUS}0 EV", "number", [], []),
]


def test_doubts_name_why_ocr_alone_is_not_enough():
    for text, expect, choices, want in DOUBTS:
        assert doubts(text, expect, choices=choices, lit=True) == want, text


def test_an_empty_reading_is_a_doubt_only_where_something_is_lit():
    assert doubts("", "label", lit=True) == ["empty"] and doubts("  ", "number") == []
    with pytest.raises(ValueError):
        doubts("Auto", "word")


def test_low_confidence_counts_only_once_its_floor_is_set(monkeypatch):
    from camkit.ocr import Line
    lines = [Line("Golden Ratio Grid", 0.3, 0, 0, 10, 10)]
    assert doubts("Golden Ratio Grid", "label", lines=lines) == []
    monkeypatch.setattr(reading, "CONF_FLOOR", 0.5)
    assert doubts("Golden Ratio Grid", "label", lines=lines) == ["low confidence: 0.30"]


AGREE = [
    (f"{CYR_ES_CAP}.Temp./Filter", "C.Temp./Filter", "label", [], True),
    ("Cont. Shooting: Hi+", "Cont. Shooting: Lo", "label", [], False),
    ("Lo", "10", "label", [], False),
    ("Spot Large", "Spot: Large", "label", ["Spot: Large", "Spot: Small"], True),
    ("Spot Small", "Spot: Large", "label", ["Spot: Large", "Spot: Small"], False),
    ("", "Auto", "label", [], False),
    (f"Add Rating ({STAR}{STAR})", "Add Rating (**)", "label", [], False),
    (f"Add Rating ({STAR}{STAR})", f"Add Rating ( {STAR}{STAR} )", "label", [], True),
    (f"Add Rating ({STAR}{STAR})", f"Add Rating ({STAR})", "label", [], False),
    ("1/4000", "1/400", "number", [], False),
    (f"{MINUS}1", "-1", "number", [], True),
    (f"{PLUS_MINUS}0", "0", "number", [], True),
    (f"{DOUBLE_DAGGER}0", "+0", "number", [], True),
    ("+2", "2", "number", [], True),
    ("80%", "80", "number", [], True),
    ("8", "8", "number", ["7", "8", "9"], True),
    (f"P{CYR_ER_CAP}{CYR_ZE_CAP}", "PP3", "code", [], True),
    ("PP1O", "PP10", "code", [], False),          # an O after a digit is a ring (PP1) or a 0: no options, neither
    ("PP1O", "PP10", "code", ["PP10", "PP11"], True),
    ("PP1O", "PP10", "code", ["PP1", "PP10"], False),
    ("PP1O", "PP1", "code", [], False),
    ("(1", "C1", "code", [], True),
    ("XL.", "XL", "code", [], True),
    ("XS", "XL", "code", [], False),
    ("0K", "OK", "button", [], True),
    (f"{CYR_O_CAP}{CYR_KA_CAP}", "OK", "button", [], True),
    ("Cancel", "OK", "button", [], False),
    ("Movie Settings", "movie  settings", "text", [], True),
    # without options, a label agrees by its key, never by match.same's likeness alone
    ("Spot Large", "Spot: Large", "label", [], False),
    ("Not registered", "Registered", "label", [], False),
    ("Compressed", "Uncompressed", "label", [], False),
    ("Display Main Menu", "Display My Menu", "label", [], False),
    ("Av (Av in M mode)", "Tv (Tv in M mode)", "label", [], False),
    (f"{CYR_ES_CAP}.Temp./Filter", "c.temp/filter", "label", [], True),
    # a point between digits is part of a code: F1.1 is never F11
    ("F1.1", "F11", "code", [], False),
    ('1.3"', '13"', "code", [], False),
    ("F1.4", "F14", "label", [], False),
    # a sign or a star more or less is another button or text, and options count for them too
    ("Hi+", "Hi", "button", [], False),
    ("Hi+", "Hi", "text", [], False),
    ("+0.3EV", "-0.3EV", "text", [], False),
    (f"Rating ({STAR}{STAR})", f"Rating ({STAR})", "text", [], False),
    ("OK.", "OK", "button", [], True),
    ("Cancel", "OK", "button", ["OK", "Cancel"], False),
    ("movie settings", "Movie Settings", "text", ["Movie Settings", "Still Settings"], True),
    (f"Move AF Frame {LR_ARROW}: L", f"Move AF Frame {UD_ARROW}: L", "number", [], False),
    # a point between a digit and a letter read for a digit stays: OCR's l, I or S after the point is no way to F11
    ("F1.l", "F11", "label", [], False),
    ("F1.I", "F11", "label", [], False),
    ("F2.S", "F25", "label", [], False),
    ("F1.l", "F11", "code", [], False),
    ("F2.S", "F25", "code", [], False),
    ("Cont.Shooting: Hi", "Cont. Shooting: Hi", "label", [], True),     # a point between words is no decimal point
    ("4:3", "43", "number", [], False),
    ("4:2:2", "422", "number", [], False),
]


def test_agree_by_the_kind_of_thing_read():
    for a, b, expect, choices, want in AGREE:
        assert agree(a, b, expect, choices) is want, (a, b, expect)
        assert agree(b, a, expect, choices) is want, (b, a, expect)


def test_no_two_options_of_one_setting_ever_agree():
    """Every pair of distinct options of one setting in the a1 II's definition (each setting's list of labels, the
    lists two settings share read once) is two things to agree(), by every kind of thing read, with the setting's
    options and without any: a reading that agreed with both could stand for the wrong one."""
    doc = json.loads((ROOT / "editor" / "definitions" / "ILCE-1M2_fw4.00.json").read_text(encoding="utf-8"))
    lists = {tuple(dict.fromkeys(str(lab) for _, lab in s.get("values") or [] if lab is not None))
             for s in doc["settings"]}
    pairs = 0
    for opts in lists:
        for i, a in enumerate(opts):
            for b in opts[i + 1:]:
                pairs += 1
                for kind in reading.EXPECTS:
                    assert not agree(a, b, kind), (a, b, kind, "without options")
                    assert not agree(a, b, kind, opts), (a, b, kind, "with the setting's options")
    assert pairs > 100000


def look_alike_misreads(option: str) -> set:
    """An option with each of its digits read as each character OCR takes for that digit (camkit.reading's _DIGITS,
    every entry), one digit at a time, and its first two digits at once in every pairing."""
    looks = {}
    for c, d in reading._DIGITS.items():
        looks.setdefault(d, []).append(c)
    at = [i for i, c in enumerate(option) if c in looks]
    out = {option[:i] + c + option[i + 1:] for i in at for c in looks[option[i]]}
    if len(at) >= 2:
        i, j = at[:2]
        out |= {option[:i] + a + option[i + 1:j] + b + option[j + 1:] for a in looks[option[i]] for b in looks[option[j]]}
    out.discard(option)
    return out


def test_a_digit_read_as_a_look_alike_never_names_another_option():
    """Every option of the a1 II's definition with its digits read as look-alikes (look_alike_misreads: the thin
    strokes and the letters, Latin, Cyrillic and Greek, one digit and two at once) never names another option of its
    setting, and never agrees with one, as a label, a number or a code. It may name its own option, or none (a doubt the
    reader settles). "1/|25" is 1/125, never 1/25; "F|4" F14, never F4; "I5 Sec" 15 Sec, never 5 Sec. A point lost
    whole is not tried here: "F11" read for F1.1 is the other option's own text, which no rule on the text can tell."""
    doc = json.loads((ROOT / "editor" / "definitions" / "ILCE-1M2_fw4.00.json").read_text(encoding="utf-8"))
    lists = {tuple(dict.fromkeys(str(lab) for _, lab in s.get("values") or [] if lab is not None))
             for s in doc["settings"]}
    tried = 0
    for opts in lists:
        for k, o in enumerate(opts):
            for m in look_alike_misreads(o):
                tried += 1
                for kind in ("label", "number", "code"):
                    assert reading.choice_of(m, kind, opts) in (None, k), (m, o, kind)
                    assert not any(agree(m, q, kind) for q in opts if q != o), (m, o, kind)
    assert tried > 1000


# Cyrillic letters the readers write for Latin ones, by the Latin letter (each named by its code point)
CYRILLIC_FOR = {lat: chr(cp) for lat, cp in (
    ("a", 0x430), ("e", 0x435), ("o", 0x43E), ("p", 0x440), ("c", 0x441), ("x", 0x445), ("y", 0x443), ("A", 0x410),
    ("B", 0x412), ("C", 0x421), ("E", 0x415), ("H", 0x41D), ("K", 0x41A), ("M", 0x41C), ("O", 0x41E), ("P", 0x420),
    ("T", 0x422), ("X", 0x425), ("i", 0x456), ("I", 0x406), ("S", 0x405))}


def renderings(o: str) -> dict:
    """An option as a reader or OCR really writes it: Cyrillic look-alikes (all, and one), a stop after it, doubled
    spaces, a space dropped, lower and upper case, spaces round it, the plus-minus zero's other forms, a radio ring read
    as "0 " or "o " or a bullet before it, the seconds mark as two apostrophes, a double prime or a quotation mark, an
    en dash for a hyphen, a curly apostrophe, a space between a letter and a digit."""
    out = {}
    if any(c in CYRILLIC_FOR for c in o):
        out["cyrillic all"] = "".join(CYRILLIC_FOR.get(c, c) for c in o)
        i = next(i for i, c in enumerate(o) if c in CYRILLIC_FOR)
        out["cyrillic one"] = o[:i] + CYRILLIC_FOR[o[i]] + o[i + 1:]
    if not o.endswith("."):
        out["trailing dot"] = o + "."
    if " " in o:
        out["doubled spaces"] = o.replace(" ", "  ")
        out["space dropped"] = o.replace(" ", "", 1)
    out["lower"], out["upper"], out["padded"] = o.lower(), o.upper(), f"  {o} "
    if re.fullmatch(PLUS_MINUS + r"0(\.0+)?( ?\w+)?", o):
        for how, sign in (("I for the sign", "I"), ("double dagger", DOUBLE_DAGGER), ("plus", "+"), ("minus", "-"),
                          ("plus and minus", "+-")):
            out[how] = sign + o[1:]
    out["zero ring before"], out["o ring before"], out["bullet before"] = "0 " + o, "o " + o, chr(0x2022) + " " + o
    if o.endswith('"'):
        out["seconds as two apostrophes"] = o[:-1] + "''"
        out["seconds as a double prime"] = o[:-1] + DOUBLE_PRIME
        out["seconds as a quotation mark"] = o[:-1] + RDQUO
    if "-" in o:
        out["en dash"] = o.replace("-", EN_DASH)
    if "'" in o:
        out["curly apostrophe"] = o.replace("'", RSQUO)
    if re.search(r"[A-Za-z]\d|\d[A-Za-z]", o):
        out["space between letter and digit"] = re.sub(r"(?<=[A-Za-z])(?=\d)|(?<=\d)(?=[A-Za-z])", " ", o, count=1)
    return out


def why_unnamed(how: str, rendering: str, option: str, opts: tuple, with_options: bool) -> str | None:
    """Why a rendering may fail to name its own option: only where it is also a reading of another option, so that
    false agreement must lose (a refusal the reader settles). None for any other failure."""
    if how == "zero ring before" and option[:1].isdigit():
        if not with_options:
            return "a zero and a space before a digit is a ring, or a point read as a space: with no options, neither"
        if f"0.{option}" in opts:
            return f"it is also 0.{option} with its point read as a space, an option of the same setting"
    if how == "I for the sign" and re.match(r"I0(?![\d.])", rendering):
        if not with_options:
            return "an I before a bare zero is a 1 (10) or the plus-minus sign: with no options, neither"
        if "1" + rendering[1:] in opts:
            return f"it is also 1{rendering[1:]}, an option of the same setting"
    return None


# every rendering that names no option of its setting although that setting has options to name: each a reading of
# another option too (why_unnamed), so refused
CONFLICTS_WITH_OPTIONS = {
    ('0 4"', '4"'), ('0 5"', '5"'), ('0 6"', '6"'), ('0 8"', '8"'),
}


def test_every_option_names_itself_as_readers_and_ocr_write_it():
    """True agreements, the other side of the rules: every option of the a1 II's definition, written as a reader or OCR
    really writes it (renderings), names itself among its setting's options and agrees with itself without options,
    as a label and as the kind kit/tools/reader_census.py takes it for. Where a rendering is also a reading of another
    option, false agreement loses: why_unnamed says why, and the ones with options are all in CONFLICTS_WITH_OPTIONS."""
    import reader_census
    doc = json.loads((ROOT / "editor" / "definitions" / "ILCE-1M2_fw4.00.json").read_text(encoding="utf-8"))
    lists = {tuple(dict.fromkeys(str(lab) for _, lab in s.get("values") or [] if lab is not None))
             for s in doc["settings"]}
    tried, conflicts = 0, set()
    for opts in lists:
        for k, o in enumerate(opts):
            kinds = {"label", reader_census.expect_of({"label": o})}
            for kind in kinds:
                assert reading.choice_of(o, kind, opts) == k, (o, kind)
            for how, r in renderings(o).items():
                for kind in kinds:
                    tried += 1
                    if reading.choice_of(r, kind, opts) != k:
                        assert why_unnamed(how, r, o, opts, True), (how, r, o, kind, "with options")
                        conflicts.add((r, o))
                    if not agree(r, o, kind):
                        assert why_unnamed(how, r, o, opts, False), (how, r, o, kind, "without options")
    assert conflicts == CONFLICTS_WITH_OPTIONS and tried > 35000


def option_lists(menu_groups: bool = False) -> list:
    """Each setting's list of option labels in the a1 II's definition, each list once, in a fixed order; with
    menu_groups, also each menu page group's row labels (the options a row search is given)."""
    doc = json.loads((ROOT / "editor" / "definitions" / "ILCE-1M2_fw4.00.json").read_text(encoding="utf-8"))
    lists = {tuple(dict.fromkeys(str(lab) for _, lab in s.get("values") or [] if lab is not None))
             for s in doc["settings"]}
    if menu_groups:
        groups = {}
        for row in doc.get("menu") or []:
            groups.setdefault((row["tab"], row["group"]), []).append(row["label"])
        lists |= {tuple(dict.fromkeys(v)) for v in groups.values()}
    return sorted(lists)


def decorations(o: str) -> dict:
    """What the screen draws round an option and OCR reads as text, and the readings a text allows two ways: rings,
    bullets and zeros before it, stops, rings and zeros after it, a glued o or O, the plus-minus zero's forms, a 1
    read as I or a thin stroke, a leading 0 read as O."""
    out = {f"prefix {p!r}": p + o for p in (chr(0x2022) + " ", chr(0xB7) + " ", chr(0x25E6) + " ", chr(0x25CF) + " ",
                                            chr(0x25CB) + " ", "o ", "O ", "0 ", "o", "O", "0", "00 ", "0  ")}
    out |= {f"suffix {s!r}": o + s for s in (".", ":", "..", " .", " o", " O", " 0", "0", "o", ". o", ":.")}
    if re.match(r"\d", o):
        out["ring 0 and a space before a digit"], out["ring O glued before a digit"] = "0 " + o, "O" + o
    if re.match(r"0\.", o):
        out["point read as a space"], out["point dropped"] = "0 " + o[2:], "0" + o[2:]
    if re.match(r"1\d", o):
        out["1 read as I"], out["1 read as a thin stroke"] = "I" + o[1:], "|" + o[1:]
    if o.startswith(PLUS_MINUS):
        for how, sign in (("I", "I"), ("thin stroke", "|"), ("plus", "+"), ("dropped", ""), ("dagger", DOUBLE_DAGGER)):
            out[f"plus-minus as {how}"] = sign + o[1:]
    if o.startswith("0"):
        out["leading 0 read as O"], out["leading 0 read as o"] = "O" + o[1:], "o" + o[1:]
    return out


def test_a_decorated_option_names_only_itself_or_nothing():
    """Every option list of the a1 II's definition and every menu page group, a fixed sample of each list's options
    (at most six, spread over the list), each decorated as OCR reads what the screen draws round it (decorations):
    never names another option of its list, and never agrees with one without options, as a label, a number or a code.
    The one thing allowed is a decorated text that is another option's own text: "1/25" with a 0 glued after it is
    1/250, which no rule on the text can tell from 1/250 (decision 22, what the rule cannot catch)."""
    tried = 0
    for opts in option_lists(menu_groups=True):
        step = max(1, len(opts) // 6)
        for k in range(0, len(opts), step):
            o = opts[k]
            for how, m in decorations(o).items():
                if m in opts and m != o:
                    continue                                # another option's own text
                for kind in ("label", "number", "code"):
                    tried += 1
                    assert reading.choice_of(m, kind, opts) in (None, k), (how, m, o, kind)
                    assert not any(agree(m, q, kind) for q in opts if q != o), (how, m, o, kind)
    assert tried > 50000


def test_two_readings_of_one_text_agree_with_nothing_without_options():
    """A text the readers allow two ways (camkit.reading._variants) names an option only where the options hold one of
    them, and without options agrees with nothing: "I0" is 10 or the plus-minus zero, "1/25o" 1/25 or 1/250, "OS&Q
    Record Setting" S&Q Record Setting with a ring glued before it."""
    for a, b in (("I0", "10"), ("I0 EV", "10 EV"), (f"{PLUS_MINUS}0", "I0"), ("1/25o", "1/250"), ("1/25o", "1/25"),
                 ("OS&Q Record Setting", "S&Q Record Setting"), ("0 4\"", "4\"")):
        for kind in ("label", "number", "code"):
            assert not agree(a, b, kind) and not agree(b, a, kind), (a, b, kind)
    assert reading.choice_of("1/25o", "number", ["1/25", "1/250"]) is None
    assert reading.choice_of("1/25o", "code", ["1/25", "1/250"]) is None
    assert reading.choice_of("1/25o", "label", ["1/250", "1/500"]) == 0
    assert reading.choice_of("ISO 100o", "label", ["ISO 100", "ISO 1000"]) is None
    assert reading.choice_of("OS&Q Record Setting", "label", ["Record Setting", "S&Q Record Setting"]) == 1
    assert reading.choice_of("I0", "label", ["10", f"{PLUS_MINUS}0"]) is None
    assert reading.choice_of("I0", "label", [f"{PLUS_MINUS}0", "+1"]) == 0


def test_a_rating_names_an_option_only_with_the_same_stars():
    """agree's star rule holds for naming too: a reading with stars names a star option only when it reads alike but
    for spacing, case and the ring; never by likeness. "Rating (2 stars)o" named "Rating (3 stars)" loosely, and with
    the reader saying 3 stars the vote stood on one eye (fifth review, 2026-11-13)."""
    ratings = [f"Rating ({STAR * n})" for n in range(1, 6)]
    for said in (f"Rating ({STAR}{STAR})o", f"Rating ({STAR}{STAR}))", f"Rating ({STAR}{STAR} {STAR})x"):
        assert reading.choice_of(said, "label", ratings) is None, said
    assert reading.choice_of(f"o Rating ( {STAR}{STAR} ).", "label", ratings) == 1
    assert reading.choice_of("Rating (**)", "label", ratings) is None


def test_a_rating_read_apart_never_stands_on_one_eye(eyes):
    """The fifth review's case through read(): OCR "Rating (2 stars)o", the reader "Rating (3 stars)". OCR's reading
    names no option (stars name one only alike), so the two are apart, and with no third vote the row stops."""
    ratings = [f"Rating ({STAR * n})" for n in range(1, 6)]
    f = eyes.frame("00090_down.png")
    eyes.see(f, f"Rating ({STAR}{STAR})o", box=CAROUSEL.box)
    eyes.answer("option", {"selected": f"Rating ({STAR * 3})"})
    r = reading.read(f, CAROUSEL, "label", "proof", choices=ratings)
    assert r.refused.startswith(reading.DISAGREE) and (r.by, r.choice, r.agreed) == ("none", None, [])


def test_votes_and_agree_never_part(eyes):
    """INVARIANT over many generated readings, for every kind: whenever read() lets a reading stand on votes, two or
    more independent sources stand behind it, and every vote it counts as agreeing agrees (agree) with what stood and
    with every other such vote. tally and agree are one predicate, so they cannot part again. Votes are OCR, the
    reader, the second OCR engine and a third reader of another model, drawn from each list's options, their
    decorations, look-alike misreads and other options; the star demonstration among them."""
    eyes.second = "rapidocr"
    eyes.models["third"] = "other-model"
    said_by = {}

    def answer(role):
        return lambda image: {"selected": said_by.get((role, image))}
    eyes.answer("option", answer("second"))
    eyes.answer("option", answer("third"), role="third")
    ratings = tuple(f"Rating ({STAR * n})" for n in range(1, 6))
    cases = [(ratings, "label", f"Rating ({STAR}{STAR})o", f"Rating ({STAR * 3})", "", "")]
    for opts in option_lists()[::3]:
        if len(opts) < 2:
            continue
        o, q = opts[0], opts[len(opts) // 2]
        pool = [o, q, *sorted(decorations(o).values())[:3], *sorted(look_alike_misreads(o))[:2], ""]
        for kind in ("label", "number", "code"):
            for i, ocr_text in enumerate(pool):
                cases.append((opts, kind, ocr_text, pool[(i + 1) % len(pool)], pool[(i + 2) % len(pool)],
                              pool[(i + 3) % len(pool)]))
    stood = 0
    for n, (opts, kind, ocr_text, reader_text, ocr2_text, third_text) in enumerate(cases):
        f = eyes.frame(f"inv{n:05d}.png")
        if ocr_text:
            eyes.see(f, ocr_text, box=CAROUSEL.box)
        if ocr2_text:
            eyes.see(f, ocr2_text, box=CAROUSEL.box, eng="rapidocr")
        image = f.path.read_bytes()
        said_by[("second", image)], said_by[("third", image)] = reader_text, third_text
        r = reading.read(f, CAROUSEL, kind, "proof", choices=opts)
        if r.refused or r.by != "votes":
            continue
        stood += 1
        counted = [v for v in r.votes if v.frame == r.frame and v.eye in r.agreed]
        assert r.independent() >= 2, (kind, ocr_text, reader_text, ocr2_text, third_text, r.agreed)
        assert all(agree(v.text, r.text, kind, opts) for v in counted), (kind, ocr_text, reader_text, r.text)
        assert all(agree(a.text, b.text, kind, opts) for a, b in itertools.combinations(counted, 2))
    assert len(cases) > 1000 and stood > 50, (len(cases), stood)


def test_number_key_is_the_scale_rule_and_keeps_a_fraction():
    """number_key is what pass2_report.scale_key(scale_clean()) makes of a scale's number (the next step moves that
    rule here), but keeps "/" and the seconds mark, and reads full-width digits through NFKC."""
    import pass2_report as R
    for t in ("+2", "2", "-1", f"{MINUS}1", f"{EN_DASH}1", f"{FULLWIDTH_HYPHEN}3", f"{PLUS_MINUS}0", f"{DOUBLE_DAGGER}0",
              "+-0", "+0", "-0", "0", "80%", "80", "-15", "+15", "1.5", "Fast", ""):
        assert number_key(t) == R.scale_key(R.scale_clean(t)), t
    assert number_key("1/250") == "1/250" != R.scale_key(R.scale_clean("1/250"))
    assert number_key('2"') == '2"' and number_key("4:3") == "4:3" and number_key("4 :") == "4"
    assert number_key("-0.0") == number_key("+0.00") == "0" != R.scale_key(R.scale_clean("-0.0"))
    assert number_key(FULLWIDTH_TWO) == "2" != R.scale_key(R.scale_clean(FULLWIDTH_TWO))


def test_codes_take_every_digit_look_alike_the_picture_profile_rule_takes():
    for k, d in safety.PROFILE_DIGIT_LOOKALIKES.items():
        c = chr(k)
        assert code_same(f"PP{c}", f"PP{d}") and canonical(c) != d, f"U+{k:04X}"
    assert safety.profile_label_kind(f"P{CYR_ER_CAP}{CYR_ZE_CAP}") == ("profile", "PP3")


def test_codes_agree_where_the_axis_cells_read_alike():
    from proving import screens
    for raw, code in ((f"{CYR_ES_CAP}{CYR_ZE_CAP}", "C3"), ("(1", "C1"), (f"{CYR_HA_CAP}S", "XS"), (CYR_EM, "M")):
        assert screens.cell_text_code(raw) == code and code_same(raw, code), raw


def test_what_the_rule_makes_of_two_readings():
    labels = ["Lo", "Mid", "Hi"]
    assert reading.outcome("Middle Speed", None, "label") == "plain"
    assert reading.outcome("Lo", "Lo", "label", labels) == "stands on both"
    assert reading.outcome("", "Hi", "label", labels) == "stands on one reader"
    assert reading.outcome("", "8", "number") == "one reader, no options"                # nothing to name
    assert reading.outcome("Xq", "Hi", "label", labels) == "ocr names no option"         # refused as apart
    assert reading.outcome("Lo", "Hi", "label", labels) == "readers apart"
    assert reading.outcome("Lo", None, "label", labels) == "reader needed"
    assert reading.outcome("", "Max", "label", labels) == "readers apart"                # the reader names none
    assert set(reading.APART) <= set(reading.OUTCOMES)


# ---------------------------------------------------------------------------------------------- votes

def test_a_reading_stands_on_two_independent_votes_and_one_source_votes_once():
    V = reading.Vote
    labels = ["Lo", "Mid", "Hi"]
    win, eyes_ = reading.tally([V("ocr", "ocr:apple", "Lo"), V("reader", "reader:m1", "Hi"),
                                V("ocr2", "ocr:rapidocr", "Hi")], "label", labels)
    assert (win.text, eyes_) == ("Hi", ("reader", "ocr2"))
    same_model = [V("ocr", "ocr:apple", "Lo"), V("reader", "reader:m1", "Hi"), V("third", "reader:m1", "Hi")]
    assert reading.tally(same_model, "label", labels) == (None, ())          # two readers of one model: one vote
    tie = [V("ocr", "ocr:apple", "Lo"), V("ocr2", "ocr:rapidocr", "Lo"), V("reader", "reader:m1", "Hi"),
           V("third", "reader:m2", "Hi")]
    assert reading.tally(tie, "label", labels) == (None, ())
    unnamed = [V("ocr", "ocr:apple", "Max"), V("ocr2", "ocr:rapidocr", "Max"), V("reader", "reader:m1", "Hi")]
    assert reading.tally(unnamed, "label", labels) == (None, ())               # what names no option backs nothing
    assert reading.tally([V("ocr", "ocr:apple", "8"), V("check", "check:site", "8")], "number")[0].text == "8"


def test_without_options_votes_stand_only_as_a_group_that_agrees_in_every_pair():
    """agree is not transitive for codes, so without options a reading leant to by two votes that contradict each other
    stands for neither: "PPB" agrees with "PP8" and with "PPb" (8 and 6), which do not agree. A label's rule is: its
    digits must match, so "Lo", "L0" and "10" agree in no pair."""
    V = reading.Vote
    lo = [V("ocr", "ocr:apple", "Lo"), V("ocr2", "ocr:rapidocr", "L0"), V("reader", "reader:m1", "10")]
    assert not any(agree(a.text, b.text, "label") for a, b in itertools.combinations(lo, 2))   # digits must match
    assert reading.tally(lo, "label") == (None, ())
    pp = [V("ocr", "ocr:apple", "PP8"), V("ocr2", "ocr:rapidocr", "PPB"), V("reader", "reader:m1", "PPb")]
    assert agree("PP8", "PPB", "code") and agree("PPB", "PPb", "code") and not agree("PP8", "PPb", "code")
    assert reading.tally(pp, "code") == (None, ())
    both = [V("ocr", "ocr:apple", "PP8"), V("ocr2", "ocr:rapidocr", "PPB"), V("reader", "reader:m1", "PP3")]
    assert reading.tally(both, "code")[1] == ("ocr", "ocr2")


def test_one_ocr_engine_is_one_vote_whatever_name_it_goes_by(eyes):
    """camkit.ocr.read runs Apple Vision for any engine name but "rapidocr", while camkit.ocr.second() compares the raw
    names: an engine configured as "Apple" would make "apple" the second engine, and Apple would vote twice. Only the
    two names ocr.read knows are taken, and a second engine that is the first is no vote."""
    assert reading.engine_of("apple") == "apple" and reading.engine_of("rapidocr") == "rapidocr"
    for name in ("Apple", "vision", "RapidOCR", "", None):
        with pytest.raises(ValueError):
            reading.engine_of(name)
    f = eyes.frame("00040_down.png")
    eyes.see(f, "Lo", box=CAROUSEL.box)
    eyes.see(f, "Lo", box=CAROUSEL.box, eng="apple")
    eyes.answer("option", {"selected": "Hi"})
    eyes.engine = "Apple"
    with pytest.raises(ValueError):
        reading.read(f, CAROUSEL, "label", "proof", choices=["Lo", "Hi"])
    eyes.engine, eyes.second = "apple", "apple"
    r = reading.read(f, CAROUSEL, "label", "proof", choices=["Lo", "Hi"])
    assert r.refused.startswith(reading.DISAGREE) and [v.eye for v in r.votes] == ["ocr", "reader"]


def test_a_run_can_check_its_ocr_engines_before_it_presses(monkeypatch):
    from camkit import ConfigMissing, ocr
    monkeypatch.setattr(ocr, "engine", lambda: "apple")
    monkeypatch.setattr(ocr, "second", lambda: "rapidocr")
    assert reading.check_engines() == ("apple", "rapidocr")
    monkeypatch.setattr(ocr, "second", lambda: "apple")
    assert reading.check_engines() == ("apple", None)
    monkeypatch.setattr(ocr, "engine", lambda: "vision")
    with pytest.raises(ConfigMissing, match="the kit knows only 'apple' and 'rapidocr'"):
        reading.check_engines()


def test_a_reader_model_is_one_vote_whatever_its_case_and_spacing():
    # one model in another build (a quantisation) is one vote too since 2026-11-18 (model_id: its family)
    assert reading.model_id(" Qwen3.8-27B ") == reading.model_id("qwen3.8-27b") == reading.model_id("qwen3.8-27b-4bit")
    assert reading.model_id("qwen3.8-27b") != reading.model_id("qwen3.8-8b")


def test_a_build_is_one_model_as_the_owners_server_lists_them():
    """The ids a reader server listed on 2026-11-19: Unsloth's dynamic quantisation ("UD") names a build, so
    unsloth/Qwen3.8-27B-UD-Q6_K is the same model as ggml-org/Qwen3.8-27B-Q4_K_M, one vote (decision 22); a tune of the
    weights (Heretic-RVN) is another model and keeps its own vote."""
    got = {m: reading.model_id(m) for m in (
        "ggml-org/Qwen3.8-27B-Q4_K_M", "unsloth/Qwen3.8-27B-UD-Q6_K", "unsloth/Qwen3.8-Flash-Next-UD-IQ3_XXS",
        "ggml-org/gemma-4-26B-A4B-it-Q4_0", "ggml-org/GLM-4.6V-Flash-Q4_K_M", "0bserverx/Qwen3.8-27B-Heretic-RVN-Q4_K_M")}
    assert got == {"ggml-org/Qwen3.8-27B-Q4_K_M": "qwen3.8-27b", "unsloth/Qwen3.8-27B-UD-Q6_K": "qwen3.8-27b",
                   "unsloth/Qwen3.8-Flash-Next-UD-IQ3_XXS": "qwen3.8-flash-next",
                   "ggml-org/gemma-4-26B-A4B-it-Q4_0": "gemma-4-26b-a4b-it", "ggml-org/GLM-4.6V-Flash-Q4_K_M": "glm-4.6v-flash",
                   "0bserverx/Qwen3.8-27B-Heretic-RVN-Q4_K_M": "qwen3.8-27b-heretic-rvn"}
    votes = [reading.Vote("reader", f"reader:{got['ggml-org/Qwen3.8-27B-Q4_K_M']}", "Auto"),
             reading.Vote("third", f"reader:{got['unsloth/Qwen3.8-27B-UD-Q6_K']}", "Auto")]
    assert reading.tally(votes, "label", ["Auto", "Manual"]) == (None, ())          # one model in two builds, one vote
    # "ud" only as a whole token: a name that merely holds the letters keeps them
    assert reading.model_id("Loud-7B") == "loud-7b" and reading.model_id("UDOP-7B-Q4_K_M") == "udop-7b"


# ---------------------------------------------------------------------------------------------- read(), with the eyes faked

def test_a_plain_reading_stands_on_ocr_alone_and_the_reader_is_not_asked(eyes):
    f = eyes.frame("00001_right.png")
    eyes.see(f, "Golden Ratio Grid", box=CAROUSEL.box)
    r = reading.read(f, CAROUSEL, "label", "find", choices=["Off", "Golden Ratio Grid", "Square Grid"])
    assert (r.text, r.choice, r.by, r.refused, r.frame, eyes.asked) == ("Golden Ratio Grid", 1, "ocr", "", "00001_right.png", [])
    assert (r.agreed, r.independent()) == (["ocr"], 1)


def test_a_look_alike_asks_the_reader_first_and_stands_when_both_agree(eyes):
    f = eyes.frame("00002_right.png")
    eyes.see(f, f"{CYR_ES_CAP}.Temp./Filter", box=CAROUSEL.box)
    eyes.answer("option", {"title": "White Balance", "selected": "C.Temp./Filter"})
    r = reading.read(f, CAROUSEL, "label", "find", choices=["Auto", "C.Temp./Filter"])
    assert (r.text, r.choice, r.by, r.refused, eyes.asked) == ("C.Temp./Filter", 1, "both", "", ["option"])
    assert r.evidence() == {"by": "both", "ocr": f"{CYR_ES_CAP}.Temp./Filter", "reader": "C.Temp./Filter",
                            "reader_name": "fake second",
                            "votes": [{"eye": "ocr", "source": "ocr:apple", "text": f"{CYR_ES_CAP}.Temp./Filter",
                                       "frame": "00002_right.png"},
                                      {"eye": "reader", "source": "reader:fake-model", "text": "C.Temp./Filter",
                                       "frame": "00002_right.png"}],
                            "agreed": ["ocr", "reader"], "doubts": ["lookalike: CYRILLIC CAPITAL LETTER ES"]}


def test_a_short_number_ocr_dropped_stands_on_the_reader_for_a_proof_never_alone_for_a_press(eyes):
    where = reading.FIELD(0, (100, 178, 339, 233))
    f = eyes.frame("00003_up.png")                         # OCR reads nothing in the box
    eyes.answer("fields", {"title": "Frame Rate", "fields": ["8", "60p"], "active": 0})
    r = reading.read(f, where, "number", "proof", choices=["7", "8", "9"])
    assert (r.text, r.choice, r.by, r.refused, r.doubts, r.agreed) == ("8", 1, "reader", "", ["empty"], ["reader"])
    p = reading.read(f, where, "number", "press", choices=["7", "8", "9"])
    assert (p.by, p.refused, p.choice) == ("reader", "one reader's reading never decides a press alone", None)
    assert eyes.asked == ["fields"]                        # one question per frame and prompt in a process
    q = reading.read(f, where, "number", "press", choices=["7", "8", "9"], second=lambda frame: "8")
    assert (q.choice, q.refused, q.by, q.raw["second"], q.agreed, q.independent()) == \
        (1, "", "votes", "8", ["reader", "check"], 2)
    n = reading.read(f, where, "number", "proof")         # no options: a lone reader has nothing to name
    assert (n.refused, n.choice) == ("one reader's reading, with no options to check it against", None)


def test_two_readers_apart_read_a_fresh_frame_then_refuse_naming_every_reading(eyes):
    frames = [eyes.frame(f"0000{n}_down.png") for n in (4, 5, 6)]
    for f, said in zip(frames, ("Lo", "Lo", "Hi"), strict=True):
        eyes.see(f, said, box=CAROUSEL.box)
    eyes.answer("option", {"selected": "Hi"})
    grab = iter(frames).__next__
    r = reading.read(grab, CAROUSEL, "label", "proof", choices=["Lo", "Mid", "Hi"], fresh=1)
    assert r.refused == f"{reading.DISAGREE}: ocr 'Lo', reader 'Hi'" and r.choice is None and r.agreed == []
    assert (r.by, r.frame) == ("none", "00005_down.png")
    assert [(v.eye, v.frame) for v in r.votes] == [("ocr", "00004_down.png"), ("reader", "00004_down.png"),
                                                   ("ocr", "00005_down.png"), ("reader", "00005_down.png")]
    s = reading.read(grab, CAROUSEL, "label", "proof", choices=["Lo", "Mid", "Hi"])
    assert (s.text, s.choice, s.by, s.refused) == ("Hi", 2, "both", "")


def test_after_a_disagreement_a_plain_ocr_reading_is_one_more_vote_never_the_way_out(eyes):
    """Frame 1: OCR "Square Grid" with a Cyrillic IE, the reader "Golden Ratio Grid". Frame 2: OCR reads "Square Grid"
    plainly, the reader still "Golden Ratio Grid": OCR's plain reading does not end it in its favour; the third vote
    decides, or the row stops."""
    labels = ["Off", "Golden Ratio Grid", "Square Grid"]
    eyes.answer("option", {"selected": "Golden Ratio Grid"})
    frames = [eyes.frame(f"0005{n}_down.png") for n in range(4)]
    for f, said in zip(frames, (f"Squar{CYR_IE} Grid", "Square Grid") * 2, strict=True):
        eyes.see(f, said, box=CAROUSEL.box)
    grab = iter(frames).__next__
    r = reading.read(grab, CAROUSEL, "label", "press", choices=labels, fresh=1)
    assert r.refused.startswith(reading.DISAGREE) and r.choice is None and r.doubts == ["apart before"]
    eyes.second = "rapidocr"
    eyes.see(frames[3], "Golden Ratio Grid", box=CAROUSEL.box, eng="rapidocr")
    s = reading.read(grab, CAROUSEL, "label", "press", choices=labels, fresh=1)
    assert (s.text, s.choice, s.by, s.agreed) == ("Golden Ratio Grid", 1, "votes", ["reader", "ocr2"])
    assert "Square Grid" in s.texts()                      # every frame's readings are kept



def test_after_a_disagreement_a_lone_reader_does_not_win(eyes):
    """Frame 1: OCR "Lo", the reader "Hi". Frame 2: OCR reads nothing, the reader says "Hi" again: the reader alone
    does not settle what it was apart on, for a proof or a find; a second, independent vote does."""
    labels = ["Lo", "Mid", "Hi"]
    eyes.answer("option", {"selected": "Hi"})
    for stakes in ("proof", "find"):
        a, b = eyes.frame(f"0008{len(stakes)}a.png"), eyes.frame(f"0008{len(stakes)}b.png")
        eyes.see(a, "Lo", box=CAROUSEL.box)
        r = reading.read(iter([a, b]).__next__, CAROUSEL, "label", stakes, choices=labels, fresh=1)
        assert r.refused.startswith("the readers were apart on an earlier frame") and r.choice is None, stakes
        assert (r.by, r.independent()) == ("reader", 0)
    eyes.second = "rapidocr"
    c, d = eyes.frame("00089a.png"), eyes.frame("00089b.png")
    eyes.see(c, "Lo", box=CAROUSEL.box)
    eyes.see(d, "Hi", box=CAROUSEL.box, eng="rapidocr")
    s = reading.read(iter([c, d]).__next__, CAROUSEL, "label", "proof", choices=labels, fresh=1)
    assert (s.text, s.by, s.independent()) == ("Hi", "votes", 2)


def test_what_the_label_rules_name_and_what_they_leave_to_the_reader():
    """A leading I or thin stroke before a digit is a 1 (the plus-minus only before a zero with decimals); a zero before
    a digit (a radio ring, or a point lost) names no option; a reading that is one option's loose likeness and another's
    look-alike names neither."""
    secs = ["5 Sec", "15 Sec", "0.4\"", "4\""]
    assert reading.choice_of("I5 Sec", "label", secs) == 1 and reading.choice_of("|5 Sec", "label", secs) == 1
    assert reading.choice_of("04\"", "label", secs) is None and reading.choice_of("0 4\"", "label", secs) is None
    assert agree("I0.0", f"{PLUS_MINUS}0.0", "label") and not agree("I0", "0", "label")
    marks = ["Shot Mark Only", "Shot Mark1 Only", "Shot Mark2 Only"]
    assert reading.choice_of("Shot MarkZ Only", "label", marks) is None
    images = ["This Image", "1 / 2 This Image", "All Images"]
    assert reading.choice_of("l / Z This Image", "label", images) in (None, 1)       # never This Image
    assert reading.choice_of("1/|25", "number", ["1/25", "1/125"]) == 1
    assert reading.choice_of("F|4", "number", ["F4", "F14"]) == 1
    assert not agree("F1.|", "F11", "code") and not agree("F1 1", "F11", "code") and not agree("F1,1", "F11", "number")
    assert reading.choice_of("PP|1", "label", ["PP1", "PP11"]) == 1

def test_a_sites_own_check_is_one_more_vote_where_the_readers_are_apart(eyes):
    f = eyes.frame("00045_down.png")
    eyes.see(f, "Lo", box=CAROUSEL.box)
    eyes.answer("option", {"selected": "Hi"})
    r = reading.read(f, CAROUSEL, "label", "proof", choices=["Lo", "Mid", "Hi"], second=lambda frame: "Hi")
    assert (r.text, r.by, r.agreed, r.independent()) == ("Hi", "votes", ["reader", "check"], 2)


def test_the_third_vote_is_the_second_ocr_engine_then_a_reader_of_another_model(eyes):
    """OCR and the reader apart on the last frame: the second OCR engine votes; where it settles nothing, a reader of
    another model (the "third" role); a "third" reader of the second's own model is never asked, for it would be one
    vote twice."""
    labels = ["Lo", "Mid", "Hi"]
    eyes.answer("option", {"selected": "Hi"})
    eyes.second = "rapidocr"
    f = eyes.frame("00020_down.png")
    eyes.see(f, "Lo", box=CAROUSEL.box)
    eyes.see(f, "Hi", box=CAROUSEL.box, eng="rapidocr")
    r = reading.read(f, CAROUSEL, "label", "proof", choices=labels)
    assert (r.text, r.choice, r.by, r.refused, r.agreed, r.independent()) == ("Hi", 2, "votes", "", ["reader", "ocr2"], 2)
    assert [v.source for v in r.votes] == ["ocr:apple", "reader:fake-model", "ocr:rapidocr"]
    eyes.second = None
    eyes.models["third"] = " Fake-Model "                  # the second's own model, case and spacing aside: no vote
    g = eyes.frame("00021_down.png")
    eyes.see(g, "Lo", box=CAROUSEL.box)
    s = reading.read(g, CAROUSEL, "label", "proof", choices=labels)
    assert s.refused.startswith(reading.DISAGREE) and not any(a.startswith("third") for a in eyes.asked)
    eyes.models["third"] = "other-model"
    eyes.answer("option", {"selected": "Lo"}, role="third")
    h = eyes.frame("00022_down.png")
    eyes.see(h, "Lo", box=CAROUSEL.box)
    t = reading.read(h, CAROUSEL, "label", "proof", choices=labels)
    assert (t.text, t.by, t.agreed, t.raw["third"]) == ("Lo", "votes", ["ocr", "third"], "Lo")
    assert eyes.asked[-1] == "third option" and t.votes[-1].source == "reader:other-model"


def test_the_third_roles_readers_vote_in_turn_until_a_reading_stands(eyes):
    """The third role may name several readers ("third", then "third.2": camkit.vlm.voter_key), asked in turn where
    OCR and the reader stay apart, each only while no reading stands: four voices (OCR, the second, two third readers),
    one vote per model family. One of the second's own model is not asked; one that does not answer is passed over;
    with no majority the reading is refused, never guessed."""
    labels = ["Lo", "Mid", "Hi"]
    eyes.models.update({"third": "gemma-4", "third.2": "glm-4.6v"})
    said = {}
    for role in ("third", "third.2"):
        eyes.answer("option", lambda image, role=role: said[(role, image)], role=role)
    eyes.answer("option", {"selected": "Hi"})

    def reading_of(n, gemma, glm):
        f = eyes.frame(f"{n:05d}_down.png")
        eyes.see(f, "Lo", box=CAROUSEL.box)
        image = f.path.read_bytes()
        said[("third", image)] = gemma if isinstance(gemma, BaseException) else {"selected": gemma}
        said[("third.2", image)] = glm if isinstance(glm, BaseException) else {"selected": glm}
        eyes.asked.clear()
        return reading.read(f, CAROUSEL, "label", "proof", choices=labels)
    r = reading_of(70, "Lo", "Hi")                         # the first third reader settles it: the next is not asked
    assert (r.text, r.by, r.agreed, eyes.asked) == ("Lo", "votes", ["ocr", "third"], ["option", "third option"])
    r = reading_of(71, "Mid", "Lo")                        # one each: the next third reader asked, and it settles it
    assert (r.text, r.by, r.agreed, r.raw["third.2"]) == ("Lo", "votes", ["ocr", "third.2"], "Lo")
    assert eyes.asked == ["option", "third option", "third.2 option"]
    assert [v.source for v in r.votes] == ["ocr:apple", "reader:fake-model", "reader:gemma-4", "reader:glm-4.6v"]
    assert r.evidence()["third.2"] == "Lo" and r.evidence()["third"] == "Mid" and "Mid" in r.texts()
    r = reading_of(72, "Mid", "Hi")                        # two of four name Hi, nothing else as often
    assert (r.text, r.by, r.agreed) == ("Hi", "votes", ["reader", "third.2"])
    r = reading_of(73, "Mid", "Max")                       # Max names no option: no majority, refused
    assert r.refused.startswith(reading.DISAGREE) and r.choice is None
    r = reading_of(74, vlm.NoReader("down"), "Lo")         # a third reader with no answer: the next one votes
    assert (r.text, r.by, r.agreed) == ("Lo", "votes", ["ocr", "third.2"])
    eyes.models["third"] = " Fake-Model "                  # the second's own model: never asked, the next one is
    r = reading_of(75, "Hi", "Lo")
    assert (r.text, r.agreed) == ("Lo", ["ocr", "third.2"]) and eyes.asked == ["option", "third.2 option"]
    eyes.models["third.2"] = "fake-model"                  # every third reader of the second's model: refused
    r = reading_of(76, "Hi", "Hi")
    assert r.refused.startswith(reading.DISAGREE) and eyes.asked == ["option"]


def test_one_family_on_two_sides_casts_no_vote_and_is_never_asked_twice(eyes):
    """Two readers of one model are one vote, never one on each side (decision 22; the review of 2026-11-19): a source
    whose readings do not all agree casts no vote at all (tally), and a third reader of a family that has read the
    frame, the second reader's included, is not asked (family_voted). The reviewer's case: the second reader (a Qwen
    build) reads Hi, OCR Lo, the third readers gemma Mid and another Qwen build: no reading stands, and the Qwen build
    is not asked; and a source stands in a group with every reading it gave or not at all."""
    V = reading.Vote
    labels = ["Lo", "Mid", "Hi"]
    torn = [V("ocr", "ocr:apple", "Lo"), V("reader", "reader:qwen", "Hi"), V("third", "reader:gemma", "Mid"),
            V("third.2", "reader:qwen", "Lo")]
    assert reading.tally(torn, "label", labels) == (None, ())                    # before: Lo, by OCR and Qwen's own build
    gemmas = [V("ocr", "ocr:apple", "Lo"), V("reader", "reader:qwen", "Hi"), V("third", "reader:gemma", "Mid"),
              V("third.2", "reader:gemma", "Lo")]
    assert reading.tally(gemmas, "label", labels) == (None, ())
    alike = [V("ocr", "ocr:apple", "Lo"), V("reader", "reader:qwen", "Hi"), V("third", "reader:qwen", "Hi"),
             V("third.2", "reader:gemma", "Hi")]
    assert reading.tally(alike, "label", labels)[0].text == "Hi"                 # one family agreeing: one vote
    # with OCR and another model on one side, the torn family's absence settles it: two independent sources
    tie = [V("ocr", "ocr:apple", "Lo"), V("third", "reader:gemma", "Lo"), V("reader", "reader:qwen", "Hi"),
           V("third.2", "reader:glm", "Hi")]
    assert reading.tally(tie, "label", labels) == (None, ())
    assert reading.tally([*tie, V("third.3", "reader:qwen", "Lo")], "label", labels)[1] == ("ocr", "third")
    # codes: PPB agrees with PP8 and with PPb, which do not agree; a family reading PP8 and PPB backs no group with PPb
    codes = [V("reader", "reader:qwen", "PP8"), V("third", "reader:qwen", "PPB"), V("ocr", "ocr:apple", "PPb")]
    assert reading.tally(codes, "code") == (None, ())
    assert reading.tally([V("third", "reader:qwen", "PPB"), V("ocr", "ocr:apple", "PPb")], "code")[0].text == "PPB"
    eyes.models.update({"second": "RedHatAI/Qwen3.8-27B-INT4", "third": "gemma-4", "third.2": "Qwen3.8-27B-4bit"})
    eyes.answer("option", {"selected": "Hi"})
    eyes.answer("option", {"selected": "Mid"}, role="third")
    eyes.answer("option", {"selected": "Lo"}, role="third.2")
    f = eyes.frame("00090_down.png")
    eyes.see(f, "Lo", box=CAROUSEL.box)
    r = reading.read(f, CAROUSEL, "label", "proof", choices=labels)
    assert r.refused.startswith(reading.DISAGREE) and eyes.asked == ["option", "third option"]
    # a family has voted where one of its readers read something: a reader that gave no answer leaves its family free
    asked_second = [V("ocr", "ocr:apple", "Lo"), V("reader", f"reader:{reading.model_id('RedHatAI/Qwen3.8-27B-INT4')}", None)]
    assert not reading.family_voted(asked_second, "Qwen3.8-27B-4bit")
    assert reading.family_voted([*asked_second[:1], V("reader", "reader:qwen3.8-27b", "Hi")], "Qwen3.8-27B-4bit")


def test_a_reading_neither_ocr_nor_the_second_reader_gave_never_stands_on_later_votes_alone(eyes):
    """A group that holds neither OCR's vote nor the second reader's never stands, whatever later votes back it: two
    third readers, or the second OCR engine and the site's check (which b3afe42 let stand); the reading is refused
    naming every reading, as a disagreement is. On the a1 II's pass-1 lines, 7 of the 10 readings two third readers
    alone carried were wrong (2026-11-19). A later vote beside OCR or the second reader still settles a reading."""
    V = reading.Vote
    labels = ["Lo", "Mid", "Hi"]
    assert reading.tally([V("ocr", "ocr:apple", "Lo"), V("reader", "reader:qwen", "Hi"), V("third", "reader:gemma", "Mid"),
                          V("third.2", "reader:glm", "Mid")], "label", labels) == (None, ())
    assert reading.tally([V("ocr", "ocr:apple", "Lo"), V("reader", "reader:qwen", "Hi"), V("ocr2", "ocr:rapidocr", "Mid"),
                          V("check", "check:site", "Mid")], "label", labels) == (None, ())
    assert reading.tally([V("ocr", "ocr:apple", "Lo"), V("ocr2", "ocr:rapidocr", "Lo")], "label", labels)[1] == ("ocr", "ocr2")
    eyes.models.update({"third": "gemma-4", "third.2": "glm-4.6v"})
    eyes.answer("option", {"selected": "Hi"})
    eyes.answer("option", {"selected": "Mid"}, role="third")
    eyes.answer("option", {"selected": "Mid"}, role="third.2")
    f = eyes.frame("00095_down.png")
    eyes.see(f, "Lo", box=CAROUSEL.box)
    r = reading.read(f, CAROUSEL, "label", "proof", choices=labels)
    assert r.refused == f"{reading.DISAGREE}: ocr 'Lo', reader 'Hi', third 'Mid', third.2 'Mid'" and r.choice is None
    eyes.second = "rapidocr"
    g = eyes.frame("00096_down.png")
    eyes.see(g, "Lo", box=CAROUSEL.box)
    eyes.see(g, "Mid", box=CAROUSEL.box, eng="rapidocr")
    s = reading.read(g, CAROUSEL, "label", "proof", choices=labels, second=lambda frame: "Mid")
    assert s.refused.startswith(reading.DISAGREE) and "check 'Mid'" in s.refused and s.choice is None


def test_a_guard_asks_no_further_third_reader_once_a_reading_stands(eyes):
    """A guard's lone reading settled by the first third reader: the next is not asked (each only while no reading
    stands)."""
    eyes.models.update({"third": "gemma-4", "third.2": "glm-4.6v"})
    eyes.answer("menu", {"rows": [{"label": "Movie", "highlighted": True}]})
    eyes.answer("menu", {"rows": [{"label": "Movie", "highlighted": True}]}, role="third")
    eyes.answer("menu", {"rows": [{"label": "Movie", "highlighted": True}]}, role="third.2")
    f = eyes.frame("00082_down.png", bar=(140, 212, 560, 252))
    r = reading.read(f, reading.LIT_ROW, "label", "guard")
    assert (r.text, r.by, r.agreed) == ("Movie", "votes", ["reader", "third"]) and eyes.asked == ["menu", "third menu"]


def test_a_guard_asks_the_third_roles_readers_in_turn_for_a_lone_readers_reading(eyes):
    """A guard where OCR read nothing: the reader's reading needs a second, independent vote, and each reader of the
    third role is asked in turn for it; every reading they gave is judged (texts), and two that differ refuse."""
    bar = (140, 212, 560, 252)
    eyes.models.update({"third": "gemma-4", "third.2": "glm-4.6v"})
    eyes.answer("menu", {"rows": [{"label": "Movie", "highlighted": True}]})
    eyes.answer("menu", vlm.NoReader("down"), role="third")
    eyes.answer("menu", {"rows": [{"label": "Movie", "highlighted": True}]}, role="third.2")
    f = eyes.frame("00080_down.png", bar=bar)
    r = reading.read(f, reading.LIT_ROW, "label", "guard")
    assert (r.text, r.by, r.refused, r.agreed) == ("Movie", "votes", "", ["reader", "third.2"])
    assert eyes.asked == ["menu", "third menu", "third.2 menu"]
    eyes.answer("menu", {"rows": [{"label": "Format", "highlighted": True}]}, role="third.2")
    g = eyes.frame("00081_down.png", bar=bar)
    s = reading.read(g, reading.LIT_ROW, "label", "guard")
    assert s.refused.startswith(reading.DISAGREE) and "Format" in s.texts() and eyes.asked[-1] == "third.2 menu"


def test_an_ocr_reading_that_names_no_option_is_never_settled_by_the_reader_alone(eyes):
    """Where OCR read something that names no option, the reader's option does not stand alone: on the a1 II's proofs
    it was now and then another option (a neighbouring row, a button), where OCR had read nothing never."""
    f = eyes.frame("00018_down.png")
    eyes.see(f, "Fixed Speed Ric", box=CAROUSEL.box)
    eyes.answer("option", {"selected": "Fixed Speed REC"})
    r = reading.read(f, CAROUSEL, "label", "proof", choices=["Fixed Speed REC", "Fixed Speed STBY"])
    assert r.refused == f"{reading.DISAGREE}: ocr 'Fixed Speed Ric', reader 'Fixed Speed REC'"
    assert (r.by, r.choice, r.raw["reader"]) == ("none", None, "Fixed Speed REC")


def test_with_the_reader_down_a_plain_reading_goes_on_and_a_doubt_is_refused(eyes):
    eyes.answer("option", urllib.error.URLError("connection refused"))
    plain = eyes.frame("00007_right.png")
    eyes.see(plain, "Golden Ratio Grid", box=CAROUSEL.box)
    r = reading.read(plain, CAROUSEL, "label", "proof", choices=["Off", "Golden Ratio Grid"])
    assert (r.by, r.refused, r.raw["reader"]) == ("ocr", "", None)
    doubt = eyes.frame("00008_right.png")
    eyes.see(doubt, f"{CYR_ES_CAP}.Temp./Filter", box=CAROUSEL.box)
    d = reading.read(doubt, CAROUSEL, "label", "find", choices=["Auto", "C.Temp./Filter"])
    assert d.refused.startswith("reader needed: lookalike: CYRILLIC CAPITAL LETTER ES (the reader failed (URLError")
    assert (d.by, d.choice) == ("ocr", None) and eyes.asked == ["option", "option"]
    # the latch is camkit.vlm.ask_role's since 2026-11-18 (kit/tests/test_review_pipeline.py): its refusal, no answer
    eyes.answer("option", vlm.ReaderDown("the second reader did not answer just before"))
    later = eyes.frame("00009_right.png")
    eyes.see(later, f"120{CYR_ER}", box=CAROUSEL.box)
    a = reading.read(later, CAROUSEL, "label", "find")
    assert "did not answer just before" in a.refused
    # a site's own check never stands in for the reader (a reader is required): still refused
    b = reading.read(doubt, CAROUSEL, "label", "find", choices=["Auto", "C.Temp./Filter"], second="C.Temp./Filter")
    assert b.refused.startswith("reader needed") and (b.choice, "second" in b.raw) == (None, False)


def test_a_prompt_that_is_no_question_raises_and_trips_no_latch(eyes):
    f = eyes.frame("00019_right.png")
    with pytest.raises(KeyError):
        reading.ask(f, "optoin")
    with pytest.raises(KeyError):
        reading.ask(f, "optoin")
    assert not reading.reader_down() and eyes.asked == []


def test_the_reader_is_never_asked_about_a_black_frame(eyes):
    # camkit.vlm.ask_role refuses a black frame before anything is sent (kit/tests/test_review_pipeline.py): its refusal
    f = eyes.frame("00010_right.png", dark=True)
    eyes.answer("option", vlm.BlackFrame("a black frame"))
    r = reading.read(f, CAROUSEL, "label", "proof", choices=["Auto", "Manual"])
    assert r.refused.startswith("reader needed: empty") and "black frame" in r.refused


def test_the_lit_item_is_read_inside_the_cursor_and_nothing_lit_is_said(eyes):
    f = eyes.frame("00011_down.png", bar=(140, 212, 560, 252))
    eyes.see(f, "Shutter Type", box=(150, 215, 400, 250))
    eyes.see(f, "Silent Shooting", box=(150, 255, 400, 290))          # another row: not lit
    r = reading.read(f, reading.LIT, "label", "note")
    assert (r.text, r.by, r.refused, eyes.asked) == ("Shutter Type", "ocr", "", [])
    n = reading.read(eyes.frame("00012_down.png"), reading.LIT, "label", "note")
    assert (n.by, n.refused, n.choice, eyes.asked) == ("none", "nothing is lit", None, [])


ICON_LEFT_OUT = [
    # (OCR's reading of a row, the rows on the page, what finding a row takes it for, or None: judged as read)
    ("SAF Frame Move Amt", ["AF Frame Move Amt", "AF Area"], "AF Frame Move Amt"),       # an icon glued in front
    ("& Priority Set in AWB", ["Priority Set in AWB", "White Balance"], "Priority Set in AWB"),
    ("v dFor viewfinder", ["For viewfinder", "Monitor Off"], "For viewfinder"),    # two characters, spacing aside
    (f"{I_CIRCUMFLEX} Fixed Speed STBY", ["Fixed Speed STBY", "Fixed Speed REC"], "Fixed Speed STBY"),
    ("Tv Auto/Manual Switch", ["Av Auto/Manual Switch"], None),    # a short first word tells two rows apart
    ("Tv Auto/Manual Switch", ["Av Auto/Manual Switch", "Tv Auto/Manual Switch"], None),   # named as read
    ("10Sec", ["0Sec", "5 Sec"], None),                            # never a digit left out, nor one before a digit
    ("S Off", ["Off", "On"], None),                                # what is left is too short to be plain
    ("uir Rear Dial R", ["Rear Dial R", "Rear Dial L"], None),     # three letters: page_model.same_text's limit too
    ("SAF Frame", ["AF Frame", "SAF Frames"], None),               # it names another row loosely as read
    ("SAF Frame Move Amt", [], None),                              # no rows to name
]


def test_finding_a_row_leaves_out_the_icon_ocr_read_in_front_of_its_label():
    """Most menu rows OCR reads with their icon in front read "loose" (the census): finding a row leaves the icon out
    first, as page_model.same_text does, where what is left names one row exactly; only the reading loses its front,
    never a row's label, so "Tv" and "Av" rows stay apart."""
    for text, rows, want in ICON_LEFT_OUT:
        assert reading.icon_left_out(text, rows) == want, (text, rows)
        found = doubts(text, "label", choices=rows, find=True)
        if want is not None:
            assert found == [] and doubts(text, "label", choices=rows) != [], text
        else:
            assert found == doubts(text, "label", choices=rows), text
    assert reading.without_icon("& Priority Set in AWB") == "Priority Set in AWB"
    assert doubts("SAF Frame Move Amt", "number", choices=["AF Frame Move Amt"], find=True) != []   # labels only


def test_read_finds_a_row_without_the_icon_and_keeps_the_label(eyes):
    f = eyes.frame("00014_down.png", bar=(140, 212, 560, 252))
    eyes.see(f, "SAF Frame Move Amt", box=(150, 215, 400, 250))
    rows = ["AF Frame Move Amt", "AF Area", "Focus Area"]
    assert doubts("SAF Frame Move Amt", "label", choices=rows) == ["loose"]     # as read, it names no row exactly
    r = reading.read(f, reading.LIT, "label", "find", choices=rows)
    assert (r.text, r.choice, r.by, r.refused, r.doubts, eyes.asked) == ("AF Frame Move Amt", 0, "ocr", "", [], [])
    assert r.raw["ocr"] == "SAF Frame Move Amt"                     # the reading as read stays the evidence
    # OCR votes with what it judged, so the vote that made the reading is one that agrees with it (census and read()
    # run the one rule)
    assert (r.agreed, [(v.eye, v.text) for v in r.votes]) == (["ocr"], [("ocr", "AF Frame Move Amt")])
    assert r.evidence()["ocr"] == "SAF Frame Move Amt" and r.independent() == 1
    eyes.answer("option", {"selected": "AF Frame Move Amt"})
    p = reading.read(f, reading.LIT, "label", "proof", choices=rows)  # a proof judges it as read, and asks
    assert (p.doubts, p.by, p.choice, eyes.asked) == (["loose"], "both", 0, ["option"])


OLD_PROMPTS = {"dialog": "1b3b30c7a27da116", "menu": "e2882d49e3ecef0d", "notice": "c362fb838cf2f179",
               "option": "6bd26e33cfdc9f59", "fields": "6dbde91f9090b179", "any": "dd3babc8f5e633f7"}
# the second questions as measured on 2026-11-13: pinned too, so that a third is a key of its own beside them
V2_PROMPTS = {"lit.v2": "77d0da5d7dc8da89", "carousel.v2": "3050c5f8b5f62d16", "cell.v2": "22026c11285871a5",
              "fields.v2": "68a3fb0b69cafab2", "look.v2": "fbec3a1213e77186", "lookscale.v2": "08fdb10bac69ea61",
              "scale.v2": "13bf73d0a7f12bbc", "stars.v2": "7dbf13167e7ebc81", "checklist.v2": "de80063942d79bb1",
              "wbgrid.v2": "a03ec6c4e2b1c82a", "notice.v2": "c18c6d7e45c49ba2", "title.v2": "629cab3640bdfb4b"}
# the ".grey" versions as measured on the three readers' census of 2026-11-19 (variant "grey"): pinned, so that a
# wording changed after the measure fails here and is a key of its own, measured again
GREY_PROMPTS = {"option.grey": "020ec469740c225b", "dialog.grey": "39b51c3f2eeffcd0", "lit.v2.grey": "f7d6aecf0b99f146",
                "carousel.v2.grey": "7b822b0cb6bb2123", "cell.v2.grey": "e698101ce732967b",
                "checklist.v2.grey": "f8594f57dfa9ad0a"}
# the questions measured next (reader census, variants "entries" and "grey"): pinned from the start, so that what is
# measured is what is pinned
NEXT_PROMPTS = {"entries.v2": "0e8d5a88822362ca", "carousel.v2.grey2": "23960e8b44fa0768"}
# the census's candidates for the whole-list question on lists (2026-11-20), pinned as measured
LIST_CANDIDATES = {"entries.radio.v3": "1a4be4df8c889b40", "entries.compare.v3": "4090e237b3e94e36"}


def test_the_whole_list_candidates_are_pinned_and_asked_by_no_kit_caller():
    """The two wordings for lists stay with the census (CANDIDATES, never camkit.vlm.PROMPTS, so reading.ask cannot
    ask them), pinned by digest; entries.v2 keeps its own pin; each keeps entries.v2's JSON line, asks the stars as
    drawn and the title left out."""
    import hashlib

    import reader_census as rc
    from proving import greyed
    for key, digest in LIST_CANDIDATES.items():
        text = rc.CANDIDATES[key]
        assert hashlib.sha1(text.encode()).hexdigest()[:16] == digest and key not in vlm.PROMPTS, key
        assert text.endswith(vlm.PROMPTS["entries.v2"][vlm.PROMPTS["entries.v2"].rfind("Reply with JSON"):]), key
        assert STAR in text and "The title is not an option" in text, key
    assert rc.ENTRY_QUESTIONS == {"entries": "entries.v2", "entries.radio": "entries.radio.v3",
                                  "entries.compare": "entries.compare.v3"}
    assert "list" not in greyed.WHOLE_LIST


# the census's candidates for the lit item (2026-11-20, from the label audit's frames checked by eye), pinned as written
CURSOR_CANDIDATES = {"lit.cursor.v3": "aa0132b9704a71ac", "lit.cursor.stars.v3": "0e053cd4e77fe4fc",
                     "lit.cursor.icons.v3": "13720eb69ff5c351"}


def test_the_lit_items_cursor_candidates_are_pinned_and_asked_by_no_kit_caller():
    """The three wordings for the lit item stay with the census (CANDIDATES, never camkit.vlm.PROMPTS or a kind's
    question, so no run asks them), pinned by digest: each is lit.v2's text, then that the option with the orange radio
    dot and the left column's category are never the lit item, then (one each) the stars drawn as stars or the icon
    before the name left out with the name's own words kept, then lit.v2's "none" sentence and JSON line. The census's
    variant "cursor" asks them on a list, a side list and a table's picker, and on no other kind."""
    import hashlib

    import reader_census as rc
    lit = vlm.PROMPTS["lit.v2"]
    head, tail = lit.split(" If no item is highlighted")[0], lit[lit.index(" If no item is highlighted"):]
    for key, digest in CURSOR_CANDIDATES.items():
        text = rc.CANDIDATES[key]
        assert hashlib.sha1(text.encode()).hexdigest()[:16] == digest and key not in vlm.PROMPTS, key
        assert text.startswith(head) and text.endswith(tail) and "radio button with an orange dot" in text, key
        assert "never copy a category" in text and key not in {q.prompt for q in reading.QUESTIONS.values()}, key
    assert STAR in rc.CANDIDATES["lit.cursor.stars.v3"] and STAR not in rc.CANDIDATES["lit.cursor.v3"]
    assert "keep every word of the name itself" in rc.CANDIDATES["lit.cursor.icons.v3"]
    picker = rc.Item("table picker", Path("f.png"), "A", ["A", "B"])
    assert [q[0] for q in rc.questions_of(picker, [picker], {"cursor"})] == ["cursor", "cursor: stars", "cursor: icons"]
    assert [q[0] for q in rc.questions_of(picker, [picker], {"new", "cursor"})][0] == "new"
    assert rc.questions_of(rc.Item("scale", Path("f.png"), "1", ["1", "2"]), [], {"cursor"}) == []
    assert "cursor" in rc.VARIANTS and set(rc.CURSOR) == {"list", "side list", "table picker"}


def test_the_census_takes_the_listed_frames_alone_and_the_list_only_from_outside_the_runs(tmp_path, monkeypatch,
                                                                                          capsys, own_runs):
    """--frames: the sample is the listed frames' items, all of them and no other, each listed by its path from the
    run root as the label audit writes it; the file is refused inside the runs and the repository (as --truth is), and
    --per-kind and --held-out do not go with it."""
    import reader_census
    root, asked = questions_run(tmp_path), []
    census_config(monkeypatch, QuestionsReader(root / "kit2_pass2" / "shots", asked))
    listed = tmp_path / "frames.json"
    listed.write_text(json.dumps(["kit2_pass2/shots/00001.png", "kit2_pass2/shots/00003.png"]), encoding="utf-8")
    args = [str(root), "--questions", "--json", "--kinds", "list", "--variants", "new,cursor", "--dry-run",
            "--cache", str(tmp_path / "answers"), "--frames", str(listed)]
    assert reader_census.main(args) == 0
    got = json.loads(capsys.readouterr().out)
    assert got["sampled"]["list"]["frames"] == 2 and got["asked"]["fake"]["would ask"] == 2 * 4 and asked == []
    for inside in (root / "frames.json", ROOT / "frames.json"):
        with pytest.raises(SystemExit):
            reader_census.main([*args[:-1], str(inside)])
        assert not inside.exists()
    for extra in (["--per-kind", "2"], ["--held-out"]):
        with pytest.raises(SystemExit):
            reader_census.main([*args, *extra])
    listed.write_text(json.dumps(["00001.png"]), encoding="utf-8")
    with pytest.raises(SystemExit):
        reader_census.main(args)


# the census's question for the icon drawn on the lit item (2026-11-20, for the held names), pinned as written
ICON_CANDIDATE = {"lit.icon.v3": "3f386abb11056ade"}


def test_the_lit_items_icon_question_says_where_an_icon_stands_and_listed_frames_take_options_drawn_alike(tmp_path):
    """lit.icon.v3 asks for the lit item's text with each icon written [icon] in its place and said in words, never
    copied as letters: what tells two options drawn alike apart (the movie Custom Keys' two "AEL hold", the Playback Fn
    Menu's two "FTP Trans. (This Img.)"). It stays with the census, asked by its variant "icon" on a list, a side list
    and a table's picker. With --frames, a listed frame's option drawn like another of its row is taken too (its
    answers say what the screen draws), where the ordinary sample leaves it out."""
    import hashlib

    import reader_census as rc
    for key, digest in ICON_CANDIDATE.items():
        text = rc.CANDIDATES[key]
        assert hashlib.sha1(text.encode()).hexdigest()[:16] == digest and key not in vlm.PROMPTS, key
        assert "[icon]" in text and '"icons"' in text and '"selected"' in text and text.isascii(), key
    picker = rc.Item("table picker", Path("f.png"), "A", ["A", "B"])
    assert [q[0] for q in rc.questions_of(picker, [picker], {"icon"})] == ["icon"] and "icon" in rc.VARIANTS
    run = tmp_path / "kit2_pass2"
    (run / "shots").mkdir(parents=True)
    from PIL import Image
    for i in (1, 2):
        Image.new("RGB", (640, 480), (30 * i, 20, 20)).save(run / "shots" / f"0000{i}.png")
    lines = [{"path": ["Zqx Keys"], "kind": "table", "option": "Zqx Button", "opens": "picker", "index": i,
              "label": lab, "shown": lab, "chosen_frame": f"0000{i + 1}.png"}
             for i, lab in enumerate(["\u2022 Zqx hold", "\u2022 E Zqx hold"])]       # BULLET; an icon read as E
    assert {it.frame.name for it in rc.question_items(run, lines, {})} == set()
    assert {it.frame.name for it in rc.question_items(run, lines, {}, alike=True)} == {"00001.png", "00002.png"}


def test_each_kind_of_screen_has_a_question_of_its_own_beside_the_old_ones():
    """The old questions keep their text (the answers already cached are keyed by it, and every caller asks them); each
    kind of screen's new question is a key of its own and asks for its field in one pinned JSON line, in plain ASCII;
    those that read a lit item that may be missing say to answer "none" then. A region of a field that holds no one
    reading (a checklist's boxes, a number-entry screen's boxes without k) is refused, where a pick would give a
    list's text."""
    import hashlib

    from camkit import vlm
    for key, digest in {**OLD_PROMPTS, **V2_PROMPTS, **GREY_PROMPTS, **NEXT_PROMPTS}.items():
        assert hashlib.sha1(vlm.PROMPTS[key].encode()).hexdigest()[:16] == digest, key
    assert set(GREY_PROMPTS) == {k for k in vlm.PROMPTS if k.endswith(".grey")}         # every grey version pinned
    for kind, q in reading.QUESTIONS.items():
        text = vlm.PROMPTS[q.prompt]
        assert re.search(r"\.v[23]$", q.prompt) and q.prompt not in OLD_PROMPTS, kind
        assert text.isascii() and "Reply with JSON only, on one line: {" in text and f'"{q.field}"' in text, kind
        assert q.expect in reading.EXPECTS and len(text) < 600, kind
    assert [k for k, v in vlm.PROMPTS.items() if k.endswith(".v2") and "write none" in v] == \
        ["lit.v2", "cell.v2", "stars.v2"]
    # a third question is kept beside the second only where it measured better (the title's); the candidates not kept
    # stay with the census, never in the prompt table a run's callers ask from
    import reader_census
    assert [k for k in vlm.PROMPTS if k.endswith(".v3")] == ["title.v3"] == \
        [q.prompt for q in reading.QUESTIONS.values() if q.prompt.endswith(".v3")]
    assert not set(reader_census.CANDIDATES) & set(vlm.PROMPTS)
    assert reading.region("number field", k=1).pick({"fields": ["5", "6"]}) == "6"
    assert reading.region("carousel").box == CAROUSEL.box and reading.region("list").box is None
    assert reading.region("wb grid", field="G-M").pick({"A-B": "A7", "G-M": "M1.5"}) == "M1.5"
    with pytest.raises(KeyError):
        reading.region("no such kind")
    for kind, k in (("checklist", None), ("checklist", 0), ("number field", None)):
        with pytest.raises(ValueError):
            reading.region(kind, k=k)


# what reads through the new questions, and the tool that measures them: nowhere else in the kit until a caller is
# switched, kind by kind (docs/REMAPPING_PLAYBOOK.md, section 5)
NEW_QUESTION_NAMES = re.compile(r'\.v[23]["\']|\.grey\d?["\']|\bicon_left_out\(|\bwithout_icon\(|\bfind=True\b'
                                r'|\breading\.region\(|\bQUESTIONS\b|\bask_named_reader\(|\bwith_options\(|\breading\.read\('
                                r'|\bCliReader\b|claude-cli')
MAY_NAME_THEM = {"kit/camkit/reading.py", "kit/camkit/vlm.py", "kit/tools/reader_census.py"}
# proving/greyed.py names QUESTIONS and the whole-list question's key ("entries.v2"), and nothing else of the list: it
# asks a carousel's ".grey" version and a list's whole-list question for their "greyed" alone, beside its pixel test,
# and only to be more careful (2026-11-19, measured by the reader census); it reads no option by them, and its own test
# holds it to those two questions (test_greyed_asks_a_grey_question_for_its_grey_alone). tools/label_audit.py, an audit
# of recorded frames as the census is, which no camera run asks, names QUESTIONS alone, to ask each kind's question
MAY_NAME_QUESTIONS = {"kit/proving/greyed.py", "kit/tools/label_audit.py"}
BUT_QUESTIONS = re.compile(NEW_QUESTION_NAMES.pattern.replace(r"|\bQUESTIONS\b", ""))
GREYED_MAY_ASK = '"entries.v2"'
# proving/looks.py uses lookscale.v2 only as an OCR fallback when a Creative Look vertical scale end ('0'/'1') is dropped
LOOKS_MAY_ASK = ("lookscale.v2",)


def test_no_caller_asks_the_new_questions_or_reads_by_the_rule_yet():
    """Every caller still asks the questions it asked before 2026-11-13: none names a ".v2" question, QUESTIONS,
    reading.region, reading.read, vlm.with_options or vlm.ask_named_reader (provers/pp_reset_run.py's own ask_reader is
    another function, asking the old questions); proving/greyed.py may name QUESTIONS alone."""
    assert BUT_QUESTIONS.pattern != NEW_QUESTION_NAMES.pattern and "QUESTIONS" not in BUT_QUESTIONS.pattern
    found = []
    for p in (ROOT / "kit").rglob("*.py"):
        name = p.relative_to(ROOT).as_posix()
        if "tests" in p.parts or "__pycache__" in p.parts or name in MAY_NAME_THEM:
            continue
        names = BUT_QUESTIONS if name in MAY_NAME_QUESTIONS else NEW_QUESTION_NAMES
        text = p.read_text(encoding="utf-8")
        if name in MAY_NAME_QUESTIONS:
            text = text.replace(GREYED_MAY_ASK, "")
        elif name == "kit/proving/looks.py":
            for allowed in LOOKS_MAY_ASK:
                text = text.replace(allowed, "lookscale")
        if names.search(text):
            found.append(name)
    assert sorted(found) == [], f"these name the new questions or read through camkit.reading.read: {found}"
    assert BUT_QUESTIONS.search("reading.read(") and BUT_QUESTIONS.search('"lit.v2"') and \
        not BUT_QUESTIONS.search("reading.QUESTIONS[kind]")


@pytest.mark.parametrize("probe", ['QUESTION = ("lit.v2.grey", "selected")', "PROMPTS['option.grey']",
                                   'ask(frame, "dialog.grey")', 'ask(frame, "carousel.v2.grey2")',
                                   "x = 'cell.v2.grey'", 'ask(frame, "entries.v2")'])
def test_a_kit_file_asking_a_measured_question_not_adopted_fails_the_no_caller_guard(probe):
    """The reviewer's probe (2026-11-20): a tuple naming lit.v2.grey added to kit/proving/sidelists.py passed the
    guard. Every ".grey" version and the second carousel wording are refused outside the reading modules, as the ".v2"
    questions are; proving/greyed.py names none of them but through QUESTIONS and entries.v2."""
    assert NEW_QUESTION_NAMES.search(probe), probe
    if "entries.v2" not in probe:
        assert BUT_QUESTIONS.search(probe.replace(GREYED_MAY_ASK, "")), probe       # greyed.py's own exemption too


def test_no_reader_a_camera_run_builds_is_the_census_claude_command_line(monkeypatch):
    """The census's Claude CLI reader is its alone: camkit.vlm.make_reader, which builds every reader a run asks,
    never builds one (an entry of that kind is no reader it knows: without an address none is built, with one it is an
    HTTP server's), never starts a program, and neither camkit.vlm nor camkit.reading names it."""
    import subprocess

    import reader_census as rc
    from camkit import vlm

    def no_program(*a, **kw):
        raise AssertionError("a program was started")
    monkeypatch.setattr(subprocess, "run", no_program)
    monkeypatch.setattr(subprocess, "Popen", no_program)
    cli = {"name": "cli:sonnet", "kind": "claude-cli", "model": "sonnet", "parallel": 1}
    with pytest.raises(TypeError):
        vlm.make_reader(cli)
    built = vlm.make_reader({**cli, "url": "http://127.0.0.1:9/v1"})
    assert type(built) is vlm.Reader and not isinstance(built, rc.CliReader)
    for module in ("kit/camkit/vlm.py", "kit/camkit/reading.py"):
        assert not re.search(r"\bCliReader\b|claude-cli", (ROOT / module).read_text(encoding="utf-8")), module


def test_read_asks_a_kinds_own_question_when_given_its_region(eyes):
    f = eyes.frame("00015_right.png")
    eyes.see(f, "1/25", box=CAROUSEL.box)
    eyes.answer("carousel.v2", {"selected": "1/250"})
    r = reading.read(f, reading.region("carousel"), "number", "proof", choices=["1/25", "1/250"])
    assert eyes.asked == ["carousel.v2"] and r.raw["reader"] == "1/250"


# the questions a ".grey" version was made from, and the kinds of screen that ask one (camkit.vlm, 2026-11-19)
GREY_OF = {"option.grey": "option", "dialog.grey": "dialog", "lit.v2.grey": "lit.v2", "carousel.v2.grey": "carousel.v2",
           "cell.v2.grey": "cell.v2", "checklist.v2.grey": "checklist.v2"}
GREY_KINDS = {"list": "lit.v2.grey", "side list": "lit.v2.grey", "table picker": "lit.v2.grey",
              "checklist": "checklist.v2.grey", "carousel": "carousel.v2.grey", "axis": "carousel.v2.grey",
              "axis cell": "cell.v2.grey"}


def test_each_question_about_a_settings_options_has_a_grey_version_that_changes_nothing_else():
    """A ".grey" version is the question it was made from word for word (that one keeps its text: the old pins above),
    with one sentence and a "greyed" field added before its JSON (or, in the old JSON-template form, the field added
    last). The kinds whose item can be drawn grey name it beside their own question (QUESTIONS' grey_prompt, grey
    "greyed"), which stays the ".v2" one it was made from, what region() and every other caller ask; the others name
    none."""
    from camkit import vlm
    assert {k: k.removesuffix(".grey") for k in vlm.PROMPTS if k.endswith(".grey")} == GREY_OF
    json_line = "Reply with JSON only, on one line: "
    for key, parent in GREY_OF.items():
        grey, was = vlm.PROMPTS[key], vlm.PROMPTS[parent]
        assert grey.isascii() and '"greyed": true' in grey and "greyed" not in was, key
        assert "as the camera draws an item it will not take" in grey, key
        if json_line in was:
            assert grey.startswith(was[:was.rfind(json_line)]) and grey.count(json_line) == 1, key
            assert grey[grey.rfind(json_line):].startswith(json_line + "{"), key
            # the parent's JSON line, with the greyed field added inside it
            assert re.sub(r', "greyed": true or false', "", grey[grey.rfind(json_line):]) == was[was.rfind(json_line):], key
        else:
            assert grey.startswith(was[:-1] + ', "greyed": true if ') and grey.endswith("else false}"), key
    assert {k: q.grey_prompt for k, q in reading.QUESTIONS.items() if q.grey_prompt} == GREY_KINDS
    assert all(q.grey == "greyed" and q.prompt == q.grey_prompt.removesuffix(".grey")
               for q in reading.QUESTIONS.values() if q.grey_prompt)
    assert all(q.grey is None for q in reading.QUESTIONS.values() if not q.grey_prompt)
    assert all(".grey" not in q.prompt for q in reading.QUESTIONS.values())
    assert all(".grey" not in reading.region(k).prompt for k in GREY_KINDS if k != "checklist")
    # the carousel's second grey wording: carousel.v2 word for word, and named by no kind (measured beside the first)
    was, second = vlm.PROMPTS["carousel.v2"], vlm.PROMPTS["carousel.v2.grey2"]
    assert second.startswith(was[:was.rfind(json_line)]) and second.endswith(
        json_line + '{"selected": "<the orange line>", "greyed": true or false}') and "copy nothing" in second
    assert "carousel.v2.grey2" not in {q.grey_prompt for q in reading.QUESTIONS.values()}


def test_greyed_of_takes_a_true_or_false_and_only_where_something_was_read():
    q, box = reading.QUESTIONS["list"], reading.QUESTIONS["checklist"]
    assert reading.greyed_of({"selected": "Movie", "greyed": True}, q) is True
    assert reading.greyed_of({"selected": "Movie", "greyed": False}, q) is False
    assert reading.greyed_of({"selected": "Movie", "greyed": "True"}, q) is True
    assert reading.greyed_of({"selected": "Movie", "greyed": " false "}, q) is False
    assert reading.greyed_of({"selected": 5, "greyed": True}, q) is True           # a number read is a reading
    for answer in ({"selected": "Movie"}, {"selected": "Movie", "greyed": "maybe"}, {"selected": "Movie", "greyed": 1},
                   {"selected": "Movie", "greyed": None}, {"selected": "none", "greyed": True},
                   {"selected": "", "greyed": True}, {"selected": None, "greyed": False},
                   {"selected": True, "greyed": True}, None, "greyed", {"_unparsed": "x"}):
        assert reading.greyed_of(answer, q) is None, answer
    assert reading.greyed_of({"selected": "Movie", "greyed": True}, reading.QUESTIONS["scale"]) is None   # asks none
    boxes = {"boxes": [{"label": "Movie", "ticked": True, "greyed": True}, {"label": "Still", "greyed": False}]}
    assert reading.greyed_of(boxes, box, "Movie") is True and reading.greyed_of(boxes, box, "Still") is False
    assert reading.greyed_of(boxes, box, "Cinema") is None and reading.greyed_of(boxes, box) is None
    two = {"boxes": [{"label": "Movie", "greyed": True}, {"label": "Movie", "greyed": False}]}
    assert reading.greyed_of(two, box, "Movie") is None and reading.greyed_of({"boxes": "x"}, box, "Movie") is None


def test_greyed_asks_a_grey_question_for_its_grey_alone():
    """proving/greyed.py, the one caller outside the reading modules that names QUESTIONS: it asks a carousel's ".grey"
    question and a list's whole-list question, and reads their grey (greyed_of, Flags.flag), never an option by them
    (no reading.read, reading.region, with_options or choice_of), of the second reader alone (role "second", never
    "third")."""
    text = (ROOT / "kit" / "proving" / "greyed.py").read_text(encoding="utf-8")
    assert not re.search(r"reading\.(read|region|choice_of|agree|tally|outcome)\(|with_options|ask_named_reader", text)
    assert not re.search(r"role\s*=\s*[\"']third|ask_role\(", text)
    from proving import greyed
    # a carousel's lit option: its ".grey" question; a list's, side list's and choice submenu's: the whole list (entries.v2)
    assert {k: reading.QUESTIONS[v].grey_prompt for k, v in greyed.ASKED.items()} == {"dialog": "carousel.v2.grey"}
    assert {"list", "sidelist", "submenu"} == greyed.LISTS and not greyed.LISTS & set(greyed.ASKED)
    assert greyed.ENTRIES == "entries.v2" and greyed.ENTRIES in vlm.PROMPTS
    assert "grey_prompt" in text and not re.search(r"\.prompt\b", text)      # never the kind's own question


def test_the_options_are_handed_to_the_reader_before_its_json_line():
    from camkit import vlm
    q = vlm.with_options(vlm.PROMPTS["lit.v2"], ["Off", f"Add Rating ({STAR})"])
    assert q.index("one of these") < q.index("Reply with JSON only") and f'"Add Rating ({STAR})"' in q
    assert q.startswith(vlm.PROMPTS["lit.v2"].split("Reply with JSON")[0])
    boxes = vlm.with_options(vlm.PROMPTS["fields.v2"], {"box 1": ["5", "6"], "box 2": []})
    assert 'The box 1 should be one of these: "5", "6".' in boxes and "box 2" not in boxes


def test_note_takes_ocr_alone_whatever_its_doubts(eyes):
    f = eyes.frame("00013_down.png")
    eyes.see(f, f"120{CYR_ER}", box=CAROUSEL.box)
    eyes.answer("option", {"selected": "120p"})
    r = reading.read(f, CAROUSEL, "label", "note")
    assert (r.text, r.by, r.refused, eyes.asked) == ("120p", "ocr", "", [])


def test_a_guard_refuses_a_doubt_without_the_readers_answer_and_a_lone_reader(eyes):
    """A guard keeps every eye's reading for its own judgement (texts, the raw beside the canonical) and refuses what
    no eye can read, a doubt the reader does not answer, and a lone reader's reading unless a second, independent
    vote names the same; a vote that settles a disagreement never takes away a refusal of the guard's own."""
    bar, row = (140, 212, 560, 252), (150, 215, 400, 250)
    f = eyes.frame("00014_down.png", bar=bar)                          # OCR reads nothing in the bar
    eyes.answer("menu", {"rows": [{"label": "Format", "highlighted": True}, {"label": "Movie", "highlighted": False}]})
    r = reading.read(f, reading.LIT_ROW, "label", "guard")
    assert (r.by, r.refused, r.texts(), eyes.asked) == ("reader", "one reader's reading never clears a guard alone",
                                                        ["Format"], ["menu"])
    assert safety.never_open(r.texts()[0])                 # the caller's guard still judges what was read
    eyes.second = "rapidocr"
    g = eyes.frame("00023_down.png", bar=bar)
    eyes.see(g, "Format", box=row, eng="rapidocr")
    s = reading.read(g, reading.LIT_ROW, "label", "guard")
    assert (s.by, s.refused, s.agreed) == ("votes", "", ["ocr2", "reader"]) and "Format" in s.texts()
    eyes.answer("menu", {"rows": []})
    eyes.second = None
    n = reading.read(eyes.frame("00015_down.png", bar=bar), reading.LIT_ROW, "label", "guard")
    assert (n.refused, n.texts()) == ("nothing could be read there: a guard cannot judge it", [])
    eyes.second = "rapidocr"
    h = eyes.frame("00016_down.png", bar=bar)
    eyes.see(h, f"F{CYR_O}rmat", box=row)
    eyes.see(h, "Format", box=row, eng="rapidocr")
    k = reading.read(h, reading.LIT_ROW, "label", "guard")
    assert k.refused.startswith("reader needed: lookalike: CYRILLIC SMALL LETTER O") and k.choice is None
    assert k.texts() == [f"F{CYR_O}rmat", "Format"] and k.raw["ocr2"] == "Format"



def test_a_guard_refuses_any_two_eyes_that_read_differently_and_no_vote_settles_it(eyes):
    """A third vote never outvotes a refusal: OCR reads "Format" (with a Cyrillic o), the reader and the second OCR
    engine "Movie". Two of three name Movie, and the guard still refuses: it may only add refusals, and every reading
    goes to its own judgement. Nor does a guard ask the third reader for anything but a lone reader's reading."""
    bar, row = (140, 212, 560, 252), (150, 215, 400, 250)
    eyes.second = "rapidocr"
    eyes.models["third"] = "other-model"
    eyes.answer("menu", {"rows": [{"label": "Movie", "highlighted": True}]})
    f = eyes.frame("00060_down.png", bar=bar)
    eyes.see(f, f"F{CYR_O}rmat", box=row)
    eyes.see(f, "Movie", box=row, eng="rapidocr")
    r = reading.read(f, reading.LIT_ROW, "label", "guard")
    assert r.refused.startswith(reading.DISAGREE) and (r.choice, r.agreed) == (None, [])
    assert r.texts() == [f"F{CYR_O}rmat", "Format", "Movie"] and safety.never_open(r.texts()[0])
    assert not any(a.startswith("third") for a in eyes.asked)


def test_a_guard_is_never_read_again_for_a_better_answer_and_every_frames_reading_is_kept(eyes):
    """With fresh frames to spare, a guard refuses on the frame that read apart: a later frame read plainly would drop
    the never-open reading it saw. Whatever the stakes, every frame's readings stay for the judging (texts)."""
    bar, row = (140, 212, 560, 252), (150, 215, 400, 250)
    eyes.answer("menu", {"rows": [{"label": "Movie", "highlighted": True}]})
    eyes.answer("option", {"selected": "Movie"})
    frames = [eyes.frame(f"0007{n}_down.png", bar=bar) for n in range(4)]
    for f, said in zip(frames, (f"F{CYR_O}rmat", "Movie") * 2, strict=True):
        eyes.see(f, said, box=row)
    grab = iter(frames).__next__
    r = reading.read(grab, reading.LIT_ROW, "label", "guard", fresh=1)
    assert r.refused.startswith(reading.DISAGREE) and r.frame == "00070_down.png" and "Format" in r.texts()
    assert grab() is frames[1]                             # the guard grabbed no fresh frame
    p = reading.read(iter(frames[2:]).__next__, reading.LIT, "label", "proof", choices=["Format", "Movie"], fresh=1)
    assert (p.text, p.by, p.frame) == ("Movie", "both", "00073_down.png")
    assert f"F{CYR_O}rmat" in p.texts() and "Format" in p.texts()        # frame 1's reading kept

def test_a_refused_reading_never_names_an_option(eyes):
    """A caller that looked at .choice first must find none on a refused reading, whatever refused it."""
    labels = ["Lo", "Mid", "Hi"]
    eyes.answer("option", {"selected": "Hi"})
    cases = []
    f = eyes.frame("00030_down.png")
    eyes.see(f, "Lo", box=CAROUSEL.box)
    cases.append(reading.read(f, CAROUSEL, "label", "proof", choices=labels))          # readers apart
    cases.append(reading.read(eyes.frame("00031_down.png"), CAROUSEL, "label", "press", choices=labels))   # lone
    eyes.answer("option", urllib.error.URLError("refused"))
    g = eyes.frame("00032_down.png")
    eyes.see(g, "Hi", box=CAROUSEL.box)
    cases.append(reading.read(g, CAROUSEL, "label", "find", choices=labels))           # reader needed
    cases.append(reading.read(g, CAROUSEL, "label", "guard", choices=labels))          # a guard's reader needed
    assert all(c.refused and c.choice is None and c.agreed == [] for c in cases), [c.refused for c in cases]


def test_read_takes_only_the_stakes_and_kinds_it_knows(eyes):
    f = eyes.frame("00017_down.png")
    with pytest.raises(ValueError):
        reading.read(f, CAROUSEL, "label", "maybe")
    with pytest.raises(ValueError):
        reading.read(f, CAROUSEL, "word", "find")


# ---------------------------------------------------------------------------------------------- who reads by themselves

# Modules that read the screen by themselves: OCR (camkit.ocr.read, runner.read_frames) or a reader (camkit.vlm.ask_role,
# proving.screens.ask_second, a reader built by camkit.vlm.make_reader) called directly, not through camkit.reading. A
# module moved onto camkit.reading leaves this list, and none joins it: it only gets shorter (docs/decisions/0022).
READ_BY_THEMSELVES = [
    "kit/camkit/live.py", "kit/crawl_run.py", "kit/drive.py", "kit/help_reads.py", "kit/help_run.py",
    "kit/page_model.py", "kit/pass1_labels.py",
    "kit/provers/afreg_run.py", "kit/provers/boxes_run.py", "kit/provers/bracket_run.py",
    "kit/provers/customshoot_run.py", "kit/provers/filter_run.py", "kit/provers/grid_run.py",
    "kit/provers/mode_switch.py", "kit/provers/mymenu_run.py", "kit/provers/orient_run.py",
    "kit/provers/pp_reset_run.py", "kit/provers/scale_run.py", "kit/provers/shootmode_run.py",
    "kit/proving/checklists.py", "kit/proving/fields.py", "kit/proving/looks.py", "kit/proving/nav.py",
    "kit/proving/options.py", "kit/proving/screens.py", "kit/proving/sidelists.py", "kit/proving/tables.py",
    "kit/proving/wbgrid.py", "kit/runner.py", "kit/table_walk.py", "kit/tiebreak.py", "kit/tools/hdmi_watch.py",
    "kit/tools/help_extras.py", "kit/tools/ocr_compare.py", "kit/tools/reread_proofs.py", "kit/tools/selftest.py",
]
SEAMS = {"kit/camkit/ocr.py", "kit/camkit/vlm.py", "kit/camkit/reading.py"}
DIRECT = re.compile(r"\bocr\.read\(|\bask_role\(|\bask_second\(|\bmake_reader\(|\bread_frames\(")


def test_the_modules_that_read_the_screen_by_themselves_only_get_fewer():
    found = {p.relative_to(ROOT).as_posix() for p in (ROOT / "kit").rglob("*.py")
             if "tests" not in p.parts and "__pycache__" not in p.parts}
    found = sorted(p for p in found - SEAMS if DIRECT.search((ROOT / p).read_text(encoding="utf-8")))
    new, gone = sorted(set(found) - set(READ_BY_THEMSELVES)), sorted(set(READ_BY_THEMSELVES) - set(found))
    assert not new, f"these read the screen by themselves: read it through camkit.reading.read instead: {new}"
    assert not gone, f"these no longer read the screen by themselves: take them off READ_BY_THEMSELVES: {gone}"


# ---------------------------------------------------------------------------------------------- kit/tools/reader_census.py

def census_run(tmp_path) -> Path:
    """A made-up camera's run root with one run: proofs (made-up labels, one reading glued to a made-up owner's word)
    and a page model whose rows carry values, one row read apart by OCR and the reader and settled by the second OCR
    engine."""
    root = tmp_path / "TEST-CAM_fw9.99"
    run = root / "kit2_pass2"
    (run / "shots").mkdir(parents=True)
    proofs = [
        {"path": ["White Balance"], "kind": "dialog", "index": 0, "label": "C.Temp./Filter",
         "shown": f"{CYR_ES_CAP}.Temp./Filter", "vlm": "C.Temp./Filter", "chosen_frame": "00001.png"},
        {"path": ["White Balance"], "kind": "dialog", "index": 1, "label": "Auto", "shown": "Auto Mode",
         "chosen_frame": "00002.png"},
        {"path": ["Black Level"], "kind": "sidelist", "index": 0, "label": "-15", "shown": "", "chosen_frame": "00003.png"},
        {"path": ["Black Level"], "kind": "sidelist", "index": 1, "label": "+15", "shown": "+15", "chosen_frame": "00004.png"},
        {"path": ["Recog. Target"], "kind": "checklist", "index": 0, "label": "Eye", "chosen_frame": "00005.png"},
        {"path": ["Ownerish"], "kind": "list", "index": 0, "label": "Zqx Option", "shown": "Zqx Secretvalue",
         "vlm": "Zqx Option", "chosen_frame": "00006.png"},
    ]
    (run / "proofs.jsonl").write_text("".join(json.dumps(p) + "\n" for p in proofs), encoding="utf-8")
    (run / "readings.jsonl").write_text(json.dumps({"frame": "00003.png", "reading": "-15"}) + "\n", encoding="utf-8")
    pages = [{"page": "1/3", "rows": [
        {"label": "Format", "readings": {"label": {"ocr": f"F{CYR_O}rmat", "vllm": "Format"}, "value": {"ocr": "OWNERVALUE"}}},
        {"label": "Drive Mode", "readings": {"label": {"ocr": "Drive Mode"}, "value": {"ocr": "OWNERVALUE"}}},
        {"label": "Shutter Type", "readings": {"label": {"ocr": "Shutter Tape", "ocr2": "Shutter Type",
                                                         "vllm": "Shutter Type"}}}]}]
    (run / "model.json").write_text(json.dumps(pages), encoding="utf-8")
    return root


def files_of(top: Path) -> dict:
    return {p: (p.stat().st_size, p.stat().st_mtime_ns) for p in top.rglob("*")}


def test_the_census_judges_each_box_of_a_number_entry_proof_apart():
    """kit/proving/fields.py keeps a number-entry screen's boxes as one reading joined by " | ", as its label: the
    census judges each box against that box's values on the row, never the joined text, whose bars the thin-stroke
    rule would read as ones."""
    import reader_census
    line = {"kind": "fields", "label": "5 | 6 | 0", "shown": "5 | 8 | 0"}
    rows = ["4 | 6 | 0", "5 | 6 | 0", "5 | 7 | 0"]
    assert reader_census.boxes_of(line, line["shown"], None, None, rows) == [
        ("5", "5", None, None, ["4", "5"]), ("8", "6", None, None, ["6", "7"]), ("0", "0", None, None, ["0"])]
    assert reader_census.boxes_of({"kind": "list", "label": "Off"}, "Off", "Off", None, ["Off", "On"]) == [
        ("Off", "Off", "Off", None, ["Off", "On"])]


def test_the_census_counts_without_a_reader_and_prints_no_reading(tmp_path, capsys):
    import reader_census
    root = census_run(tmp_path)
    before = files_of(root)
    assert reader_census.main([str(root), "--json"]) == 0
    out = capsys.readouterr().out
    got = json.loads(out)
    p, m = got["proofs"], got["menus"]
    assert got["runs"] == 1 and p["counts"]["proof lines"] == 6 and p["counts"]["no OCR reading kept"] == 1
    assert p["counts"]["read"] == 5 and p["readers"] == {"own": 2, "none": 2, "readings.jsonl": 1}
    assert p["doubts"] == {"no option": 2, "lookalike": 1, "empty": 1, "short": 1}
    assert p["letters"] == {"lookalike: CYRILLIC CAPITAL LETTER ES": 1}
    assert p["outcomes"] == {"reader needed": 2, "stands on both": 1, "stands on one reader": 1, "ocr names no option": 1}
    assert p["counts"]["extra reader calls"] == 2 and "with a second OCR engine's reading" not in p["counts"]
    assert p["third vote"] == {"apart, no second OCR engine's reading kept": 1}
    assert m["counts"]["read"] == 3 and m["sites"]["menu row"] == {"read": 3, "plain": 1, "doubtful": 2}
    assert m["third vote"] == {"apart, settled by the second OCR engine: names the label": 1}
    assert reader_census.main([str(root / "kit2_pass2")]) == 0
    text = capsys.readouterr().out
    assert "no proof line keeps a second OCR engine's reading" in text
    for said in ("Secretvalue", "OWNERVALUE", "Zqx", "Temp", "Format", "Black Level", "Shutter"):
        assert said not in out and said not in text, said
    assert files_of(root) == before                        # the runs are only read


def test_the_census_asks_the_reader_only_when_told_and_keeps_no_answer_in_the_runs(tmp_path, eyes, monkeypatch, capsys):
    import numpy as np
    import reader_census
    from camkit import vlm
    from PIL import Image
    root = census_run(tmp_path)
    Image.fromarray(np.full((480, 640, 3), 90, np.uint8)).save(root / "kit2_pass2" / "shots" / "00004.png")
    monkeypatch.setattr(vlm, "config", lambda: {"readers": [{"name": "fake reader", "url": "http://127.0.0.1:9/v1",
                                                              "model": "m"}]})
    monkeypatch.setattr(vlm, "CACHE", None)
    # what the kit says on the way (a reader standing in) must not reach the JSON on standard output
    eyes.answer("option", lambda image: print("reader 'fake' does not answer: 'other' stands in") or {"selected": "+15"})
    before = files_of(root)
    assert reader_census.main([str(root), "--json"]) == 0 and eyes.asked == []
    capsys.readouterr()
    assert reader_census.main([str(root), "--json", "--ask", "--cache", str(tmp_path / "answers")]) == 0
    said = capsys.readouterr()
    got = json.loads(said.out)
    assert "stands in" in said.err and eyes.asked == ["option"] and got["asked"] == {"frames": 1, "answered": 1}
    assert got["proofs"]["readers"]["asked"] == 1 and Path(vlm.CACHE) == tmp_path / "answers"
    assert files_of(root) == before
    with pytest.raises(SystemExit):
        reader_census.main([str(root), "--limit", "3"])


# ---------------------------------------------------------------------------------------------- reader_census.py --questions

Q_ANSWERS = {
    # frame: (a marker the options question holds and the decoy question leaves out, {question: the fake's answer})
    "00001.png": ('"Zqx Alpha"', {"option": {"selected": "Zqx Alpha"}, "new": {"selected": "Zqx Alpha"},
                                  "decoy": {"selected": "Zqx Beta"}}),
    "00002.png": ('"Zqx Beta"', {"option": {"selected": "Mode"}, "new": {"selected": "Zqx Beta"}}),
    "00003.png": ('"Zqx Gamma"', {"option": {"selected": "Zqx Beta"}, "new": {"selected": "Zqx Gamma"}}),
    "00004.png": ('"5"', {"option": {"selected": "Minimum"}, "fields": {"fields": ["5", "6"], "active": 0},
                          "new": {"fields": ["5", "6"], "active": 0}, "decoy": {"fields": ["7", "6"], "active": 0}}),
    "00005.png": ('"7"', {"option": {"selected": "7"}, "fields": {"fields": ["7", "6"], "active": 0},
                          "new": {"fields": ["7 sec", "6"], "active": 0}}),
    "00006.png": ('"A7"', {"option": {"selected": "Auto"}, "new": {"A-B": "A7", "G-M": "0"}}),
    "00007.png": ('"B7"', {"option": {"selected": "Auto"}, "new": {"A-B": "B 7", "G-M": "0"}}),
    "00008.png": ("", {"option": {"selected": "Enter"},
                       "new": {"boxes": [{"label": "Zqx One", "ticked": False}, {"label": "Zqx Two", "ticked": True}]}}),
}


def questions_run(tmp_path) -> Path:
    """A made-up camera's run root with proofs of four kinds (made-up labels), a picture of its own for each frame and
    one black frame."""
    import numpy as np
    from PIL import Image
    root = tmp_path / "TEST-CAM_fw9.99"
    run = root / "kit2_pass2"
    (run / "shots").mkdir(parents=True)
    proofs = [
        {"path": ["Zqx Mode"], "kind": "list", "label": "Zqx Alpha", "shown": "Zqx Alpha", "vlm": "Zqx Alpha",
         "chosen_frame": "00001.png"},
        {"path": ["Zqx Mode"], "kind": "list", "label": "Zqx Beta", "shown": "Zqx Beta", "vlm": "Mode",
         "chosen_frame": "00002.png"},
        {"path": ["Zqx Mode"], "kind": "list", "label": "Zqx Gamma", "shown": "Zqx Gamma", "chosen_frame": "00003.png"},
        {"path": ["Zqx Mode"], "kind": "list", "label": "Zqx Delta", "shown": "", "chosen_frame": "00009.png"},
        {"path": ["Zqx Level"], "kind": "fields", "label": "5 | 6", "shown": "5 | 6", "value": "5", "vlm": "Minimum",
         "chosen_frame": "00004.png"},
        {"path": ["Zqx Level"], "kind": "fields", "label": "7 | 6", "shown": "7 | 6", "value": "7",
         "chosen_frame": "00005.png"},
        {"path": ["White Balance"], "kind": "wbgrid", "option": "grid 0", "axis": "A-B", "label": "Auto A-B -7000",
         "value": -7000, "vlm": "Auto", "chosen_frame": "00006.png"},
        {"path": ["White Balance"], "kind": "wbgrid", "option": "grid 0", "axis": "A-B", "label": "Auto A-B 7000",
         "value": 7000, "chosen_frame": "00007.png"},
        {"path": ["Zqx Set"], "kind": "checklist", "label": "Zqx Two", "vlm": "Enter", "chosen_frame": "00008.png",
         "boxes": [{"box": 0, "label": "Zqx One", "ticked": False}, {"box": 1, "label": "Zqx Two", "ticked": True}]},
    ]
    (run / "proofs.jsonl").write_text("".join(json.dumps(p) + "\n" for p in proofs), encoding="utf-8")
    for n in range(1, 10):
        level = 0 if n == 9 else 60 + n
        Image.fromarray(np.full((480, 640, 3), level, np.uint8)).save(run / "shots" / f"{n:05d}.png")
    return root


class QuestionsReader:
    """A reader faked for the census's --questions: its answer by the frame and the question (Q_ANSWERS)."""

    def __init__(self, shots: Path, asked: list):
        self.by_bytes = {p.read_bytes(): p.name for p in shots.glob("*.png")}
        self.asked = asked

    def answer(self, image: bytes, prompt: str, waits=None):
        from camkit import vlm
        name = self.by_bytes[image]
        marker, said = Q_ANSWERS[name]
        which = ("option" if prompt == vlm.PROMPTS["option"] else "fields" if prompt == vlm.PROMPTS["fields"]
                 else "decoy" if "one of these" in prompt and marker not in prompt and "decoy" in said else "new")
        self.asked.append((name, which))
        return said.get(which) or said["new"]


def test_the_census_measures_each_kinds_questions_against_the_option_proved(tmp_path, monkeypatch, capsys):
    import reader_census
    from camkit import vlm
    root = questions_run(tmp_path)
    asked = []
    monkeypatch.setattr(vlm, "config", lambda: {"readers": [{"name": "fake", "url": "http://127.0.0.1:9/v1",
                                                              "model": "m", "parallel": 2}]})
    monkeypatch.setattr(vlm, "CACHE", None)
    monkeypatch.setattr(vlm, "make_reader", lambda cfg, **kw: QuestionsReader(root / "kit2_pass2" / "shots", asked))
    before = files_of(root)
    answers = tmp_path / "answers"
    assert reader_census.main([str(root), "--questions", "--json", "--cache", str(answers)]) == 0
    got = json.loads(capsys.readouterr().out)
    s = got["scores"]
    assert got["readers"] == ["fake"] and got["black frames left out"] == 1
    assert s["list"]["old: option"]["fake"] == {"right": 1, "no option": 1, "another option": 1}
    assert s["list"]["new"]["fake"] == {"right": 3} and s["list"]["new + options"]["fake"] == {"right": 3}
    assert s["list"]["new + decoy"]["fake"] == {"right": 2, "another option": 1}     # the list's pick: a wrong one
    # a number-entry screen: the box the proof changed, which its file proved (the others are as the run planned them)
    assert s["number field"]["old: option"]["fake"] == {"no option": 1, "right": 1}
    assert s["number field"]["old: fields"]["fake"] == {"right": 2} == s["number field"]["new"]["fake"]
    assert s["number field"]["new + decoy"]["fake"] == {"right": 1, "another option": 1}
    assert s["wb grid"]["old: option"]["fake"] == {"no option": 2} and s["wb grid"]["new"]["fake"] == {"right": 2}
    assert s["checklist"]["old: option"]["fake"] == {"no option": 1} and s["checklist"]["new"]["fake"] == {"right": 1}
    assert got["sampled"]["list"] == {"frames": 3, "items": 3, "agreed": 1, "apart": 1, "none": 1}
    assert got["asked"]["fake"]["asked"] == len(asked) and "00009.png" not in {n for n, _ in asked}
    assert files_of(root) == before and any(answers.iterdir())          # the runs only read, the answers kept apart
    asked.clear()
    assert reader_census.main([str(root), "--questions", "--minutes", "0", "--cache", str(answers)]) == 0
    text = capsys.readouterr().out
    assert asked == [] and "from a cache" in text                      # --minutes 0: the caches alone
    for said in ("Zqx", "Minimum", "Auto", "Enter", "00001", ".png"):
        assert said not in text, said
    with pytest.raises(SystemExit):
        reader_census.main([str(root), "--questions", "--reader", "nobody"])
    with pytest.raises(SystemExit):
        reader_census.main([str(root), "--questions", "--kinds", "no such kind"])
    with pytest.raises(SystemExit):
        reader_census.main([str(root), "--reader", "fake"])                # --reader goes with --questions


def grey_run(tmp_path) -> Path:
    """A made-up camera's run root for the census's grey variant: a list row whose options' lines say, needing no
    person, applied (white), refused "not available" (grey), greyed as drawn (grey), applied though its pixels say grey
    (the sources disagree) and nothing but its pixels (white); a carousel row with one option refused and one applied;
    a checklist proof (no truth)."""
    import numpy as np
    from PIL import Image
    root = tmp_path / "TEST-CAM_fw9.99"
    run = root / "kit2_pass2"
    (run / "shots").mkdir(parents=True)
    took = [{"key": "global:0x0101", "before": 0, "after": 1}]
    refused = {"text": "This operation or setting not available as follows Zqx Gamma OK", "frame": "x.png"}
    lines = [
        {"path": ["Zqx Mode"], "kind": "list", "label": "Zqx Alpha", "shown": "Zqx Alpha", "chosen_frame": "00001.png",
         "applied": True, "changes": took, "notice": None},
        {"path": ["Zqx Mode"], "kind": "list", "label": "Zqx Beta", "shown": "Zqx Beta", "chosen_frame": "00002.png",
         "applied": False, "changes": [], "notice": refused},
        {"path": ["Zqx Mode"], "kind": "list", "label": "Zqx Gamma", "shown": "Zqx Gamma", "chosen_frame": "00003.png",
         "applied": False, "changes": [], "notice": None, "dat": None, "greyed": "drawn", "greyed_by": "pixels"},
        {"path": ["Zqx Mode"], "kind": "list", "label": "Zqx Delta", "shown": "Zqx Delta", "chosen_frame": "00004.png",
         "applied": True, "changes": took, "notice": None},
        {"path": ["Zqx Mode"], "kind": "list", "label": "Zqx Omega", "shown": "Zqx Omega", "chosen_frame": "00005.png"},
        {"path": ["Zqx Drive"], "kind": "dialog", "label": "Zqx Slow", "shown": "Zqx Slow", "chosen_frame": "00006.png",
         "applied": False, "changes": [], "notice": refused},
        {"path": ["Zqx Drive"], "kind": "dialog", "label": "Zqx Fast", "shown": "Zqx Fast", "chosen_frame": "00007.png",
         "applied": True, "changes": took, "notice": None},
        {"path": ["Zqx Set"], "kind": "checklist", "label": "Zqx One", "chosen_frame": "00008.png",
         "boxes": [{"box": 0, "label": "Zqx One", "ticked": True}, {"box": 1, "label": "Zqx Two", "ticked": False}]},
    ]
    (run / "proofs.jsonl").write_text("".join(json.dumps(x) + "\n" for x in lines), encoding="utf-8")
    for n in range(1, 9):
        Image.fromarray(np.full((480, 640, 3), 60 + n, np.uint8)).save(run / "shots" / f"{n:05d}.png")
    return root


# the pixels' measure the made-up frames are given (proving.screens.drawn_grey's, on a list's frames): Delta's says grey
# though the camera applied it, Omega's white, Alpha's in between (no truth of its own, the line's stands)
GREY_LEVELS = {"00001.png": 170.0, "00002.png": 120.0, "00003.png": None, "00004.png": 118.0, "00005.png": 230.0}
# each frame's answers by question: grey (drawn grey), white, or the reader's slip
GREY_SAID = {"00001.png": ("Zqx Alpha", False), "00002.png": ("Zqx Beta", True), "00003.png": ("Zqx Gamma", False),
             "00004.png": ("Zqx Delta", True), "00005.png": ("Zqx Omega", True), "00006.png": ("Zqx Slow", True),
             "00007.png": ("Zqx Fast", False), "00008.png": ("Zqx One", False)}


class GreyReader:
    """A reader faked for the grey variant: each question's answer by its key (camkit.vlm.PROMPTS); the ".grey" ones
    answer the frame's grey (GREY_SAID), but option.grey, which reads Beta as another option (its wording costing the
    reading); the questions they were made from answer the text alone."""

    def __init__(self, shots: Path, asked: list):
        self.by_bytes = {p.read_bytes(): p.name for p in shots.glob("*.png")}
        self.asked = asked

    def answer(self, image: bytes, prompt: str, waits=None):
        from camkit import vlm
        name = self.by_bytes[image]
        key = next(k for k, v in vlm.PROMPTS.items() if v == prompt)
        self.asked.append((name, key))
        label, grey = GREY_SAID[name]
        if key.startswith("checklist"):
            return {"boxes": [{"label": "Zqx One", "ticked": True, **({"greyed": grey} if ".grey" in key else {})}]}
        if key == "option.grey" and name == "00002.png":
            return {"selected": "Zqx Alpha", "greyed": True}
        return {"selected": label, **({"greyed": grey} if ".grey" in key else {})}


def test_the_census_judges_the_grey_questions_against_a_truth_that_needs_no_person(tmp_path, monkeypatch, capsys):
    """--variants grey: the list's frames drawn grey (Beta refused, Gamma greyed as drawn) and drawn white (Alpha
    applied, Omega's pixels), Delta left out (applied, its pixels grey), the carousel's by its lines alone, the
    checklist with no truth; each ".grey" question's grey judged right, wrong or no answer, grey and white apart, and
    the text of each question beside the one it was made from on the same frames."""
    import reader_census as rc
    root = grey_run(tmp_path)
    asked = []
    census_config(monkeypatch, GreyReader(root / "kit2_pass2" / "shots", asked))
    monkeypatch.setattr(rc, "pixel_level", lambda frame: GREY_LEVELS.get(frame.name))
    # the carousel's lit icon: Slow's dim (grey), Fast's in between (cannot tell)
    monkeypatch.setattr(rc, "icon_level", lambda frame: {"00006.png": (True, 110.0)}.get(frame.name, (None, 170.0)))
    before = files_of(root)
    assert rc.main([str(root), "--questions", "--json", "--variants", "grey", "--cache", str(tmp_path / "answers")]) == 0
    got = json.loads(capsys.readouterr().out)
    g = got["grey"]
    assert g["truth"]["list"] == {"frames": 5, "grey": 2, "white": 2, "sources disagree": 1, "grey by refused": 1,
                                  "grey by pixels": 1, "grey by drawn": 1, "white by applied": 1, "white by pixels": 1}
    assert g["truth"]["carousel"] == {"frames": 2, "grey": 1, "white": 1, "grey by refused": 1, "white by applied": 1,
                                      "icon on grey: grey": 1, "icon on grey: lowest": 110, "icon on grey: highest": 110,
                                      "icon on white: cannot tell": 1, "icon on white: lowest": 170,
                                      "icon on white: highest": 170}
    assert g["truth"]["checklist"] == {"frames": 1, "no truth": 1} and "checklist" not in g["scores"]
    assert g["sampled"] == {"list": {"grey": 2, "white": 2}, "carousel": {"grey": 1, "white": 1}}
    lit = g["scores"]["list"]
    assert set(lit) == {"lit.v2", "lit.v2.grey", "option", "option.grey"}
    assert lit["lit.v2"]["fake"]["text"] == {"right": 4} and "grey" not in lit["lit.v2"]["fake"]
    # Gamma answered white where it is drawn grey; Omega grey where it is white
    assert lit["lit.v2.grey"]["fake"]["grey"] == {"grey: right": 1, "grey: wrong": 1, "white: right": 1,
                                                  "white: wrong": 1}
    assert lit["lit.v2.grey"]["fake"]["text"] == {"right": 4}
    assert lit["option.grey"]["fake"]["text"] == {"right": 3, "another option": 1}     # the wording cost a reading
    assert lit["option.grey"]["fake"]["text, grey"] == {"right": 1, "another option": 1}
    car = g["scores"]["carousel"]
    assert set(car) == {"carousel.v2", "carousel.v2.grey", "carousel.v2.grey2", "option", "option.grey", "dialog",
                        "dialog.grey"}
    assert car["carousel.v2.grey"]["fake"]["grey"] == {"grey: right": 1, "white: right": 1}
    assert car["carousel.v2.grey2"]["fake"]["grey"] == {"grey: right": 1, "white: right": 1}   # beside the first
    assert car["dialog.grey"]["fake"]["grey"] == {"grey: right": 1, "white: right": 1}
    assert {k for _, k in asked} == {"lit.v2", "lit.v2.grey", "option", "option.grey", "carousel.v2",
                                     "carousel.v2.grey", "carousel.v2.grey2", "dialog", "dialog.grey"}
    assert "00004.png" not in {n for n, _ in asked} and "00008.png" not in {n for n, _ in asked}
    assert files_of(root) == before
    # the text form prints counts and rates alone: no label, reading or file name
    assert rc.main([str(root), "--questions", "--variants", "grey", "--minutes", "0",
                    "--cache", str(tmp_path / "answers")]) == 0
    text = capsys.readouterr().out
    assert "== grey:" in text and "lit.v2.grey" in text and "50.0% of 2" in text
    for said in ("Zqx", "00001", ".png"):
        assert said not in text, said


def test_a_lines_grey_and_the_pixels_make_the_truth_and_disagree_out():
    import reader_census as rc
    took = [{"key": "k", "before": 0, "after": 1}]
    assert rc.line_grey({"greyed": "drawn", "applied": False}) == {"drawn": True}
    for who in ("pixels", "both"):
        assert rc.line_grey({"greyed": "drawn", "greyed_by": who, "applied": False}) == {"drawn": True}
    # the reader alone told it grey: its own earlier answer is no truth to judge a reader by, the camera's refusal is
    assert rc.line_grey({"greyed": "drawn", "greyed_by": "reader", "applied": False}) == {}
    assert rc.line_grey({"greyed": "drawn", "greyed_by": "reader", "entered": "for its reason", "applied": False,
                         "notice": {"text": "This operation or setting not available as follows Gamma"}}) == \
        {"refused": True}
    assert rc.line_grey({"greyed": "drawn", "greyed_by": "a guess"}) == {}
    assert rc.line_grey({"notice": {"text": "... not available as follows Gamma"}, "applied": True}) == {"refused": True}
    assert rc.line_grey({"applied": True, "changes": took, "notice": None}) == {"applied": True}
    for r in ({"applied": True, "changes": [], "notice": None}, {"applied": True, "changes": took,
                                                                 "notice": {"text": "Saved."}}, {}):
        assert rc.line_grey(r) == {}, r

    def item(said):
        return rc.Item("list", Path("f.png"), "A", ["A"], extra={"line_grey": said} if said else {})
    assert rc.grey_truth(item({}), 120.0) == ("grey", ("pixels",), False)
    assert rc.grey_truth(item({}), 140.0) == ("grey", ("pixels",), False)
    assert rc.grey_truth(item({}), 141.0) == (None, (), False)              # within the margin: no truth
    assert rc.grey_truth(item({}), 199.0) == (None, (), False)
    assert rc.grey_truth(item({}), 200.0) == ("white", ("pixels",), False)
    assert rc.grey_truth(item({"refused": True}), 230.0) == (None, ("refused", "pixels"), True)
    assert rc.grey_truth(item({"applied": True}), None) == ("white", ("applied",), False)
    assert rc.grey_truth(item({"drawn": True, "refused": True}), 125.0) == ("grey", ("drawn", "refused", "pixels"),
                                                                            False)


# --------------------------------------------------- the census's whole-list question (variant "entries", 2026-11-19)

COLOR_MODE = ["Movie", "Still", "S-Cinetone", "Cinema", "Pro", "ITU709 Matrix", "Black & White", "S-Gamut3.Cine",
              "S-Gamut3", "BT.2020", "709"]


def color_lines(base: str, grey=(), white=(), drawn=(), frames=None) -> list:
    """Side-list proof lines of a made-up row like PP4's Color Mode: refused ("not available") for grey, applied for
    white, greyed as drawn (by the pixels) for drawn, each on a frame of its own."""
    took = [{"key": "global:0x073b", "before": 0, "after": 1}]
    refused = {"text": "This operation or setting not available as follows Gamma HLG OK", "frame": "x.png"}
    out = []
    for i, label in enumerate(COLOR_MODE):
        line = {"path": ["Picture Profile", "PP4", "Color Mode"], "kind": "sidelist", "index": i, "label": label,
                "shown": label, "chosen_frame": (frames or {}).get(label, f"{base[:5]}{i:02d}_down.png"), "base": base}
        if label in grey:
            line.update(applied=False, changes=[], notice=refused)
        elif label in white:
            line.update(applied=True, changes=took, notice=None)
        elif label in drawn:
            line.update(applied=False, changes=[], notice=None, dat=None, greyed="drawn", greyed_by="pixels")
        else:
            continue
        out.append(line)
    return out


def test_the_entries_truth_is_each_options_own_lines_in_the_same_state(tmp_path):
    """entry_items: a row's options told grey or white by its own lines with the same start file (the state), never by
    another state's; a label two lines of one state disagree on is no truth; each line's frame an item, lit on its
    own option."""
    import reader_census as rc
    run = tmp_path / "kit2_pass2"
    (run / "shots").mkdir(parents=True)
    hlg = color_lines("00100_base.DAT", grey=COLOR_MODE[:9], white=["709", "BT.2020"])
    movie = color_lines("00200_base.DAT", white=COLOR_MODE[:4], drawn=["709"])
    both = color_lines("00100_base.DAT", white=["Movie"], frames={"Movie": "00199_down.png"})   # disagrees with hlg
    for line in hlg + movie + both:
        (run / "shots" / line["chosen_frame"]).write_bytes(b"x")
    items = rc.entry_items(run, hlg + movie + both)
    assert {it.kind for it in items} == {"side list"} and len(items) == len(hlg) + len(movie) + len(both)
    first = next(it for it in items if it.frame.name == hlg[1]["chosen_frame"])
    assert first.extra["lit"] == "Still" and first.options[:3] == COLOR_MODE[:3]
    assert first.truth == {**dict.fromkeys(COLOR_MODE[1:9], "grey"), "709": "white", "BT.2020": "white"}   # no Movie
    other = next(it for it in items if it.frame.name == movie[0]["chosen_frame"])
    assert other.truth == {**dict.fromkeys(COLOR_MODE[:4], "white"), "709": "grey"}
    # every state here holds a grey option: up to 2 such frames and no white-only one; the same frames every time
    sampled = rc.entry_sample(items, 2)["side list"]
    assert len(sampled) == 2 and all("grey" in it.truth.values() for it in sampled)
    assert [it.frame for it in rc.entry_sample(items, 2)["side list"]] == [it.frame for it in sampled]
    white = [rc.Item("side list", Path(f"w{n}.png"), {"Movie": "white"}, COLOR_MODE) for n in range(3)]
    assert len(rc.entry_sample(items + white, 2)["side list"]) == 4
    assert rc.entry_sample(items, 2, usable=lambda f: False)["side list"] == []     # black frames left out


def test_the_entries_answer_is_judged_entry_by_entry_the_lit_one_apart():
    """entry_verdicts on a side list of six bands (Movie lit), the truth from its lines and its bands' pixels: each entry
    drawn and known counted right, wrong, no answer or not listed, the lit one apart; the list the reader gives against
    the one OCR names on the bands; the highlighted entry against the lit band; an entry whose sources disagree out."""
    import reader_census as rc
    it = rc.Item("side list", Path("f.png"), {**dict.fromkeys(COLOR_MODE[:9], "grey"), "709": "white"}, COLOR_MODE,
                 extra={"lit": "Movie", "expect": "label"})
    drawn = [(0, True, "grey"), (1, False, "grey"), (2, False, None), (3, False, "white"), (4, False, "grey"),
             (5, False, "grey")]                       # Cinema's band reads white where its line says grey: left out
    answer = {"entries": [{"label": "Movie", "greyed": False, "highlighted": True},
                          {"label": "Still", "greyed": True, "highlighted": False},
                          {"label": "S-Cinetone", "greyed": "true"}, {"label": "Cinema", "greyed": True},
                          {"label": "Pro", "greyed": "maybe"}]}                          # ITU709 Matrix not listed
    c = rc.entry_verdicts(answer, it, drawn)
    assert c == {"lit, grey: wrong": 1, "others, grey: right": 2, "others, grey: no answer": 1,
                 "others, grey: not listed": 1, "entries: sources disagree": 1, "lists: differ": 1,
                 "highlighted: right": 1, "frames: answer length differs": 1}     # 5 entries for 6 bands
    full = {"entries": [{"label": x, "greyed": True, "highlighted": x == "Still"} for x in COLOR_MODE[:6]]}
    c = rc.entry_verdicts(full, it, drawn)
    assert (c["lists: same"], c["highlighted: wrong"], c["lit, grey: right"]) == (1, 1, 1)
    assert rc.entry_verdicts({"entries": "x"}, it, drawn)["frames: no list in the answer"] == 1
    assert rc.entry_verdicts(rc.NOT_ASKED, it, drawn) == {"frames: not asked": 1}
    unread = rc.entry_verdicts(full, it, [(0, True, "grey"), (None, False, "grey")])
    assert unread["lists: screen unread"] == 1 and unread["lit, grey: right"] == 1
    # two bands OCR named alike are unread, and a lit band unread judges no highlight
    alike = rc.entry_verdicts(full, it, [(1, True, "grey"), (1, False, "grey"), (2, False, None)])
    assert alike == {"others, grey: right": 1, "lists: screen unread": 1, "highlighted: lit band unread": 1,
                     "frames: answer length differs": 1}


def side_frame(levels, lit: int):
    """A side list's frame as the a1 II draws it: six option bands from y 86, 51 px apart, the lit one on the orange
    bar, each band's letters at its level (~120 greyed, ~225 white)."""
    import numpy as np
    a = np.zeros((480, 640, 3), np.uint8)
    bands = []
    for j, level in enumerate(levels):
        t = 86 + 51 * j
        b = t + 47
        if j == lit:
            a[t:b, 303:595] = (170, 51, 0)
        for x in range(315, 465, 9):
            a[t + 12:b - 12, x - 1:x + 4] = 10
            a[t + 12:b - 12, x:x + 3] = level
        bands.append((t, b))
    return a, bands


def test_grey_rows_tells_each_band_of_a_side_list():
    """proving.screens.grey_rows: every band of the side list on show, top to bottom, the lit one marked, each by the
    lit option's rule; an empty band measures nothing; another screen gives none."""
    from types import SimpleNamespace

    from proving import screens as PS
    a, bands = side_frame([120, 225, 122, 230, 118, 226], lit=2)
    cam = SimpleNamespace(frame=SimpleNamespace(image=a), read=lambda: SimpleNamespace(kind="sidelist", bar=bands[2]))
    rows = PS.grey_rows(cam)
    assert [(t, lit, grey) for t, _, lit, grey, _ in rows] == [(86, False, True), (137, False, False), (188, True, True),
                                                               (239, False, False), (290, False, True),
                                                               (341, False, False)]
    a2, bands2 = side_frame([120, 225], lit=0)
    cam2 = SimpleNamespace(frame=SimpleNamespace(image=a2), read=lambda: SimpleNamespace(kind="sidelist", bar=bands2[0]))
    assert [g for *_, g, _ in PS.grey_rows(cam2)][:2] == [True, False] and all(
        lvl is None for *_, lvl in PS.grey_rows(cam2)[2:])
    assert PS.grey_rows(SimpleNamespace(frame=SimpleNamespace(image=a), read=lambda: SimpleNamespace(kind="dialog",
                                                                                                     bar=None))) == []


@pytest.mark.parametrize("name, greys", [
    ("260193_down.png", [True] * 6), ("260354_down.png", [True, True, True, True, False, False]),
    ("57253_down.png", [False, False, False, False, True, True]), ("14373_down.png", [False, True, False])])
def test_grey_rows_on_the_cameras_own_lists(name, greys):
    """PP4's Color Mode with Gamma on HLG (all six bands grey, then four grey and two white), PP10's in Movie mode (two
    grey at the bottom), Flash Sync Spd. Prty. with the electronic shutter (On grey between two white)."""
    from types import SimpleNamespace

    from camkit import paths, screen
    from camkit.frames import load
    from proving import screens as PS
    frame = paths.a1ii_root() / "kit2_pass2" / "shots" / name
    if not frame.exists():
        pytest.skip(f"{frame} not present")
    f = load(frame)
    s = screen.read(f)
    rows = [r for r in PS.grey_rows(SimpleNamespace(frame=f, read=lambda: s)) if r[4] is not None]
    assert [g for *_, g, _ in rows] == greys and sum(lit for _, _, lit, _, _ in rows) == 1


def test_the_census_measures_the_whole_list_question_entry_by_entry(tmp_path, monkeypatch, capsys):
    """--variants entries on a made-up run of a Color Mode side list: each sampled frame asked entries.v2 once, its
    bands (faked: entry_screen) joined to its row's lines, and the counts per reader, the lit entry apart."""
    import numpy as np
    import reader_census as rc
    from PIL import Image
    root = tmp_path / "TEST-CAM_fw9.99"
    run = root / "kit2_pass2"
    (run / "shots").mkdir(parents=True)
    lines = color_lines("00100_base.DAT", grey=COLOR_MODE[:9], white=["709", "BT.2020"])
    (run / "proofs.jsonl").write_text("".join(json.dumps(x) + "\n" for x in lines), encoding="utf-8")
    for n, line in enumerate(lines):
        Image.fromarray(np.full((480, 640, 3), 30 + n, np.uint8)).save(run / "shots" / line["chosen_frame"])
    lit_of = {x["chosen_frame"]: x["index"] for x in lines}

    def window(i):                               # six options drawn: the first six, or the last six for the lower ones
        return list(range(6)) if i < 6 else list(range(5, 11))

    def screen_of(frame, item, ocr_lines):
        i = lit_of[frame.name]
        return [(j, j == i, None) for j in window(i)]
    monkeypatch.setattr(rc, "entry_screen", screen_of)
    monkeypatch.setattr(reading, "_ocr_lines", lambda frame, eng=None: [])
    asked = []
    by_bytes = {(run / "shots" / x["chosen_frame"]).read_bytes(): x["index"] for x in lines}

    class Reader:
        def answer(self, image, prompt, waits=None):
            asked.append(prompt)
            i = by_bytes[image]
            # every option drawn named in order, the lit one highlighted, each grey as its lines say but Movie (a slip)
            return {"entries": [{"label": COLOR_MODE[j], "greyed": j < 9 and j != 0, "highlighted": j == i}
                                for j in window(i)]}
    census_config(monkeypatch, Reader())
    assert rc.main([str(root), "--questions", "--json", "--variants", "entries", "--cache", str(tmp_path / "a")]) == 0
    got = json.loads(capsys.readouterr().out)["entries"]
    assert got["question"] == "entries.v2" and set(asked) == {vlm.PROMPTS["entries.v2"]} and len(asked) == 11
    assert got["frames"]["side list"] == {"with grey": 11, "white only": 0, "no list drawn": 0}
    c = {k: v for k, v in got["scores"]["side list"]["fake"].items() if not k.startswith("seconds")}
    assert c == {"lit, grey: right": 8, "lit, grey: wrong": 1, "lit, white: right": 2, "others, grey: right": 42,
                 "others, grey: wrong": 5, "others, white: right": 8, "lists: same": 11, "highlighted: right": 11}
    # the two candidates for lists, on the same frames, judged the same way, beside entries.v2 (from the cache)
    asked.clear()
    assert rc.main([str(root), "--questions", "--json", "--variants", "entries,entries.radio,entries.compare",
                    "--cache", str(tmp_path / "a")]) == 0
    both = json.loads(capsys.readouterr().out)
    assert set(asked) == {rc.CANDIDATES["entries.radio.v3"], rc.CANDIDATES["entries.compare.v3"]} and len(asked) == 22
    for v, key in (("entries", "entries.v2"), ("entries.radio", "entries.radio.v3"),
                   ("entries.compare", "entries.compare.v3")):
        assert both[v]["question"] == key and {k: n for k, n in both[v]["scores"]["side list"]["fake"].items()
                                               if not k.startswith("seconds")} == c, v
    assert rc.main([str(root), "--questions", "--variants", "entries", "--minutes", "0", "--cache",
                    str(tmp_path / "a")]) == 0
    text = capsys.readouterr().out
    assert "== entries:" in text and "Movie" not in text and ".png" not in text


def test_the_census_judges_each_answer_by_its_kind_of_screen():
    import reader_census as rc
    assert [rc.number_of(t) for t in ("ISO 2500", f"{PLUS_MINUS}0", "-0", "+9", "02", "1,5 sec", "Minimum")] == \
        ["2500", "0", "0", "9", "2", "1.5", None]
    assert [rc.star_count(t) for t in (STAR * 3, "2", "4 stars", "**", "off", "none")] == [3, 2, 4, 2, 0, None]
    assert [rc.wb_value("A-B", t) for t in ("A7", "B 0.5", "A-B: A7", "0", "G2")] == [-7000, 500, -7000, 0, None]
    assert rc.wb_readout("G-M", 1250) == "M1.25" and rc.wb_readout("A-B", -7000) == "A7"
    base = rc.Item("look base", Path("f.png"), "PT", ["ST", "PT", "NT"])
    assert [rc.judge(base, t) for t in ("PT (Portrait)", "PT(Portrait)", "NT", "Look")] == \
        ["right", "right", "another option", "no option"]
    pick = rc.Item("table picker", Path("f.png"), "& Priority Set in AWB", ["White Balance", "& Priority Set in AWB"],
                   extra={"expect": "label"})
    assert rc.judge(pick, "Priority Set in AWB") == "right" and rc.judge(pick, "AF/MF") == "no option"
    stars = rc.Item("star rating", Path("f.png"), 2, [1, 2, 3])
    assert [rc.judge(stars, t) for t in ("2", STAR, "none")] == ["right", "another option", "no option"]
    title = rc.Item("title", Path("f.png"), "Grid Line Type")
    assert [rc.judge(title, t) for t in ("Grid Line Type", "Grid Line", "none")] == ["right", "another option",
                                                                                     "no option"]
    note = rc.Item("notice", Path("f.png"), "The input value is invalid. Please verify and input again. OK")
    assert rc.judge(note, "The input value is invalid. Please verify and input again.") == "right"
    # a run's labels as OCR recorded them (an icon glued on, a letter lost, stars) against what a reader reads drawn
    assert rc.names("Rating Only (*****)", [f"Rating Only ({STAR * 4})", f"Rating Only ({STAR * 5})"], "label") == 1
    assert rc.names("Fixed Speed STBY", [f"{I_CIRCUMFLEX} Fixed Speed SBY", "Fixed Speed REC"], "label") == 0
    assert rc.names("Right 1/2", ["LRight 1/2", "Left 1/2"], "label") == 0
    assert rc.names("Fixed Speed", ["Fixed Speed STBY", "Fixed Speed REC"], "label") is None    # close to both
    assert rc.drawn_alike("LRight 1/2", ["LRight 1/2", "Right 1/2"]) and not rc.drawn_alike("+3", ["+3", "3"])
    assert reading.without_icon("+3 EV") == "+3 EV" and reading.without_icon("- 5") == "5"
    # only the reading loses an icon in front, never the label, and a label's short first word must be read too
    assert not rc.drawn_alike("AF On", ["AF On", "MF On"]) and not rc.drawn_alike("MF On", ["AF On", "MF On"])
    assert rc.names("Tv Auto/Manual Switch", ["Av Auto/Manual Switch"], "label") is None
    av = rc.Item("list", Path("f.png"), "Av Auto/Manual Switch", ["Av Auto/Manual Switch", "Off"],
                 extra={"expect": "label"})
    assert rc.judge(av, "Tv Auto/Manual Switch") == "no option" and rc.judge(av, "Av Auto/Manual Switch") == "right"
    assert rc.judge(rc.Item("title", Path("f.png"), "Av Auto/Manual Switch"), "Tv Auto/Manual Switch") == \
        "another option"
    rating = rc.Item("checklist", Path("f.png"), [(STAR * 2, True)], [STAR, STAR * 2], extra={"label": STAR * 2})
    assert rc.judge(rating, [{"label": "2", "ticked": True}, {"label": "1", "ticked": False}]) == "right"
    assert rc.judge(rating, [{"label": "2", "ticked": False}]) == "another option"
    assert rc.judge(rating, [{"label": "3", "ticked": True}]) == "no option"


class FailingReader:
    """A reader whose every question fails (a server short of memory: HTTP 507), counting the questions put to it."""

    def __init__(self, asked: list):
        self.asked = asked

    def answer(self, image: bytes, prompt: str, waits=None):
        self.asked.append(prompt)
        raise urllib.error.HTTPError("http://127.0.0.1:9/v1", 507, "Insufficient Storage", {}, None)


def test_the_census_asks_the_second_reader_and_each_third_one_by_default(tmp_path, monkeypatch, capsys):
    """--questions with no --reader: the second reader and every reader of the third role, one or several, in that
    order; a reader that plays no role, or a paid one, only when named."""
    import reader_census
    from camkit import vlm
    root = questions_run(tmp_path)
    lan = {"url": "http://127.0.0.1:9/v1", "model": "m", "parallel": 1}
    listed = [{"name": n, **lan} for n in ("vllm", "omlx", "gemma", "glm")]
    paid = {"name": "openai", **lan, "api_key_env": "CAMSET_TEST_READER_KEY"}
    monkeypatch.setattr(vlm, "CACHE", None)
    monkeypatch.setattr(vlm, "make_reader", lambda cfg, **kw: QuestionsReader(root / "kit2_pass2" / "shots", []))
    for roles, want in ((None, ["vllm", "omlx"]), ({"second": "vllm", "third": ["gemma", "glm"]}, ["vllm", "gemma", "glm"]),
                        ({"second": "vllm", "third": ["openai", "glm"]}, ["vllm", "glm"])):
        monkeypatch.setattr(vlm, "config", lambda roles=roles: {"readers": [*listed, paid], **({"roles": roles} if roles else {})})
        assert reader_census.main([str(root), "--questions", "--json", "--dry-run", "--cache", str(tmp_path / "a")]) == 0
        assert json.loads(capsys.readouterr().out)["readers"] == want, roles


def census_config(monkeypatch, reader):
    from camkit import vlm
    monkeypatch.setattr(vlm, "config", lambda: {"readers": [{"name": "fake", "url": "http://127.0.0.1:9/v1",
                                                              "model": "m", "parallel": 1}]})
    monkeypatch.setattr(vlm, "CACHE", None)
    monkeypatch.setattr(vlm, "make_reader", lambda cfg, **kw: reader)


def test_a_readers_failures_are_its_own_and_stop_it_after_a_run_of_them(tmp_path, monkeypatch, capsys):
    """A reader that fails (HTTP 507, a timeout, a refusal, no JSON) is counted "reader failed", never a question's
    "no answer", and is left out of the right rate; after FAIL_RUN failures in a row it is asked nothing more ("not
    asked"), and the run says so once, rather than waiting out --minutes."""
    import reader_census
    root, asked = questions_run(tmp_path), []
    census_config(monkeypatch, FailingReader(asked))
    # one question each (the v3 route asks a list proof's own question again, one answer judged twice)
    assert reader_census.main([str(root), "--questions", "--json", "--variants", "old,new,options,decoy",
                               "--cache", str(tmp_path / "answers")]) == 0
    said = capsys.readouterr()
    got = json.loads(said.out)
    a = got["asked"]["fake"]
    assert a["failed"] == reader_census.FAIL_RUN == len(asked) and a["stopped after failures"] == 1
    assert a["not asked"] > 0 and "asked" not in a and "failed 8 questions in a row" in said.err
    every = collections_merge(got["scores"])
    assert set(every) == {"reader failed", "not asked"} and every["reader failed"] == reader_census.FAIL_RUN
    assert a["failures"] == {"HTTP 507 Insufficient Storage": reader_census.FAIL_RUN}
    assert "failed 8 questions in a row: asked nothing more (the last: HTTP 507 Insufficient Storage)" in said.err
    # as text: the reasons by count beside the summary line
    census_config(monkeypatch, FailingReader([]))
    assert reader_census.main([str(root), "--questions", "--variants", "old,new,options,decoy",
                               "--cache", str(tmp_path / "answers2")]) == 0
    text = capsys.readouterr().out
    assert "\nwhy the readers failed: fake: HTTP 507 Insufficient Storage 8\n" in text
    assert "asked: fake: failed 8, not asked" in text and "{'HTTP" not in text


class MixedReader:
    """A reader that fails one way per question, by the frame asked about: a server short of memory, a timeout, a
    refused connection, an answer that is no JSON object (it holds a made-up label and a frame's name), a refusal held
    in the answer, an error whose words name a frame's path and one that names a frame's file; the next frame is
    answered."""

    def __init__(self, frames: dict):
        self.frames = frames

    def answer(self, image: bytes, prompt: str, waits=None):
        name = self.frames[image]
        if name == "00001.png":
            raise urllib.error.HTTPError("http://127.0.0.1:9/v1", 507, "Insufficient Storage", {}, None)
        if name == "00002.png":
            raise TimeoutError("timed out")
        if name == "00003.png":
            raise urllib.error.URLError(ConnectionRefusedError(61, "Connection refused"))
        if name == "00004.png":
            return {"_unparsed": "Zqx Alpha on 00004.png"}
        if name == "00005.png":
            return {"_error": "Zqx Beta"}
        if name == "00006.png":
            raise OSError(2, "No such file or directory", "/x/runs/TEST-CAM_fw9.99/kit2_pass2/shots/00006.png")
        if name == "00007.png":
            raise ValueError("cannot decode 00007_down.png")
        return {"selected": "Zqx Delta"}


def test_a_bulk_job_says_why_each_reader_failed_by_count_and_never_what_it_read(tmp_path, monkeypatch):
    """ask_all keeps, per reader, why each question failed, by count ("failures", most first): camkit.vlm.failure's
    plain words for an exception (an HTTP status, a timeout, a refused connection), with any path or file name in them
    taken out, and an answer that is no usable JSON a reason of its own, never the answer's text; the summary's text
    gives them beside the asked line, a reader with no failure has none, and no label or frame name is printed."""
    import reader_census
    root = questions_run(tmp_path)
    shots = root / "kit2_pass2" / "shots"
    frames = {p.read_bytes(): p.name for p in shots.glob("*.png")}
    census_config(monkeypatch, MixedReader(frames))
    cfg = {"name": "fake", "url": "http://127.0.0.1:9/v1", "model": "m", "parallel": 1}
    asks = [(shots / f"0000{i}.png", vlm.PROMPTS["option"], None) for i in range(1, 9)]
    said = []
    answers, tally, _ = reader_census.ask_all(cfg, asks, 5, tmp_path / "answers", (), 7, say=said.append, fail_run=100)
    assert tally["failed"] == 7 and tally["asked"] == 1 and "stopped after failures" not in tally
    assert answers[asks[7]] == {"selected": "Zqx Delta"} and all(answers[a] is reader_census.FAILED for a in asks[:7])
    assert tally["failures"] == {"HTTP 507 Insufficient Storage": 1, "no answer within 7 s (timed out)": 1,
                                 "could not connect (Connection refused)": 1, reader_census.NO_JSON: 2,
                                 "FileNotFoundError: [Errno 2] No such file or directory: <path>": 1,
                                 "ValueError: cannot decode <file>": 1}
    assert list(tally["failures"].values()) == sorted(tally["failures"].values(), reverse=True)
    lines = reader_census.asked_lines({"fake": tally, "calm": {"asked": 3, "seconds": 1}})
    text = "\n".join(lines)
    assert lines[0] == f"asked: fake: failed 7, asked 1, seconds {tally['seconds']}; calm: asked 3, seconds 1"
    assert lines[1].startswith("why the readers failed: fake: an answer that is no usable JSON 2, HTTP 507 ")
    assert "calm" not in lines[1] and len(lines) == 2
    for secret in ("Zqx", "0000", ".png", "/x/runs", "TEST-CAM"):
        assert secret not in text + "\n".join(said), secret
    assert reader_census.asked_lines({"calm": {"asked": 3, "seconds": 1}}) == ["asked: calm: asked 3, seconds 1"]


def test_a_bulk_jobs_failure_reason_says_an_http_error_by_its_status_alone():
    """The review of 2026-11-20: a server's error body can echo the request, and so the start of a census question
    with a list's labels: the bulk tools say an HTTP failure by its status and reason phrase alone, never by the body
    camkit.vlm.failure passes on (which reader_check.py, asking the kit's fixed test picture, keeps saying)."""
    import reader_census as rc
    body = io.BytesIO(json.dumps({"error": {"message": "invalid request: This is a Sony camera menu screen. "
                                                       "Options: Zqx Alpha, Zqx Beta"}}).encode())
    e = urllib.error.HTTPError("http://127.0.0.1:9/v1", 400, "Bad Request", {}, body)
    assert rc.failure_reason(e, 7) == "HTTP 400 Bad Request"
    body.seek(0)
    assert "Zqx Alpha" in vlm.failure(urllib.error.HTTPError("http://127.0.0.1:9/v1", 400, "Bad Request", {}, body))

    class SdkError(Exception):                  # the Anthropic SDK's errors: a status code and a message
        status_code, message = 503, "upstream said: This is a Sony camera menu screen. Zqx Gamma"
    assert rc.failure_reason(SdkError("Zqx Gamma"), 7) == "HTTP 503 Service Unavailable"
    assert rc.failure_reason(TimeoutError("timed out"), 7) == "no answer within 7 s (timed out)"


def test_the_failed_in_a_row_line_names_the_last_reason(tmp_path, monkeypatch):
    """A reader stopped after a run of failures is said once, with the last failure's reason: a server that went from
    short of memory to refusing connections says the refusal."""
    import reader_census
    root = questions_run(tmp_path)
    shots = root / "kit2_pass2" / "shots"
    calls = []

    class Failing:
        def answer(self, image, prompt, waits=None):
            calls.append(image)
            if len(calls) < 3:
                raise urllib.error.HTTPError("http://127.0.0.1:9/v1", 507, "Insufficient Storage", {}, None)
            raise urllib.error.URLError(ConnectionRefusedError(61, "Connection refused"))
    census_config(monkeypatch, Failing())
    cfg = {"name": "fake", "url": "http://127.0.0.1:9/v1", "model": "m", "parallel": 1}
    asks = [(shots / f"0000{i}.png", vlm.PROMPTS["option"], None) for i in range(1, 9)]
    said = []
    _, tally, _ = reader_census.ask_all(cfg, asks, 5, tmp_path / "answers", (), 7, say=said.append, fail_run=4)
    assert len(calls) == 4 and tally["stopped after failures"] == 1 and tally["not asked"] == 4
    assert tally["failures"] == {"HTTP 507 Insufficient Storage": 2, "could not connect (Connection refused)": 2}
    assert said == ["  fake: failed 4 questions in a row: asked nothing more (the last: could not connect (Connection "
                    "refused))"]


def collections_merge(scores: dict) -> dict:
    out = {}
    for by_question in scores.values():
        for by_reader in by_question.values():
            for counts in by_reader.values():
                for k, v in counts.items():
                    out[k] = out.get(k, 0) + v
    return out


def test_once_time_is_up_nothing_is_asked_and_only_usable_answers_are_taken(tmp_path, monkeypatch, capsys):
    """--minutes 0 takes the answers already kept and asks nothing: an entry of the camera's own cache that is garbled
    ({"_unparsed": ...}) or cut short is no answer kept, so it is "not asked", never asked and never counted as from a
    cache."""
    import reader_census
    from camkit import vlm
    root, asked = questions_run(tmp_path), []
    census_config(monkeypatch, FailingReader(asked))
    image = (root / "kit2_pass2" / "shots" / "00001.png").read_bytes()
    own = root / "_cache" / "vlm"
    own.mkdir(parents=True)
    (own / f"{vlm.cache_key(image, vlm.PROMPTS['option'], 'm')}.json").write_text('{"_unparsed": "x"}', encoding="utf-8")
    (own / f"{vlm.cache_key(image, vlm.PROMPTS['lit.v2'], 'm')}.json").write_text('{"selected": "Zq', encoding="utf-8")
    (own / f"{vlm.cache_key(image, vlm.PROMPTS['fields'], 'm')}.json").write_text('{"fields": []}', encoding="utf-8")
    before = files_of(root)
    assert reader_census.main([str(root), "--questions", "--json", "--minutes", "0",
                               "--cache", str(tmp_path / "answers")]) == 0
    got = json.loads(capsys.readouterr().out)
    assert asked == [] and "from a cache" not in got["asked"]["fake"] and files_of(root) == before
    assert vlm.usable({"selected": "A"}) and not vlm.usable({"_unparsed": "x"}) and not vlm.usable({"_error": "x"})


def test_the_census_keeps_its_answers_outside_the_runs(tmp_path, monkeypatch, own_runs, capsys):
    import reader_census
    root = questions_run(tmp_path)
    census_config(monkeypatch, FailingReader([]))
    for inside in (root / "answers", root / "kit2_pass2" / "_cache", own_runs / "answers"):
        for mode in (["--questions"], ["--ask"]):
            with pytest.raises(SystemExit):
                reader_census.main([str(root), *mode, "--cache", str(inside)])
            assert not inside.exists()
    reader_census.main([str(root), "--minutes", "3", "--per-kind", "2"])
    assert "--per-kind, --minutes go with --questions" in capsys.readouterr().err


def test_the_census_judges_against_a_corrected_truth_and_says_where_ocr_and_the_reader_stand():
    """A run's label recorded as OCR read an icon ("S Zebra Display") is judged as drawn once a truth file corrects it,
    beside the raw judgement; and against the proof's OCR reading, a reader's wrong answer is "alike" (dangerous: both
    name the same other option, or read the same unknown text) or "apart" (decision 22's backup would catch it)."""
    import reader_census as rc
    raw = rc.Item("table picker", Path("f.png"), "S Zebra Display", ["S Zebra Display", "Off"],
                  extra={"expect": "label"})
    fixed = rc.corrected(raw, {"S Zebra Display": "Zebra Display"})
    assert (rc.judge(raw, "Zebra Display"), rc.judge(fixed, "Zebra Display")) == ("no option", "right")
    assert rc.corrected(raw, {}) is raw and raw.truth == "S Zebra Display"          # the item itself is untouched
    it = rc.Item("list", Path("f.png"), "Alpha", ["Alpha", "Beta", "Gamma"], extra={"expect": "label", "ocr": "Beta"})
    assert [rc.together(it, s) for s in ("Beta", "Gamma", "Alpha")] == \
        ["both wrong, alike", "both wrong, apart", "OCR wrong, reader right"]
    it.extra["ocr"] = "Alpha"
    assert (rc.together(it, "Beta"), rc.together(it, "Alpha")) == ("reader wrong, OCR right", "both right")
    it.extra["ocr"] = "Zqxx"
    assert (rc.together(it, "zqxx"), rc.together(it, "Wvvv")) == ("both wrong, alike", "both wrong, apart")
    assert rc.together(rc.Item("list", Path("f.png"), "Alpha", ["Alpha"]), "Alpha") is None   # no OCR kept


def test_a_truth_fix_that_would_make_two_options_one_is_not_made_and_is_counted():
    """A fix putting an option as another option of the same reading is drawn would merge the two, and a reader's
    wrong answer naming the other would be judged right: it is not made there (the reading keeps its truth), and it is
    counted; a fix onto a label no other option has is made."""
    import collections

    import reader_census as rc
    it = rc.Item("list", Path("f.png"), "S Zebra", ["S Zebra", "Zebra", "Off"], extra={"expect": "label"})
    left = collections.Counter()
    got = rc.corrected(it, {"S Zebra": "Zebra"}, left)
    assert got.options == ["S Zebra", "Zebra", "Off"] and got.truth == "S Zebra" and rc.judge(got, "Zebra") != "right"
    assert left == {"list": 1}
    got = rc.corrected(it, {"S Zebra": "Zebra Display"}, left)                           # no merge: made
    assert got.truth == "Zebra Display" and rc.judge(got, "Zebra Display") == "right" and left == {"list": 1}
    two = rc.Item("list", Path("f.png"), "Zqx A", ["Zqx A", "Zqx B", "Off"], extra={"expect": "label"})
    got = rc.corrected(two, {"Zqx A": "Zqx", "Zqx B": "Zqx"}, left)                     # two onto one: neither made
    assert got.options == ["Zqx A", "Zqx B", "Off"] and left == {"list": 3}
    box = rc.Item("checklist", Path("f.png"), [("Exposure: On", True)], ["No Disp. Info.", "Exposure: On"],
                  extra={"label": "Exposure: On", "radios": ["Exposure: On", "Exposure: TimeOut"]})
    got = rc.corrected(box, {"Exposure: TimeOut": "Exposure: On"}, left)               # a radio onto its other
    assert got.extra["radios"] == ["Exposure: On", "Exposure: TimeOut"] and left == {"list": 3, "checklist": 1}


def test_the_census_takes_a_truth_file_only_outside_the_repository_and_the_runs(tmp_path, monkeypatch, own_runs):
    """--truth holds the owner's labels (decision 16): refused, before it is read, inside the runs (the runs folder, a
    camera's run root read) and inside the clone other than under private/."""
    import camkit
    import reader_census as rc
    clone = tmp_path / "clone"
    monkeypatch.setattr(camkit, "ROOT", clone)
    truth = {"list": {"S Zebra Display": "Zebra Display"}}
    camera = tmp_path / "TEST-CAM_fw9.99"
    for where in (tmp_path / "elsewhere" / "truth.json", clone / "private" / "truth.json",
                  clone / "data" / "truth.json", clone / "runs" / "truth.json", own_runs / "truth.json",
                  camera / "truth.json"):
        where.parent.mkdir(parents=True, exist_ok=True)
        where.write_text(json.dumps(truth), encoding="utf-8")
    assert rc.read_truth(tmp_path / "elsewhere" / "truth.json", [camera]) == truth
    assert rc.read_truth(clone / "private" / "truth.json", [camera]) == truth
    for where, why in ((clone / "data" / "truth.json", "inside the repository"),
                       (clone / "runs" / "truth.json", "inside the repository"),
                       (own_runs / "truth.json", "inside the runs"), (camera / "truth.json", "inside the runs")):
        with pytest.raises(SystemExit, match=why):
            rc.read_truth(where, [camera])


def test_the_census_third_questions_crops_routes_and_radio_rows(tmp_path):
    import numpy as np
    import reader_census as rc
    from PIL import Image
    a = np.full((480, 640, 3), 24, np.uint8)
    a[212:252, 340:620] = (235, 90, 20)                   # an orange bar
    Image.fromarray(a).save(tmp_path / "f.png")
    lit = Image.open(io.BytesIO(rc.image_of(tmp_path / "f.png", "lit crop")))
    scale = Image.open(io.BytesIO(rc.image_of(tmp_path / "f.png", "scale crop")))
    assert lit.size == (2 * (628 - 332), 2 * (260 - 204)) and scale.size == (200, 404)
    assert rc.image_of(tmp_path / "f.png") == (tmp_path / "f.png").read_bytes()
    assert rc._routed(rc.Item("list", Path("f.png"), "A", ["A"], extra={"strip": True})) == "carousel.v2"
    assert rc._routed(rc.Item("list", Path("f.png"), "A", ["A"])) == "lit.v2"
    assert rc._rows({"rows": [2, 3]}, None) == "5" and rc._rows({"selected": "off"}, None) == "off"
    assert rc._starless("Rating Only (5 stars)") == "Rating Only (*****)"
    row = [{"boxes": [{"box": 1, "label": "No Disp. Info.", "ticked": True},
                      {"box": 2, "label": "Exposure: On", "ticked": True, "radio": "Exposure: TimeOut"}]},
           {"boxes": [{"box": 0, "label": "Display All Info.", "ticked": False}]}]
    extra = rc.radio_of(row, row[0], "Exposure: On")
    assert extra == {"radio_of": "No Disp. Info.", "radios": ["Exposure: On", "Exposure: TimeOut"],
                     "other": "Exposure: TimeOut", "boxes_only": ["No Disp. Info.", "Display All Info."]}
    assert rc.radio_of(row, row[0], "No Disp. Info.") == {}
    item = rc.Item("checklist", Path("f.png"), [("Exposure: On", True)], ["No Disp. Info.", "Exposure: On"],
                   extra={"label": "Exposure: On", **extra})

    def answer(selected, parent="No Disp. Info."):
        return [{"label": parent, "ticked": True, "radios": [
            {"label": "Exposure: On", "selected": selected == "On"},
            {"label": "Exposure: TimeOut", "selected": selected == "TimeOut"}]}]
    assert [rc.judge(item, answer("On")), rc.judge(item, answer("TimeOut")), rc.judge(item, answer("On", "Level"))] \
        == ["right", "another option", "no option"]
    assert rc.judge(item, [{"label": "No Disp. Info.", "ticked": True}]) == "no option"   # v2's answer: no radios


def test_the_census_held_out_sample_never_repeats_the_tune_sample(tmp_path, monkeypatch, capsys):
    import reader_census
    root, asked = questions_run(tmp_path), []
    census_config(monkeypatch, QuestionsReader(root / "kit2_pass2" / "shots", asked))
    args = [str(root), "--questions", "--json", "--per-kind", "2", "--kinds", "list", "--variants", "new",
            "--cache", str(tmp_path / "answers")]
    assert reader_census.main(args) == 0
    tune = {n for n, _ in asked}
    got = json.loads(capsys.readouterr().out)
    assert got["sample"] == "tune" and got["sampled"]["list"]["frames"] == 2 and got["timing"]["list"]["new"]["fake"][
        "asked now"] == 2
    asked.clear()
    assert reader_census.main([*args, "--held-out"]) == 0
    held = json.loads(capsys.readouterr().out)
    assert held["sample"] == "held out" and held["sampled"]["list"]["frames"] == 1 and not tune & {n for n, _ in asked}


def test_a_self_check_is_counted_against_whether_the_answer_was_right(tmp_path, monkeypatch, capsys):
    import reader_census
    root = questions_run(tmp_path)
    check = reader_census.CANDIDATES["lit.check.v3"]

    class Unsure(QuestionsReader):
        def answer(self, image, prompt, waits=None):
            got = dict(super().answer(image, prompt, waits))
            return {**got, "unsure": self.by_bytes[image] == "00002.png"} if prompt == check else got
    census_config(monkeypatch, Unsure(root / "kit2_pass2" / "shots", []))
    assert reader_census.main([str(root), "--questions", "--json", "--kinds", "list", "--variants", "v3",
                               "--cache", str(tmp_path / "answers")]) == 0
    got = json.loads(capsys.readouterr().out)
    assert got["flags"]["list"]["v3: check"]["fake"] == {"right, sure": 2, "right, unsure": 1}
    assert set(got["scores"]["list"]) == {"v3: route", "v3: codes", "v3: stars", "v3: crop", "v3: check"}


def test_a_hosted_reader_is_never_sent_a_frame_that_may_name_the_network_or_a_credential():
    """Before any frame goes to a hosted reader (a paid service, the Claude Code command line): a run named for a
    network look, a menu path or label naming the camera's identity, a connection or a credential (the crawls that
    opened Display Wi-Fi Info. and Display Wired LAN Info.), a screen that is no menu or option screen, a frame whose
    text OCR read names any of those or holds an address, and a frame whose text could not be read are all left out."""
    import reader_census as rc
    run = Path("/x/runs/CAM_fw1.00/kit2_pass2/shots/00001.png")

    def item(path=(), frame=run, truth="Off"):
        return rc.Item("list", frame, truth, [truth], extra={"path": list(path)})
    ok = "Drive Mode Single Shooting Off On"
    assert rc.hosted_refused(item(["Drive Mode"]), ok, "list") is None
    assert rc.hosted_refused(item(["Network", "Display Wi-Fi Info."]), ok, "list") == "its menu path"
    assert rc.hosted_refused(item(["Network", "Display Wired LAN Info."]), ok, "list") == "its menu path"
    assert rc.hosted_refused(item(truth="Access Authen. Info"), ok, "list") == "its menu path"
    assert rc.hosted_refused(item(frame=Path("/x/runs/CAM_fw1.00/kit2_wifi_info/shots/1.png")), ok, "list") == \
        "a network run"
    assert rc.hosted_refused(item(), ok, "shooting") == "no menu screen"
    assert rc.hosted_refused(item(), None, "list") == "no text read"
    assert rc.hosted_refused(item(), "", "list") == "no text read" == rc.hosted_refused(item(), " \n ", "list")
    assert rc.hosted_refused(item(), "Display Wi-Fi Info. SSID", "list") == "its screen's words"
    assert rc.hosted_refused(item(), "Status 203.0.113.7", "list") == "an address on screen"
    assert rc.hosted_refused(item(), "Wired LAN 00:11:22:33:44:55", "list") in ("its screen's words",
                                                                               "an address on screen")
    assert rc.is_hosted({"kind": "claude-cli"}) and rc.is_hosted({"kind": "anthropic"})
    assert not rc.is_hosted({"name": "local", "url": "http://127.0.0.1:9/v1"})


def test_a_reader_off_the_persons_own_network_is_hosted_paid_or_not():
    """An unpaid OpenAI-compatible reader is hosted, and gets only the frames the guard lets through, unless its address
    is the person's own machine or network: localhost, a .local name, a loopback, private or link-local address. A
    public address (the documentation range Python's is_private takes), any other name, a bare one, or no address is
    hosted."""
    import ipaddress

    import reader_census as rc
    # 10/8, 172.16/12 and 169.254/16 addresses built from their numbers: kit/tools/check_public.py refuses a private
    # address written out, but its placeholders (192.168.1.100, fd00::1, fe80::1)
    made = [str(ipaddress.ip_address(n)) for n in ((10 << 24) + 5, (172 << 24) + (20 << 16) + 5,
                                                   (169 << 24) + (254 << 16) + 7)]
    for url in ("http://127.0.0.1:9/v1", "http://localhost:8000/v1", "http://192.168.1.100:8000/v1",
                *(f"http://{a}/v1" for a in made), "http://[::1]:8000/v1", "http://[fe80::1%25en0]:8000/v1",
                "http://[fd00::1]/v1", "http://gpu-box.local:8000/v1", "http://[::ffff:192.168.1.50]/v1"):
        assert not rc.is_hosted({"name": "r", "url": url, "model": "m"}), url
    for url in ("http://203.0.113.5/v1", "https://api.example.com/v1", "http://gpu:8000/v1", "http://8.8.8.8/v1",
                "http://172.32.0.1/v1", "http://[2001:db8::1]/v1", "127.0.0.1:9/v1", "", None):
        assert rc.is_hosted({"name": "r", "url": url, "model": "m"}), url
    assert rc.is_hosted({"name": "r", "url": "http://127.0.0.1:9/v1", "api_key_env": "SOME_KEY"})   # paid


def test_a_frame_is_left_out_for_a_hosted_reader_when_any_of_its_readings_is_refused(monkeypatch):
    """A frame holds several readings (a number-entry screen's boxes, a frame sampled for two kinds): it goes to a
    hosted reader only when the guard lets every one through, whichever comes first, and is counted once."""
    import reader_census as rc
    f = Path("/x/runs/CAM_fw1.00/kit2_pass2/shots/00001.png")
    g = Path("/x/runs/CAM_fw1.00/kit2_pass2/shots/00002.png")
    monkeypatch.setattr(rc, "screen_kind", lambda frame: "list")
    monkeypatch.setattr(reading, "screen_texts", lambda paths: {p: "Zqx Mode Zqx Alpha" for p in paths})

    def it(frame, truth, kind="list", path=("Zqx Mode",)):
        return rc.Item(kind, frame, truth, [truth], extra={"path": list(path)})
    chosen = {"list": [[it(f, "Zqx Alpha"), it(f, "Access Authen. Info")], [it(g, "Zqx Beta")]],
              "table picker": [[it(g, "Zqx Beta", "table picker")]]}
    kept, left = rc.hosted_sample(chosen)
    assert [u[0].frame for u in kept["list"]] == [g] and left == {"its menu path": 1}
    chosen = {"list": [[it(g, "Zqx Beta")]],
              "table picker": [[it(g, "Zqx Beta", "table picker", ("Network", "Display Wi-Fi Info."))]]}
    kept, left = rc.hosted_sample(chosen)
    assert kept == {"list": [], "table picker": []} and left == {"its menu path": 1}


FAKE_CLI = '''#!{python}
import json, os, sys
here = sorted(os.listdir("."))
with open({log!r}, "a", encoding="utf-8") as f:
    f.write(json.dumps({{"cwd_files": here, "args": sys.argv[1:-1], "env": sorted(os.environ)}}) + "\\n")
if os.path.exists({log!r} + ".limit"):     # the census's environment never reaches it: a file says so
    print(json.dumps({{"type": "result", "subtype": "error_during_execution", "is_error": True,
                       "result": "Claude usage limit reached"}}))
    sys.exit(1)
print(json.dumps({{"type": "result", "subtype": "success", "is_error": False, "num_turns": 2,
                   "duration_api_ms": 2500, "result": json.dumps({{"selected": "Zqx Alpha"}}),
                   "usage": {{"input_tokens": 4, "cache_read_input_tokens": 1800, "cache_creation_input_tokens": 500,
                             "output_tokens": 120}}}}))
'''


def fake_cli(tmp_path, monkeypatch) -> Path:
    import os
    import sys as _sys
    log = tmp_path / "cli.log"
    script = tmp_path / ("fake_claude.py" if os.name == "nt" else "fake_claude")    # Windows starts no shebang script:
    script.write_text(FAKE_CLI.format(python=_sys.executable, log=str(log)), encoding="utf-8")   # the reader runs a .py
    os.chmod(script, 0o755)                                                                      # with this Python
    monkeypatch.setenv("CAMSET_CLAUDE_CLI", str(script))
    return log


def test_the_claude_command_line_reads_one_frame_alone_in_an_empty_folder(tmp_path, monkeypatch, capsys):
    """A Claude CLI reader (census-only) is called once per question, one at a time, in a new folder that holds the
    one frame alone, with the Read tool only and no settings, MCP servers or session kept; its answers are kept by
    model; the frames the guard leaves out are never sent, and how many is said."""
    import reader_census
    root = questions_run(tmp_path)
    log = fake_cli(tmp_path, monkeypatch)
    census_config(monkeypatch, QuestionsReader(root / "kit2_pass2" / "shots", []))
    monkeypatch.setattr(reader_census, "screen_kind", lambda f: "list")
    monkeypatch.setattr(reading, "screen_texts", lambda paths: {
        p: ("Display Wi-Fi Info." if p.name == "00002.png" else "Zqx Mode") for p in paths})
    answers = tmp_path / "answers"
    assert reader_census.main([str(root), "--questions", "--json", "--claude-cli", "sonnet", "--kinds", "list",
                               "--variants", "best", "--cache", str(answers)]) == 0
    said = capsys.readouterr()
    got = json.loads(said.out)
    calls = [json.loads(x) for x in log.read_text(encoding="utf-8").splitlines()]
    assert got["readers"] == ["cli:sonnet"] and len(calls) == 2           # three list frames, one left out
    assert all(c["cwd_files"] == ["frame.png"] for c in calls)
    a = calls[0]["args"]
    assert a[a.index("--model") + 1] == "sonnet" and a[a.index("--tools") + 1] == "Read"
    assert {"--restricted", "--safe-mode", "--strict-mcp-config", "--no-session-persistence"} <= set(a)
    assert got["left out for hosted readers"] == {"its screen's words": 1} and "1 sampled frames left out" in said.err
    assert got["cli calls"]["cli:sonnet"] == {"calls": 2, "mean seconds": got["cli calls"]["cli:sonnet"]["mean seconds"],
                                             "mean api seconds": 2.5, "mean input tokens": 2304.0,
                                             "mean output tokens": 120.0, "mean turns": 2.0}
    assert got["scores"]["list"]["v3: route"]["cli:sonnet"] == {"right": 1, "another option": 1}  # the best question
    assert not list((answers / "_cli_work").iterdir())                   # each call's folder removed
    assert reader_census.main([str(root), "--questions", "--json", "--claude-cli", "sonnet", "--kinds", "list",
                               "--variants", "best", "--cache", str(answers)]) == 0
    capsys.readouterr()
    assert len(log.read_text(encoding="utf-8").splitlines()) == 2                        # kept: a run again asks nothing twice


def test_the_claude_command_line_stops_at_a_usage_limit(tmp_path, monkeypatch, capsys):
    import reader_census
    root = questions_run(tmp_path)
    log = fake_cli(tmp_path, monkeypatch)
    log.with_name(log.name + ".limit").write_text("", encoding="utf-8")
    census_config(monkeypatch, QuestionsReader(root / "kit2_pass2" / "shots", []))
    monkeypatch.setattr(reader_census, "screen_kind", lambda f: "list")
    monkeypatch.setattr(reading, "screen_texts", lambda paths: {p: "Zqx Mode" for p in paths})
    assert reader_census.main([str(root), "--questions", "--json", "--claude-cli", "sonnet", "--variants", "best",
                               "--cache", str(tmp_path / "answers")]) == 0
    got = json.loads(capsys.readouterr().out)
    assert len(log.read_text(encoding="utf-8").splitlines()) == 1                         # one call, then nothing more
    assert got["asked"]["cli:sonnet"]["stopped at a usage or rate limit"] == 1


def test_the_claude_command_line_gets_no_api_key_base_url_or_session_variable(tmp_path, monkeypatch, capsys):
    """The command line is run with only what it needs to run and find the person's sign-in: an API key, a base URL
    or a Claude Code session's variables in the census's environment never reach it, so the plan answers."""
    import reader_census
    root = questions_run(tmp_path)
    log = fake_cli(tmp_path, monkeypatch)
    for k, v in (("ANTHROPIC_API_KEY", "sk-ant-zqx"), ("ANTHROPIC_AUTH_TOKEN", "zqx"),
                 ("ANTHROPIC_BASE_URL", "http://203.0.113.5"), ("CLAUDECODE", "1"), ("CLAUDE_CODE_ENTRYPOINT", "cli"),
                 ("CLAUDE_CODE_OAUTH_TOKEN", "zqx-plan"), ("LC_CTYPE", "UTF-8"), ("ZQX_OTHER", "1")):
        monkeypatch.setenv(k, v)
    census_config(monkeypatch, QuestionsReader(root / "kit2_pass2" / "shots", []))
    monkeypatch.setattr(reader_census, "screen_kind", lambda f: "list")
    monkeypatch.setattr(reading, "screen_texts", lambda paths: {p: "Zqx Mode" for p in paths})
    assert reader_census.main([str(root), "--questions", "--json", "--claude-cli", "sonnet", "--kinds", "list",
                               "--variants", "best", "--cache", str(tmp_path / "answers")]) == 0
    capsys.readouterr()
    calls = [json.loads(x) for x in log.read_text(encoding="utf-8").splitlines()]
    assert calls
    for c in calls:
        env = set(c["env"])
        assert not env & {"ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN", "ANTHROPIC_BASE_URL", "CLAUDECODE",
                          "CLAUDE_CODE_ENTRYPOINT", "ZQX_OTHER", "CAMSET_CLAUDE_CLI"}
        assert {"PATH", "CLAUDE_CODE_OAUTH_TOKEN", "LC_CTYPE"} <= env
    assert set(reader_census.cli_env({"PATH": "/bin", "HOME": "/h", "ANTHROPIC_API_KEY": "k", "LC_ALL": "C",
                                      "CLAUDE_CODE_SSE_PORT": "1"})) == {"PATH", "HOME", "LC_ALL"}


def test_the_command_lines_environment_names_per_system():
    import reader_census as rc
    posix, win = set(rc.cli_env_names("posix")), set(rc.cli_env_names("nt"))
    assert {"PATH", "HOME", "CLAUDE_CODE_OAUTH_TOKEN"} <= posix and not posix & set(rc.CLI_ENV_WINDOWS)
    assert posix < win and {"SYSTEMROOT", "PATHEXT", "COMSPEC", "USERPROFILE", "APPDATA"} <= win
    assert not win & {"ANTHROPIC_API_KEY", "ANTHROPIC_BASE_URL", "CLAUDECODE"}


def test_the_claude_command_lines_model_is_a_name_never_an_option(tmp_path, monkeypatch, capsys):
    import reader_census
    root = questions_run(tmp_path)
    log = fake_cli(tmp_path, monkeypatch)                # were it let through: the fake, and nothing asked (--minutes 0)
    for bad in ("-p", "--dangerously-skip-permissions", "sonnet;rm", "son net", ""):
        with pytest.raises(SystemExit):
            reader_census.main([str(root), "--questions", f"--claude-cli={bad}", "--minutes", "0",
                                "--cache", str(tmp_path / "answers")])
        assert "--claude-cli" in capsys.readouterr().err
    assert not log.exists() and not (tmp_path / "answers").exists()
    with pytest.raises(ValueError):
        reader_census.CliReader({"name": "cli:x", "model": "-x"}, tmp_path, 1)
    for good in ("sonnet", "claude-sonnet-4-5", "claude-opus-4-1[1m]", "us.anthropic.claude:0"):
        assert reader_census.CliReader({"name": f"cli:{good}", "model": good}, tmp_path, 1).model == good


def test_the_census_asks_a_local_server_as_many_at_once_as_parallel_allows(tmp_path, monkeypatch, capsys):
    import threading

    import reader_census
    root = questions_run(tmp_path)
    seen, lock, live = [], threading.Lock(), [0]

    class Slow(QuestionsReader):
        def answer(self, image, prompt, waits=None):
            import time
            with lock:
                live[0] += 1
                seen.append(live[0])
            time.sleep(0.05)
            with lock:
                live[0] -= 1
            return super().answer(image, prompt, waits)
    from camkit import vlm
    monkeypatch.setattr(vlm, "config", lambda: {"readers": [{"name": "fake", "url": "http://127.0.0.1:9/v1",
                                                              "model": "m", "parallel": 8}]})
    monkeypatch.setattr(vlm, "CACHE", None)
    monkeypatch.setattr(vlm, "make_reader", lambda cfg, **kw: Slow(root / "kit2_pass2" / "shots", []))
    assert reader_census.main([str(root), "--questions", "--json", "--parallel", "2", "--variants", "old,new",
                               "--cache", str(tmp_path / "answers")]) == 0
    capsys.readouterr()
    assert max(seen) <= 2
    with pytest.raises(SystemExit):
        reader_census.main([str(root), "--questions", "--parallel", "9"])


def test_the_census_samples_the_same_frames_every_time_a_smaller_sample_the_start_of_a_larger():
    import collections

    import reader_census as rc
    items = [rc.Item("list", Path(f"run/shots/{n:05d}.png"), "A", ["A", "B"], old="A" if n % 2 else "B",
                     extra={"expect": "label"}) for n in range(40)]
    small, large = rc.sample(items, 6)["list"], rc.sample(items, 20)["list"]
    assert [u[0].frame for u in small] == [u[0].frame for u in rc.sample(list(reversed(items)), 6)["list"]]
    assert {u[0].frame for u in small} <= {u[0].frame for u in large}
    assert collections.Counter(rc.old_split(u) for u in small) == {"agreed": 3, "apart": 3}
    dark = {small[0][0].frame}
    assert small[0][0].frame not in {u[0].frame for u in rc.sample(items, 6, lambda f: f not in dark)["list"]}


def test_the_menus_census_leaves_out_the_icon_before_judging_a_row():
    import reader_census
    t = reader_census.Tally()
    rows = ["AF Frame Move Amt", "AF Area"]
    assert t.add("menu row", "SAF Frame Move Amt", "AF Frame Move Amt", None, "label", rows, find=True) == "plain"
    assert t.add("menu row", "SAF Frame Move Amt", "AF Frame Move Amt", None, "label", rows) == "reader needed"
    assert t.c["icon left out"] == 1 and t.sites["menu row"]["plain"] == 1


def test_number_key_normalizes_signed_zero_units_and_trailing_decimal_zeros():
    """number_key equates signed zeros with trailing units and trims decimal trailing zeros without altering
    integers or ratios."""
    assert number_key("-0.0 EV") == number_key("+0.0 EV") == number_key("+-0.0 EV") == "0EV"
    assert number_key("2.0") == "2" and number_key("2.00 EV") == "2EV"
    assert number_key("1.50") == "1.5" and number_key("20") == "20"
    assert number_key("1/250") == "1/250" and number_key("-0.5") == "-0.5"


def test_reading_ask_rejects_error_and_forget_clears_memo(eyes, monkeypatch):
    """reading.ask treats {'_error': ...} as no answer without memoizing, and vlm.forget() clears reading._MEMO."""
    f = eyes.frame("00021_right.png")
    answers = iter([{"_error": "refused"}, {"selected": "Single"}])
    monkeypatch.setattr(reading, "_reader_answer",
                        lambda img, q, timeout, role="second": (next(answers), "claude", "claude-opus-5-5"))
    first = reading.ask(f, "option")
    assert first.answer is None and "refused" in first.why and "error" in first.why
    second = reading.ask(f, "option")
    assert second.answer == {"selected": "Single"} and len(reading._MEMO) == 1
    vlm.forget()
    assert reading._MEMO == {}


def test_ocr_unknown_engine_page_model_option_voting_and_read_ocr2_exception(tmp_path, monkeypatch):
    """Track 4: unknown OCR engine raises ValueError cleanly; page_model.same_option never merges digits/Cyrillic look-alikes;
    page_model.vote collapses same-family votes and picks largest clique; read_ocr2 abstains cleanly on OCR failure."""
    import numpy as np
    import page_model
    from camkit import ocr
    from camkit.frames import Frame
    from camkit.reading import Region

    monkeypatch.setenv("CAMSET_OCR", "nonexistent-engine")
    with pytest.raises(ValueError, match="the kit knows only 'apple' and 'rapidocr'"):
        ocr.engine()
    with pytest.raises(ValueError, match="the kit knows only 'apple' and 'rapidocr'"):
        ocr.read([], eng="nonexistent-engine")

    assert not page_model.same_option("10", "Lo")
    assert not page_model.same_option(f"{CYR_ES_CAP}1", "1")

    # Same-family quorum collapse: two qwen votes collapse to one and tie 1-1 with claude
    tied, _ = page_model.vote(
        {"q1": "Auto", "q2": "Auto", "c1": "Manual"},
        families={"q1": "qwen", "q2": "qwen", "c1": "claude"},
    )
    assert tied is None

    # Distinct families or ungrouped readers: largest clique wins
    won, _ = page_model.vote({"r1": "Auto", "r2": "Daylight", "r3": "Auto"})
    assert won == "Auto"

    # read_ocr2 exception handling in reading.read(stakes="guard")
    monkeypatch.delenv("CAMSET_OCR", raising=False)
    monkeypatch.setattr(ocr, "engine", lambda: "apple")
    monkeypatch.setattr(ocr, "second", lambda: "rapidocr")

    seen_engs = []

    def boom_ocr(frame, eng=None):
        seen_engs.append(eng)
        if eng == "rapidocr":
            raise RuntimeError("rapidocr crashed")
        return [ocr.Line("Auto", 0.99, 10, 10, 40, 20)]

    monkeypatch.setattr(reading, "_ocr_lines", boom_ocr)
    monkeypatch.setattr(vlm, "ask_role", lambda *a, **kw: None)
    p = tmp_path / "f.png"
    p.write_bytes(b"png")
    img = np.full((480, 640, 3), 240, dtype=np.uint8)
    got = reading.read(Frame(img, 0.0, path=p), Region("test", (0, 0, 100, 40), "lit.v2", lambda a: a.get("text")),
                       "label", "guard")
    assert "rapidocr" in seen_engs and got.raw["ocr"] == "Auto" and got.raw["ocr2"] is None
