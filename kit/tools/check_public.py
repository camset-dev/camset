"""Refuse a commit that would publish what is kept private (docs/decisions/0016, 0018). Run by pre-commit and, on
every pull request, by .github/workflows/kit-ci.yml.

    .venv/bin/python kit/tools/check_public.py          # the paths of every tracked file; the contents of those staged
    .venv/bin/python kit/tools/check_public.py --all    # the contents of every tracked file too (what CI runs)
    .venv/bin/python kit/tools/check_public.py --commits BASE..HEAD   # every commit of a pull request (CI)

Paths (every tracked or staged file, as git names them byte for byte: a name with a non-ASCII letter is read as it
is, never in git's quoted form):
- Nothing under private/, runs/ or kit/sdk/ (but its README) is tracked, and no tracked file is one .gitignore
  ignores: a force-added file (git add -f) is refused.
- None of Sony's SDK files anywhere, by name: CrSDK_*, Cr*.h / ICr*.h and the other headers, libCr_* and Cr_Core,
  libmonitor_protocol*, CrAdapter/, RemoteCli*, SimpleCli*, the SDK's readme and reference (docs/RELEASING.md).
- No settings file but the definitions' samples (each named by its definition's camera section, "sample", beside it
  in editor/definitions/, personal values removed), no spreadsheet, and no binary file outside the published images
  (docs/images/, editor/assets/, kit/camkit/glyphs/) and those samples: camera frames and downloads stay in runs/ and
  private/.
- A tracked link is published as its target's name: the name is read for what follows, and a link out of the clone
  or into private/, runs/ or kit/sdk/ is refused.
- No path holds a control character (a newline, a tab, a carriage return, NUL or any other C0 or C1 one): such a name
  reads as two lines to anything that reads names a line at a time.
Contents (text files, and the ASCII strings in binary ones):
- No MAC address in any notation (aa:bb:..., aa-bb-..., aabb.ccdd.eeff, and twelve digits where a label says it is
  one: "mac": "aabbccddeeff") but the placeholders below and RFC 7042's documentation range; no private network
  address: IPv4 10/8, 172.16/12, 192.168/16, 169.254/16, 100.64/10 (leading zeros or not) but the placeholders below,
  IPv6 unique local (fc00::/7) with its network's own id (fd00::1 is the docs'), and link-local (fe80::/10, but the
  short placeholder kind such as fe80::1, and one made from a placeholder MAC), and no IPv6 address whose interface
  id is a MAC (EUI-64); no serial-number value ("serial": 1234567-like, S/N: or SN=, five digits or more); no e-mail
  address but noreply and example ones; and no home folder (/Users/NAME, /home/NAME, C:\\Users\\NAME or
  C:/Users/NAME, any case on Windows) but placeholder names.
- The published images carry no metadata that names the body or the person (EXIF: the body's serial, the owner, the
  artist, the copyright holder, a GPS position, the maker's notes; a PNG's Author, Artist, Copyright or Creator text;
  XMP's dc:creator and dc:rights).
- No path under private/ but the places the docs tell everyone to use (docs/decisions/0018): private/ itself,
  private/config.json, and what is under private/help/, private/camsets/, private/data/, private/evidence/ and
  private/lut/ (the user LUTs kit/tools/lut_import.py imports, docs/decisions/0026); any other, a comment's
  too, is refused with its line (the maintainers' own folders stay out of the public files). A path with backslashes
  counts when it reads as one: another backslash or slash after its first name, or a file name with an extension
  (private\\help\\help_x.json, private\\config.json), never an escape before a word (private\\nThe). Only macOS's own
  /private/tmp, /private/var and /private/etc, as absolute paths, are not the clone's; a placeholder after private/
  (<name>, {name}, %s, $NAME, *) names no folder.
- None of the home network addresses in private/config.json (but the docs' placeholders), as text or as raw bytes
  in any tracked file and the samples (written out, or packed as a settings file may keep one: an IPv4 address's four
  bytes in either order, an IPv6 address's sixteen; ~/.config/camset/network.json is never read, as it holds the
  camera's credentials, docs/decisions/0009, and no address), nor its
  "private_strings", nor the owner's name or the body's serial as the camera's properties hold them
  (private/data/picture_profile/properties.json), when present.
- Each definition's sample holds no personal value and valid checksums: no record whose value reads as text, and
  each record its camera's own file lists in "personal_records" (data/<model>_fw<fw>/camera_<model>_fw<fw>.json: the
  working tree's, or a range's last commit's) zeroed or at the camera's default; a camera file without that key, one
  not shaped as the schema says or listing a record twice, a record the sample does not hold and a default of another
  length than its record are refused, as kit/tools/make_sample.py refuses them. What is found is named by its record
  and what the list says it holds, a text by its length, never by its value; a list naming no record to zero or set
  back is said in a note. The sample is a file of the model and firmware the definition's layout names (whose camera
  file it is checked by), and a definition whose "model" is not its layout's is refused.
- Each definition is lean (camkit.definitions.evidence_in_public): none of the mapping's evidence (how, when, in which
  run or from which state a thing was proved), which stays in the mapper's private/evidence/ (docs/decisions/0016).
  Its camera menus (camera.menus, each setting's row_menus and row_places) hold names and places only (menu_problems):
  no row's state, no option list read off a carousel, no My Menu item page, no page counter.
- So is every camera's data folder, data/<model>_fw<fw>/ (camkit.datafiles.evidence_in_public): no menu tree, no
  accepted file and no record shapes there (private whole), no coverage ledger's looks file, nor its public form,
  printed and never kept (docs/decisions/0023), no run's folder (runs/, or Windows' runs\\), kit2_ run name, ISO date
  or download's or frame's file name (.DAT, .png, .jpg; but the camera file's own sample and saved-file suffix) in any
  of its files, and a reset file as lean as kit/definition_update.py writes it (no test's own words, no reading no test
  could tell).
- Every help text in each definition (editor/definitions/<model>_fw<fw>.json) is the project's own, as its
  data/<model>_fw<fw>/help_<model>_fw<fw>.json has it, and that file says it is for the definition's own model and
  firmware (kit/camkit/help_files.py).
- No text in the definitions, data/, docs/ or kit/'s Python strings shares a run of eight words with the camera's
  In-Camera Guide text in private/help/ (when it is here), so a rewording that stayed too close to Sony's is caught.
Every commit of a range (--commits BASE..HEAD, which CI runs for a pull request: a pull request publishes its branch's
whole history, not only its last tree): each file a commit adds or changes is held to the rules above as --all holds
the tree's, the same functions on that commit's version of it: the path rules (never published, Sony's SDK, a settings
file no definition names as its sample, a spreadsheet, a file .gitignore ignores), the content rules (a binary file
by the binary rule and its ASCII strings, a text file by its text, a link by its target, a sample's personal values),
the data folder's and the definitions' leanness and the camera's In-Camera Guide text; a file added in
one commit and removed in the next is refused by the first; a submodule (gitlink) by the path rules, as it has no file
to read. The
samples are the ones the range's last commit's definitions name, checked by its camera files' personal records; a
camera file whose personal records the range weakens is refused for the maintainer's eye, as the list could otherwise
shrink in the same pull request as its sample: a record no longer zeroed or set back, one newly kept from the text
check, a text newly kept, the key gone, and a default's bytes changed, a record moved from zeroed to defaults or newly
set to a default (its bytes go into the sample), each compared at the first commit's parent and at the range's own
BASE with the last commit; and a camera file new in the range for a model a base already has one of (another
firmware) is compared with that one the same way. Each commit's files are read as blobs with git's
plumbing (diff-tree, one long-lived cat-file --batch: a blob at a time, dropped once judged, and a version seen again
at the same path judged once), nothing checked out; each finding starts with its commit. Objects are asked for by
their ids alone (from diff-tree and ls-tree -z), never by a name, and each answer must be the object asked for,
ended as git ends one; a blob git does not hold (a shallow or partial clone) or an answer that is not the one asked
for is a finding, never a file passed unread.
"""
import argparse
import ast
import collections
import contextlib
import fnmatch
import io
import ipaddress
import json
import os
import re
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from camkit import ROOT, camset, datafiles, definitions, grey_rules, help_files, paths, placement  # noqa: E402
from writer import hand_tables  # noqa: E402
from make_sample import (PERSONAL, empty_note, missing_words, personal, personal_problems, personal_rules,  # noqa: E402
                         rid_text, shown_why)

RUN = 8
# MAC addresses: six pairs with one separator, a run of more refused too (a label or a name before it, such as
# "mac:" or "ILCE-1M2-", ends in a hex digit as often as not, so nothing around the pairs is taken to make them
# something else), or Cisco's three dotted quads; twelve digits with nothing between them only where a label says it
# is a MAC (not inside a word: hmac), since such runs are common elsewhere (a test's numbers, a hash)
MAC_RE = re.compile(r"(?<![0-9A-Fa-f])(?:[0-9A-Fa-f]{2}([:-])(?:[0-9A-Fa-f]{2}\1){4}[0-9A-Fa-f]{2}"
                    r"|[0-9A-Fa-f]{4}\.[0-9A-Fa-f]{4}\.[0-9A-Fa-f]{4})(?![0-9A-Fa-f])")
MAC_LABELLED_RE = re.compile(r"(?<![A-Za-z])mac(?:[ _-]?addr(?:ess)?)?[\"']?\s*[:=]\s*[\"']?([0-9A-Fa-f]{12})"
                             r"(?![0-9A-Za-z])", re.I)
# the placeholders the docs and tests use (written without separators, upper case), and RFC 7042's documentation
# range, 00-00-5E-00-53-00 to -FF (mac_placeholder)
MAC_PLACEHOLDERS = {"001122334455", "0A1B2C3D4E5F", "001A2B3C4D5E", "AABBCCDDEEFF", "00AABBCCDDEE",
                    "000000000000", "FFFFFFFFFFFF", "020000000001", "000000000001"}
MAC_DOC_PREFIX = "00005E0053"
IP_RE = re.compile(r"(?<![\d.])(?:\d{1,3}\.){3}\d{1,3}(?![\d.])")
PRIVATE_NETS = [ipaddress.ip_network(n) for n in ("10.0.0.0/8", "172.16.0.0/12", "192.168.0.0/16", "169.254.0.0/16",
                                                     "100.64.0.0/10")]
# kit/config.example.json's and the docs' made-up addresses
IP_PLACEHOLDERS = {"192.168.1.50", "192.168.1.100", "192.168.1.20", "192.168.1.60", "192.168.1.77", "192.168.1.99"}
# an IPv6 address: hex groups and colons (two colons at least), maybe a dotted IPv4 at the end, maybe a zone (%en0);
# after a label's colon ("addr:fe80::...") but not inside a name (C++'s std::string, Rust's Self::Foo) nor inside a
# longer run of groups, and before a sentence's colon or full stop; ipaddress decides what is one (ipv6s)
IP6_RE = re.compile(r"(?<![\w.])(?<![0-9A-Fa-f:]:)((?:[0-9A-Fa-f]{0,4}:){2,7}(?:[0-9A-Fa-f]{1,4}|(?:\d{1,3}\.){3}\d{1,3})?)"
                    r"(?:%[\w.-]*\w)?(?!\w)(?!\.\d)(?!:[0-9A-Fa-f])")
ULA6, LINK_LOCAL6 = ipaddress.ip_network("fc00::/7"), ipaddress.ip_network("fe80::/10")
# the documentation ranges (RFC 5737, RFC 3849): made up by definition
DOC_NETS = [ipaddress.ip_network(n) for n in ("192.0.2.0/24", "198.51.100.0/24", "203.0.113.0/24", "2001:db8::/32")]
# a serial number's value after its label: serial, serial no., serial number, S/N, SN (two patterns, each starting
# from a fixed letter, which is several times faster over the whole tree than one with both)
SERIAL_VALUE = r"[\"']?\s*[:=#]\s*[\"']?([A-Za-z]{0,3}\d{5,}[A-Za-z0-9]*)"
SERIAL_RES = (re.compile(r"serial(?:[ _-]?(?:no\.?|number|num))?" + SERIAL_VALUE, re.I),
              re.compile(r"\b[Ss]/?[Nn]" + SERIAL_VALUE))
SERIAL_PLACEHOLDERS = {"1234567", "7654321", "2345678", "0000000", "12345678"}
# tried only from the start of a run of the local part's characters: from every character of it, a long run with no
# @ (a minified file, a binary's string) took minutes; a match found inside a run is found from its start too
EMAIL_RE = re.compile(r"(?<![A-Za-z0-9._%+-])[A-Za-z0-9._%+-]+@[A-Za-z0-9-]+(?:\.[A-Za-z0-9-]+)*\.[A-Za-z]{2,}")
EMAIL_OK = re.compile(r"(?:^no-?reply@|@users\.noreply\.github\.com$|@(?:[A-Za-z0-9-]+\.)*example\.(?:com|org|net)$)",
                      re.I)
# a home folder: macOS and Linux as written, WSL's /mnt/c/users/ in any case, macOS typed in lower case (not a web
# address's /users/, which follows a host name); and Windows, in any case: with backslashes after any letter and a
# colon, as the guard always took it, with forward slashes only after a drive letter alone (C:/Users/, reported once,
# from its drive letter; not a word's colon: api:/users/list, file:/Users/ being macOS'). Its match starts at the
# colon (a pattern that starts with a letter is tried at every letter of the tree)
HOME_RE = re.compile(r"/(?:home|(?<!(?<![A-Za-z])[A-Za-z]:/)Users|(?i:mnt/[a-z]/users)|(?<![\w.:/-]/)(?i:users))"
                     r"/([A-Za-z0-9._-]+)")
HOME_WIN_RE = re.compile(r"(?<=[A-Za-z]):(?:\\{1,2}(?i:users)\\{1,2}|(?<=(?<![A-Za-z])[A-Za-z]:)/(?i:users)/)"
                         r"([A-Za-z0-9._-]+)")
HOME_OK = {"first", "first last", "you", "user", "username", "name", "your name", "me", "runner", "shared", "public",
           "example", "your-name", "yourname", "default"}
# the EXIF tags of a published image that name the body or the person (Pillow reads them; the Exif sub-directory as
# well as the first, and the GPS one when it holds a latitude or a longitude, tags 1 to 4); the PNG text keys and
# XMP's Dublin Core fields of the same kind
IMAGE_TAGS = {0xA431: "the body's serial number", 0xA435: "the lens's serial number",
              0xC62F: "the camera's serial number", 0xA430: "the camera owner's name",
              0x013B: "an artist's name", 0x8298: "a copyright holder",
              0x927C: "the camera maker's notes", 0x9286: "a user comment", 0x8825: "a GPS position"}
PNG_TEXT = {"Author": "an author's name", "Artist": "an artist's name", "Copyright": "a copyright holder",
            "Creator": "a creator's name"}
XMP_RE = re.compile(r"<dc:(creator|rights)\b(?:(?!</dc:).){0,4096}?</dc:\1>", re.S)
# Sony's SDK, by file or folder name anywhere in the tree
SDK_FILE_RE = re.compile(r"(^|/)(I?Cr[A-Z][A-Za-z0-9_]*\.(h|cpp))$")
SDK_CI_RE = re.compile(
    r"(^|/)(CrSDK_[^/]*|IDeviceCallback\.h|PropertyValueTable\.h"
    r"|(lib)?Cr_[A-Za-z0-9_]*\.(so|dylib|dll|lib)[^/]*|libmonitor_protocol[^/]*|[^/]*Remote_?SDK[^/]*"
    r"|RemoteSampleApp[^/]*|(RemoteCli|SimpleCli)[^/]*)$"
    r"|(^|/)(CrAdapter|RemoteCli|SimpleCli|SourceCodeOfOpenSourceSoftware)/",
    re.I,
)
NEVER_TRACKED = ("private/", "runs/", "kit/sdk/")
# the places in private/ a public file may name (docs/decisions/0018), by the first name after private/: the kit's
# settings and the folders the docs tell everyone to use (lut: the user LUTs kit/tools/lut_import.py imports, the only
# folder it takes them from, docs/decisions/0026); private/ alone names none. Any other (the maintainers' own notes, an
# archive, a person's folder) is refused
PRIVATE_OK = ("config.json", "help", "camsets", "data", "evidence", "lut")
PRIVATE_OK_WORDS = ("private/, private/config.json, private/help/, private/camsets/, private/data/, private/evidence/ "
                    "and private/lut/")
# private/ as a path: not the end of a longer name (my_private/, .private/); then its separator (/, or one or two
# backslashes, as Windows and a string in code write it), its first name read up to a character no name holds (a
# quote, a space, a bracket, a placeholder's <, {, %, $ or *), and the rest of the path, which the finding shows. After
# a backslash, only a path-like name counts (BACKSLASH_FILE_RE below): an escape before a word (private\nThe) is not a
# folder
PRIVATE_PATH_RE = re.compile(r"(?<![\w.-])private(/|\\{1,2})([\w.@+~=-]*)((?:(?:/|\\{1,2})[\w.@+~=-]*)*)")
# macOS's own folders under its /private/, the only private/ paths not the clone's: as absolute paths alone (the slash
# before private/ follows no name), so a path from the clone's root (/private/<name>, "$ROOT"/private/<name>) is the
# clone's unless it is one of these
MACOS_PRIVATE = ("tmp", "var", "etc")
# a first name after a backslash that reads as a path: another separator follows it, or it is a file name with an
# extension
BACKSLASH_FILE_RE = re.compile(r"\.[A-Za-z0-9]{1,8}$")
# binary files that may be published: the docs' images, the editor's icon, the screen reader's glyphs (and the
# definitions' samples, samples() below)
BINARY_OK = ["docs/images/*", "editor/assets/*", "kit/camkit/glyphs/*"]
FONT_OK = ["editor/assets/fonts/*"]
FONT_SIGNATURES = {
    ".ttf": lambda d: d.startswith((b"\x00\x01\x00\x00", b"true")),
    ".otf": lambda d: d.startswith(b"OTTO"),
}
IMAGE_SIGNATURES = {
    ".png": lambda d: d.startswith(b"\x89PNG\r\n\x1a\n"),
    ".jpg": lambda d: d.startswith(b"\xff\xd8\xff"),
    ".jpeg": lambda d: d.startswith(b"\xff\xd8\xff"),
    ".gif": lambda d: d.startswith((b"GIF87a", b"GIF89a")),
    ".webp": lambda d: len(d) >= 12 and d[:4] == b"RIFF" and d[8:12] == b"WEBP",
    ".ico": lambda d: d.startswith(b"\x00\x00\x01\x00"),
    ".icns": lambda d: d.startswith(b"icns"),
    ".bmp": lambda d: d.startswith(b"BM"),
}


_DEFINITIONS = {}


def definition_files() -> list:
    """[(path, definition)] of every definition in editor/definitions/ (read once)."""
    if ROOT not in _DEFINITIONS:
        found = []
        for p in sorted((ROOT / "editor" / "definitions").glob("*.json"), key=lambda p: p.name):
            try:
                found.append((p, json.loads(p.read_text(encoding="utf-8"))))
            except ValueError:
                continue
        _DEFINITIONS[ROOT] = found
    return _DEFINITIONS[ROOT]


def samples() -> dict:
    """{the published path of a definition's sample: its definition, its camera section as the camera's own file in the
    tree has it (with_camera_file)} for every definition that names one."""
    out = {}
    for p, doc in definition_files():
        s = definitions.sample(doc, p)
        if s is not None:
            try:
                facts = json.loads((ROOT / camera_file_of(doc)).read_text(encoding="utf-8"))
            except (OSError, ValueError):
                facts = None
            out[s.relative_to(ROOT).as_posix()] = with_camera_file(doc, facts)
    return out


def camera_file_of(doc: dict) -> str:
    """data/<model>_fw<fw>/camera_<model>_fw<fw>.json of a definition's camera, as a published path."""
    key = definitions.key(doc)
    return f"data/{key}/camera_{key}.json"


def with_camera_file(doc: dict, facts) -> dict:
    """The definition with its camera section as the camera's own file has it (`facts`, read from the tree or from a
    commit): a sample's personal records are checked by that file's (one_sample), the one source the definition's
    section is copied from; the definition as it is where there is no such file."""
    return dict(doc, camera=facts) if isinstance(facts, dict) else doc


# said after each change that puts a default's bytes into the published sample (personal_weakened)
OWN_DEFAULT = (": a default's bytes go into the published sample, so they must be the camera's own, read from the file "
               "it wrote right after Initialize, never from the owner's working file")


def personal_weakened(before, after, against: str = None) -> list:
    """How the personal records of the camera file `after` are weaker than those of `before` (each a camera file read
    as JSON; None: not there, or not JSON), each in words naming the records and never a default's bytes: the key
    gone; records no longer zeroed or set back; records newly kept from the text check (not_text); texts newly kept
    (keep_text); and what puts bytes of the list's own into the published sample, which may be the owner's: a
    default's bytes changed, a record moved from zeroed to defaults, a record newly set to a default (OWN_DEFAULT).
    `before` is an older version of the same file, or (`against`, its path) another camera file of the same model,
    which the words then name. Read loosely, as the older version may not be shaped as the kit reads it now; [] when
    `before` has no personal records."""
    def part(facts):
        pr = facts.get(PERSONAL) if isinstance(facts, dict) else None
        return pr if isinstance(pr, dict) else None

    def entries(pr, group: str) -> list:
        return [e for e in pr.get(group) if isinstance(e, dict)] if isinstance(pr.get(group), list) else []

    def ids(pr, group: str) -> set:
        got = set()
        for e in entries(pr, group):
            v = e.get("record" if group == "defaults" else "records")
            got |= {str(x).lower() for x in (v if isinstance(v, list) else [v]) if x is not None}
        return got

    def default_bytes(pr) -> dict:
        return {str(e.get("record")).lower(): str(e.get("bytes")) for e in entries(pr, "defaults")}

    def texts(pr) -> set:
        return {str(t) for t in pr.get("keep_text")} if isinstance(pr.get("keep_text"), list) else set()

    def listed(records) -> str:
        return ", ".join(sorted(records))
    old, new = part(before), part(after)
    if old is None:
        return []
    if new is None:
        return [f"has no \"{PERSONAL}\", which {against} has" if against else f"its \"{PERSONAL}\" is gone"]
    out = []
    gone = (ids(old, "zeroed") | ids(old, "defaults")) - (ids(new, "zeroed") | ids(new, "defaults"))
    if gone:
        out.append(f"does not zero or set back {listed(gone)}, which {against} does" if against else
                   f"\"{PERSONAL}\" no longer zeroes or sets back {listed(gone)}")
    kept = ids(new, "not_text") - ids(old, "not_text")
    if kept:
        out.append(f"keeps {listed(kept)} from the text check (not_text), which {against} does not" if against else
                   f"\"{PERSONAL}\" newly keeps {listed(kept)} from the text check (not_text)")
    more = texts(new) - texts(old)
    if more:
        n = f"{len(more)} text{'s' if len(more) > 1 else ''}"
        out.append(f"keeps {n} (keep_text), which {against} does not" if against else
                   f"\"{PERSONAL}\" newly keeps {n} (keep_text)")
    was, now = default_bytes(old), default_bytes(new)
    own = []
    changed = {r for r in now if r in was and now[r] != was[r]}
    if changed:                                     # never the bytes: they may be the owner's
        own.append(f"gives {listed(changed)} other default bytes than {against}" if against else
                   f"\"{PERSONAL}\" changes the default bytes of {listed(changed)}")
    moved = (set(now) & ids(old, "zeroed")) - set(was)
    if moved:
        own.append(f"sets back to a default {listed(moved)}, which {against} zeroes" if against else
                   f"\"{PERSONAL}\" moves {listed(moved)} from zeroed to defaults")
    added = set(now) - set(was) - ids(old, "zeroed")
    if added:
        own.append(f"sets {listed(added)} to a default, which {against} does not" if against else
                   f"\"{PERSONAL}\" newly sets {listed(added)} to a default")
    return out + [x + OWN_DEFAULT for x in own]


def sony_sdk(path: str) -> bool:
    """A tracked path that is Sony's SDK: anything in kit/sdk/ but its README, or one of the SDK's own files anywhere."""
    low = path.lower()
    return ((low.startswith("kit/sdk/") and low != "kit/sdk/readme.md")
            or bool(SDK_FILE_RE.search(path))
            or bool(SDK_CI_RE.search(path)))


def words(text: str) -> list:
    return re.findall(r"[a-z0-9]+", text.lower())


def runs(text: str) -> set:
    w = words(text)
    return {tuple(w[i:i + RUN]) for i in range(max(1, len(w) - RUN + 1))}


def texts(table: dict):
    for key, t in table.items():
        if t.get("help"):
            yield key, t["help"]
        if t.get("guide"):
            yield f"{key} (guide)", t["guide"]
        if t.get("affects"):
            yield f"{key} (affects)", t["affects"]
        for v, h in t.get("option_help") or []:
            yield f"{key} = {v}", h


def git(*args) -> list:
    """The paths a git command lists, one per NUL (its -z): each as it is, a non-ASCII name too, never in git's
    quoted form, which no path test would match. Stops when git does not answer: an empty list would pass the guard."""
    try:
        r = subprocess.run(["git", *args], cwd=ROOT, capture_output=True)
    except OSError as e:
        raise SystemExit(f"check_public: git is needed to list the tracked files ({e})") from None
    if r.returncode:
        raise SystemExit(f"check_public: git {' '.join(args)} failed: {r.stderr.decode('utf-8', 'replace').strip()}")
    return [p for p in r.stdout.decode("utf-8", "surrogateescape").split("\0") if p]


def ascii_strings(data: bytes, least: int = 6) -> str:
    """The printable ASCII runs of a binary file, one per line (as `strings` gives them)."""
    return "\n".join(m.decode("ascii") for m in re.findall(rb"[\x20-\x7e]{%d,}" % least, data))


def utf16_strings(data: bytes, least: int = 6) -> str:
    """The printable ASCII UTF-16LE and UTF-16BE runs of a binary file, one per line."""
    found = []
    for pat, enc in ((rb"(?:[\x20-\x7e]\x00){%d,}" % least, "utf-16-le"),
                     (rb"(?:\x00[\x20-\x7e]){%d,}" % least, "utf-16-be")):
        found += [m.decode(enc) for m in re.findall(pat, data)]
    return "\n".join(found)


def ipv4(text: str):
    """The IPv4 address a dotted quad is, leading zeros or not (192.168.001.005 too, which ipaddress refuses as
    written); None when an octet is past 255."""
    parts = [int(x) for x in text.split(".")]
    return ipaddress.IPv4Address(".".join(map(str, parts))) if all(x <= 255 for x in parts) else None


def ipv6s(text: str):
    """(as written, the address) of every IPv6 address in the text; a sentence's colon after one is not part of it."""
    for m in IP6_RE.finditer(text):
        written, addr = m.group(0), m.group(1)
        if addr.endswith(":") and not addr.endswith("::"):
            written, addr = written.replace(addr, addr[:-1], 1), addr[:-1]
        try:
            yield written, ipaddress.IPv6Address(addr)
        except ValueError:
            continue


def mac_placeholder(digits: str) -> bool:
    """Twelve hex digits (any case) one of the made-up MACs the docs use, or in RFC 7042's documentation range."""
    d = digits.upper()
    return d in MAC_PLACEHOLDERS or d.startswith(MAC_DOC_PREFIX)


def eui64_mac(ip) -> str | None:
    """The MAC an IPv6 address's interface id was made from (EUI-64: ff:fe in its middle, the universal bit flipped),
    as twelve upper-case digits; None when it was not made from one."""
    iid = int(ip) & (2 ** 64 - 1)
    if (iid >> 24) & 0xFFFF != 0xFFFE:
        return None
    mac = ((iid >> 40) << 24 | (iid & 0xFFFFFF)) ^ (0x02 << 40)
    return f"{mac:012X}"


def private6(ip) -> bool:
    """An IPv6 address of the owner's own network: unique local with its network's random 40-bit id (fd12:3456:789a::;
    fc00::/7 itself and fd00::1 are the zero id the docs use), or link-local with an interface id past the short
    placeholder kind (fe80::1) and not made from a placeholder MAC."""
    if ip in ULA6:
        return (int(ip) >> 80) & (2 ** 40 - 1) != 0
    mac = eui64_mac(ip)          # a link-local's interface id is all it says: one made from a placeholder MAC, nothing
    return ip in LINK_LOCAL6 and int(ip) & (2 ** 64 - 1) > 0xFFFF and not (mac and mac_placeholder(mac))


def addresses(text: str) -> set:
    """Every IPv4 and IPv6 address in the text, each in its one written form (str of ipaddress)."""
    out = {str(ip) for ip in map(ipv4, IP_RE.findall(text)) if ip is not None}
    return out | {str(ip.ipv4_mapped or ip) for _, ip in ipv6s(text)}


def leaks(text: str) -> list:
    """What in the text looks like the owner's network, body or person: (kind, the match)."""
    out = []
    for m in MAC_RE.finditer(text):
        if not mac_placeholder(re.sub(r"[^0-9A-Fa-f]", "", m.group(0))):
            out.append(("a MAC address", m.group(0)))
    for m in MAC_LABELLED_RE.finditer(text):
        if not mac_placeholder(m.group(1)):
            out.append(("a MAC address", m.group(1)))
    for m in IP_RE.finditer(text):
        ip = ipv4(m.group(0))
        if ip is not None and any(ip in n for n in PRIVATE_NETS) and str(ip) not in IP_PLACEHOLDERS:
            out.append(("a private network address", m.group(0)))
    for written, ip in ipv6s(text):
        mac = eui64_mac(ip)
        mapped = ip.ipv4_mapped
        if mac and not mac_placeholder(mac):
            out.append(("a MAC address (an IPv6 address made from it)", written))
        elif mapped is not None:
            if any(mapped in n for n in PRIVATE_NETS) and str(mapped) not in IP_PLACEHOLDERS:
                out.append(("a private network address", written))
        elif private6(ip):
            out.append(("a private network address", written))
    for rx in SERIAL_RES:
        out += [("a serial number", m.group(1)) for m in rx.finditer(text) if m.group(1) not in SERIAL_PLACEHOLDERS]
    for m in EMAIL_RE.finditer(text):
        if not EMAIL_OK.search(m.group(0)):
            out.append(("an e-mail address", m.group(0)))
    for rx, back in ((HOME_RE, 0), (HOME_WIN_RE, 1)):          # Windows': shown from its drive letter
        for m in rx.finditer(text):
            user, end = m.group(1), m.end()
            extra = re.match(r"(?: [A-Za-z0-9._-]+)+(?=[/\\])", text[end:])
            if extra is not None:
                user += extra.group(0)
                end += extra.end()
            if user.lower() not in HOME_OK:
                out.append(("a home folder", text[m.start() - back:end]))
    return out


def never_published(path: str) -> bool:
    """A path under private/, runs/ or kit/sdk/ (but the SDK folder's README)."""
    low = path.lower()
    return low.startswith(NEVER_TRACKED) and low != "kit/sdk/readme.md"


def macos_own(text: str, at: int, sep: str, first: str) -> bool:
    """private/ at `at` is macOS's /private/tmp, /private/var or /private/etc, an absolute path: its slash follows no
    name (the start, a space, a quote, a bracket), as in /private/tmp/x; after a folder's name it is the clone's."""
    before = text[at - 2:at] if at >= 2 else text[:at]
    return (sep == "/" and first in MACOS_PRIVATE and before.endswith("/")
            and not (len(before) == 2 and (before[0].isalnum() or before[0] in "_.")))


def private_path_problems(f: str, text: str) -> list:
    """Each path under private/ a public file names that is not one of the documented places (PRIVATE_OK) nor macOS's
    own (macos_own), with its line; a sentence's full stop after a name is not part of it. After a backslash only a
    path counts (another separator after the first name, or a file name with an extension), not a string's escape
    before a word (private\\nThe, private\\tab)."""
    out = []
    for m in PRIVATE_PATH_RE.finditer(text) if "private/" in text or "private\\" in text else ():
        sep, name, rest = m.groups()
        first = name if rest else name.rstrip(".")
        if (not first or first in PRIVATE_OK or macos_own(text, m.start(), sep, first)
                or (sep != "/" and not rest and not BACKSLASH_FILE_RE.search(first))):
            continue
        line = text.count("\n", 0, m.start()) + 1
        named = ("private" + sep + name + rest).rstrip(".")
        out.append(f"{f}:{line}: names {named}; the maintainer's own folders stay out of the public files; the "
                   f"documented locations are {PRIVATE_OK_WORDS}")
    return out


CONTROL_RE = re.compile(r"[\x00-\x1f\x7f-\x9f]")          # C0, DEL and C1, as code points


def path_problems(paths: list, ignored: list, published: dict = None) -> list:
    """The path rules (Paths, above) over `paths`; `ignored` the ones .gitignore ignores; `published` the definitions'
    samples (samples(), by default the tree's)."""
    out, published = [], samples() if published is None else published
    for f in paths:
        if CONTROL_RE.search(f):
            out.append(f"{f!r}: the name holds a control character (a newline, a tab, NUL or another); rename it: a "
                       "name that reads as two lines is never published")
        if never_published(f):
            out.append(f"{f}: {f.split('/')[0]}/ is never published (private/, runs/ and Sony's SDK stay on your "
                       "computer); git rm --cached it")
        elif sony_sdk(f):
            out.append(f"{f}: Sony's SDK is never published (its agreement: docs/RELEASING.md); only kit/sdk/README.md "
                       "is tracked")
        if f.lower().endswith(".dat") and f not in published:
            out.append(f"{f}: a settings file, and no definition names it as its sample; real ones belong in "
                       "private/camsets (kit/tools/make_sample.py makes a public one beside its definition)")
        if f.lower().endswith((".xlsx", ".xls", ".numbers")):
            out.append(f"{f}: a spreadsheet (those held real files' values); keep it in private/")
    out += [f"{f}: .gitignore ignores it, yet it is tracked (force-added): git rm --cached it" for f in ignored]
    return out


def home_address(ip) -> bool:
    """An address of the owner's network as private/config.json names one: a unicast host, not loopback, not a
    netmask or 0.0.0.0, not a documentation range nor one of the docs' placeholders (an owner who kept the example's
    reader address must still be able to commit the docs that name it)."""
    return not (ip.is_loopback or ip.is_unspecified or ip.is_multicast or ip.is_reserved
                or any(ip.version == n.version and ip in n for n in DOC_NETS) or str(ip) in IP_PLACEHOLDERS)


def private_tokens() -> tuple:
    """(home addresses, owner strings) from private/ when it is here."""
    conf = ROOT / "private" / "config.json"
    data_dir = ROOT / "private" / "data"
    owner = set()
    if data_dir.is_dir():
        for dump in sorted(data_dir.rglob("properties.json"), key=lambda p: p.as_posix()):
            try:
                loaded = json.loads(dump.read_text(encoding="utf-8"))
            except (OSError, ValueError):
                continue
            if not isinstance(loaded, list):
                continue
            for x in loaded:
                if not isinstance(x, dict):
                    continue
                text = x.get("text")
                if (
                    x.get("name") in ("SetPhotographer", "SetCopyright", "BodySerialNumber")
                    and isinstance(text, str)
                    and len(text) >= 4
                ):
                    owner.add(text)
    home = set()
    if conf.exists():
        text = conf.read_text(encoding="utf-8")
        try:
            cfg = json.loads(text)
        except ValueError as e:
            raise SystemExit(f"check_public: private/config.json is not valid JSON ({e}): its addresses and "
                             "private_strings cannot be checked") from None
        home = {a for a in addresses(text) if home_address(ipaddress.ip_address(a))}
        owner |= {s for s in cfg.get("private_strings") or [] if isinstance(s, str) and len(s) >= 4}
    return home, owner


def raw_forms(home: set) -> list:
    """The byte strings each home address can be kept as: written out (ASCII), and packed, an IPv4 address's four
    bytes in network order and reversed (a little-endian number), an IPv6 address's sixteen."""
    out = []
    for a in sorted(home):
        ip = ipaddress.ip_address(a)
        out += [a.encode("ascii"), ip.packed] + ([ip.packed[::-1]] if ip.version == 4 else [])
    return out


def raw_home(data: bytes, home: set) -> bool:
    """Whether the bytes hold a home address in any of its raw forms (raw_forms)."""
    return any(b in data for b in raw_forms(home))


def owner_problems(f: str, text: str, home: set, owner: set, holds: str = "holds") -> list:
    """private/'s own: a home network address from private/config.json, the owner's name or serial."""
    out = [f"{f}: {holds} a home network address from private/config.json"] if home and home & addresses(text) else []
    low = text.lower()
    return out + [f"{f}: {holds} the owner's name or serial from the camera's properties or private_strings"
                  for n in owner if n.lower() in low]


def link_problems(f: str, target: str, home: set = frozenset(), owner: set = frozenset(), root: Path = None) -> list:
    """A tracked link: git publishes its target's name; the file it points at is checked as a file of its own when it
    is one in the clone (content_problems), as before links were told apart. `root`: the clone it is read in."""
    root = ROOT if root is None else root
    holds = "a link whose target names"
    out = [f"{f}: {holds} {kind} ({what})" for kind, what in leaks(target)] + owner_problems(f, target, home, owner, holds)
    where = os.path.normpath((root / f).parent / target)
    try:
        rel = Path(where).relative_to(root).as_posix()
    except ValueError:
        return out + [f"{f}: a link out of the clone ({target}); publish the file itself, or nothing"]
    if never_published(rel):
        out.append(f"{f}: a link into {rel.split('/')[0]}/ ({target}), which is never published")
    return out


def image_problems(f: str, data: bytes) -> list:
    """The EXIF of a published image (its bytes) that names the body or the person (IMAGE_TAGS); none from a file
    Pillow does not read as an image, or without Pillow."""
    try:
        from PIL import Image
    except ImportError:
        return []
    try:
        with Image.open(io.BytesIO(data)) as im:
            exif = im.getexif()
            gps = exif.get_ifd(0x8825)
            tags = {**exif, **exif.get_ifd(0x8769)}
            tags[0x8825] = 1 if any(t in gps for t in (1, 2, 3, 4)) else None          # a position, not a version alone
            info = dict(im.info)
    except Exception:                                     # noqa: BLE001  not an image Pillow reads: nothing to say
        return []

    def held(v) -> bool:
        return v not in (None, b"") and (not isinstance(v, str) or v.strip() != "")
    found = [why for tag, why in IMAGE_TAGS.items() if held(tags.get(tag))]
    info_low = {str(k).lower(): v for k, v in info.items()}
    found += [why for key, why in PNG_TEXT.items() if held(info_low.get(key.lower())) and why not in found]
    xmp = info_low.get("xml:com.adobe.xmp") or info_low.get("xmp") or ""
    xmp = xmp.decode("utf-8", "replace") if isinstance(xmp, bytes) else str(xmp)
    for m in XMP_RE.finditer(xmp):
        why = "a creator's name" if m.group(1) == "creator" else "a copyright holder"
        if re.sub(r"<[^>]*>", "", m.group(0)).strip() and why not in found:
            found.append(why)
    return [f"{f}: its metadata (EXIF, PNG text or XMP) holds {', '.join(found)}; strip it before publishing (for "
            "example: open it and save a copy without metadata)"] if found else []


def content_problems(files: list, home: set, owner: set) -> list:
    """The content rules (Contents, above) over the tree's files: each read from the clone (a link's target as git
    publishes it, and the file it points at read through, as git's checkout leaves it readable)."""
    out, published = [], samples()
    for f in files:
        p = ROOT / f
        if p.is_symlink():
            out += link_problems(f, os.readlink(p), home, owner)
        if p.is_file():
            out += file_problems(f, p.read_bytes(), home, owner, published)
    return out


def _contains_owner_bytes(raw: bytes, token: str, low_raw: bytes | None = None) -> bool:
    """True when `raw` holds `token` in UTF-8 or UTF-16LE/BE (exact or case-folded ASCII)."""
    low_hay = raw.lower() if low_raw is None else low_raw
    low_t = token.lower()
    return (
        low_t.encode("utf-8") in low_hay
        or low_t.encode("utf-16-le") in low_hay
        or low_t.encode("utf-16-be") in low_hay
        or token.encode("utf-16-le") in raw
        or token.encode("utf-16-be") in raw
    )


def file_problems(f: str, data: bytes, home: set, owner: set, published: dict) -> list:
    """The content rules over one file, `f` its path and `data` its bytes (from the tree, or a commit's blob): a binary
    file by the binary rule (the published images' metadata, the definitions' samples) and its ASCII/UTF-16 strings, a
    text file by its text; `published` the definitions' samples."""
    out = []
    try:
        text, binary = data.decode("utf-8"), b"\0" in data
    except UnicodeDecodeError:
        text, binary = None, True
    if binary:
        if any(fnmatch.fnmatch(f, g) for g in FONT_OK):
            sig = FONT_SIGNATURES.get(os.path.splitext(f)[1].lower())
            if not (sig and sig(data)):
                out.append(f"{f}: under {', '.join(FONT_OK)}, which holds TrueType/OpenType font files alone "
                           f"({', '.join(sorted(FONT_SIGNATURES))}) whose bytes match their type")
        elif any(fnmatch.fnmatch(f, g) for g in BINARY_OK):
            sig = IMAGE_SIGNATURES.get(os.path.splitext(f)[1].lower())
            if sig and sig(data):
                out += image_problems(f, data)
            else:
                out.append(f"{f}: under {', '.join(BINARY_OK)}, which holds image files alone "
                           f"({', '.join(sorted(IMAGE_SIGNATURES))}) whose bytes match their type")
        elif f not in published:
            out.append(f"{f}: a binary file outside the published images ({', '.join(BINARY_OK)}), bundled fonts ({', '.join(FONT_OK)}), and the "
                       "definitions' samples: camera frames and downloads stay in runs/ and private/")
        text = "\n".join(part for part in (ascii_strings(data), utf16_strings(data)) if part)
    own = owner_problems(f, text, home, owner)
    out += own
    if binary and owner and not any("owner's name or serial" in x for x in own):
        low_data = data.lower()
        if any(_contains_owner_bytes(data, n, low_data) for n in owner):
            out.append(f"{f}: holds the owner's name or serial from the camera's properties or private_strings")
    if home and not any("home network address" in x for x in own) and raw_home(data, home):
        out.append(f"{f}: holds a home network address from private/config.json as raw bytes (written out in a "
                   "binary string, or packed)")
    out += private_path_problems(f, text)
    if f == "kit/tools/check_public.py":
        return out                                        # this file's own placeholders and patterns
    seen = set()
    for kind, what in leaks(text):
        if (kind, what) not in seen:
            seen.add((kind, what))
            out.append(f"{f}: holds {kind} ({what}); use a placeholder (see kit/tools/check_public.py)")
    return out


def sample_problems(home: set, owner: set) -> list:
    out = []
    for rel, doc in samples().items():
        sample = ROOT / rel
        if not sample.exists():
            out.append(f"{rel}: the definition names it as its sample, and it is not there")
            continue
        out += one_sample(rel, sample.read_bytes(), doc, home, owner)
    return out


def one_sample(rel: str, raw_sample: bytes, doc: dict, home: set, owner: set) -> list:
    """A definition's sample (`rel`, its bytes): no personal value, no home address or owner string, valid checksums,
    the model and firmware of the camera the definition's layout names (the camera file its sample is checked by),
    and a definition whose "model" is that layout's. Personal values by the camera file's personal records
    (make_sample.py's rules, checked against the sample as make_sample checks them against its source:
    personal_problems), each found named by the record and what the list says it holds, or a text by its length,
    never by its value: a pull request's check log is public. A list naming no record to zero or set back is said in
    a note."""
    out = []
    if home and raw_home(raw_sample, home):
        out.append(f"{rel}: holds a home network address from private/config.json (written out or packed)")
    if owner:
        low_sample = raw_sample.lower()
        for n in owner:
            if _contains_owner_bytes(raw_sample, n, low_sample):
                out.append(f"{rel}: holds the owner's name or serial from the camera's properties")
    try:
        cs = camset.parse(raw_sample, check=False, name="the sample")
    except ValueError as e:
        return out + [f"{rel}: {e}"]
    if not cs.checksums_ok:
        out.append(f"{rel}: invalid checksums")
    # the camera the definition is, by its layout (definitions.key): the camera file its sample is checked by
    layout = (doc.get("layouts") or [{}])[0] or {}
    model, firmware = layout.get("model") or doc.get("model"), layout.get("firmware")
    if doc.get("model") != model:
        out.append(f"{rel}: its definition names the model {doc.get('model')} and its layout the {model}: a definition "
                   f"is one model's, and its sample is checked by the camera file its layout names "
                   f"({camera_file_of(doc)}), so the two must be the same")
    if cs.model != model:
        out.append(f"{rel}: a {cs.model} file, the sample of the {model}'s definition")
    elif firmware and cs.firmware != firmware:
        out.append(f"{rel}: a firmware {cs.firmware} file, the sample of the {model} firmware {firmware} "
                   "definition: its personal records are checked by that firmware's camera file, so make the sample "
                   "from a file this firmware wrote")
    # which records hold an owner's own data: the camera's own file's personal records (make_sample.py's), each body's
    camera = doc.get("camera") if isinstance(doc.get("camera"), dict) else {}
    try:
        rules = personal_rules(camera)
    except ValueError as e:
        return out + [f"{rel}: {camera_file_of(doc)}: {e}"]
    if rules is None:
        return out + [f"{rel}: not shown clean: " + missing_words(camera_file_of(doc), doc["model"])]
    bad = personal_problems(rules, cs, "the sample")
    if bad:
        return out + [f"{rel}: not shown clean: {camera_file_of(doc)}'s \"personal_records\": {why}" for why in bad]
    if not rules.protects():
        print(f"note: {rel}: " + empty_note(camera_file_of(doc)), file=sys.stderr)
    for si, sec in enumerate(cs.sections):
        for rid, r in sec.items():
            default = rules.defaults.get(rid)
            if default is not None and r.raw != default[0]:          # its value never printed: it can be the owner's
                out.append(f"{rel} section {si} {rid_text(rid)}: not the camera's default "
                           f"({default[1] or 'personal record'})")
            why = personal(rid, r.raw, rules)
            if why and any(r.raw):
                out.append(f"{rel} section {si} {rid_text(rid)}: unscrubbed personal value "
                           f"({shown_why(rid, why, rules)})")
    return out


def _guide_text_target(f: str) -> str | None:
    """Return 'py', 'text', or None depending on whether `f` is scanned against Sony In-Camera Guide runs."""
    if f.startswith("kit/") and f.endswith(".py"):
        return "py"
    if (
        f in ("README.md", "CHANGELOG.md", "AGENTS.md", "CONTRIBUTING.md")
        or f.startswith(("data/", "docs/"))
        or (f.startswith("editor/src/") and f.endswith(".rs"))
        or (f.startswith("editor/web/") and f.endswith((".html", ".js", ".css")))
    ):
        return "text"
    return None


def _definition_own_help_problems(p: Path, doc: dict) -> tuple[list, set, set]:
    out = []
    rel = p.relative_to(ROOT).as_posix()
    why = help_files.refused(help_files.own_path(doc), doc)
    if why:          # another camera's help under this one's name: said once, not as every setting's text differing
        out.append(f"{paths.shown(help_files.own_path(doc))}: not this definition's help file: {why}")
    own = {} if why else help_files.read(help_files.own_path(doc), doc)
    for s in doc["settings"] if not why else []:
        mine = own.get(s["key"]) or {}
        for f in ("help", "guide", "affects", "option_help"):
            if s.get(f) and s[f] != mine.get(f):
                out.append(f"{rel} {s['key']} {f}: not the text of {help_files.own_path(doc).relative_to(ROOT)}")
    sony = help_files.read(help_files.PRIVATE / help_files.name(doc), doc)
    if not sony:
        return out, set(), set()
    theirs = set().union(*(runs(t) for _, t in texts(sony)))
    published = dict(texts(own))
    published.update((f"{s['key']} ({rel})", s["help"]) for s in doc["settings"] if s.get("help"))
    published.update((f"{s['key']} guide ({rel})", s["guide"]) for s in doc["settings"] if s.get("guide"))
    published.update((f"{s['key']} affects ({rel})", s["affects"]) for s in doc["settings"] if s.get("affects"))
    published.update((f"{s['key']} = {v} ({rel})", h) for s in doc["settings"] for v, h in (s.get("option_help") or []))
    for where, t in published.items():
        if runs(t) & theirs:
            out.append(f"{where}: shares {RUN} words in a row with the camera's In-Camera Guide text")
    return out, theirs, menu_names(doc)


def _tracked_guide_problems(tracked: list, theirs: set, names: set) -> list:
    out = []
    if not theirs:
        return out
    seen_kit: set[str] = set()
    for f in tracked:
        kind = _guide_text_target(f)
        if kind is None:
            continue
        if kind == "py":
            seen_kit.add(Path(f).as_posix())
        try:
            text = (ROOT / f).read_text(encoding="utf-8")
        except (OSError, UnicodeDecodeError):
            continue
        out += guide_problems(f, text, theirs, names, python=(kind == "py"))
    kit_dir = ROOT / "kit"
    if kit_dir.is_dir():
        for kp in sorted(kit_dir.rglob("*.py")):
            rel = kp.relative_to(ROOT).as_posix()
            if rel in seen_kit or rel.startswith("kit/sdk/"):
                continue
            try:
                text = kp.read_text(encoding="utf-8")
            except (OSError, UnicodeDecodeError):
                continue
            out += guide_problems(str(kp.relative_to(ROOT)), text, theirs, names, python=True)
    return out


def help_problems(tracked: list) -> list:
    out, all_theirs, all_names = [], set(), set()
    for p, doc in definition_files():
        found, theirs, names = _definition_own_help_problems(p, doc)
        out += found
        all_theirs |= theirs
        all_names |= names
    if all_theirs:
        out += _tracked_guide_problems(tracked, all_theirs, all_names)
    return out


def definition_help_problems(p: Path, doc: dict, tracked: list) -> list:
    out, theirs, names = _definition_own_help_problems(p, doc)
    if not theirs:
        return out
    return out + _tracked_guide_problems(tracked, theirs, names)


def menu_names(doc: dict) -> set:
    """A definition's menu names of three words or more (guide_problems lets a shared run that holds one pass)."""
    # data/ and docs/ name the camera's settings all the time: a shared run that holds a whole menu name of three
    # words or more ("when Rec. Media dur HDMI Output is On") is the name, not Sony's prose
    return {n for n in (tuple(words(s.get("name") or "")) for s in doc.get("settings") or []) if len(n) >= 3}


def guide_problems(f: str, text: str, theirs: set, names: set, python: bool = None) -> list:
    """A file of data/ or docs/ (its text) that shares a run of eight words with the camera's In-Camera Guide text
    (`theirs`, its runs) but for a menu name (`names`), or a Python file's strings that do, each with its line;
    `python` tells a kit/ Python file (by default: its name ends in .py)."""
    if python is None:
        python = f.endswith(".py")
    if not python:
        def a_name(run: tuple) -> bool:
            return any(run[i:i + len(n)] == n for n in names for i in range(RUN - len(n) + 1))
        hit = any(not a_name(r) for r in runs(text) & theirs)
        return [f"{f}: shares {RUN} words in a row with the camera's In-Camera Guide text"] if hit else []
    try:
        tree = ast.parse(text)
    except (SyntaxError, ValueError):
        return []
    return [f"{f}:{node.lineno}: shares {RUN} words in a row with the camera's In-Camera Guide text"
            for node in ast.walk(tree)
            if (isinstance(node, ast.Constant) and isinstance(node.value, str) and len(node.value.split()) >= RUN
                and runs(node.value) & theirs)]


def problems(everything: bool = True) -> list:
    """Everything the guard refuses. everything=False reads the contents of the staged files only (a commit's);
    with nothing staged it reads them all."""
    if not (ROOT / "private").exists():
        print("note: private/ not present; skipping the checks that read it (the name, the addresses, Sony's help "
              "text); the generic ones still run", file=sys.stderr)
    tracked = git("ls-files", "-z")
    staged = git("diff", "--cached", "--name-only", "-z", "--diff-filter=ACMR")
    ignored = git("ls-files", "-z", "-ci", "--exclude-standard")
    out = path_problems(sorted(set(tracked) | set(staged)), ignored)
    home, owner = private_tokens()
    out += content_problems(tracked if everything or not staged else staged, home, owner)
    out += sample_problems(home, owner)
    out += lean_problems()
    out += data_problems()
    out += help_problems(tracked)
    return out


def data_problems() -> list:
    """Each file of a camera's data folder that carries what decision 16 keeps private (datafiles.evidence_in_public),
    place by place (the first five of each, and how many in all)."""
    out = []
    for d in datafiles.camera_folders(ROOT / "data"):
        for p in sorted(d.iterdir(), key=lambda p: p.name):
            if not p.is_file() or p.suffix not in (".json", ".jsonl"):
                continue
            found = datafiles.evidence_in_public(p)
            rel = p.relative_to(ROOT).as_posix()
            if datafiles.kind_of(p) in (*datafiles.PRIVATE_WHOLE, "coverage"):
                out += [f"{rel}: {why}" for why in found]          # the one line, with what to do
                continue
            where = ("the reset file is lean, by hand (docs/DATA_CONTRACTS.md, \"The reset file\")"
                     if datafiles.kind_of(p) == "settings_reset" else
                     "write it again with kit/tools/coverage.py --write, which keeps runs, days, hashes and values in "
                     f"private/evidence/{d.name}/" if datafiles.kind_of(p) == "seen" else
                     f"the kit keeps it in private/evidence/{d.name}/")
            out += [f"{rel}: carries evidence ({why}); {where}" for why in found[:5]]
            if len(found) > 5:
                out.append(f"{rel}: {len(found)} places of evidence in all")
    return out


MENU_FIELDS = ("name", "label", "modes", "main_tiles", "hover")             # a camera menu (camera.menus)
MENU_PLACE = ("row", "row_at", "row_tab", "row_group", "under_option", "row_icons")       # a place in a menu (row_places)


def icon_words(doc: dict) -> set:
    """The words a definition's row_icons may hold: the camera's ROW_ICONS hand table's (data/<model>_fw<fw>/
    hand_tables_<model>_fw<fw>.json), a short fixed vocabulary of what its icons mean; none without the table."""
    try:
        f = datafiles.hand_tables_file(definitions.key(doc))
    except Exception:            # a document that names no camera: no table
        return set()
    return set((json.loads(f.read_text(encoding="utf-8-sig")).get("ROW_ICONS") or {}).values()) if f.exists() else set()
PAGE_COUNTER = re.compile(r"^\s*(page\s*)?(\d+)\s*/\s*(\d+)\s*$", re.I)       # "38/63": moves with the camera's state


def page_counter(label: str) -> bool:
    """Whether a row, tab or group label is a page counter: "Page N/M", or "N/M" with a menu's two-digit total (M of 10
    or more, N not past it). A row's label is a name, never a value: a fraction written as one (a step "1/3", "2/3")
    has a one-digit total, while the camera's menus run to dozens of pages. An option's name ("1/60", a shutter
    speed) is no label of these and is never held to it."""
    m = PAGE_COUNTER.match(label or "")
    return bool(m) and (bool(m[1]) or (int(m[3]) >= 10 and int(m[2]) <= int(m[3])))


def menu_problems(doc: dict, *, blob: bool = False) -> list:
    """Each place a definition's camera menus say more than names and places (decision 16): a camera menu or a place in
    a menu holding a field it does not have (a row's state, an option list read off a carousel, a page), a row_menus or
    row_places name no camera menu has, a row, tab or group label that is a page counter ("38/63", "Page 38/63", which
    move with My Menu's pages: page_counter), one that is one of My Menu's item pages however written (camera.text.
    my_menu_name and a number, "MyMenu1", "★My Menu1", "My Menu Page 1": what the owner put there,
    camkit.placement.item_page), a row on My Menu's tab outside its setting page (an owner's item), row_menus or
    row_places on a copy (which follows its setting), row_icons that is not one item per label of its row, each null
    or one of the camera's icon words (icon_words: no place and no value, a fixed vocabulary), at least one not null,
    a row whose settings disagree on its row_icons (icons_disagree), and a grey_in, inactive_if or inactive_when out of
    camkit.grey_rules' shapes (the camera's own mode names, within the menus that list the row; hdmi_device only true;
    no rule on the live-mode record; nothing of how it was measured, a look never: grey_rules.problems)."""
    cam = doc.get("camera") or {}
    menus = cam.get("menus")
    mine = ((cam.get("text") or {}).get("my_menu_name")) or "My Menu"
    out, names = [], set()
    for i, m in enumerate(menus or []):
        if not isinstance(m, dict):
            out.append(f"camera.menus[{i}] is no menu")
            continue
        out += [f"camera.menus[{i}] holds {f!r}" for f in m if f not in MENU_FIELDS]
        names.add(m.get("name"))

    def labels(where, *texts, option=None):
        return [f"{where}: {x!r} is a page counter" for x in texts if isinstance(x, str) and page_counter(x)] + \
            [f"{where}: {x!r} is one of {mine}'s item pages" for x in (*texts, option)
             if isinstance(x, str) and placement.item_page(x, mine)]

    def not_labels(where, place):
        return [f"{where}: {f} is no label" for f in ("row_tab", "row_group", "under_option")
                if place.get(f) is not None and not isinstance(place[f], str)]

    words = icon_words(doc) if not blob else None
    icon_pat = re.compile(hand_tables.ICON_WORDS) if blob else None

    def icons(where, place):
        got = place.get("row_icons")
        if got is None:
            return []
        row = place.get("row") or []
        if not isinstance(got, list) or len(got) != len(row) or not row:
            return [f"{where}: row_icons is not one item per label of its row"]
        if blob:
            bad = [f"{where}: row_icons holds {w!r}, not one of the icon words ({hand_tables.ICON_WORDS})"
                   for w in got if w is not None and (not isinstance(w, str) or not icon_pat.fullmatch(w))]
        else:
            bad = [f"{where}: row_icons holds {w!r}, none of the camera's icon words (ROW_ICONS)"
                   for w in got if w is not None and w not in words]
        return bad + ([f"{where}: row_icons names no word"] if not any(got) else [])

    def on_my_menu(where, tab, group):
        if not isinstance(tab, str) or not isinstance(group, str):
            return []                    # no label: not_labels says so
        if placement.norm(tab) == placement.norm(mine) and \
                not placement.norm(group).startswith(placement.norm(mine) + "setting"):
            return [f"{where}: a row on {mine}'s tab outside its setting page ({group!r}): one of the owner's own items"]
        return []
    for s in doc.get("settings") or []:
        k = s.get("key")
        if ("row_menus" in s or "row_places" in s) and menus is None:
            out.append(f"{k}: row_menus or row_places without camera.menus")
        if s.get("copy_of") and ("row_menus" in s or "row_places" in s):
            out.append(f"{k}: row_menus on a copy, which follows its setting ({s['copy_of']})")
        out += not_labels(k, s)
        if s.get("row"):
            out += on_my_menu(k, s.get("row_tab") or s.get("tab"), s.get("row_group") or s.get("group"))
        out += [f"{k}: row_menus names {n!r}, no camera menu" for n in s.get("row_menus") or [] if n not in names]
        out += labels(f"{k}: row", *(s.get("row") or []), s.get("row_tab"), s.get("row_group"), option=s.get("under_option"))
        out += icons(k, s)
        for n, place in (s.get("row_places") or {}).items():
            where = f"{k}: row_places[{n!r}]"
            if n not in names or n not in (s.get("row_menus") or []):
                out.append(f"{where}: no camera menu of the setting's row_menus")
            if not isinstance(place, dict):
                out.append(f"{where} is no place")
                continue
            out += [f"{where} holds {f!r}" for f in place if f not in MENU_PLACE]
            out += [f"{where}: row holds {x!r}, not a label" for x in place.get("row") or [] if not isinstance(x, str)]
            out += not_labels(where, place)
            out += icons(where, place)
            out += labels(where, *(place.get("row") or []), place.get("row_tab"), place.get("row_group"),
                          option=place.get("under_option"))
            out += on_my_menu(where, place.get("row_tab") or s.get("row_tab") or s.get("tab"),
                              place.get("row_group") or s.get("row_group") or s.get("group"))
    return out + icons_disagree(doc) + grey_rules.problems(doc)


def icons_disagree(doc: dict) -> list:
    """Each row whose settings disagree on what its icon means (row_icons, at that level: a word, another or none),
    in a place or a menu's place: the editor draws a heading's words only where every setting on or under the row gives
    the same, so the writer gives them alike (camkit.placement.with_icons, one row one node). Not compared yet: one
    setting's own place as a menu shows it against another's row_places entry for that same menu (no such case on
    the one row_places entry, 0x02e7's, carries no icons); a menu's own grouping would have to merge the two."""
    said = collections.defaultdict(set)          # (menu or None, tab, labels, row_at) down to a level -> its words
    for s in doc.get("settings") or []:
        tab = s.get("row_tab") or s.get("tab")
        for menu, place in [(None, s)] + [(m, p) for m, p in (s.get("row_places") or {}).items() if isinstance(p, dict) and p.get("row")]:
            row, at = place.get("row") or [], place.get("row_at") or []
            got = place.get("row_icons") if isinstance(place.get("row_icons"), list) else []
            for i in range(min(len(row), len(at))):
                where = place.get("row_tab") or tab          # a field no label is said apart (not_labels), never a crash here
                said[(menu, str(where), tuple(map(str, row[:i + 1])), tuple(map(str, at[:i + 1])))].add(
                    got[i] if i < len(got) and isinstance(got[i], (str, type(None))) else None)
    return [f"row {' > '.join(labels)}{f' in {menu}' if menu else ''}: its settings disagree on row_icons "
            f"({', '.join(sorted(map(str, words)))})" for (menu, _, labels, _), words in sorted(said.items(), key=str) if len(words) > 1]


MENU_WORDS = ("its camera menus say more than names and places ({why}): mend the camera's MENUS or HAND_PLACES table "
              "or its menu tree, then write the definition again (kit/definition_update.py --write)")


_HELP_SENTENCE_RE = re.compile(r"\b(?:after|when|is pressed|shoots)\b", re.I)


def help_sentence_problems(doc: dict) -> list:
    """Flag leaked Help Guide prose sentences sitting in an option's discrete `values` list."""
    out = []
    for s in doc.get("settings") or ():
        k = s.get("key")
        for pair in s.get("values") or ():
            if not (isinstance(pair, list) and len(pair) == 2 and isinstance(pair[1], str)):
                continue
            lab = pair[1].strip()
            if len(lab) > 48 and lab.endswith(".") and _HELP_SENTENCE_RE.search(lab):
                out.append(f"{k}: value {pair[0]} carries a Help Guide sentence ({lab[:40]}...) instead of an option label")
    return out


def lean_problems() -> list:
    """Each definition that carries the mapping's evidence (definitions.evidence_in_public), place by place (the first
    five of each, and how many in all)."""
    out = []
    for p, doc in definition_files():
        found = definitions.evidence_in_public(doc, p.read_text(encoding="utf-8"))
        rel = p.relative_to(ROOT).as_posix()
        out += [f"{rel}: carries evidence ({why}); kit/definition_update.py --write keeps it in private/evidence/"
                for why in found[:5]]
        if len(found) > 5:
            out.append(f"{rel}: {len(found)} places of evidence in all")
        menus = menu_problems(doc)
        out += [f"{rel}: " + MENU_WORDS.format(why=why) for why in menus[:5]]
        if len(menus) > 5:
            out.append(f"{rel}: {len(menus)} places its camera menus say more in all")
        refs = grey_rules.reference_problems(doc)
        out += [f"{rel}: {why}" for why in refs[:5]]
        if len(refs) > 5:
            out.append(f"{rel}: {len(refs)} broken grey-rule references in all")
        helps = help_sentence_problems(doc)
        out += [f"{rel}: {why}" for why in helps[:5]]
        if len(helps) > 5:
            out.append(f"{rel}: {len(helps)} leaked Help Guide sentences in option values in all")
        structs = structural_problems(p, doc)
        out += [f"{rel}: {why}" for why in structs[:5]]
        if len(structs) > 5:
            out.append(f"{rel}: {len(structs)} structural invariant problems in all")
    return out


def structural_problems(p: Path | None, doc: dict, *, blob: bool = False) -> list[str]:
    """Cross-body structural invariants: volatile records never camera-proved, valid relational links
    (copy_of/copies/keeps_apart/at_most/at_least), valid multi-section mirrors against the sample, and camera metadata sync."""
    out: list[str] = []
    settings = doc.get("settings")
    if not isinstance(settings, list):
        return out
    try:
        key = definitions.key(doc)
    except Exception:
        key = None
    doc_tier = doc.get("provenance", {}).get("evidence_tier") if isinstance(doc.get("provenance"), dict) else None
    by_key = {s["key"]: s for s in settings if isinstance(s, dict) and isinstance(s.get("key"), str)}

    cam_doc: dict = {}
    if not blob and key:
        cam_file = ROOT / "data" / key / f"camera_{key}.json"
        if cam_file.is_file():
            with contextlib.suppress(ValueError):
                loaded = json.loads(cam_file.read_text(encoding="utf-8-sig"))
                if isinstance(loaded, dict):
                    cam_doc = loaded

    volatile: set[int] = set()
    for vr in cam_doc.get("volatile_records") or ():
        with contextlib.suppress(ValueError):
            volatile.add(int(str(vr), 0))

    for s in settings:
        if not isinstance(s, dict):
            continue
        k = s.get("key")
        if volatile and s.get("area") == "global" and s.get("id") in volatile and isinstance(s.get("proved"), dict):
            tier = s["proved"].get("evidence_tier") or doc_tier
            if tier != "unverified":
                out.append(f"{k}: volatile record marked camera-proved (tier={tier or 'camera_proved'})")
        c_of = s.get("copy_of")
        if c_of:
            if c_of == k:
                out.append(f"{k}: copy_of points to itself")
            elif c_of not in by_key:
                out.append(f"{k}: copy_of references missing setting {c_of!r}")
            elif isinstance(by_key[c_of], dict) and by_key[c_of].get("copy_of"):
                out.append(f"{k}: copy_of points to another copy {c_of!r}")
            if "row_mode" in s:
                out.append(f"{k}: copy_of setting carries row_mode ({s['row_mode']!r})")
        for field in ("copies", "keeps_apart"):
            for ref in s.get(field) or ():
                rk = ref.get("setting") if isinstance(ref, dict) else ref
                if rk == k:
                    out.append(f"{k}: {field} points to itself")
                elif rk not in by_key:
                    out.append(f"{k}: {field} references missing setting {rk!r}")
        for field in ("at_most", "at_least"):
            lim = s.get(field)
            if isinstance(lim, dict):
                rk = lim.get("setting")
                if rk == k:
                    out.append(f"{k}: {field} points to itself")
                elif rk not in by_key:
                    out.append(f"{k}: {field} references missing setting {rk!r}")

    cam = doc.get("camera") if isinstance(doc.get("camera"), dict) else {}
    mirrors = cam.get("mirrors") or []
    if not blob and isinstance(cam.get("file"), dict) and isinstance(mirrors, list) and mirrors and p is not None:
        sname = cam.get("sample")
        samp = p.parent / str(sname) if isinstance(sname, str) and sname and Path(sname).name == sname else None
        if samp is not None and samp.is_file():
            try:
                cs = camset.read(samp, block=camset.Block.parse(cam["file"]))
            except Exception as exc:
                out.append(f"mirrors: sample {samp.name} failed container parse ({exc})")
                cs = None
            if cs is not None:
                for idx, m in enumerate(mirrors):
                    if not isinstance(m, dict):
                        out.append(f"mirrors[{idx}]: not an object")
                        continue
                    fs, secs = m.get("first_section"), m.get("sections") or []
                    lr, sr = m.get("live_record"), m.get("set_record")
                    live = cs.sections[0].get(lr) if cs.sections else None
                    if not isinstance(fs, int) or fs < 1 or not isinstance(secs, list) or not secs:
                        out.append(f"mirrors[{idx}]: invalid first_section={fs!r} or empty sections")
                        continue
                    if len(set(secs)) != len(secs):
                        out.append(f"mirrors[{idx}]: duplicate section in {secs!r}")
                        continue
                    if live is None:
                        out.append(f"mirrors[{idx}]: live_record {lr} absent in section 0 of {samp.name}")
                        continue
                    stride = m.get("element_bytes") or live.size
                    if not isinstance(stride, int) or stride <= 0 or len(live.raw) < stride * len(secs) or len(live.raw) % stride != 0:
                        out.append(f"mirrors[{idx}]: live_record {lr} length {len(live.raw)} incompatible with stride {stride} x {len(secs)}")
                        continue
                    for sec_i in secs:
                        if not isinstance(sec_i, int) or sec_i < fs or sec_i - fs >= len(secs) or sec_i >= len(cs.sections):
                            out.append(f"mirrors[{idx}]: section {sec_i!r} out of range for {samp.name}")
                            continue
                        set_rec = cs.sections[sec_i].get(sr)
                        if set_rec is None or len(set_rec.raw) != stride:
                            got_len = len(set_rec.raw) if set_rec is not None else None
                            out.append(f"mirrors[{idx}]: section {sec_i} set_record {sr} length {got_len} != {stride}")

    if cam_doc:
        if cam_doc.get("base_iso") is not None and cam.get("base_iso") != cam_doc.get("base_iso"):
            out.append(f"camera.base_iso disagrees with camera_{key}.json ({cam.get('base_iso')!r} != {cam_doc.get('base_iso')!r})")
        if isinstance(cam_doc.get("memory_sets"), dict):
            expected_ms = {mk: mv for mk, mv in cam_doc["memory_sets"].items() if mk != "screen"}
            if cam.get("memory_sets") != expected_ms:
                out.append(f"camera.memory_sets disagrees with camera_{key}.json")

    return out


def _git_bytes(*args, repo: Path = ROOT, stdin: bytes = None) -> bytes:
    """A git command's output as bytes, run in `repo` (fed `stdin`); stops in plain words when git fails (a range this
    clone does not hold)."""
    try:
        r = subprocess.run(["git", *args], cwd=repo, capture_output=True, input=stdin)
    except OSError as e:
        raise SystemExit(f"check_public: git is needed to read the commits ({e})") from None
    if r.returncode:
        raise SystemExit(f"check_public: git {' '.join(args)} failed: {r.stderr.decode('utf-8', 'replace').strip()}")
    return r.stdout


DATA_PATH = re.compile(r"data/([^/]+)/([^/]+\.jsonl?)")
DEFINITION_PATH = re.compile(r"editor/definitions/[^/]+\.json")
CAMERA_FILE_PATH = re.compile(r"data/([^/]+)/camera_\1\.json")


def model_of(camera_file: str) -> str:
    """The model a camera file's path names (data/<model>_fw<fw>/camera_<model>_fw<fw>.json: <model>)."""
    key = CAMERA_FILE_PATH.fullmatch(camera_file).group(1)
    m = paths.KEY.match(key)
    return m.group("model") if m else key


def range_bases(spec: str, commits: list, repo: Path) -> list:
    """The commits a range's end is compared with for what it drops (commit_problems): the parents of its oldest
    commit (where its own first commit started) and the range's own base, BASE of BASE..HEAD (of BASE...HEAD, the
    merge base): a branch cut from an older main that merges main and then drops a record is caught by the second.
    A base may hold no camera file at all (a new camera): nothing is compared from it."""
    out = _git_bytes("rev-list", "--parents", "-n", "1", commits[0], repo=repo).decode().split()[1:]
    if "..." in spec:
        a, b = spec.split("...", 1)
        out += _git_bytes("merge-base", a or "HEAD", b or "HEAD", repo=repo).decode().split()[:1]
    elif ".." in spec:
        out += _git_bytes("rev-parse", "--verify", f"{spec.split('..', 1)[0] or 'HEAD'}^{{commit}}",
                          repo=repo).decode().split()
    return list(dict.fromkeys(out))


def blob_problems(path: str, text: str) -> list:
    """What a commit's version of `path` (its contents `text`) publishes that is private: a private-whole data file or
    one that is not lean (datafiles.evidence_in_public), a definition that carries evidence."""
    m = DATA_PATH.fullmatch(path)
    if m and paths.KEY.match(m.group(1)):
        return datafiles.evidence_in_public(Path(path), text)[:5]
    if DEFINITION_PATH.fullmatch(path):
        try:
            doc = json.loads(text)
        except ValueError:
            return []
        if not isinstance(doc, dict):
            return []
        return (
            definitions.evidence_in_public(doc, text)
            + [MENU_WORDS.format(why=why) for why in menu_problems(doc, blob=True)]
            + grey_rules.reference_problems(doc)
            + help_sentence_problems(doc)
            + structural_problems(Path(path), doc, blob=True)
        )[:5]
    return []


def _changed(c: str, repo: Path) -> list:
    """[(path, mode, blob id)] of what commit `c` adds or changes, as git's raw diff gives them (-c: a merge's own
    paths, those that differ from every parent; what it brings from a parent in the range is that parent's commit's,
    read there, and from one outside it, such as the project's main, is public already). The new side is the last
    mode and the last id of each entry; a submodule (mode 160000) is kept, its id a commit, not a blob."""
    raw = _git_bytes("diff-tree", "-r", "-c", "--root", "--no-commit-id", "--no-abbrev", "-z", "--diff-filter=ACMRT",
                     c, repo=repo).decode("utf-8", "surrogateescape").split("\0")
    out, i = [], 0
    while i + 1 < len(raw):
        head, path = raw[i], raw[i + 1]
        i += 2
        if not head.startswith(":"):
            continue
        n = len(head) - len(head.lstrip(":"))          # one colon per parent
        fields = head.lstrip(":").split(" ")
        out.append((path, fields[n], fields[2 * n + 1]))
    return out


OBJECT_ID = re.compile(r"[0-9a-f]{40}|[0-9a-f]{64}")


class Unreadable(Exception):
    """git's answer is not the object asked for, or not ended as git ends one: the stream is not to be trusted after
    it, so nothing more is read from it."""


class _Objects:
    """One long-lived git cat-file --batch: read(oid) gives one object's bytes, asked for by its id alone (never a
    <commit>:<path> name, which a path holding a newline would split into two requests), None for one git does not
    hold. Each answer's header must name the id asked for and the object must be followed by its newline, else
    Unreadable. Each is read when asked for and kept by no one here, so a range of many commits that each change a
    large file holds one version at a time."""

    def __init__(self, repo: Path):
        try:
            self.git = subprocess.Popen(["git", "cat-file", "--batch"], cwd=repo, stdin=subprocess.PIPE,
                                        stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
        except OSError as e:
            raise SystemExit(f"check_public: git is needed to read the commits ({e})") from None

    def read(self, oid: str):
        if not OBJECT_ID.fullmatch(oid or ""):
            raise Unreadable(f"{oid!r} is not an object id: objects are read by their ids alone")
        self.git.stdin.write(oid.encode("ascii") + b"\n")
        self.git.stdin.flush()
        header = self.git.stdout.readline()
        if not header:
            raise SystemExit("check_public: git cat-file --batch stopped answering")
        if not header.endswith(b"\n"):
            raise Unreadable(f"git's answer for {oid} is cut short")
        fields = header[:-1].split(b" ")
        if fields[0] != oid.encode("ascii"):
            raise Unreadable(f"git answered for {fields[0].decode('ascii', 'replace')!r} when {oid} was asked for")
        if fields[1:] == [b"missing"]:          # nothing follows
            return None
        if len(fields) != 3 or not fields[2].isdigit():
            raise Unreadable(f"git's answer for {oid} is not an object's header")
        size = int(fields[2])
        data = self.git.stdout.read(size)
        if len(data) != size or self.git.stdout.read(1) != b"\n":          # the newline after the object
            raise Unreadable(f"git's answer for {oid} does not end where its header says")
        return data

    def close(self):
        if self.git.stdin and not self.git.stdin.closed:
            self.git.stdin.close()
        self.git.stdout.close()
        self.git.wait()


NOT_READABLE = ("not readable: git does not hold this version (a shallow or partial clone); fetch the full history "
                "(git fetch --unshallow) and check again")


def _tree_blobs(commit: str, folder: str, repo: Path) -> list:
    """[(path, blob id)] of the files under `folder` in `commit`'s tree, from ls-tree -z (each entry "mode type
    id<TAB>path", NUL-ended: a path holding a newline stays one path); a submodule or a tree is left out."""
    out = []
    for entry in _git_bytes("ls-tree", "-r", "-z", commit, "--", folder, repo=repo).split(b"\0"):
        if not entry:
            continue
        meta, _, path = entry.partition(b"\t")
        fields = meta.split(b" ")
        if len(fields) == 3 and fields[1] == b"blob":
            out.append((path.decode("utf-8", "surrogateescape"), fields[2].decode("ascii")))
    return out


def _ignored(names: list, repo: Path) -> set:
    """The paths .gitignore (the clone's own, as checked out) ignores, whether or not they are tracked."""
    if not names:
        return set()
    try:
        r = subprocess.run(["git", "check-ignore", "--no-index", "-z", "--stdin"], cwd=repo, capture_output=True,
                           input=b"".join(n.encode("utf-8", "surrogateescape") + b"\0" for n in names))
    except OSError as e:
        raise SystemExit(f"check_public: git is needed to read the commits ({e})") from None
    if r.returncode not in (0, 1):          # 1: none of them ignored
        raise SystemExit(f"check_public: git check-ignore failed: {r.stderr.decode('utf-8', 'replace').strip()}")
    return {p for p in r.stdout.decode("utf-8", "surrogateescape").split("\0") if p}


def guide_runs() -> tuple:
    """(the runs of eight words of the camera's In-Camera Guide text in private/help/, the menu names of three words
    or more) over every definition of the tree; nothing when private/help/ is not here."""
    theirs, names = set(), set()
    for _, doc in definition_files():
        sony = help_files.read(help_files.PRIVATE / help_files.name(doc), doc)
        if sony:
            theirs |= set().union(*(runs(t) for _, t in texts(sony)))
            names |= menu_names(doc)
    return theirs, names


def commit_problems(spec: str, repo: Path = ROOT) -> list:
    """Each commit of the range `spec` (BASE..HEAD, oldest first) checked as --all checks the tree, on the files it
    adds or changes: the path rules (never published, Sony's SDK, a settings file no definition names as its sample, a
    spreadsheet, a file .gitignore ignores), the content rules (a binary file outside the published images and the
    samples, an image's metadata, a link's target, the leaks, a private/ path, private/'s own addresses and names, a
    sample's personal values), a data file or definition carrying what decision 16 keeps private (blob_problems) and
    the camera's In-Camera Guide text; a submodule (gitlink) by the path rules alone. Read from git's objects
    (diff-tree, one long-lived cat-file --batch, each blob read and judged in its turn and dropped after), nothing
    checked out: a pull request publishes every commit of its branch, not only its last tree. A version seen again at
    the same path (a revert) is not read or judged again. The samples are those the range's last commit's
    definitions name, checked by the personal records of the last commit's camera files; and a camera file whose
    personal records the range weakens (personal_weakened: each of its bases, range_bases, against its last commit;
    a camera file new in the range against a base's camera file of the same model) is a problem for the maintainer's
    eye, as the list a sample is checked by would otherwise shrink in the same pull request as the sample."""
    commits = _git_bytes("rev-list", "--reverse", spec, repo=repo).decode().split()
    if not commits:
        return []
    changed = {c: _changed(c, repo) for c in commits}
    last = commits[-1]
    defs = _tree_blobs(last, "editor/definitions/", repo)
    # each camera's own file in the last commit: what its sample's personal records are checked by (with_camera_file)
    camera_blobs = {n: b for n, b in _tree_blobs(last, "data/", repo) if CAMERA_FILE_PATH.fullmatch(n)}
    # and at each base of the range (range_bases): what the range's end is compared with (personal_weakened)
    base_blobs = {b: {n: blob for n, blob in _tree_blobs(b, "data/", repo) if CAMERA_FILE_PATH.fullmatch(n)}
                  for b in range_bases(spec, commits, repo)}
    ignored = _ignored(sorted({f for c in commits for f, _, _ in changed[c]}), repo)
    home, owner = private_tokens()
    theirs, names = guide_runs()
    objects, judged, out = _Objects(repo), {}, []
    try:
        def facts(blob):
            data = objects.read(blob)
            try:
                return json.loads(data.decode("utf-8")) if data is not None else None
            except ValueError:                        # not JSON: the definition's own camera section stands
                return None
        cameras = {n: facts(blob) for n, blob in camera_blobs.items()}
        weaker = {}
        before = {(b, n): facts(blob) for b, blobs in base_blobs.items() for n, blob in blobs.items()}
        for (_b, n), was in sorted(before.items()):
            for why in personal_weakened(was, cameras.get(n)):
                weaker.setdefault((n, why), None)
        # a camera file new in the range, for a model a base holds another camera file of (another firmware): what
        # that model's list holds and the new one lacks
        known = {n for _b, n in before}
        for n in sorted(set(cameras) - known):
            for (_b, m), was in sorted(before.items()):
                if model_of(m) == model_of(n):
                    for why in personal_weakened(was, cameras[n], against=m):
                        weaker.setdefault((n, f"a new camera file of the {model_of(n)}, which {m} lists already: "
                                              f"{why}"), None)
        for n, why in weaker:
            out.append(f"{last[:12]} {n}: {why}: a pull request that weakens a camera's personal records needs the "
                       "maintainer's eye; say in its description why, record by record")
        published = {}
        for n, blob in defs:
            if not DEFINITION_PATH.fullmatch(n) or CONTROL_RE.search(n):
                continue                              # a name with a control character: refused by its path
            data = objects.read(blob)
            if data is None:
                out.append(f"{last[:12]} {n}: {NOT_READABLE}")
                continue
            try:
                doc = json.loads(data.decode("utf-8"))
            except ValueError:
                continue
            s = definitions.sample(doc, Path(n)) if isinstance(doc, dict) else None
            if s is not None:
                published[s.as_posix()] = with_camera_file(doc, cameras.get(camera_file_of(doc)))
        for c in commits:
            found = []
            for f, mode, blob in sorted(changed[c]):
                found += path_problems([f], [f] if f in ignored else [], published)
                if mode == "160000":                  # a submodule: a commit, no blob to read; its path is all it says
                    continue
                if (f, mode, blob) not in judged:     # the same version at the same path seen again costs nothing
                    data = objects.read(blob)
                    judged[(f, mode, blob)] = ([f"{f}: {NOT_READABLE}"] if data is None else
                                               blob_judged(f, mode, data, published, home, owner, theirs, names, repo))
                found += judged[(f, mode, blob)]
            out += [f"{c[:12]} {x}" for x in dict.fromkeys(found)]
    except Unreadable as e:
        out.append(f"check_public: git cat-file's answers can no longer be trusted ({e}); nothing after it was read, so "
                   "the range is not shown clean")
    finally:
        objects.close()
    if out:
        out.append("a pull request publishes every commit of its branch, so open it from a fresh branch cut from the "
                   "updated main with one commit of the final files (CONTRIBUTING.md, \"What a contribution must keep\")")
    return out


def blob_judged(f: str, mode: str, data: bytes, published: dict, home: set, owner: set, theirs: set, names: set,
                repo: Path) -> list:
    """The content rules over one version of a file in a commit (`data`, its blob), as commit_problems holds it: a
    link by its target, a file by file_problems, a sample by one_sample, a data file or definition by blob_problems,
    and the camera's In-Camera Guide text (`theirs`)."""
    if mode == "120000":                                         # a link: git publishes its target's name
        return link_problems(f, data.decode("utf-8", "surrogateescape"), home, owner, root=repo)
    found = file_problems(f, data, home, owner, published)
    if f in published:
        found += one_sample(f, data, published[f], home, owner)
    text = data.decode("utf-8", "replace")
    found += [f"{f}: {why}" for why in blob_problems(f, text)]
    kind = _guide_text_target(f) if theirs else None
    if kind is not None:
        found += guide_problems(f, text, theirs, names, python=(kind == "py"))
    if theirs and DEFINITION_PATH.fullmatch(f):
        found += definition_guide_problems(f, text, theirs)
    return found


def definition_guide_problems(f: str, text: str, theirs: set) -> list:
    """Each help text of a definition (its text) that shares a run of eight words with the camera's In-Camera Guide
    text (`theirs`)."""
    try:
        doc = json.loads(text)
    except ValueError:
        return []
    settings = doc.get("settings") if isinstance(doc, dict) else None
    out = []
    for s in settings if isinstance(settings, list) else []:
        if not isinstance(s, dict):
            continue
        helps = ([(s.get("key"), s["help"])] if isinstance(s.get("help"), str) else [])
        helps += ([(f"{s.get('key')} (guide)", s["guide"])] if isinstance(s.get("guide"), str) else [])
        helps += ([(f"{s.get('key')} (affects)", s["affects"])] if isinstance(s.get("affects"), str) else [])
        helps += [(f"{s.get('key')} = {v}", h) for v, h in (s.get("option_help") or []) if isinstance(h, str)]
        out += [f"{f} {where}: shares {RUN} words in a row with the camera's In-Camera Guide text"
                for where, h in helps if runs(h) & theirs]
    return out


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--all", action="store_true", help="read every tracked file's contents, not only the staged ones")
    ap.add_argument("--commits", metavar="BASE..HEAD",
                    help="only check every commit of this range (a pull request's): the files each adds or changes, "
                         "by the path and content rules --all reads the tree by")
    a = ap.parse_args()
    if a.commits:
        found = commit_problems(a.commits)
        for p in found:
            print(p)
        sys.exit(1 if found else 0)
    found = problems(everything=a.all)
    for p in found:
        print(p)
    sys.exit(1 if found else 0)


if __name__ == "__main__":
    main()
