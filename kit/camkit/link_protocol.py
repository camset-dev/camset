"""Pure-stdlib camlink wire parser and argument quoting (shared with tests without importing camkit)."""
import re


def quoted(text) -> str:
    """One argument for camlink, quoted (kit/link/protocol.h): spaces and backslashes arrive as they are."""
    t = str(text)
    if "\n" in t or "\r" in t:
        raise ValueError(f"{t!r}: an argument is one line")
    return '"' + t.replace("\\", "\\\\").replace('"', '\\"') + '"'


def _word(s: str, i: int) -> tuple:
    """protocol::word: (argument, next index); a word, or a quoted string with \\" and \\\\ inside."""
    while i < len(s) and s[i] in " \t":
        i += 1
    if i >= len(s):
        return None, i
    if s[i] != '"':
        j = i
        while j < len(s) and s[j] not in " \t":
            j += 1
        return s[i:j], j
    out, i = [], i + 1
    while i < len(s):
        c = s[i]
        if c == '"':
            return "".join(out), i + 1
        if c == "\\" and i + 1 < len(s):
            d = s[i + 1]
            out.append(d if d in '"\\' else c + d)
            i += 2
            continue
        out.append(c)
        i += 1
    raise ValueError("a quoted argument has no closing quote")


def _rest(s: str, i: int) -> str:
    """protocol::rest: a quoted string (nothing after it), or the rest of the line, trimmed."""
    while i < len(s) and s[i] in " \t":
        i += 1
    if i < len(s) and s[i] == '"':
        out, j = _word(s, i)
        if s[j:].strip():
            raise ValueError("text after the quoted argument: " + s[j:].strip())
        return out
    return s[i:].rstrip(" \t")


# a SHA-256 written as hex (protocol::isSha256): upload's second argument
SHA256 = re.compile(r"[0-9a-fA-F]{64}")


def _path_and_hash(s: str, i: int) -> list:
    """protocol::pathAndHash, upload's PATH [SHA256]: [path] or [path, hash]. A quoted path may be followed by the hash
    and nothing else (another word there is refused); an unquoted one is the rest of the line, whose last word is the
    hash when it is 64 hex digits."""
    while i < len(s) and s[i] in " \t":
        i += 1
    if i < len(s) and s[i] == '"':
        path, j = _word(s, i)
        more = s[j:].split(None, 2)                     # the words after it as they come, as the C++ ">>" reads them
        if not more:
            return [path]
        if not SHA256.fullmatch(more[0]):
            raise ValueError("not a SHA-256 (64 hex digits) after the path: " + more[0])
        if len(more) > 1:
            raise ValueError("text after the SHA-256: " + more[1])
        return [path, more[0]]
    line = _rest(s, i)
    gap = max(line.rfind(" "), line.rfind("\t"))
    if gap >= 0 and SHA256.fullmatch(line[gap + 1:]):
        return [line[:gap].rstrip(" \t"), line[gap + 1:]]
    return [line]


def parse_command(line: str) -> tuple:
    """(command, arguments) as camlink reads the line (kit/link/protocol.h); ValueError on a quote left open."""
    line = line[:-1] if line.endswith("\r") else line
    cmd, i = _word(line, 0)
    if cmd == "osd":
        return cmd, [_rest(line, i)]
    if cmd == "upload":
        return cmd, _path_and_hash(line, i)
    if cmd in ("download", "setstr"):
        first, i = _word(line, i)
        return cmd, [first, _rest(line, i)]
    args = []
    while True:
        w, i = _word(line, i)
        if w is None:
            return cmd, args
        args.append(w)
