"""The web page's own script (editor/web/app.js) under node, without a browser: the camera layout's grouping and
folding, where the Menu shows a tab (`menuPlace`, the editor's routes) and how a setting is opened in it
(`openSetting`, and from Compare's record map and the Exposure page), the set a row changes (`rowTarget`), the nested
options (`treeAt`, `treePick`, `treeControls`), Compare's "Open in Edit" and its back button, whose words a help text
is, the My Menu picker, numbers put on their steps, the keyboard (its shortcuts' guard, the focus kept through a
change, Enter and Space on what acts as a button, the menus' keys, Compare's column headers as one Tab stop the arrows
move along, greyed-out toolbar buttons that stay reachable and say why), the camera's menus heading the Menu column
(its buttons, `aria-pressed`, what a click asks for, links into another menu) and that column in Compare, and how the
page holds up when the editor refuses a page, ends the session or answers out of order. Three tests need no node:
every element the script asks for by id is in the page, only the status bar, the toast and the editor-closed notice
speak up by themselves, and the Compare bar has no tab list.

Run: .venv/bin/python -m pytest kit/tests/test_page_script.py -q
kit/tests/page_harness.js loads the whole script as the browser does, in a small made-up DOM with no editor behind
it, then runs each test's script in the same context; the tests stub the page's own drawing and requests by name and
look at the elements the page made. The rows, tabs and menus are made up; nothing talks to the editor or a camera.
"""
import atexit
import json
import contextlib
import os
import queue
import re
import shutil
import subprocess
import threading
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[2]
WEB_JS = ROOT / "editor" / "web" / "js"
APP_SCRIPTS = [WEB_JS / f"{name}.js" for name in ("state", "api", "frame", "menu", "detail", "panels", "pages", "compare", "windows", "boot")]
HARNESS = Path(__file__).with_name("page_harness.js")


def app_text() -> str:
    return "\n".join(p.read_text(encoding="utf-8") for p in APP_SCRIPTS)

PAGE = ROOT / "editor" / "web" / "index.html"

IN_CI = os.environ.get("CI") == "true"
needs_node = pytest.mark.skipif(not IN_CI and shutil.which("node") is None, reason="node is not installed")

# made-up rows and the page's state for them, shared by the tests below; `act` and the page's drawing are stubbed so
# nothing is asked of the editor, and every request the page would send is kept in `sent`
COMMON = """
const sent = [];
const pageAct = act;
act = async (what, body) => { sent.push([what, body]); return { message: "done" }; };
const pageRender = render;
render = () => {};
refresh = async () => {};
const pageDrawSide = drawSide;
drawSide = () => {};
const row = (key, name, extra = {}) => ({ key, name, kind: "shown", label: "one", editable: true, ...extra });
const names = (box) => box.querySelectorAll(".row > .name").map((n) => n.textContent);
const tick = () => new Promise((r) => setTimeout(r, 0));
// the person's last input before the focus moves, as the page tells it (a key, or a tap or a click)
const viaKeys = () => { for (const f of document.listeners.keydown) f({ key: "Tab", shiftKey: false, defaultPrevented: false, preventDefault() {} }); };
const viaPointer = () => { for (const f of document.listeners.pointerdown) f({ target: document.body }); };
state = { rev: 1, file: { editable: true }, prefs: {}, targets: [[0, "Live"], [3, "Memory 1"]], tab_info: [{ name: "Shoot", color: "#123456" }],
  routes: {}, row_hovers: {}, my_menu: { name: "My Menu" } };
"""


_WORKER = None
_WORKER_Q = None
_WORKER_SEQ = 0


def _stop_worker():
    global _WORKER, _WORKER_Q
    proc = _WORKER
    _WORKER = None
    _WORKER_Q = None
    if proc is not None and proc.poll() is None:
        with contextlib.suppress(OSError):
            proc.stdin.close()
        try:
            proc.wait(timeout=3)
        except subprocess.TimeoutExpired:
            proc.kill()
            proc.wait(timeout=3)


atexit.register(_stop_worker)


def _drain_stdout(stream, out_q):
    try:
        for line in stream:
            out_q.put(line)
    finally:
        out_q.put(None)


def _get_worker():
    global _WORKER, _WORKER_Q
    if _WORKER is None or _WORKER.poll() is not None:
        _stop_worker()
        proc = subprocess.Popen(
            ["node", str(HARNESS), "--worker", *(str(p) for p in APP_SCRIPTS)],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
            encoding="utf-8",
            bufsize=1,
        )
        out_q: queue.Queue = queue.Queue()
        t = threading.Thread(target=_drain_stdout, args=(proc.stdout, out_q), daemon=True)
        t.start()
        _WORKER, _WORKER_Q = proc, out_q
    return _WORKER, _WORKER_Q


def run(tmp_path, code):
    """The page's script loaded, then `code` run beside it; what it printed, as JSON. The test's own names are kept
    in a block, so none of them hides a name of the page's (a script's top-level const would, for the page too)."""
    global _WORKER_SEQ
    src = "{" + COMMON + code + "}\n"
    test = tmp_path / "test.js"
    test.write_text(src, encoding="utf-8")
    proc, out_q = _get_worker()
    _WORKER_SEQ += 1
    req = json.dumps({"id": _WORKER_SEQ, "filename": str(test), "code": src})
    proc.stdin.write(req + "\n")
    proc.stdin.flush()
    try:
        line = out_q.get(timeout=60)
    except queue.Empty:
        _stop_worker()
        raise AssertionError("page_harness.js worker timed out after 60s") from None
    if line is None:
        err = proc.stderr.read() if proc.stderr else ""
        _stop_worker()
        raise AssertionError(f"page_harness.js worker exited unexpectedly: {err}")
    res = json.loads(line)
    assert res["ok"], res["stderr"]
    return json.loads(res["stdout"])


@needs_node
def test_the_pages_script_parses():
    """node --check of each script the editor serves."""
    for p in APP_SCRIPTS:
        r = subprocess.run(["node", "--check", str(p)], capture_output=True, text=True, timeout=60)
        assert r.returncode == 0, (p.name, r.stderr)


@needs_node
def test_the_page_loads_whole_and_asks_for_the_access_code(tmp_path):
    """The script runs from top to bottom in the harness: with no access code given it shows its login, hides the
    app and asks the editor nothing. Each window it opens by name has its section in the page."""
    got = run(tmp_path, """
console.log(JSON.stringify({ login: $("login").hidden, app: $("app").hidden, asked: __fetches.length, view, windows: Object.keys(xp.windows) }));
""")
    assert (got["login"], got["app"], got["asked"]) == (False, True, 0)
    assert got["view"]["page"] == "main" and got["view"]["mode"] == "edit"
    ids = set(re.findall(r'id="([^"]+)"', PAGE.read_text(encoding="utf-8")))
    assert got["windows"] and set(got["windows"]) <= ids, got["windows"]


# a group laid out as on the camera: a heading with two rows under it, a heading with none, the rows only Movie mode's
# menu has, and the settings the definition does not place
LAYOUT = """
const drive = { name: "Drive", color: "#000", rows: [row("k:a", "Alpha"), row("k:b", "Beta", { changed: true, original: "two" }), row("k:c", "Gamma"), row("k:d", "Delta")],
  layout: [{ head: "Speed", depth: 0, path: ["Speed"] }, { key: "k:a", depth: 1 }, { key: "k:b", depth: 1 }, { head: "Empty", depth: 0, path: ["Empty"] },
    { mode: "In Movie mode", name: "Movie" }, { key: "k:c", depth: 0 }, { more: "More settings in this group" }, { key: "k:d", depth: 0 }] };
const other = { name: "Other", rows: [row("k:e", "Epsilon")] };
"""


@needs_node
def test_the_camera_layout_groups_and_folds_its_rows(tmp_path):
    """A tab's groups: the first open the first time, the others' rows made when opened and remembered open; as on
    the camera, a heading over its rows (indented), "In Movie mode" and "More settings in this group" as lines of
    their own, a heading with no row under it left out; a heading folds the rows under it down to the next line as
    shallow, a mode or "More" line ends the fold, and a fold stays across a redraw. With Only edited, a heading stays
    only with a row still under it, and a tab with nothing edited says so. The layout switch shows only when the
    definition places the settings."""
    got = run(tmp_path, LAYOUT + """
view.tab = "Shoot";
const [d1, d2] = drawGroups([drive, other], "Shoot", false);
const lines = d1.querySelector(".grid").children.map((n) => [n.querySelector(".name").textContent, n.className, n.dataset.depth ?? null]);
const before = { second_open: d2.open, second_rows: d2.querySelector(".grid").childElementCount };
d2.open = true; d2.dispatchEvent({ type: "toggle" });
const opened = { rows: names(d2), kept: [...openGroups.get("Shoot")] };
const head = d1.querySelector(".rowhead > .name");
head.click();
const folded = { cls: head.parentElement.classList.contains("folded"), aria: head.getAttribute("aria-expanded"),
  hidden: d1.querySelector(".grid").children.map((n) => n.hidden) };
const [again] = drawGroups([drive, other], "Shoot", false);
const redrawn = again.querySelector(".grid").children.map((n) => n.hidden);
head.click();
const unfolded = d1.querySelector(".grid").children.map((n) => n.hidden);
const sum = d1.querySelector("summary");
view.only = true;
const [h, ...edited] = drawTab([drive, other], { places: true, flat: false });
const onlyEdited = edited.map((d) => [d.dataset.group, d.querySelector(".grid").children.map((n) => n.querySelector(".name").textContent)]);
const none = drawTab([other], { places: false }).map((e) => e.textContent);
console.log(JSON.stringify({ lines, before, opened, folded, redrawn, unfolded, summary: [sum.textContent, sum.style["--c"]],
  head: [h.querySelector("h1").textContent, h.querySelector("h1").style.color, h.querySelectorAll(".layout-switch button").map((b) => [b.textContent, b.classList.contains("on")])],
  onlyEdited, none }));
""")
    assert got["lines"] == [["Speed", "row rowhead", "0"], ["Alpha", "row", "1"], ["Beta", "row changed", "1"],
                            ["In Movie mode", "row rowmore rowmode", "0"], ["Gamma", "row", "0"],
                            ["More settings in this group", "row rowmore", "0"], ["Delta", "row", "0"]]
    assert got["lines"][2][0] == "Beta" and got["before"] == {"second_open": False, "second_rows": 0}
    assert got["opened"] == {"rows": ["Epsilon"], "kept": ["Drive", "Other"]}
    # the heading folds Alpha and Beta; the mode line ends the fold
    assert got["folded"] == {"cls": True, "aria": "false", "hidden": [False, True, True, False, False, False, False]}
    assert got["redrawn"] == got["folded"]["hidden"] and got["unfolded"] == [False] * 7
    assert got["summary"][0].startswith("Drive  (4)1") and got["summary"][1] == "#000"   # its count, and 1 edited
    assert got["head"] == ["Shoot", "#123456", []]
    assert got["onlyEdited"] == [["Drive", ["Speed", "Beta"]]]
    assert got["none"] == ["Shoot", "No settings match."]


@needs_node
def test_collapse_and_expand_all_by_the_keys_and_the_buttons(tmp_path):
    """Item 4: Ctrl+Shift+↑ / ↓ (Cmd on a Mac) fold and open everything that folds, as the Collapse all and Expand all
    buttons do (one function, `foldAll`): in a tab of Edit its groups and the camera's rows that hold others drawn, in
    Compare its tabs; a group whose rows are not made yet has its headings folded and unfolded too; the keyboard in a
    group that closes goes to the group's head; a text field with the keyboard keeps the keys; the buttons say the keys
    and carry them as aria-keyshortcuts."""
    got = run(tmp_path, LAYOUT + """
redrawCompare = () => {};
const key = (k) => ({ key: k, ctrlKey: true, metaKey: false, shiftKey: true, altKey: false, preventDefault() {} });
view.mode = "edit"; view.page = "tab"; view.tab = "Shoot"; view.q = "";
// no text field with the keyboard to start with (the harness starts in one)
if (document.activeElement && document.activeElement.blur) document.activeElement.blur();
// a third group, closed, its rows not made, a heading of it folded on an earlier visit
const third = { name: "Third", color: "#111", rows: [row("k:f", "Phi")], layout: [{ head: "Mode", depth: 0, path: ["Mode"] }, { key: "k:f", depth: 1 }] };
const thirdKey = JSON.stringify(["Shoot", "Third", ["Mode"]]);
xp.rowFolds.add(thirdKey);
const drawn = drawTab([drive, other, third], { places: true, flat: false });
$("content").replaceChildren(...drawn);
const groups = () => $("content").querySelectorAll("details.grp").map((d) => d.open);
const heads = () => $("content").querySelectorAll(".rowhead").map((h) => h.classList.contains("folded"));
const folds = () => ({ groups: groups(), heads: heads(), open: [...openGroups.get("Shoot")].sort(), keys: [...xp.rowFolds].sort() });
const out = { start: groups() };
const speed = $("content").querySelector(".rowhead > .name");
speed.focus();
out.taken = shortcut(key("ArrowUp"));
out.focus_to_head = document.activeElement === $("content").querySelector("details.grp").firstChild;
out.keys_collapsed = folds();
shortcut(key("ArrowDown"));
out.keys_expanded = folds();
const [collapse, expand] = drawn[0].querySelectorAll(".fold-all button");
collapse.click();
out.button_collapsed = folds();
expand.click();
out.button_expanded = folds();
out.said = collapse.title.includes(FOLD_KEYS[0]) && collapse.getAttribute("aria-keyshortcuts") === FOLD_ARIA[0]
  && expand.title.includes(FOLD_KEYS[1]) && expand.getAttribute("aria-keyshortcuts") === FOLD_ARIA[1];
const input = el("input");
$("content").append(input);
input.focus();
out.typing = shortcut(key("ArrowUp"));
out.after_typing = groups();
input.blur();
view.mode = "compare"; cmp.records = false;
cmp.last = { rows: [{ tab: "Shoot", group: "Drive" }, { tab: "Look", group: "Color" }] };
cmp.folded.clear();
shortcut(key("ArrowUp"));
out.cmp_keys = [...cmp.folded].sort();
shortcut(key("ArrowDown"));
out.cmp_cleared = cmp.folded.size;
foldAll(true);
out.cmp_button = [...cmp.folded].sort();
console.log(JSON.stringify(out));
""")
    assert got["start"] == [True, False, False] and got["taken"] is True and got["focus_to_head"] is True
    keys = sorted(['["Shoot","Drive",["Speed"]]', '["Shoot","Drive",["Empty"]]', '["Shoot","Third",["Mode"]]'])
    assert got["keys_collapsed"] == {"groups": [False, False, False], "heads": [True], "open": [], "keys": keys}
    assert got["keys_expanded"] == {"groups": [True, True, True], "heads": [False], "open": ["Drive", "Other", "Third"], "keys": []}
    assert got["button_collapsed"] == got["keys_collapsed"] and got["button_expanded"] == got["keys_expanded"]
    assert got["said"] is True
    assert got["typing"] is False and got["after_typing"] == [True, True, True]
    assert got["cmp_keys"] == ["g\u0000Look\u0000Color", "g\u0000Shoot\u0000Drive", "t\u0000Look", "t\u0000Shoot"] and got["cmp_cleared"] == 0 and got["cmp_button"] == got["cmp_keys"]


@needs_node
def test_the_keys_fold_the_search_results_and_my_menu_too(tmp_path):
    """The keys fold every group of the view in front, whichever it is: the search results and My Menu's tab as a tab,
    each with its own Collapse all and Expand all (the keys in words and as aria-keyshortcuts); where nothing folds the
    keys are left to the browser."""
    got = run(tmp_path, LAYOUT + """
const key = (k) => ({ key: k, ctrlKey: true, metaKey: false, shiftKey: true, altKey: false, preventDefault() {} });
if (document.activeElement && document.activeElement.blur) document.activeElement.blur();
const groups = () => $("content").querySelectorAll("details.grp").map((d) => d.open);
const look = (where, drawn) => {
  $("content").replaceChildren(...drawn);
  const o = { start: groups(), taken: shortcut(key("ArrowUp")) };
  o.collapsed = groups(); o.kept = [...openGroups.get(where)];
  shortcut(key("ArrowDown"));
  o.expanded = groups(); o.open = [...openGroups.get(where)].sort();
  const bs = drawn[0].querySelectorAll(".fold-all button");
  o.buttons = bs.map((b) => [b.textContent, b.getAttribute("aria-keyshortcuts"), b.title.includes(FOLD_KEYS[bs.indexOf(b)])]);
  bs[0].click(); o.button_collapsed = groups();
  return o;
};
view.mode = "edit"; view.page = "tab"; view.q = "a";
const search = look("?", drawSearch([drive, other]));
view.q = ""; view.page = "mymenu";
const mymenu = look("mymenu", drawMyMenu({ name: "My Menu", missing: "No My Menu here", groups: [drive, other] }));
$("content").replaceChildren(el("p", {}, "nothing folds here"));
const nothing = shortcut(key("ArrowUp"));
const none = drawMyMenu({ name: "My Menu", missing: "No My Menu here", groups: [] })[0].querySelectorAll(".fold-all button").length;
console.log(JSON.stringify({ search, mymenu, nothing, none }));
""")
    buttons = [["Collapse all", "Control+Shift+ArrowUp", True], ["Expand all", "Control+Shift+ArrowDown", True]]
    assert got["search"] == {"start": [True, True], "taken": True, "collapsed": [False, False], "kept": [],
                             "expanded": [True, True], "open": ["Drive", "Other"], "buttons": buttons,
                             "button_collapsed": [False, False]}
    assert got["mymenu"] == {"start": [True, False], "taken": True, "collapsed": [False, False], "kept": [],
                             "expanded": [True, True], "open": ["Drive", "Other"], "buttons": buttons,
                             "button_collapsed": [False, False]}
    assert got["nothing"] is False and got["none"] == 0


@needs_node
def test_the_fold_keys_work_from_every_pane(tmp_path):
    """The owner's report: the keys fold and open from wherever the focus is on the page (the Menu, a row's control, a
    heading, a tick box, Compare's table), and only a box to type in keeps them."""
    got = run(tmp_path, LAYOUT + """
const key = (k) => ({ key: k, ctrlKey: true, metaKey: false, shiftKey: true, altKey: false, preventDefault() {} });
view.mode = "edit"; view.page = "tab"; view.tab = "Shoot"; view.q = "";
$("content").replaceChildren(...drawTab([drive, other], { places: true, flat: false }));
const groups = () => $("content").querySelectorAll("details.grp").map((d) => d.open);
const side = el("button", {}, "Shoot"); $("side").append(side);
const tickBox = el("input", { type: "checkbox" }); $("side").append(tickBox);
const textBox = el("input", { type: "search" }); $("side").append(textBox);
const places = { menu: side, row: $("content").querySelector(".row:not(.rowhead) button, .row:not(.rowhead) .val") || $("content").querySelector(".row:not(.rowhead)"),
  heading: $("content").querySelector(".rowhead > .name"), summary: $("content").querySelector("details.grp > summary"), tick: tickBox };
const out = {};
for (const [name, at] of Object.entries(places)) {
  at.focus();
  shortcut(key("ArrowUp")); const folded = groups();
  shortcut(key("ArrowDown")); const opened = groups();
  out[name] = [folded, opened];
}
textBox.focus();
out.text = [shortcut(key("ArrowUp")), groups()];
textBox.blur();
view.mode = "compare"; cmp.records = false; cmp.folded.clear();
cmp.last = { rows: [{ tab: "Shoot", group: "Drive" }] };
redrawCompare = () => {};
const cell = el("button", {}, "a cell"); $("content").replaceChildren(cell); cell.focus();
shortcut(key("ArrowUp"));
out.compare = [...cmp.folded];
console.log(JSON.stringify(out));
""")
    for pane in ("menu", "row", "heading", "summary", "tick"):
        assert got[pane] == [[False, False], [True, True]], pane
    assert got["text"] == [False, [True, True]], "a box to type in keeps the keys"
    assert got["compare"] == ["t\u0000Shoot", "g\u0000Shoot\u0000Drive"]


@needs_node
def test_the_fold_keys_are_taken_as_the_window_takes_them(tmp_path):
    """The reviewer's finding 4: the page takes the fold keys as the window does: never with Alt held too, Cmd+Shift
    on a Mac and Ctrl+Shift elsewhere (not the other), and not while a right-click menu, the My Menu pop-up or
    Compare's value picker is open."""
    got = run(tmp_path, LAYOUT + """
const key = (k, mods) => ({ key: k, ctrlKey: false, metaKey: false, shiftKey: true, altKey: false, preventDefault() {}, ...mods });
if (document.activeElement && document.activeElement.blur) document.activeElement.blur();
view.mode = "edit"; view.page = "tab"; view.tab = "Shoot"; view.q = "";
$("content").replaceChildren(...drawTab([drive, other], { places: true, flat: false }));
const folds = (e) => { foldAll(false); shortcut(e); return $("content").querySelectorAll("details.grp").every((d) => !d.open); };
const out = {};
onMac = false;
out.ctrl = folds(key("ArrowUp", { ctrlKey: true }));
out.cmd_elsewhere = folds(key("ArrowUp", { metaKey: true }));
out.alt = folds(key("ArrowUp", { ctrlKey: true, altKey: true }));
onMac = true;
out.cmd_mac = folds(key("ArrowUp", { metaKey: true }));
out.ctrl_mac = folds(key("ArrowUp", { ctrlKey: true }));
onMac = false;
cmpMenuBox = el("div"); out.menu = folds(key("ArrowUp", { ctrlKey: true })); cmpMenuBox = null;
cmp.pick = { box: el("div") }; out.picker = folds(key("ArrowUp", { ctrlKey: true })); cmp.pick = null;
$("mymenu").append(el("button", {}, "Add")); $("mymenu").hidden = false;
out.mymenu = folds(key("ArrowUp", { ctrlKey: true }));
$("mymenu").hidden = true;
out.after = folds(key("ArrowUp", { ctrlKey: true }));
console.log(JSON.stringify(out));
""")
    assert got == {"ctrl": True, "cmd_elsewhere": False, "alt": False, "cmd_mac": True, "ctrl_mac": False,
                   "menu": False, "picker": False, "mymenu": False, "after": True}


@needs_node
def test_the_record_maps_bytes_fold_by_the_keys_and_the_buttons(tmp_path):
    """The reviewer's inventory, B: the record map's bytes fold and show by the keys as by its own Collapse all and
    Expand all (the keys in words and as aria-keyshortcuts): Expand all asks the editor for the bytes of every
    multi-byte record listed, Collapse all for none; a map with no multi-byte record has neither."""
    got = run(tmp_path, """
const key = (k) => ({ key: k, ctrlKey: true, metaKey: false, shiftKey: true, altKey: false, preventDefault() {} });
if (document.activeElement && document.activeElement.blur) document.activeElement.blur();
let redraws = 0;
redraw = () => { redraws += 1; };
const rec = (id, big) => ({ id, big, offset: "000000", hex: "0x" + id, shape: big ? "u8[16]" : "u16", value: "v", raw: "r", raw_full: "r", edited: false, setting: null });
view.mode = "edit"; view.page = "records"; view.q = "";
const j = { title: "Live: records in file order", unmapped_words: "u", rows: [rec(1, true), rec(2, false), rec(3, true)] };
const drawn = drawRecords(j);
$("content").replaceChildren(...drawn);
const out = { taken: shortcut(key("ArrowDown")) };
out.expanded = [...xp.rm.open].sort();
shortcut(key("ArrowUp")); out.collapsed = [...xp.rm.open];
const bs = drawn[0].querySelectorAll(".fold-all button");
out.buttons = bs.map((b) => [b.textContent, b.getAttribute("aria-keyshortcuts")]);
bs[1].click(); out.button_expanded = [...xp.rm.open].sort();
bs[0].click(); out.button_collapsed = [...xp.rm.open];
out.redraws = redraws;
out.none = drawRecords({ ...j, rows: [rec(2, false)] })[0].querySelectorAll(".fold-all button").length;
console.log(JSON.stringify(out));
""")
    assert got["taken"] is True and got["expanded"] == [1, 3] and got["collapsed"] == []
    assert got["buttons"] == [["Collapse all", "Control+Shift+ArrowUp"], ["Expand all", "Control+Shift+ArrowDown"]]
    assert got["button_expanded"] == [1, 3] and got["button_collapsed"] == [] and got["redraws"] == 4
    assert got["none"] == 0


@needs_node
def test_collapse_all_closes_the_rows_details_too(tmp_path):
    """The reviewer's inventory, D: the page's Collapse all closes a row's own details too (by the keys as by the
    button); Expand all opens the groups and leaves every row's details closed, as the window shows one setting's at a
    time."""
    got = run(tmp_path, LAYOUT + """
const key = (k) => ({ key: k, ctrlKey: true, metaKey: false, shiftKey: true, altKey: false, preventDefault() {} });
if (document.activeElement && document.activeElement.blur) document.activeElement.blur();
view.mode = "edit"; view.page = "tab"; view.tab = "Shoot"; view.q = "";
const withHelp = (g) => ({ ...g, rows: g.rows.map((r) => ({ ...r, help: "Help for " + r.name })) });
const drawn = drawTab([withHelp(drive), withHelp(other)], { places: true, flat: false });
$("content").replaceChildren(...drawn);
const name = $("content").querySelector(".row .name.dt");
const open = () => $("content").querySelectorAll(".row.open").length;
name.click();
const out = { opened: open(), kept: xp.detail.size };
shortcut(key("ArrowUp"));
out.after_keys = [open(), xp.detail.size];
shortcut(key("ArrowDown"));
out.after_expand = [open(), xp.detail.size, $("content").querySelectorAll("details.grp").every((d) => d.open)];
name.click();
drawn[0].querySelectorAll(".fold-all button")[0].click();
out.after_button = [open(), xp.detail.size];
console.log(JSON.stringify(out));
""")
    assert got["opened"] == 1 and got["kept"] == 1, got
    assert got["after_keys"] == [0, 0] and got["after_expand"] == [0, 0, True] and got["after_button"] == [0, 0]


@needs_node
def test_the_memories_groups_fold_by_the_keys_the_buttons_and_one_heading(tmp_path):
    """The Memories page's groups fold (all open to start with): every one by the keys as by its Collapse all and
    Expand all (the keys in words and as aria-keyshortcuts), one by a click on its heading or Enter on it; the
    keyboard on a row a fold hides goes to that group's heading."""
    got = run(tmp_path, """
const key = (k) => ({ key: k, ctrlKey: true, metaKey: false, shiftKey: true, altKey: false, preventDefault() {} });
if (document.activeElement && document.activeElement.blur) document.activeElement.blur();
const cell = (text, differs) => ({ text, differs, section: 1, takes: [true, true] });
const r = (key, name) => ({ key, name, live: { text: "a" }, cells: [cell("b", true)] });
const j = { title: "Memories", intro: "i", buttons: [], editable: true, others: [], cols: [[1, "M1"]], only_diff: false,
  groups: [{ tab: "Shoot", group: "Drive", color: "#000", rows: [r("k:a", "Alpha"), r("k:b", "Beta")] },
           { tab: "Focus", group: "AF", color: "#111", rows: [r("k:c", "Gamma")] }] };
view.mode = "edit"; view.page = "memories"; view.q = "";
const drawn = drawMemories(j);
$("content").replaceChildren(...drawn);
const hidden = () => $("content").querySelectorAll("tr").filter((tr) => !tr.classList.contains("mem-head") && tr.parentElement && tr.parentElement.tagName === "TBODY").map((tr) => tr.hidden);
const out = { start: hidden() };
const arrow = $("content").querySelector(".cmp-gap button");
arrow.focus();
out.taken = shortcut(key("ArrowUp"));
out.collapsed = [hidden(), [...memView.closed].sort()];
out.focus_to_head = document.activeElement.classList.contains("mem-fold") && document.activeElement.textContent === "\u23f5 Shoot > Drive";
shortcut(key("ArrowDown"));
out.expanded = [hidden(), memView.closed.size];
const bs = drawn[0].querySelectorAll(".fold-all button");
out.buttons = bs.map((b) => [b.textContent, b.getAttribute("aria-keyshortcuts")]);
bs[0].click(); out.button_collapsed = hidden();
bs[1].click(); out.button_expanded = hidden();
const head = $("content").querySelector(".mem-fold");
head.click(); out.one = [hidden(), head.getAttribute("aria-expanded")];
head.dispatchEvent({ type: "keydown", key: "Enter", preventDefault() {} }); out.enter = hidden();
console.log(JSON.stringify(out));
""")
    assert got["start"] == [False, False, False] and got["taken"] is True
    assert got["collapsed"] == [[True, True, True], ["Focus > AF", "Shoot > Drive"]] and got["focus_to_head"] is True
    assert got["expanded"] == [[False, False, False], 0]
    assert got["buttons"] == [["Collapse all", "Control+Shift+ArrowUp"], ["Expand all", "Control+Shift+ArrowDown"]]
    assert got["button_collapsed"] == [True, True, True] and got["button_expanded"] == [False, False, False]
    assert got["one"] == [[True, True, False], "false"] and got["enter"] == [False, False, False]


@needs_node
def test_memories_a_search_opens_the_groups_of_its_hits(tmp_path):
    """The reviewer's mend 3: on the Memories page a new search opens the groups of its hits, as a jump to a row under a
    folded heading does in Edit; a group folded during the same search stays folded."""
    got = run(tmp_path, """
const cell = (text, differs) => ({ text, differs, section: 1, takes: [true, true] });
const r = (key, name) => ({ key, name, live: { text: "a" }, cells: [cell("b", true)] });
const j = { title: "Memories", intro: "i", buttons: [], editable: true, others: [], cols: [[1, "M1"]], only_diff: false,
  groups: [{ tab: "Shoot", group: "Drive", color: "#000", rows: [r("k:a", "Alpha")] }] };
view.mode = "edit"; view.page = "memories"; view.q = "";
const heads = () => $("content").querySelectorAll(".mem-fold").map((h) => h.getAttribute("aria-expanded"));
memView.closed.add("Shoot > Drive"); memView.closed.add("Focus > AF");
$("content").replaceChildren(...drawMemories(j));
const out = { before: heads() };
memView.q = "alp";
$("content").replaceChildren(...drawMemories(j));
out.searched = [heads(), [...memView.closed]];
memView.closed.add("Shoot > Drive");
$("content").replaceChildren(...drawMemories(j));
out.same_search = heads();
console.log(JSON.stringify(out));
""")
    assert got["before"] == ["false"]
    assert got["searched"] == [["true"], ["Focus > AF"]], "the hit's group opened, the others left as they were"
    assert got["same_search"] == ["false"], "folded during the same search, it stays folded"


@needs_node
def test_two_rows_of_one_label_fold_apart(tmp_path):
    """Two headings of one label in one group, apart by their places (`at`, as the editor sends them: on the camera an
    icon alone tells them apart): folding one leaves the other's rows shown, by a click and by Collapse all's keys
    alike, each kept by its own key."""
    got = run(tmp_path, """
const key = (k) => ({ key: k, ctrlKey: true, metaKey: false, shiftKey: true, altKey: false, preventDefault() {} });
if (document.activeElement && document.activeElement.blur) document.activeElement.blur();
const g = { name: "Operation Customize", color: "#000", rows: [row("k:a", "Key A"), row("k:b", "Key B")],
  layout: [{ head: "Custom Key/Dial Set. (Still)", depth: 0, path: ["Custom Key/Dial Set."], at: [5] }, { key: "k:a", depth: 1 },
           { head: "Custom Key/Dial Set. (Movie)", depth: 0, path: ["Custom Key/Dial Set."], at: [6] }, { key: "k:b", depth: 1 }] };
view.mode = "edit"; view.page = "tab"; view.tab = "Setup"; view.q = "";
const drawn = drawTab([g], { places: true, flat: false });
$("content").replaceChildren(...drawn);
const hidden = () => $("content").querySelectorAll(".grid > .row").map((n) => n.hidden);
const heads = $("content").querySelectorAll(".rowhead > .name");
heads[0].click();
const out = { one: hidden(), keys: [...xp.rowFolds] };
heads[0].click();
shortcut(key("ArrowUp"));
out.all = [...xp.rowFolds].sort();
console.log(JSON.stringify(out));
""")
    assert got["one"] == [False, True, False, False], "the Still heading folded, the Movie one's row shown"
    assert got["keys"] == ['["Setup","Operation Customize",["Custom Key/Dial Set."],[5]]']
    assert got["all"] == ['["Setup","Operation Customize",["Custom Key/Dial Set."],[5]]', '["Setup","Operation Customize",["Custom Key/Dial Set."],[6]]']


@needs_node
def test_a_rows_greys_are_drawn_as_the_window_draws_them(tmp_path):
    """The greys the editor works out for the menu a row is shown in (`grey`): dimmed where they cover every mode the
    menu stands for (`dim`), as usual with the words beside the row where they cover some (`grey_note`); the detail's
    words for a rule of some modes or an HDMI device with its Activate and that the cable is the owner's
    (`inactive.cable`), and where the camera greys it whatever the file holds beside "Applies in" (`grey_in`). An older
    answer with no `dim` dims a greyed row as before."""
    got = run(tmp_path, LAYOUT + """
const some = drawRow(row("k:tc", "Time Code Run", { dim: false, grey_note: "grey in S&Q", grey_in: "The camera greys this out in S&Q.", modes: "movie" }));
const all = drawRow(row("k:au", "Audio Recording", { dim: true, grey_note: null }));
const hdmi = drawRow(row("k:th", "Touch Func. in Shooting", { dim: false, grey_note: "greyed with an HDMI device connected",
  inactive: { text: "Greyed out on the camera while HDMI Info. Display = On and a device is connected to the HDMI socket.", unlock: "Activate (set HDMI Info. Display to Off)", cable: "Unplugging the HDMI device is yours to do: Activate changes the setting only." } }));
const older = drawRow(row("k:old", "Old", { inactive: { text: "Greyed out on the camera while X = Y.", unlock: null } }));
const muted = drawRow(row("k:zr", "Zoom Range", { dim: false, inactive: { text: "Greyed out on the camera while S&Q Frame Rate = 120fps, in S&Q only.", unlock: null, muted: "Nothing to activate in this menu: the camera greys it in S&Q only." } }));
console.log(JSON.stringify({
  some: [some.classList.contains("inactive"), some.querySelector("[data-grey]").textContent, some.querySelector("[data-grey-in]") && some.querySelector("[data-grey-in]").textContent],
  all: all.classList.contains("inactive"),
  hdmi: [hdmi.classList.contains("inactive"), hdmi.querySelector("[data-grey]"), hdmi.querySelector(".under").textContent.includes("yours to do"), !!hdmi.querySelector(".under button")],
  older: older.classList.contains("inactive"),
  muted: [!!muted.querySelector(".under button"), muted.querySelector("[data-muted]") && muted.querySelector("[data-muted]").textContent.trim()],
}));
""")
    assert got["some"] == [False, "grey in S&Q", "The camera greys this out in S&Q."]
    assert got["all"] is True and got["older"] is True
    assert got["hdmi"] == [False, None, True, True]
    assert got["muted"] == [False, "Nothing to activate in this menu: the camera greys it in S&Q only."], "no Activate, and why"


@needs_node
def test_activate_button_sends_rows_evaluated_menu_when_different_from_sidebar(tmp_path):
    """Clicking Activate on a search/row whose inactive rule was evaluated in another menu sends that row's
    inactive.menu rather than letting placed() overwrite it with the sidebar's curMenu()."""
    got = run(tmp_path, MENUS + """
act = pageAct;
state.menu = "Still";
view.menu = "Still";
view.target = 0;
replies.activate = () => ({ row: row("k:zr", "Zoom Range"), rows: [], rev: "r2", message: "done" });
const settle = async () => { for (let i = 0; i < 6; i++) await tick(); };
const zr = drawRow(row("k:zr", "Zoom Range", {
  inactive: { text: "Greyed out on the camera while S&Q Frame Rate = 120fps, in S&Q only.", unlock: "Activate (set S&Q Frame Rate to 60fps)", menu: "S&Q" }
}));
const btn = zr.querySelector(".under button");
(async () => {
  btn.click(); await settle();
  console.log(JSON.stringify(sentTo("activate")));
})();
""")
    assert got == [{"target": 0, "menu": "S&Q", "key": "k:zr"}]

    extra_and_opt = run(tmp_path, MENUS + """
act = pageAct;
state.menu = "Still";
view.menu = "Still";
view.target = 0;
replies.activate = () => ({ row: row("k:ex", "Display LUT"), rows: [], rev: "r2", message: "done" });
const settle = async () => { for (let i = 0; i < 6; i++) await tick(); };
const og = drawRow(row("k:og", "Gamma Disp", {
  editable: true,
  kind: "choice",
  value: 1,
  options: [[1, "Auto", true, null], [2, "Manual", true, null]],
  option_grey: {"2": {text: "Greyed out on the camera while Log = On.", dim: true}},
}));
const opt2 = Array.from(og.querySelectorAll("option")).find((o) => o.value === "2");
const ex = drawRow(row("k:ex", "Display LUT", {
  inactive: { text: "Clause 0", unlock: "Activate A", menu: "Movie" },
  inactive_extra: [{ text: "Clause 1", unlock: "Activate B", menu: "Movie", clause: 1 }],
}));
const btns = ex.querySelectorAll(".under button");
(async () => {
  btns[1].click(); await settle();
  console.log(JSON.stringify({
    optText: opt2.textContent,
    optTitle: opt2.getAttribute("title"),
    sent: sentTo("activate"),
  }));
})();
""")
    assert extra_and_opt["optText"] == "Manual (greyed)"
    assert extra_and_opt["optTitle"] == "Greyed out on the camera while Log = On."
    assert extra_and_opt["sent"] == [{"target": 0, "menu": "Movie", "key": "k:ex", "clause": 1}]


@needs_node
def test_a_tab_without_an_entry_goes_where_the_editor_routes_it(tmp_path):
    """menuPlace: a tab with its own Menu entry is shown there; a tab with none goes where the editor's routes say:
    My Menu's tab to the My Menu page, "Not in the menus" to the first tab when the flat list has no such entry, an
    unlisted tab to the entry that shows it."""
    got = run(tmp_path, """
state.routes = { "Mine": { page: "mymenu" }, "Not in the menus": { page: "tab", tab: "Shoot" }, "Spare": { page: "tab", tab: "Other" } };
console.log(JSON.stringify(["Shoot", "Mine", "Not in the menus", "Spare"].map(menuPlace)));
""")
    assert got == [{"page": "tab", "tab": "Shoot"}, {"page": "mymenu", "tab": None}, {"page": "tab", "tab": "Shoot"},
                   {"page": "tab", "tab": "Other"}]


@needs_node
def test_opening_a_setting_unfolds_its_own_row(tmp_path):
    """openSetting: the page and tab where the Menu shows the setting (its `open_tab` first, then its tab's route),
    the search cleared, the group that shows it (`open_group`, else its own) open, its details unfolded, and its own
    row of the group (not a copy of it in another row's details, earlier on the page) unfolded from under a folded
    heading and brought into view."""
    got = run(tmp_path, LAYOUT + """
const copy = el("div", { class: "row", "data-key": "k:b" });
drawContent = async () => {
  const where = view.page === "tab" ? view.tab : view.page;
  $("content").replaceChildren(el("div", { class: "detail" }, copy), ...drawGroups([other, drive], where, false));
};
const open = async (s) => {
  view.q = "words";
  await openSetting(s);
  const own = document.querySelector('details.grp > .grid > [data-key="' + s.key + '"]');
  return { page: view.page, tab: view.tab, q: view.q, search: $("search").value, groups: [...(openGroups.get(view.page === "tab" ? view.tab : view.page) || [])],
    detail: xp.detail.has(s.key), reveal: xp.reveal, own: own && { hidden: own.hidden, seen: !!own.scrolledTo }, copy: !!copy.scrolledTo };
};
(async () => {
  state.routes = { "Mine": { page: "mymenu" } };
  xp.rowFolds.add(JSON.stringify(["Shoot", "Drive", ["Speed"]]));
  const shoot = await open({ key: "k:b", tab: "Shoot", group: "Drive" });
  const mine = await open({ key: "k:e", tab: "Mine", group: "Other" });
  const off = await open({ key: "k:d", tab: "Shoot", group: "Elsewhere", open_tab: "Not in the menus", open_group: "Drive" });
  state.routes["Not in the menus"] = { page: "tab", tab: "Shoot" };
  const flat = await open({ key: "k:a", tab: "Shoot", group: "Drive", open_tab: "Not in the menus" });
  console.log(JSON.stringify({ shoot, mine, off, flat, unfolded: !xp.rowFolds.has(JSON.stringify(["Shoot", "Drive", ["Speed"]])) }));
})();
""")
    assert got["shoot"] == {"page": "tab", "tab": "Shoot", "q": "", "search": "", "groups": ["Drive"], "detail": True, "reveal": None,
                            "own": {"hidden": False, "seen": True}, "copy": False}
    assert got["unfolded"]          # the folded heading over Beta was unfolded to show it
    assert got["mine"]["page"] == "mymenu" and got["mine"]["groups"] == ["Other"] and got["mine"]["own"] == {"hidden": False, "seen": True}
    assert (got["off"]["page"], got["off"]["tab"], got["off"]["groups"]) == ("tab", "Not in the menus", ["Drive"])
    assert (got["flat"]["page"], got["flat"]["tab"], got["flat"]["groups"]) == ("tab", "Shoot", ["Drive"])


@needs_node
def test_a_row_changes_the_set_it_was_drawn_for(tmp_path):
    """rowTarget: a row drawn for a set of its own (the My Menu page's, the live settings, set 0) changes that set,
    whatever set the page edits; any other row the page's; Revert sends that set."""
    got = run(tmp_path, """
view.target = 3;
(async () => {
  const live = drawRow(row("k:a", "Alpha", { changed: true, original: "two", target: 0 }));
  const page = drawRow(row("k:b", "Beta", { changed: true, original: "two" }));
  for (const r of [live, page]) r.querySelectorAll("button").find((b) => b.textContent === "Revert").click();
  await tick();
  console.log(JSON.stringify({ targets: [rowTarget({ target: 0 }), rowTarget({ target: 2 }), rowTarget({})], sent }));
})();
""")
    assert got["targets"] == [0, 2, 3]
    assert got["sent"] == [["revert", {"target": 0, "key": "k:a"}], ["revert", {"target": 3, "key": "k:b"}]]


TREE = """
const tree = [{ label: "Auto", value: 0 }, { label: "Preset", options: [[1, "Sun", true, "In the sun."], [2, "Shade", false, null]] }, { label: "Manual", value: 9 }];
const options = [[0, "Auto", true, "Chosen by the camera."], [1, "Sun", true, null], [2, "Shade", false, null], [9, "Manual", false, null]];
"""


@needs_node
def test_nested_options_keep_the_main_option_of_the_value(tmp_path):
    """treeAt: the main option that holds the value (its own value or one of its choices), else -1, then the row
    shows its flat list. treePick: choosing a main option keeps the value when it is one of that option's choices,
    else stores its first choice, or its one value. treeControls: the main list on the option of the value (help on
    hover, "not checked" said, but not on the value held now, as the window draws it), and the option's own choices
    under it; a change stores only a new value."""
    got = run(tmp_path, TREE + """
const sets = [];
const r = row("k:w", "Balance", { kind: "choice", value: 2, options, tree });
const [main, sub] = treeControls(r, (b) => sets.push(b)).map((s) => s.querySelector("select"));
const shown = { main: [main.value, main.children.map((o) => [o.textContent, o.title])], sub: [sub.value, sub.children.map((o) => [o.textContent, o.title])] };
main.value = "1"; main.dispatchEvent({ type: "change" });
main.value = "2"; main.dispatchEvent({ type: "change" });
sub.value = "1"; sub.dispatchEvent({ type: "change" });
const single = treeControls({ ...r, value: 0 }, () => {}).length;
const flat = drawRow({ ...r, value: 5 }).querySelectorAll("select").length;
console.log(JSON.stringify({ at: [treeAt(r), treeAt({ ...r, value: 0 }), treeAt({ ...r, value: 9 }), treeAt({ ...r, value: 5 }), treeAt({ value: 1 })],
  pick: [treePick(tree[1], 2), treePick(tree[1], 0), treePick(tree[0], 2), treePick(tree[2], 9)], shown, sets, single, flat }));
""")
    assert got["at"] == [1, 0, 2, -1, -1]
    assert got["pick"] == [2, 1, 0, 9]
    assert got["shown"]["main"] == ["1", [["Auto", "Chosen by the camera."], ["Preset", "Has a choice of its own: Sun, Shade"], ["Manual (not checked)", ""]]]
    assert got["shown"]["sub"] == ["2", [["Sun", "In the sun."], ["Shade", ""]]]
    assert got["sets"] == [{"value": 9}, {"value": 1}]     # Preset again keeps Shade: nothing to store
    assert (got["single"], got["flat"]) == (1, 1)


COMPARE = """
render = () => {};
drawContent = async () => {};
cmp.last = { cols: [{ editable: true, section: 0 }, { editable: true, section: 3 }, { editable: false, section: 3 }] };
const r = (extra) => ({ key: "k:a", tab: "Shoot", group: "Drive", in_sets: true, cells: [{ edited: false }, { edited: true }, null], ...extra });
const edit = async (row, section, only) => {
  view.mode = "compare"; view.only = only; view.target = 0; $("only").checked = only;
  await cmpOpenInEdit(row, section);
  return { target: view.target, mode: view.mode, page: view.page, tab: view.tab, only: view.only, box: $("only").checked, from: cmp.from };
};
const back = () => { const b = cmpBackButton(); return b && b.textContent.includes("Back to Compare"); };
"""


@needs_node
def test_open_in_edit_opens_the_section_that_keeps_the_setting(tmp_path):
    """cmpOpenInEdit: Edit on the setting in the column's set when that set keeps it, else in the live settings (a
    setting the sets do not keep, or a set the file has not); Only edited turned off only when it would hide the
    setting there; the tab where the Menu shows it (`open_tab`)."""
    got = run(tmp_path, COMPARE + """
(async () => {
  const out = {
    memory: await edit(r(), 3, true),
    live_only: await edit(r({ in_sets: false }), 3, true),
    no_such_set: await edit(r(), 5, false),
    off_menu: await edit(r({ open_tab: "Not in the menus" }), 0, false),
  };
  console.log(JSON.stringify(out));
})();
""")
    assert got["memory"] == {"target": 3, "mode": "edit", "page": "tab", "tab": "Shoot", "only": True, "box": True,
                             "from": {"key": "k:a", "tab": "Shoot", "target": 3}}
    assert (got["live_only"]["target"], got["live_only"]["only"], got["live_only"]["box"]) == (0, False, False)
    assert got["no_such_set"]["target"] == 0
    assert got["off_menu"]["tab"] == "Not in the menus" and got["off_menu"]["from"]["tab"] == "Not in the menus"


@needs_node
def test_open_in_edit_opens_another_menus_memory_set(tmp_path):
    """cmpOpenInEdit from a column of another camera menu's memory set (one the Editing row of the menu shown does not
    offer): Edit on that set, as the window opens it, and the Editing row the editor then answers (which keeps the set
    edited) keeps it."""
    got = run(tmp_path, COMPARE + """
(async () => {
  state.targets = [[0, "Live", true], [1, "Memory 1", true]];
  cmp.last = { cols: [{ editable: true, section: 0 }, { editable: true, section: 4 }] };
  const opened = await edit(r(), 4, false);
  keepViewValid({ ...state, tabs: ["Shoot"], targets: [[0, "Live", true], [1, "Memory 1", true], [4, "Movie Memory 1", true]] });
  console.log(JSON.stringify({ opened: opened.target, kept: view.target }));
})();
""")
    assert got == {"opened": 4, "kept": 4}


@needs_node
def test_the_back_to_compare_button_lasts_while_the_setting_is_shown(tmp_path):
    """"← Back to Compare" heads the tab "Open in Edit" opened while that tab is shown in that set, again when the
    person comes back to it, never on another tab, set or page; it takes the page back to Compare on the row it was
    opened from, and is gone after."""
    got = run(tmp_path, COMPARE + """
(async () => {
  await edit(r(), 3, false);
  const out = { shown: back(), drawn: drawTab([], {})[0].firstChild.tagName };
  view.tab = "Other"; out.other_tab = back();
  view.tab = "Shoot"; out.back_again = back();
  view.target = 0; out.other_set = back(); view.target = 3;
  view.page = "main"; out.main = back(); view.page = "tab";
  cmpBackButton().click();
  out.after = { mode: view.mode, goKey: cmp.goKey, from: cmp.from };
  view.mode = "edit"; out.gone = back();
  console.log(JSON.stringify(out));
})();
""")
    assert (got["shown"], got["drawn"]) == (True, "BUTTON")
    assert (got["other_tab"], got["back_again"], got["other_set"], got["main"]) == (None, True, None, None)
    assert got["after"] == {"mode": "compare", "goKey": "k:a", "from": None} and got["gone"] is None


@needs_node
def test_hovers_say_whose_words_the_help_is(tmp_path):
    """A row's details: its help on hover says whose words they are, the camera's own (a help file) or Camset's, in
    the editor's words (`row_hovers`); the name's hover says first where the setting sits on the camera."""
    got = run(tmp_path, """
state.row_hovers = { help: "The camera's own guide", help_own: "Camset's own words", modes: "The shooting modes" };
const own = rowDetail(row("k:a", "Alpha", { help: "Words.", help_from_file: false, modes: "Stills" }));
const camera = rowDetail(row("k:b", "Beta", { help: "Words.", help_from_file: true }));
const name = drawRow(row("k:c", "Gamma", { help: "Words.", place: "Shoot > Page 2" })).querySelector(".name");
console.log(JSON.stringify({ own: own.map((e) => [e.className, e.title]), camera: camera.map((e) => e.title), name: name.title,
  none: drawRow(row("k:d", "Delta")).querySelector(".name").title }));
""")
    assert got["own"] == [["ai-guide", "Camset's own words"], ["meta", ""]]
    assert got["camera"] == ["The camera's own guide"]
    assert got["name"] == "Shoot > Page 2\nClick for more about this setting" and got["none"] == ""


MYMENU = """
const j = { name: "Favourites", editable: true, excluded: "The camera keeps some items out.",
  items: [{ code: 11, name: "Alpha", tab: "Shoot" }, { code: 12, name: "Beta", tab: "Exposure", in: { page: 1, item: 2 } }, { code: 13, name: "Gamma" }] };
const pop = $("mymenu");
const list = () => pop.querySelector(".mm-pick-list").children.map((b) => [b.textContent, b.disabled, b.title]);
const type = (q) => { pop.querySelector("input").dispatchEvent({ type: "input", target: { value: q } }); return list(); };
"""


@needs_node
def test_the_my_menu_picker_filters_and_refuses(tmp_path):
    """The My Menu picker: every item a place can hold with its tab, narrowed by name or tab as one types, "No item
    matches." when none does; the items already in My Menu greyed out with where they are; a click puts the item in
    the place and closes the picker. A row's My Menu items: Add when it can be, where it is and Remove when it is,
    greyed out with the reason when the camera has no item for it or the file cannot be edited."""
    got = run(tmp_path, MYMENU + """
(async () => {
  showMyMenuPicker(j, 0, 1, { empty: true, code: 0, name: "Empty" }, el("button"));
  const out = { open: !pop.hidden, head: pop.firstChild.textContent, note: pop.querySelector(".small.weak").textContent, all: list(),
    by_name: type("  GAM "), by_tab: type("expo"), none: type("zzz"), back: type("").length };
  pop.querySelector(".mm-pick-list").children[0].click();
  await tick();
  out.chose = { sent, closed: pop.hidden };
  showMyMenuPicker(j, 1, 0, { code: 12, name: "Beta" }, el("button"));
  out.replace = pop.firstChild.textContent;
  const items = (r) => myMenuItems(r).map((e) => [e.textContent, e.tagName === "BUTTON" ? e.disabled : e.querySelector("button") ? e.querySelector("button").disabled : null, e.title]);
  out.cannot = items(row("k:a", "Alpha", { mymenu_why: "The camera has no My Menu item for this setting." }));
  out.add = items(row("k:a", "Alpha", { menu_code: 5 }));
  out.held = items(row("k:a", "Alpha", { menu_code: 5, mymenu: { page: 2, item: 3 } }));
  state.file.editable = false; state.my_menu.name = "Shelf";
  out.locked = items(row("k:a", "Alpha", { menu_code: 5 }));
  console.log(JSON.stringify(out));
})();
""")
    assert got["open"] and got["head"] == "Add to Favourites 1" and got["note"] == "The camera keeps some items out."
    assert got["all"] == [["Alpha   (Shoot)", False, ""], ["Beta   (in Favourites 1, item 2)", True, "Already in Favourites 1, item 2"],
                          ["Gamma", False, ""]]
    assert [x[0] for x in got["by_name"]] == ["Gamma"] and [x[0] for x in got["by_tab"]] == ["Beta   (in Favourites 1, item 2)"]
    assert got["none"] == [["No item matches.", False, ""]] and got["back"] == 3
    assert got["chose"] == {"sent": [["mymenu_slot", {"page": 0, "item": 1, "code": 0, "do": "set", "to": 11}]], "closed": True}
    assert got["replace"] == "In place of Beta"
    assert got["cannot"] == [["Add to My Menu", True, "The camera has no My Menu item for this setting."]]
    assert got["add"] == [["Add to My Menu", False, ""]]
    assert got["held"] == [["In My Menu: page 2, item 3", None, ""], ["Remove from My Menu", False, ""]]
    assert got["locked"] == [["Add to Shelf", True, ""]]


@needs_node
def test_open_in_edit_marks_the_place_of_my_menu_it_opens(tmp_path):
    """Compare's Open in Edit on a place of My Menu opens My Menu's page with that place marked "▶ n" and found by its key
    (`data-key`, which `openSetting` brings into view), as the window marks it; another place is not marked."""
    got = run(tmp_path, MYMENU + """
(async () => {
  xp.subFocus = "global:0x0c8a[1]";
  const place = (i, key, empty) => myMenuPlace(j, 0, i, { key, code: empty ? 2 : 11, name: empty ? "(empty)" : "Alpha", empty, edited: false, was: null,
    opens: null, more: [], up: false, down: false, pick: true });
  const rows = [place(0, "global:0x0c8a[0]", false), place(1, "global:0x0c8a[1]", false), place(2, "global:0x0c8a[2]", true)];
  console.log(JSON.stringify(rows.map((r) => [r.getAttribute("data-key"), r.children[0].textContent, r.classList.contains("mm-here")])));
})();
""")
    assert got == [["global:0x0c8a[0]", "1", False], ["global:0x0c8a[1]", "▶ 2", True], ["global:0x0c8a[2]", "3", False]]


@needs_node
def test_mapping_text_reaches_expert_mode_only(tmp_path):
    """A row and its details: the mapping team's note, the records, the record id beside the name, the proof badge
    and the values no file has held are drawn in Expert mode only, whatever the editor sends (while raw values follow
    the independent `show_raw` toggle when the editor sends `r.raw`); the help comes first, and a setting not on this
    camera's menu says so in plain words. The refusals a proof run met (menu_blocked) are evidence, in no definition:
    the page draws none, whatever it is sent."""
    got = run(tmp_path, """
const r = row("k:a", "Alpha", { help: "Words.", note: "Seen in pass 2", records: "Record 0x0123 (global)",
  record_hex: "0x0123", record_id: "0x0123", proof: "Proved on the camera (3/3)", proof_kind: "ok", raw: 7,
  hidden: 2, hidden_words: "2 value(s) not checked on the camera yet are hidden (the window's words)", stored: "sets", not_on_camera: true,
  blocked: [{ label: "One", reason: "Tracking is on" }, { label: "Two", reason: "Tracking is on" }, { label: "Three", reason: "in Movie mode" }] });
const rNoRaw = row("k:b", "Beta", { help: "Words.", note: "Seen in pass 2", records: "Record 0x0124 (global)" });
const text = () => { const box = drawRow(r); return box.textContent; };
state.prefs = { expert: false, show_proof: true, show_record_ids: true, show_raw: true };
const plainRow = text();
const plainNoRaw = drawRow(rNoRaw).textContent;
const plainFirst = rowDetail(r)[0].className;
state.prefs = { expert: true, expert_tech_details: true, show_proof: false };
const expertRow = text();
state.prefs = { expert: true, expert_tech_details: true, show_proof: true };
const badged = text();
console.log(JSON.stringify({ plainRow, plainNoRaw, plainFirst, expertRow, badged }));
""")
    mapping = ["Seen in pass 2", "Record 0x0123", "0x0123", "Proved on the camera",
               "not checked on the camera yet"]
    for t in mapping:
        assert t not in got["plainRow"], t
        assert t in got["expertRow"] or t == "Proved on the camera", t
    assert "raw value: 7" in got["plainRow"]
    assert "raw value" not in got["plainNoRaw"]
    assert got["plainFirst"] == "ai-guide"
    assert "Not on this camera's menu" in got["plainRow"] and "Not on this camera's menu" in got["expertRow"]
    assert "Not on this camera's menu" not in got["badged"] and "Proved on the camera" in got["badged"]
    assert "Not offered while" not in got["plainRow"] + got["expertRow"]
    assert "Kept in the memories too" in got["plainRow"]


@needs_node
def test_a_number_shown_as_the_definition_says(tmp_path):
    """shown_as: the number box, its range and its step in the shown terms (7500 stored, 75 shown; 9250 is 92.5, never
    rounded away), a typed number stored multiplied back, the tile's list in those terms; without it, as stored."""
    got = run(tmp_path, """
const r = row("k:n", "Knee", { kind: "range", value: 7500, lo: 7500, hi: 10500, step: 250, unit: "%", label: "75 %", shown_as: { divide: 100, decimals: 0 } });
const node = drawRow(r);
const input = node.querySelector("input");
const words = node.querySelector(".more").textContent;
const before = input.value;
input.value = "92.5";
input.dispatchEvent({ type: "change" });
const plain = drawRow(row("k:p", "Plain", { kind: "range", value: 3, lo: 0, hi: 10, step: 1, unit: "ms", label: "3 ms" }));
(async () => {
  await tick();
  console.log(JSON.stringify({ shown: [before, input.getAttribute("min"), input.getAttribute("max"), input.getAttribute("step")], words,
    sent, numbers: [shownNumber(r, 9250), shownNumber({ shown_as: { divide: 10, decimals: 1 } }, 3), storedNumber(r, "75"), storedNumber(r, "x")],
    tile: rangeOptions(r).slice(0, 2), plain: [plain.querySelector("input").value, plain.querySelector(".more").textContent] }));
})();
""")
    assert got["shown"] == ["75", "75", "105", "2.5"]
    assert got["words"] == "%, 75 to 105 in steps of 2.5"
    assert [b.get("value") for _, b in got["sent"]] == [9250], got["sent"]
    assert got["numbers"] == ["92.5", "0.3", 7500, None]
    assert got["tile"] == [[7500, "75 %"], [7750, "77.5 %"]]
    assert got["plain"] == ["3", "ms, 0 to 10"]


@needs_node
def test_sub_choices_beside_the_chosen_option(tmp_path):
    """As on the camera an option's sub-choices are no rows: the owner's details show every choice of the option chosen
    now, in the order sent, each with its control, and an edited one of another option; the group counts them and
    Only edited keeps an owner whose choice is edited. Opening a choice opens its owner's details, its box marked; a
    search's row of a choice links there. In Expert mode a disputed setting says so in place of the proof line; no
    option is marked for where its name came from (a name source is evidence, in no definition), whatever is sent."""
    got = run(tmp_path, """
const sub = (key, name, option, extra = {}) => row(key, name, { option, ...extra });
const owner = row("k:o", "Look", { kind: "choice", value: 1, options: [[0, "A", true, null], [1, "B", true, null]],
  subs: { options: ["A", "B"], now: "B", edited: 1, rows: [sub("k:a1", "A only", "A", { changed: true, original: "two" }), sub("k:a2", "A other", "A"), sub("k:b1", "B first", "B"), sub("k:b2", "B second", "B")] } });
const look = { name: "Looks", color: "#000", beside: true, rows: [owner, row("k:x", "Other")] };
view.tab = "Shoot";
const [d] = drawGroups([look], "Shoot", false);
const drawnRows = d.querySelectorAll("details.grp > .grid > .row").map((n) => n.dataset.key);
const ownerRow = d.querySelector('[data-key="k:o"]');
const subs = ownerRow.querySelectorAll(".subs > .grid > .row").map((n) => n.dataset.key);
const labels = ownerRow.querySelectorAll(".subs > .strong").map((n) => n.textContent);
const controls = ownerRow.querySelectorAll(".subs > .grid > .row .ctl").length;
const count = d.querySelector("summary").textContent;
view.only = true;
const only = onlyEdited([look]).map((g) => [g.name, g.rows.map((r) => r.key), groupCount(g)]);
view.only = false;
drawContent = async () => { $("content").replaceChildren(...drawGroups([look], "Shoot", false)); };
const link = drawRow(row("k:b2", "B second", { beside: { owner: "k:o", name: "Look", option: "B", tab: "Shoot", group: "Looks" } }));
const linkText = link.querySelectorAll(".detail a").map((a) => a.textContent);
state.prefs = { expert: true, expert_tech_details: true };
const marked = optionWords({ names: { "1": "Name from one reader" } }, 1, "B", false, null);
const disputed = drawRow(row("k:d", "D", { disputed: "Disputed: left out of the proofs until a mapper decides", proof: "Proved", proof_kind: "ok" })).querySelector(".more").textContent;
state.prefs = {};
const plainMark = optionWords({ names: { "1": "Name from one reader" } }, 1, "B", false, null);
(async () => {
  await openSetting({ key: "k:a2", tab: "Shoot", group: "Looks" });
  const opened = document.querySelector('details.grp > .grid > [data-key="k:o"]');
  const focus = opened.querySelector(".subs .grid.focus [data-key]");
  console.log(JSON.stringify({ drawnRows, subs, labels, controls, count, only, linkText, marked, disputed, plainMark,
    detail: xp.detail.has("k:o"), focus: focus && focus.dataset.key, seen: !!(focus && focus.scrolledTo),
    shownAfter: opened.querySelectorAll(".subs > .grid > .row").map((n) => n.dataset.key) }));
})();
""")
    assert got["drawnRows"] == ["k:o", "k:x"]
    assert got["subs"] == ["k:a1", "k:b1", "k:b2"], "B's two in order, and A's edited one"
    assert got["labels"] == ["For A: A only", "For B: B first", "For B: B second"] and got["controls"] == 3
    assert got["count"].startswith("Looks  (6)")
    assert got["only"] == [["Looks", ["k:o"], 2]]
    assert got["linkText"] == ["Open beside Look > B"]
    assert got["marked"] == ["B", None] and got["plainMark"] == ["B", None]
    assert got["disputed"].startswith("Disputed: left out of the proofs") and "Proved" not in got["disputed"]
    assert got["detail"] and got["focus"] == "k:a2" and got["seen"]
    assert got["shownAfter"] == ["k:a1", "k:a2", "k:b1", "k:b2"]


@needs_node
def test_an_option_opens_its_page(tmp_path):
    """Right on an option (Picture Profile's PP1) opens a whole page of rows: the option is marked "›" with the page's
    count on hover, the owner's details link to the chosen option's page ("Open the PP1 page") and the others', and a
    link opens the page's group (marked "›" in its head), laid out with the page's own headings, the stills and movie
    copies of a parameter side by side."""
    got = run(tmp_path, """
const page = (option, key) => ({ option, count: 3, key, open_tab: "Shoot", open_group: `Profile ${option}`, words: `Open the ${option} page` });
const owner = row("k:o", "Profile", { kind: "choice", value: 1, label: "P1", options: [[0, "Off", true, null], [1, "P1", true, null], [2, "P2", true, null]],
  pages: [page("P1", "k:bl"), page("P2", "k:p2")] });
const color = { name: "Color", color: "#000", beside: true, rows: [owner] };
const p1 = { name: "Profile P1", color: "#000", beside: true, page: "P1",
  rows: [row("k:bl", "Black Level"), row("k:bls", "Black Level (stills)"), row("k:bgr", "Black Gamma Range"), row("k:bgl", "Black Gamma Level")],
  layout: [{ key: "k:bl", depth: 0 }, { key: "k:bls", depth: 0 }, { head: "Black Gamma", depth: 0, path: ["Black Gamma"] }, { key: "k:bgr", depth: 1 }, { key: "k:bgl", depth: 1 }] };
view.tab = "Shoot";
const opts = drawRow(owner).querySelectorAll("option").map((o) => [o.textContent, o.title || null]);
const links = drawRow(owner).querySelectorAll(".pages a").map((a) => a.textContent);
drawContent = async () => { $("content").replaceChildren(...drawGroups([color, p1], "Shoot", false)); };
(async () => {
  try {
    await openSetting({ key: "k:bl", tab: "Shoot", open_tab: "Shoot", open_group: "Profile P1" });
    const g = document.querySelectorAll("details.grp").find((n) => n.dataset.group === "Profile P1");
    console.log(JSON.stringify({ opts, links, open: g.open, head: g.querySelector("summary").textContent,
      lines: g.querySelector(".grid").children.map((n) => [n.querySelector(".name").textContent, n.dataset.depth ?? null]) }));
  } catch (e) { console.log(JSON.stringify({ error: String(e && e.stack) })); }
})();
""")
    assert "error" not in got, got.get("error")
    assert got["opts"][0] == ["Off", None]
    assert got["opts"][1][0] == "P1  ›" and "page of 3 settings" in got["opts"][1][1]
    assert got["links"] == ["Open the P1 page", "P2"]
    assert got["open"] and got["head"].startswith("› Profile P1  (4)")
    assert got["lines"] == [["Black Level", "0"], ["Black Level (stills)", "0"], ["Black Gamma", "0"], ["Black Gamma Range", "1"], ["Black Gamma Level", "1"]]


@needs_node
def test_a_view_only_setting_says_why(tmp_path):
    """A setting the editor sends as view only outside Expert mode (one no menu of the camera writes) has its control
    off and says why under it, in the editor's words, the definition's own reason on hover; a setting that may be
    changed says nothing of the kind."""
    got = run(tmp_path, """
const locked = drawRow(row("k:p", "Black Level", { kind: "choice", value: 0, options: [[0, "0", true, null], [1, "1", true, null]], editable: false,
  locked: "View only: this setting is not on this camera's menu, so no camera writes it.",
  locked_why: "PP7 to PP9 are not on this camera's menu." }));
const line = locked.querySelector("[data-locked]");
const free = drawRow(row("k:f", "Black Level", { kind: "choice", value: 0, options: [[0, "0", true, null], [1, "1", true, null]] }));
console.log(JSON.stringify({ text: line && line.textContent, title: line && line.title, off: locked.querySelector("select").disabled,
  free: !!free.querySelector("[data-locked]"), freeOff: free.querySelector("select").disabled }));
""")
    assert got["text"].startswith("View only: this setting is not on") and got["title"].startswith("PP7 to PP9")
    assert got["off"] is True and (got["free"], got["freeOff"]) == (False, False)


@needs_node
def test_a_copy_says_what_changing_it_changes(tmp_path):
    """A row the editor sends a note for (`copy_note`: a value the camera keeps in more than one record, what changing
    it changes, or that the file is out of step there) shows it under the row in the editor's words, its hover the
    editor's, the control left on; a Main tile says it on hover (`why`); a row without one shows none."""
    got = run(tmp_path, """
const note = "Changing this changes Black Level too, and reverting it reverts them: they held the same value when this file was opened or read, so the editor keeps them together.";
const r = drawRow(row("k:c", "Black Level (stills)", { kind: "choice", value: 0, options: [[0, "0", true, null], [1, "1", true, null]],
  copy_note: note, copy_note_why: "The camera keeps some values in more than one record." }));
const line = r.querySelector("[data-copy-note]");
const plainRow = drawRow(row("k:f", "Black Level", { kind: "choice", value: 0, options: [[0, "0", true, null], [1, "1", true, null]] }));
const tile = drawTile({ caption: "ISO", text: "ISO 100", why: note });
console.log(JSON.stringify({ text: line && line.textContent, title: line && line.title, on: !r.querySelector("select").disabled,
  none: !plainRow.querySelector("[data-copy-note]"), tile: tile.title }));
""")
    assert got["text"].startswith("Changing this changes Black Level too") and got["title"].startswith("The camera keeps some values")
    assert got["on"] is True and got["none"] is True
    assert got["tile"].startswith("ISO 100") and "Changing this changes Black Level too" in got["tile"]


@needs_node
def test_a_copy_reverts_through_the_editor_and_the_sample_says_so(tmp_path):
    """A changed copy's row, its All edits line and its Compare cell offer Revert, as any setting's, and each asks the
    editor, which decides what goes back with it (a copy in step takes its setting back along) or refuses with why. A
    download of the sample, or a file made from it, says that it must never be loaded into a camera, in the editor's
    words (`sample_words`)."""
    got = run(tmp_path, """
const buttons = (n) => n.querySelectorAll("button").map((b) => b.textContent);
const copy = drawRow(row("k:c", "Black Level (stills)", { changed: true, original: "0" }));
const edits = drawChanges([{ where: "Live", name: "Black Level (stills)", was: "0", now: "1", section: 0, id: 2 },
  { where: "Live", name: "Black Level", was: "0", now: "1", section: 0, id: 1 }]);
const table = edits[1].querySelectorAll("tr").map((tr) => buttons(tr).length);
const j = { cols: [{ src: "a", section: 0, name: "A Live", editable: true }], editable: true, rows: [] };
const cellMenu = cmpCellMenu(j, { key: "k:c", in_sets: false, cells: [{ stored: true, edited: true, text: "1" }] }, 0).map((x) => x[0]);
copy.querySelectorAll("button").find((b) => b.textContent === "Revert").click();
let said = null;
downloadAnswer = async (name, body, fallback, words) => { said = words("CAMSET02.DAT"); };
state.file = { issues: 0, sample_words: "This is the editor's sample: never load it into a camera." };
(async () => {
  await tick();
  const asked = sent[sent.length - 1];
  await downloadFile();
  const sample = said;
  state.file = { issues: 0 };
  await downloadFile();
  console.log(JSON.stringify({ copy: buttons(copy), asked, table, cellMenu, sample, plain: said }));
})();
""")
    assert "Revert" in got["copy"] and got["asked"] == ["revert", {"target": 0, "key": "k:c"}]
    assert got["table"][1:] == [1, 1], "All edits: a Revert for each record"
    assert "Revert" in got["cellMenu"]
    assert got["sample"] == "Downloaded CAMSET02.DAT. This is the editor's sample: never load it into a camera."
    assert got["plain"] == "Downloaded CAMSET02.DAT"


@needs_node
def test_what_only_the_cameras_copy_shows_and_putting_back(tmp_path):
    """What the editor marks as only the camera's copy showing (`camera_only`: in the file as opened, not on the camera
    now) is listed under its own heading with the editor's sentence, but not counted among the values flagged: the
    button reads Write anyway with no count, and no all-clear shows. A row the editor offers to put back where the
    camera keeps it (`put_back`, in its words, with what it does on hover) has that button, which asks the editor to
    "restore" it."""
    got = run(tmp_path, """
const base = { summary: [], warnings: [], rev: "r1", leave_on: "", words: { all_clear: "✔ All clear.", camera_only: "2 records of this file differ from what the camera holds now." } };
const theirs = (name) => ({ name, value: "v", reason: "why", kind: "In the file as opened, not on the camera now", kind_line: "line", edited: false, camera_only: true });
drawSend({ ...base, issues: [theirs("A"), theirs("B")] });
const box = $("send");
const out = { buttons: box.querySelectorAll("button").map((b) => b.textContent), texts: box.querySelectorAll("p").map((p) => p.textContent) };
const r = drawRow(row("k:c", "Black Level (stills)", { put_back: "Back in step with Black Level", put_back_why: "Sets this copy to the value Black Level holds now." }));
const put = r.querySelector("[data-put-back]");
put.click();
(async () => {
  await tick();
  console.log(JSON.stringify({ ...out, put: put.textContent, putWhy: put.title, asked: sent[sent.length - 1] }));
})();
""")
    assert "Write anyway" in got["buttons"] and not any("flagged" in b for b in got["buttons"]) and "Revert all flagged" not in got["buttons"]
    assert "2 records of this file differ from what the camera holds now." in got["texts"] and not any("All clear" in t for t in got["texts"])
    assert got["put"] == "Back in step with Black Level" and got["putWhy"] == "Sets this copy to the value Black Level holds now."
    assert got["asked"] == ["restore", {"target": 0, "key": "k:c"}]


@needs_node
def test_the_write_window_lists_each_value_under_what_it_is(tmp_path):
    """The page's Write window lists the values the editor sends under what each is (its heading, the line saying what
    such a value is), in the order sent, with the editor's words over them; its button says it writes them anyway, and
    Revert all flagged is there while one of them is an edit. With none sent, the editor's all-clear and the plain
    Write to camera."""
    got = run(tmp_path, """
const words = { issues: "3 values the camera is not known to take as written.", todo: "What to do: Revert the flagged values.", all_clear: "✔ Every changed value was checked on the camera and is one it takes." };
const issue = (name, kind, edited = true) => ({ name, value: "v", reason: "why", kind, kind_line: kind + " line", edited });
const base = { summary: [], warnings: [], rev: "r1", leave_on: "", words };
drawSend({ ...base, issues: [issue("A", "Not checked on the camera"), issue("B", "Not checked on the camera"), issue("C", "Raw edits")] });
const box = $("send");
const kinds = box.querySelectorAll(".issue-kind").map((n) => [n.textContent, n.title]);
const rows = box.querySelectorAll(".issues tr").map((n) => n.querySelector("td").textContent);
const buttons = box.querySelectorAll("button").map((b) => b.textContent);
const texts = box.querySelectorAll("p").map((p) => p.textContent);
drawSend({ ...base, issues: [issue("D", "Another video system's values", false)] });
const unedited = $("send").querySelectorAll("button").map((b) => b.textContent);
drawSend({ ...base, issues: [] });
const clear = { texts: $("send").querySelectorAll("p").map((p) => p.textContent), buttons: $("send").querySelectorAll("button").map((b) => b.textContent) };
console.log(JSON.stringify({ kinds, rows, buttons, texts, unedited, clear }));
""")
    assert got["kinds"] == [["Not checked on the camera", "Not checked on the camera line"], ["Raw edits", "Raw edits line"]]
    assert got["rows"] == ["A", "B", "C"]
    assert "Write anyway, with 3 flagged" in got["buttons"] and "Revert all flagged" in got["buttons"] and "Write to camera" not in got["buttons"]
    assert "3 values the camera is not known to take as written." in got["texts"] and "What to do: Revert the flagged values." in got["texts"]
    assert not any("experiment" in t or "known to accept" in t for t in got["texts"])
    assert "Revert all flagged" not in got["unedited"] and "Write anyway, with 1 flagged" in got["unedited"]
    assert any("Every changed value was checked on the camera" in t for t in got["clear"]["texts"]) and "Write to camera" in got["clear"]["buttons"]


def test_every_element_the_script_asks_for_is_in_the_page():
    """Each `$("id")` in the script names an element of index.html (but dynamically created Compare element
    `cmp-at`, which the script makes itself). The windows the script opens by name are checked
    from the running script, in `test_the_page_loads_whole_and_asks_for_the_access_code`."""
    script, page = app_text(), PAGE.read_text(encoding="utf-8")
    ids = set(re.findall(r'id="([^"]+)"', page))
    asked = set(re.findall(r'\$\("([A-Za-z0-9_-]+)"\)', script)) - {"cmp-at"}
    assert asked and asked <= ids, sorted(asked - ids)
    # the window "Edit a file from another firmware" is the desktop app's alone: the page has no section for it
    assert "unchecked" not in ids


@needs_node
def test_shortcuts_send_nothing_from_the_login_or_behind_a_window(tmp_path):
    """Cmd/Ctrl+Z and +Y undo and redo only while the page is in use: not on the login (a request there carries no
    code, which the editor counts as a wrong one), not behind a question or the Write window (the page is inert), not
    while the editor is out of reach, not in a text field; the text size keys work on the login too."""
    got = run(tmp_path, """
const press = (key, extra = {}) => { const ev = { key, metaKey: true, ctrlKey: false, altKey: false, shiftKey: false, defaultPrevented: false,
  preventDefault() { this.defaultPrevented = true; }, ...extra }; for (const f of document.listeners.keydown) f(ev); return ev.defaultPrevented; };
const out = {};
// the keyboard off the code box (on the login's Connect button): a text field keeps its keys
$("code").blur();
out.login = { taken: press("z"), sent: sent.length };
out.font = { taken: press("="), pct: $("font-scale-pct").textContent };
press("0");
$("app").hidden = false; $("app").inert = false; away.since = 0;
press("z"); press("Z", { shiftKey: true }); press("y");
out.inUse = sent.map(([w]) => w);
sent.length = 0;
ask("Write to camera", "Sure?", "Yes"); out.modal = $("app").inert; press("z");
askOpen(false); away.since = 1; press("z");
away.since = 0; document.activeElement = el("input"); press("z");
out.blocked = sent.length;
console.log(JSON.stringify(out));
""")
    assert got["login"] == {"taken": False, "sent": 0}
    assert got["font"] == {"taken": True, "pct": "110%"}
    assert got["inUse"] == ["undo", "redo", "redo"]
    assert got["modal"] is True and got["blocked"] == 0


@needs_node
def test_a_change_keeps_the_keyboard_on_its_control(tmp_path):
    """A list changed from the keyboard: the request goes with the focus kept (it is not let go of), and the row the
    editor answers with, drawn anew in place, takes the focus on the same control, with the new value; a row drawn
    again by the next poll does the same (`redrawRow`), and Main's patch replaces its own rows only, not the grids of
    sub-choices in a row's details. A list tapped or clicked lets go of the focus, so the page is drawn again."""
    got = run(tmp_path, """
const r = row("k:a", "Alpha", { kind: "choice", value: 1, label: "one", options: [[1, "one", true, null], [2, "two", true, null]] });
act = pageAct;
api = async (name, body) => { sent.push([name, body]); return { row: { ...r, value: body.value, label: "two", changed: true }, rows: [{ ...r, value: body.value, label: "two", changed: true }], rev: "r2" }; };
(async () => {
  $("content").replaceChildren(el("div", { class: "grid" }, drawRow(r)));
  const tapped = $("content").querySelector("select");
  viaPointer(); tapped.focus();
  tapped.value = "2"; tapped.dispatchEvent({ type: "change" });
  await tick(); await tick();
  const letGo = document.activeElement === document.body;
  sent.length = 0;
  $("content").replaceChildren(el("div", { class: "grid" }, drawRow(r)));
  const old = $("content").querySelector("select");
  viaKeys(); old.focus();
  old.value = "2";
  old.dispatchEvent({ type: "change" });
  await tick(); await tick();
  const a = document.activeElement;
  const after = { sent, fresh: a !== old && a.tagName === "SELECT", value: a.value, inPage: $("content").contains(a) };
  const node = $("content").querySelector('[data-key="k:a"]');
  redrawRow(node, { ...r, value: 1, label: "one" });
  const again = document.activeElement;
  const sub = row("k:s", "Sub", { option: "one", kind: "choice", value: 1, options: [[1, "x", true, null], [2, "y", true, null]] });
  const owner = row("k:o", "Owner", { caption: "Owner", kind: "choice", value: 1, label: "one", options: [[1, "one", true, null], [2, "two", true, null]],
    subs: { options: ["one"], now: "one", rows: [sub], edited: 0 } });
  const main = (v) => ({ set: 0, sets: ["Stills"], tiles: [{ caption: "Owner", text: v }], rows: [{ ...owner, label: v }] });
  view.focus = null;
  $("content").replaceChildren(...drawMain(main("one")));
  const patched = patchMain(main("one"), main("two"));
  console.log(JSON.stringify({ letGo, after, redrawn: again !== a && again.tagName === "SELECT" && again.value === "1", patched,
    rows: $("content").querySelectorAll(".grid > .row").length }));
})();
""")
    assert got["letGo"], "a tapped list lets go of the focus"
    assert got["after"] == {"sent": [["set", {"target": 0, "key": "k:a", "value": 2}]], "fresh": True, "value": "2", "inPage": True}
    assert got["redrawn"]
    assert got["patched"] is True, "Main with a row of sub-choices is patched in place, not drawn anew"


@needs_node
def test_undo_from_the_keyboard_draws_the_list_that_has_it_again(tmp_path):
    """Cmd/Ctrl+Z, Shift+Cmd/Ctrl+Z and Cmd/Ctrl+Y with a list of the settings reached with the keys: the page is drawn
    again for the editor's answer, the keyboard kept on the same list (a fresh one, drawn anew) and the list showing
    the value put back, not the undone one until the focus leaves it. Only until the editor has answered, whatever the
    answer (an undo it refuses too): a poll alone does not draw the list again under the person's hand, and a text
    field keeps Cmd/Ctrl+Z for itself."""
    got = run(tmp_path, """
const press = (key, extra = {}) => { const ev = { key, metaKey: true, ctrlKey: false, altKey: false, shiftKey: false, defaultPrevented: false,
  preventDefault() { this.defaultPrevented = true; }, ...extra }; for (const f of document.listeners.keydown) f(ev); return ev.defaultPrevented; };
// the editor: the list's value, which Undo puts back on "one" and Redo on "two"; `typing()` looked at while it answers
let value = 2, refuse = false;
const during = [];
const r = () => row("k:a", "Alpha", { kind: "choice", value, label: value === 1 ? "one" : "two", options: [[1, "one", true, null], [2, "two", true, null]] });
const n = row("k:n", "Knee", { kind: "range", value: 7500, lo: 7500, hi: 10500, step: 250, unit: "%", label: "75 %", shown_as: { divide: 100, decimals: 0 } });
act = pageAct;
api = async (name) => {
  sent.push(name);
  if (name === "undo" || name === "redo") {
    during.push(typing());
    if (refuse) throw new Refused("Nothing to undo.", 409, {});
    value = name === "undo" ? 1 : 2;
    return { message: "done" };
  }
  return { groups: [{ name: "Drive", color: "#000", rows: [r(), n] }] };
};
// the poll after a request, as `render` ends: the file's new revision, and the page drawn for it
refresh = async () => { state.rev += 1; maybeDraw(); };
$("app").hidden = false; $("app").inert = false; away.since = 0;
state.tabs = ["Shoot"];
view.page = "tab"; view.tab = "Shoot"; view.q = "";
openGroups.set("Shoot", new Set(["Drive"]));
const list = () => $("content").querySelector('[data-key="k:a"] select');
const step = async (key, extra) => {
  const was = document.activeElement, taken = press(key, extra);
  await tick(); await tick();
  const a = document.activeElement;
  return { taken, fresh: a !== was && a === list(), value: a.value, drawn: drawn === contentKey(), typing: typing() };
};
(async () => {
  const out = {};
  await drawContent(contentKey());
  const old = list();
  viaKeys(); old.focus();
  // the file changed elsewhere: the list that has the keyboard is not drawn again under it
  state.rev += 1; maybeDraw(); await tick();
  out.poll = { same: list() === old, typing: typing(), drawn: drawn === contentKey() };
  out.undo = await step("z");
  out.redo = await step("Z", { shiftKey: true });
  out.again = await step("z");
  out.y = await step("y");
  refuse = true;
  out.refused = { ...(await step("z")), count: undoKeys };
  out.during = during;
  out.sent = sent.splice(0);
  // a text field of the settings keeps Cmd/Ctrl+Z, and an undo on its way does not draw the page under it
  const box = $("content").querySelector('[data-key="k:n"] input');
  viaKeys(); box.focus();
  out.field = { taken: press("z"), sent: sent.length };
  undoKeys += 1; out.field.typing = typing(); undoKeys -= 1;
  console.log(JSON.stringify(out));
})();
""")
    assert got["poll"] == {"same": True, "typing": True, "drawn": False}, "a poll alone leaves the focused list as it is"
    for k, v in (("undo", "1"), ("redo", "2"), ("again", "1"), ("y", "2")):
        assert got[k] == {"taken": True, "fresh": True, "value": v, "drawn": True, "typing": True}, k
    assert got["refused"] == {"taken": True, "fresh": False, "value": "2", "drawn": True, "typing": True, "count": 0}
    assert got["during"] == [False] * 5, "the list is drawn again while each answer is on its way"
    assert [w for w in got["sent"] if w != "tab"] == ["undo", "redo", "undo", "redo", "undo"]
    assert got["field"] == {"taken": False, "sent": 0, "typing": True}


@needs_node
def test_a_typed_number_goes_on_the_steps_of_its_range(tmp_path):
    """As the window's number box: a typed number off the steps is put on the nearest one and one past the range on
    its end, before it is sent (the editor refuses any other); the value already held, an emptied box or one holding
    no number sends nothing, and the box shows the value again. The raw value box of an unmapped record likewise
    writes nothing for an emptied box (Number("") is 0) or a fraction."""
    got = run(tmp_path, """
const r = row("k:n", "Knee", { kind: "range", value: 7500, lo: 7500, hi: 10500, step: 250, unit: "%", label: "75 %", shown_as: { divide: 100, decimals: 0 } });
const input = drawRow(r).querySelector("input");
const type = (box, t) => { box.value = t; box.dispatchEvent({ type: "change" }); return box.value; };
const shown = ["92.4", "200", "", "abc", "75", "70"].map((t) => type(input, t));
const typed = sent.splice(0).map(([, b]) => b.value);
state.prefs = { page_sets: ["allow_raw_edits"] };
const page = drawUnmapped({ allow_raw_edits: true, editable: true, rows: [{ id: 0x10, hex: "0x0010", shape: "1×1", value: "7", int: 7, changed: false }] });
const raw = page[3].querySelector("input");
const rawShown = ["", "1.5", "7", "12"].map((t) => type(raw, t));
(async () => {
  await tick();
  console.log(JSON.stringify({ shown, typed, rawShown, raw: sent, snap: [snapToStep(7, 0, 10, 3), snapToStep(11, 0, 10, 3), snapToStep(-5, 0, 10, 3), snapToStep(5, 5, 5, 1)] }));
})();
""")
    # 92.4 is put on 92.5 and 200 on 105; nothing for "", "abc", 75 (held) and 70 (75, the bottom, is held)
    assert got["typed"] == [9250, 10500], got["typed"]
    assert got["shown"] == ["92.5", "105", "75", "75", "75", "75"]
    assert got["rawShown"] == ["7", "7", "7", "12"]
    assert got["raw"] == [["raw_set", {"target": 0, "id": 16, "value": 12}]]
    assert got["snap"] == [6, 9, 0, 5]


@needs_node
def test_a_page_the_file_lost_and_a_refused_page(tmp_path):
    """A page the open file or its definition does not have (Memories, My Menu) gives way to Main, and a set
    it does not show to the live settings; a page the editor refuses says why in its place and counts as drawn (it
    is not asked for, and toasted, again at every poll); a page asked for after the session ended brings up the
    login."""
    got = run(tmp_path, """
state.tabs = ["Shoot"];
const kept = (page, extra) => { view.page = page; view.target = 0; Object.assign(state, { memories: null, my_menu: null }, extra); keepViewValid(state); return view.page; };
const pages = { memories: kept("memories", {}), mymenu: kept("mymenu", {}), kept: kept("memories", { memories: "Memories" }) };
view.target = 7; keepViewValid(state); const target = view.target;
(async () => {
  view.page = "edits"; view.q = "";
  api = async () => { throw new Refused("This camera's definition has no My Menu.", 409, {}); };
  await drawContent("k1");
  const refused = { text: $("content").textContent, drawn, toast: $("toast").textContent };
  api = async () => { throw new CodeError("Your session ended: enter the access code again."); };
  $("app").hidden = false;
  await drawContent("k2");
  console.log(JSON.stringify({ pages, target, refused, login: [$("login").hidden, $("app").hidden, $("login-msg").textContent] }));
})();
""")
    assert got["pages"] == {"memories": "main", "mymenu": "main", "kept": "memories"}
    assert got["target"] == 0
    assert got["refused"] == {"text": "This camera's definition has no My Menu.", "drawn": "k1", "toast": ""}
    assert got["login"] == [False, True, "Your session ended: enter the access code again."]


@needs_node
def test_the_record_map_opens_a_setting_by_its_key(tmp_path):
    """Compare's record map opens a setting in the baseline column's set, as `openSetting` does: by its key, so in
    Expert mode with the record id beside its name, and in a group that is a page an option opens ("› …"), its row is
    found and brought into view with its details unfolded."""
    got = run(tmp_path, """
state.prefs = { expert: true, expert_tech_details: true, show_record_ids: true };
const page = { name: "Profile P1", color: "#000", page: "P1", rows: [row("k:bl", "Black Level", { record_id: "0x0123" })] };
const exp = { name: "ISO", color: "#000", rows: [row("k:min", "ISO AUTO Min. SS", { record_id: "0x0201" }), row("k:iso", "ISO", { record_id: "0x0200" })] };
drawContent = async () => { $("content").replaceChildren(...drawGroups([page, exp], view.tab, false)); };
(async () => {
  view.mode = "compare";
  await cmpOpenSetting({ key: "k:bl", name: "Black Level", tab: "Shoot", group: "Profile P1", open_group: "Profile P1" }, 3);
  const bl = document.querySelector('[data-key="k:bl"]');
  const record = { mode: view.mode, target: view.target, page: view.page, tab: view.tab, seen: !!bl.scrolledTo, detail: xp.detail.has("k:bl") };
  console.log(JSON.stringify({ record }));
})();
""")
    assert got["record"] == {"mode": "edit", "target": 3, "page": "tab", "tab": "Shoot", "seen": True, "detail": True}


@needs_node
def test_the_login_clears_what_floats_over_the_page(tmp_path):
    """The login takes down every menu, picker and question over the page and the editor-closed notice (the editor
    answered), drops a poll already on its way, and polls nothing while it is shown; a question that another takes
    the place of answers no."""
    got = run(tmp_path, """
(async () => {
  const picker = el("div"); document.body.append(picker); cmp.pick = { box: picker, key: "k", col: ["a", 0] };
  cmpMenuBox = el("div"); document.body.append(cmpMenuBox);
  for (const id of ["mymenu", "moremenu", "offline"]) $(id).hidden = false;
  away.since = 5; away.fails = 3;
  const first = ask("One", "First?", "Yes");
  const second = ask("Two", "Second?", "Yes");
  const before = polls;
  const answers = [];
  first.then((v) => answers.push(["first", v]));
  showLogin("Signed out.");
  await tick();
  const floating = { picker: !!cmp.pick || document.body.contains(picker), menu: !!cmpMenuBox, mymenu: $("mymenu").hidden, more: $("moremenu").hidden,
    offline: $("offline").hidden, away: [away.since, away.fails], polled: polls > before };
  second.then((v) => answers.push(["second", v]));
  await tick();
  const asked = __fetches.length;
  await poll();
  console.log(JSON.stringify({ floating, answers, polledWhileLogin: __fetches.length - asked, msg: $("login-msg").textContent }));
})();
""")
    assert got["floating"] == {"picker": False, "menu": False, "mymenu": True, "more": True, "offline": True, "away": [0, 0], "polled": True}
    assert got["answers"] == [["first", False], ["second", False]]
    assert got["polledWhileLogin"] == 0 and got["msg"] == "Signed out."


@needs_node
def test_answers_out_of_order_and_a_second_tap(tmp_path):
    """Edit history asked twice (two edits in a row): the older answer, coming last, is dropped. Write tapped twice
    before the first answer starts one check, not two."""
    got = run(tmp_path, """
drawWindows = () => {};
(async () => {
  const answers = [];
  api = (name, body) => { sent.push([name, body]); return new Promise((res) => answers.push(res)); };
  const a = loadHistory(), b = loadHistory();
  answers[1]({ steps: [{ step: 1 }] }); await b;
  answers[0]({ steps: [{ step: 0 }] }); await a;
  const history = xp.history.steps[0].step;
  sent.length = 0;
  openSend(); openSend();
  await tick();
  console.log(JSON.stringify({ history, checks: sent.map(([w]) => w), sending: xp.sending }));
})();
""")
    assert got["history"] == 1
    assert got["checks"] == ["send_check"] and got["sending"] is True


@needs_node
def test_open_send_renders_immediately_when_pre_read_skipped(tmp_path):
    """When send_check returns the summary directly (expert_skip_pre_write_read), openSend skips the reading spinner."""
    got = run(tmp_path, """
$("app").hidden = false;
api = async (name, body) => {
  sent.push([name, body]);
  return {
    src: "a",
    summary: [["Pre-write camera read is turned off (Expert mode).", true]],
    warnings: [],
    issues: [],
    words: { all_clear: "Every changed value passed." },
    rev: "0123456789abcdef",
    leave_on: "Leave the camera on until it finishes restarting.",
  };
};
(async () => {
  await openSend("a");
  const box = $("send");
  const btn = box.querySelectorAll("button").find((b) => b.textContent.trim() === "Write to camera");
  console.log(JSON.stringify({
    sent,
    hidden: box.hidden,
    hasSpinner: !!box.querySelector(".spinner"),
    text: box.textContent,
    writeEnabled: !!btn && !btn.disabled,
  }));
})();
""")
    assert got["sent"] == [["send_check", {"read": True, "src": "a"}]], got["sent"]
    assert got["hidden"] is False and got["hasSpinner"] is False
    assert "Pre-write camera read is turned off" in got["text"]
    assert got["writeEnabled"] is True


@needs_node
def test_write_window_review_cards_and_show_once_safety_tip(tmp_path):
    """Structured review payload renders context chips, diff table, first-time safety tip with Got it, and toggleable ℹ Safety tips."""
    got = run(tmp_path, """
api = async (name, body) => { sent.push([name, body]); return { ok: true }; };
drawSend({
  src: "a",
  summary: [],
  warnings: [],
  issues: [],
  words: { all_clear: "✔ Every changed value was checked on the camera and is one it takes." },
  rev: "r1",
  leave_on: "",
  review: {
    chips: [{ label: "⚡ Post-write check skipped", tooltip: "Post-write read-back is off." }],
    changes: {
      kind: "diff",
      heading: "Changes on camera (1 setting)",
      rows: [{ name: "ISO", before: "100", after: "400" }],
      more: 0,
    },
    footer: "Replaces all camera settings and restarts (~15 s) · ↩ Undo backup saved · read-back off",
    safety_seen: false,
    safety_bullets: [
      "Replaces every setting on the camera.",
      "Save a copy to the SD card first.",
      "Leave the camera on.",
    ],
  },
});
const box = $("send");
const chip = box.querySelector(".send-chip");
const diffCells = box.querySelectorAll(".send-diff-scroll td").map((td) => td.textContent);
const safety = box.querySelector(".send-safety");
const initialHidden = safety.hidden;
const gotIt = box.querySelectorAll("button").find((b) => b.textContent === "Got it");
const tipBtn = box.querySelectorAll("button").find((b) => b.textContent.includes("Safety tips") || b.textContent.includes("Hide tips"));
const tipHiddenInitially = tipBtn.hidden;
gotIt.click();
const afterGotIt = {
  safetyHidden: safety.hidden,
  tipHidden: tipBtn.hidden,
  tipText: tipBtn.textContent,
  tipExpanded: tipBtn.getAttribute("aria-expanded"),
  gotItHidden: gotIt.hidden,
};
tipBtn.click();
const afterOpen = {
  safetyHidden: safety.hidden,
  tipText: tipBtn.textContent,
  tipExpanded: tipBtn.getAttribute("aria-expanded"),
};
tipBtn.click();
const afterClose = {
  safetyHidden: safety.hidden,
  tipText: tipBtn.textContent,
  tipExpanded: tipBtn.getAttribute("aria-expanded"),
};
(async () => {
  await tick();
  console.log(JSON.stringify({
    chipLabel: chip.textContent,
    chipTitle: chip.title,
    diffCells,
    initialHidden,
    tipHiddenInitially,
    afterGotIt,
    afterOpen,
    afterClose,
    sent,
  }));
})();
""")
    assert got["chipLabel"] == "⚡\ufe0e Post-write check skipped" or "Post-write check skipped" in got["chipLabel"]
    assert got["chipTitle"] == "Post-write read-back is off."
    assert got["diffCells"][0] == "ISO" and "100" in got["diffCells"][1] and "400" in got["diffCells"][1]
    assert got["initialHidden"] is False and got["tipHiddenInitially"] is True
    assert got["afterGotIt"] == {
        "safetyHidden": True,
        "tipHidden": False,
        "tipText": "ℹ Safety tips",
        "tipExpanded": "false",
        "gotItHidden": True,
    }
    assert got["afterOpen"] == {
        "safetyHidden": False,
        "tipText": "ℹ Hide tips",
        "tipExpanded": "true",
    }
    assert got["afterClose"] == {
        "safetyHidden": True,
        "tipText": "ℹ Safety tips",
        "tipExpanded": "false",
    }
    assert got["sent"] == [["prefs", {"name": "write_safety_seen", "value": True}]], got["sent"]


@needs_node
def test_buttons_that_are_not_buttons_and_the_menus_keys(tmp_path):
    """What acts as a button without being one (the record map's setting and shape cells, a firmware badge) is reached
    with Tab and does its work on Enter and on Space. A compare cell's menu opened with the mouse or the keyboard takes
    the focus on its first item, steps with the arrows and gives the focus back on Escape. The status bar's live
    region keeps its text node when the words are the same."""
    got = run(tmp_path, """
const opened = [];
openSetting = async (s) => { opened.push(s.key); };
redraw = () => opened.push("redraw");
const key = (node, k) => node.dispatchEvent({ type: "keydown", key: k });
const page = drawRecords({ title: "Live: records in file order", rows: [{ offset: "000010", id: 16, hex: "0x0010", shape: "2×8", big: true, raw: "00", raw_full: "00",
  value: "x", edited: false, setting: { key: "k:a", title: "Alpha", tab: "Shoot", group: "Drive", note: "" } }] });
const cells = page[2].querySelectorAll('td[role="button"]');
const attrs = cells.map((c) => [c.className, c.getAttribute("tabindex")]);
for (const c of cells) { key(c, "Enter"); key(c, " "); }
const badge = firmwareBadge({ kind: "warn", text: "⚠ firmware not checked", tip: "Why." });
key(badge, " ");
const from = el("td", { tabindex: "0" }); document.body.append(from); from.focus();
cmpShowMenu(10, 10, [["One", null, () => {}], "-", ["Two", null, () => {}]], false);
const menu = cmpMenuBox, first = document.activeElement.textContent;
key(menu, "ArrowDown");
const second = document.activeElement.textContent;
key(menu, "Escape");
$("status").textContent = "Ready";
const node = $("status").firstChild;
setText($("status"), "Ready");
console.log(JSON.stringify({ attrs, opened, toast: $("toast").textContent, role: badge.getAttribute("role"), first, second,
  back: document.activeElement === from, closed: cmpMenuBox === null, kept: $("status").firstChild === node }));
""")
    assert got["attrs"] == [["rm-shape big", "0"], ["rm-setting", "0"]]
    assert got["opened"] == ["redraw", "redraw", "k:a", "k:a"]
    assert got["toast"] == "Why." and got["role"] == "button"
    assert (got["first"], got["second"], got["back"], got["closed"]) == ("One", "Two", True, True)
    assert got["kept"]


@needs_node
def test_stepping_to_the_top_keeps_the_keyboard_off_revert(tmp_path):
    """The keyboard on "+" one step below the top of a range: Enter steps the value to its top, where "+" greys out
    and Revert is there (the row is edited). The focus goes to the setting's own value box, found by what it is, not
    by its place among the row's controls (that place is Revert's now), so Enter again reverts nothing. At the bottom,
    where "+" stays and "−" comes back, the focus stays on "+"; a row of sub-choices does not take it either."""
    got = run(tmp_path, """
act = pageAct;
const base = row("k:n", "Level", { kind: "range", lo: 0, hi: 3, step: 1, original: "0" });
api = async (name, body) => {
  sent.push([name, body]);
  const r = { ...base, value: body.value, label: String(body.value), changed: body.value !== 0 };
  return { row: r, rows: [r], rev: "r" + sent.length };
};
const plusOf = () => $("content").querySelectorAll("button").find((b) => b.getAttribute("aria-label") === "Level: one step up");
const press = async (node) => { node.click(); await tick(); await tick(); };
(async () => {
  $("content").replaceChildren(el("div", { class: "grid" }, drawRow({ ...base, value: 2, label: "2", changed: true })));
  viaKeys(); plusOf().focus();
  await press(plusOf());
  const top = document.activeElement;
  const atTop = { tag: top.tagName, ctl: top.dataset.ctl, words: top.getAttribute("aria-label") || top.textContent };
  // Enter again on whatever has the focus: a button would be pressed, a number box does nothing
  if (top.tagName === "BUTTON") await press(top);
  const afterTop = sent.map(([w, b]) => [w, b.value ?? null]);
  sent.length = 0;
  $("content").replaceChildren(el("div", { class: "grid" }, drawRow({ ...base, value: 0, label: "0", changed: false })));
  viaKeys(); plusOf().focus();
  await press(plusOf());
  const bottom = document.activeElement;
  console.log(JSON.stringify({ atTop, afterTop, bottom: bottom.getAttribute("aria-label") }));
})();
""")
    assert got["atTop"] == {"tag": "INPUT", "ctl": "value", "words": "Level"}
    assert got["afterTop"] == [["set", 3]], "Enter after the step to the top must not revert the setting"
    assert got["bottom"] == "Level: one step up"


@needs_node
def test_the_raw_value_box_is_never_stale(tmp_path):
    """The raw value box of an unmapped record keeps the keyboard after a value is written, so the page is not drawn
    again under it by a poll: it is drawn anew once the editor has taken the value (the focus on the same box), and
    typing the old value back writes it."""
    got = run(tmp_path, """
act = pageAct;
state.prefs = { page_sets: ["allow_raw_edits"] };
let held = 7;
api = async (name, body) => {
  sent.push([name, body]);
  if (name === "raw_set") { held = body.value; return { ok: true }; }
  if (name === "unmapped") return { allow_raw_edits: true, editable: true, rows: [{ id: 16, hex: "0x0010", shape: "1×1", value: String(held), int: held, changed: held !== 7 }] };
  return {};
};
view.page = "unmapped"; view.q = "";
const settle = () => new Promise((r) => setTimeout(r, 20));
(async () => {
  await drawContent(contentKey());
  const box = () => $("content").querySelectorAll("input").find((i) => i.getAttribute("type") === "number");
  viaKeys(); box().focus();
  const type = async (t) => { const b = document.activeElement; b.value = t; b.dispatchEvent({ type: "change" }); await settle(); };
  await type("12");
  const kept = document.activeElement === box();
  await type("7");
  console.log(JSON.stringify({ writes: sent.filter(([w]) => w === "raw_set").map(([, b]) => b.value), kept, held, shows: box().value,
    marked: box().classList.contains("edit") }));
})();
""")
    assert got["writes"] == [12, 7] and got["held"] == 7
    assert got["kept"] and got["shows"] == "7" and got["marked"] is False


@needs_node
def test_the_login_ends_a_write_check_and_the_toasts_undo(tmp_path):
    """A Write check waiting for the camera's read ends once the login takes the page's place: no request after it
    (it would carry no code), and Write can be pressed again. The toast goes with the login; under a modal window it
    stays audible (not inert: a screen reader still hears it) but its Undo presses nothing, nor on the login. The
    Camera link report, still in the state after the code is entered again, comes back as a modal window."""
    got = run(tmp_path, """
act = pageAct;
$("app").hidden = false;
state.job = { title: "Reading the camera" };
api = async (name) => { sent.push([name]); return name === "send_check" ? { reading: true } : {}; };
refresh = async () => {};
(async () => {
  openSend();
  await tick(); await tick();
  const open = !$("send").hidden;
  showLogin("Your session ended: enter the access code again.");
  const at = sent.length;
  await new Promise((r) => setTimeout(r, 1200));
  const write = { open, after: sent.slice(at).map(([w]) => w), sending: xp.sending };
  toast("Recall: 3 value(s) copied.", true);
  showLogin("Signed out.");
  const toastGone = $("toast").hidden;
  $("app").hidden = false; away.since = 0;
  toast("Recall: 3 value(s) copied.", true);
  ask("Write to camera", "Sure?", "Yes");
  const inert = !!$("toast").inert;
  sent.length = 0;
  $("toast").querySelector("button").click();
  await tick();
  const undoUnderWindow = sent.length;
  askOpen(false);
  toast("Recall: 3 value(s) copied.", true);
  $("app").hidden = true;
  $("toast").querySelector("button").click();
  await tick();
  const undoOnLogin = sent.length;
  $("app").hidden = false;
  const rep = { title: "Read failed", ok: false, lines: [["The camera did not answer.", false]] };
  drawReport(rep, false);
  showLogin("Your session ended: enter the access code again.");
  $("app").hidden = false;
  drawReport(rep, false);
  console.log(JSON.stringify({ write, toastGone, inert, undoUnderWindow, undoOnLogin, report: { shown: !$("report").hidden, modal: $("app").inert === true, top: dialogs.length && dialogs[dialogs.length - 1].box.id } }));
})();
""")
    assert got["write"] == {"open": True, "after": [], "sending": False}
    assert got["toastGone"] and got["inert"] is False and got["undoUnderWindow"] == 0 and got["undoOnLogin"] == 0
    assert got["report"] == {"shown": True, "modal": True, "top": "report"}


@needs_node
def test_a_change_the_editor_asks_about_waits_for_the_answer(tmp_path):
    """A change the editor holds back with a question (`ask`: a box whose untick on the camera changes other settings
    too) shows it in the page's question window, the editor's title and words, each choice with its hover, and Cancel;
    a choice sends the same request again with the answer in the field the question names, and the answer's reply is
    drawn as any change's (`done`); Cancel sends nothing more and puts the control back (`undo`, with the row the
    question came with). The answer carries back the file's state the question was asked of (`rev`, as `ask_rev`). A
    choice the editor says cannot be made is greyed out with its reason: pressed, it says why and the question stays
    open. Made-up words and keys."""
    got = run(tmp_path, """
act = pageAct;
const q = { title: "Set Box: Colour to Off?", text: "When this was tried on the camera, setting Box: Colour to Off also set Colour to Auto.", field: "untick", rev: "r1",
  choices: [["Do as the camera does", "camera", "Sets them all.", null], ["Change this setting only", "box", "Leaves them.", null]], cancel: "Leaves Box: Colour at On." };
const blocked = { ...q, choices: [["Do as the camera does", "camera", "Sets them all.", "Not changed: Colour is view only here."], q.choices[1]] };
api = async (name, body) => { sent.push([name, body]); return body.untick ? { row: { key: "k:b" }, done: true } : { ask: q, row: { key: "k:b", value: 1 } }; };
(async () => {
  const drawn = [], undone = [];
  const first = pageAct("set", { target: 0, key: "k:b", value: 0 }, null, { done: (j) => drawn.push(j.done), undo: (e) => undone.push(e.body.row.value) });
  await tick();
  const box = $("ask");
  const shown = { open: !box.hidden, text: box.querySelector("p").textContent,
    buttons: box.querySelectorAll("button").map((b) => [b.textContent, b.title]).filter(([t]) => t !== "×" && t !== "✕") };
  box.querySelectorAll("button").find((b) => b.textContent === "Do as the camera does").click();
  await first;
  const answered = sent.map(([, b]) => b.untick ?? null);
  const askRev = [sent[0][1].ask_rev ?? null, sent[1][1].ask_rev];
  sent.length = 0;
  const second = pageAct("set", { target: 0, key: "k:b", value: 0 }, null, { done: (j) => drawn.push(j.done), undo: (e) => undone.push(e.body.row.value) });
  await tick();
  $("ask").querySelectorAll("button").find((b) => b.textContent === "Cancel").click();
  await second;
  const cancelled = sent.length, closed = $("ask").hidden;
  // a choice that cannot be made: greyed out, its reason said when pressed, the question still open
  const third = choose(blocked);
  const off = $("ask").querySelectorAll("button").find((b) => b.textContent === "Do as the camera does");
  off.click();
  await tick();
  const greyed = { off: off.classList.contains("off"), title: off.title, open: !$("ask").hidden, toast: $("toast").textContent };
  $("ask").querySelectorAll("button").find((b) => b.textContent === "Change this setting only").click();
  const picked = await third;
  console.log(JSON.stringify({ shown, answered, askRev, drawn, undone, cancelled, closed, greyed, picked }));
})();
""")
    assert got["shown"]["open"] and got["shown"]["text"] == "When this was tried on the camera, setting Box: Colour to Off also set Colour to Auto."
    assert [b for b in got["shown"]["buttons"] if b[0] in ("Do as the camera does", "Change this setting only", "Cancel")] == [
        ["Do as the camera does", "Sets them all."], ["Change this setting only", "Leaves them."], ["Cancel", "Leaves Box: Colour at On."]]
    assert got["answered"] == [None, "camera"] and got["drawn"] == [True]
    assert got["askRev"] == [None, "r1"], "the answer carries the file's state the question was asked of"
    assert got["cancelled"] == 1 and got["undone"] == [1] and got["closed"] is True
    assert got["greyed"] == {"off": True, "title": "Not changed: Colour is view only here.", "open": True,
                             "toast": "Not changed: Colour is view only here."}
    assert got["picked"] == "box"


@needs_node
def test_a_page_load_cut_off_once_is_not_the_editor_gone(tmp_path):
    """One page load that cannot reach the editor (a Wi-Fi blip right after a good poll) counts as a failed poll does:
    the editor-closed notice comes after two in a row, not at once, and no toast is added on top of it."""
    got = run(tmp_path, """
$("offline").hidden = true; $("toast").hidden = true; away.fails = 0; away.since = 0;
api = async () => { throw new Offline("The editor could not be reached. Is it still running, with the web page on?"); };
view.page = "edits";
(async () => {
  await drawContent("k1");
  const once = { notice: !$("offline").hidden, fails: away.fails, toast: !$("toast").hidden };
  await drawContent("k2");
  console.log(JSON.stringify({ once, twice: !$("offline").hidden }));
})();
""")
    assert got["once"] == {"notice": False, "fails": 1, "toast": False}
    assert got["twice"] is True


@needs_node
def test_pop_ups_follow_the_window_and_the_picker_takes_the_keyboard(tmp_path):
    """A pop-up placed near the right edge is moved in again when the window narrows (a phone turned), and is no
    taller than the height the browser leaves. A family table's list marks a value the camera refuses, as a row's
    does. Compare's picker opened from the keyboard takes the focus on its value control, keeps it when drawn again,
    and gives it back to its cell on Escape; Tab out of a compare menu gives the focus back to what opened it."""
    got = run(tmp_path, """
const out = {};
showMyMenuPopup("My Menu: Alpha", [el("button", {}, "Add to My Menu")], 1000, 100, null);
innerWidth = 400; innerHeight = 500;
placePopups();
out.placed = [$("mymenu").style.left, $("mymenu").style.maxHeight];
const cell = familyCell(row("k:f", "Gamma", { kind: "choice", value: 1, cell_title: "PP1 Gamma", options: [[1, "Movie", true, null], [2, "Still", true, null]], refused: [2], refused_why: "Refused." }));
out.family = cell.querySelectorAll("option").map((o) => [o.textContent, o.title || null]);
const r = { key: "k:c", name: "Gamma", cells: [{ editable: true, stored: true, text: "Movie" }], arrows: [] };
const j = { cols: [{ src: "a", section: 0, name: "A Live", editable: true }], rows: [r] };
api = async (name) => ({ row: row("k:c", "Gamma", { kind: "choice", value: 1, options: [[1, "Movie", true, null], [2, "Still", true, null]] }) });
(async () => {
  const td = el("td", { tabindex: "0" }); document.body.append(td);
  viaKeys(); td.focus();
  await cmpPick(j, r, 0, td);
  const a = document.activeElement;
  out.picker = { inPicker: cmp.pick.box.contains(a), ctl: a.dataset.ctl };
  await cmpPickRefresh();
  out.kept = cmp.pick.box.contains(document.activeElement) && document.activeElement.dataset.ctl === "value";
  for (const f of document.listeners.keydown) f({ key: "Escape", defaultPrevented: false, preventDefault() { this.defaultPrevented = true; } });
  out.back = document.activeElement === td && cmp.pick === null;
  cmpShowMenu(10, 10, [["One", null, () => {}]], false);
  cmpMenuBox.dispatchEvent({ type: "keydown", key: "Tab" });
  out.tab = document.activeElement === td && cmpMenuBox === null;
  console.log(JSON.stringify(out));
})();
""")
    assert got["placed"] == ["396px", "492px"]
    assert got["family"] == [["Movie", None], ["Still (refused by the camera)", "Refused."]]
    assert got["picker"] == {"inPicker": True, "ctl": "value"} and got["kept"]
    assert got["back"] and got["tab"]


@needs_node
def test_the_focus_stays_in_the_same_place_of_a_setting_shown_twice(tmp_path):
    """A setting the page shows twice keeps the keyboard in the place it was: Main's row (not its tile at the top) when
    Main is drawn anew with the focus on the row's Revert; a flat list's own row of a sub-choice (not its copy beside the
    owner's option) when the tab is drawn anew. A compare cell keeps it when the compare is drawn anew with the cell's
    new value (its words change, its column does not). A window's button greyed out leaves the focus on the window."""
    got = run(tmp_path, """
const where = (a) => a === document.body || !document.contains(a) ? "lost" : a.closest(".tile") ? "tile" : a.closest(".subs") ? "copy" : a.closest(".row") ? "row" : a.tagName;
(async () => {
  const out = {};
  const m = row("k:o", "Owner", { caption: "Owner", kind: "choice", value: 2, label: "two", changed: true, original: "one", options: [[1, "one", true, null], [2, "two", true, null]] });
  const main = { set: 0, sets: ["Stills"], tiles: [{ caption: "Owner", text: "two", edit: m, changed: true }], rows: [m] };
  view.page = "main"; view.q = ""; view.set = 0;
  api = async () => main;
  await drawContent(contentKey());
  viaKeys(); $("content").querySelectorAll("button").find((b) => b.textContent === "Revert").focus();
  await drawContent(contentKey(), true);
  out.main = [where(document.activeElement), document.activeElement.textContent];
  const sub = row("k:s", "Sub", { option: "one", kind: "choice", value: 1, options: [[1, "x", true, null], [2, "y", true, null]] });
  const owner = row("k:w", "Owner", { kind: "choice", value: 1, label: "one", options: [[1, "one", true, null], [2, "two", true, null]],
    subs: { options: ["one"], now: "one", rows: [sub], edited: 0 } });
  const group = { name: "Drive", color: "#000", rows: [owner, sub] };
  state.tabs = ["Shoot"]; state.prefs = { flat_list: true };
  view.page = "tab"; view.tab = "Shoot";
  openGroups.set("Shoot", new Set(["Drive"]));
  api = async () => ({ groups: [group] });
  await drawContent(contentKey());
  const own = [...$("content").querySelectorAll('[data-key="k:s"]')].find((n) => !n.closest(".subs"));
  viaKeys(); own.querySelector("select").focus();
  await drawContent(contentKey(), true);
  out.flat = where(document.activeElement);
  const cols = [{ src: "a", section: 0, name: "A Live", editable: true }];
  const answer = (text) => ({ cols, rows: [{ key: "k:c", name: "Gamma", where: "", in_sets: false, cells: [{ editable: true, stored: true, text }], arrows: [] }], three: null });
  $("content").replaceChildren(el("table", {}, el("tbody", {}, cmpRow(answer("Movie"), answer("Movie").rows[0], 0))));
  viaKeys(); $("content").querySelector("td.cmp-v").focus();
  const mark = focusMark($("content"));
  $("content").replaceChildren(el("table", {}, el("tbody", {}, cmpRow(answer("Still"), answer("Still").rows[0], 0))));
  focusAgain($("content"), mark);
  out.cell = document.activeElement.classList.contains("cmp-v") && document.activeElement.getAttribute("aria-label").includes("Still");
  const go = (off) => el("button", { disabled: off }, "Connect and read from camera");
  fillWindow("connect", "Connect to the camera", go(false));
  viaKeys(); $("connect").querySelector("button:not(.sel)").focus();
  fillWindow("connect", "Connect to the camera", go(true));
  out.window = document.activeElement === $("connect");
  console.log(JSON.stringify(out));
})();
""")
    assert got["main"] == ["row", "Revert"], "the Main row's Revert, not the tile's list"
    assert got["flat"] == "row", "the sub-choice's own row, not its copy in the owner's details"
    assert got["cell"] and got["window"]


@needs_node
def test_keyboard_or_pointer_is_the_last_input(tmp_path):
    """A list reached with the keys, then a click elsewhere that moves no focus (Safari focuses no clicked button):
    the change lets go of the focus. A list clicked open, then stepped with an arrow key: the change keeps it. A raw
    value written while the box keeps the keyboard draws the page once, and not when digits were typed meanwhile."""
    got = run(tmp_path, """
const r = row("k:a", "Alpha", { kind: "choice", value: 1, label: "one", options: [[1, "one", true, null], [2, "two", true, null]] });
act = pageAct;
api = async (name, body) => { sent.push([name, body]); return { row: { ...r, value: body.value, changed: true }, rows: [{ ...r, value: body.value, changed: true }], rev: "r2" }; };
const arrow = () => { for (const f of document.listeners.keydown) f({ key: "ArrowDown", shiftKey: false, defaultPrevented: false, preventDefault() {} }); };
const change = async (sel) => { sel.value = "2"; sel.dispatchEvent({ type: "change" }); await tick(); await tick(); };
(async () => {
  const out = {};
  $("content").replaceChildren(el("div", { class: "grid" }, drawRow(r)));
  viaKeys(); $("content").querySelector("select").focus();
  viaPointer();
  await change($("content").querySelector("select"));
  out.clickedAway = document.activeElement === document.body;
  $("content").replaceChildren(el("div", { class: "grid" }, drawRow(r)));
  viaPointer(); $("content").querySelector("select").focus();
  arrow();
  await change($("content").querySelector("select"));
  out.arrowKept = document.activeElement.tagName === "SELECT" && $("content").contains(document.activeElement);
  state.prefs = { page_sets: ["allow_raw_edits"] };
  let held = 7, release = null;
  const loads = () => sent.filter(([w]) => w === "unmapped").length;
  api = async (name, body) => {
    sent.push([name, body]);
    if (name === "raw_set") { await new Promise((res) => { release = res; }); held = body.value; return { ok: true }; }
    return { allow_raw_edits: true, editable: true, rows: [{ id: 16, hex: "0x0010", shape: "1×1", value: String(held), int: held, changed: true }] };
  };
  view.page = "unmapped"; view.q = "";
  await drawContent(contentKey());
  const box = () => $("content").querySelectorAll("input").find((i) => i.getAttribute("type") === "number");
  viaKeys(); box().focus();
  const before = loads();
  box().value = "12"; box().dispatchEvent({ type: "change" });
  await tick(); release(); await new Promise((res) => setTimeout(res, 20));
  out.oneDraw = loads() - before;
  const now = loads();
  box().value = "30"; box().dispatchEvent({ type: "change" });
  await tick(); box().value = "305"; release(); await new Promise((res) => setTimeout(res, 20));
  out.typedMeanwhile = { draws: loads() - now, shows: box().value };
  console.log(JSON.stringify(out));
})();
""")
    assert got["clickedAway"] and got["arrowKept"]
    assert got["oneDraw"] == 1
    assert got["typedMeanwhile"] == {"draws": 0, "shows": "305"}


# a comparison of file A's live settings and Memory 1 with file B's live settings, from made-up answers that follow the
# page's columns (`cmp.cols`); each request is kept in `asked`, with the columns or the three-way filter it asked for
MATRIX = """
state.file = { editable: true, name: "A.DAT", model: "M", saved: "" };
state.compare = { b: { name: "B.DAT", model: "M", saved: "" }, base: null, cols: [], tabs: ["Shoot"] };
state.edits = 0;
view.mode = "compare"; view.page = "compare";
cmp.cols = [["a", 0], ["b", 0], ["a", 3]];
const asked = [];
const setName = { 0: "Live", 3: "Memory 1" };
const answer = (differs = true, three = null) => {
  const cols = cmp.cols.map(([src, section]) => ({ src, section, name: `${src.toUpperCase()} · ${setName[section]}`, editable: src === "a" }));
  return { cols, counts: cols.map((c, i) => (differs ? i : 0)), shown: 1, total: 1, three, editable: true, dial: [], whole_sets: [],
    sections: [[0, "Live", "Live settings"], [3, "M1", "Memory 1"]],
    rows: [{ key: "k:a", name: "Alpha", where: "", tab: "Shoot", group: "Drive", color: "#000", in_sets: true, differs, mark: differs ? "differs" : "same",
      cells: cols.map((c, i) => ({ text: differs && i ? "two" : "one", stored: true, editable: c.editable, differs: differs && i > 0 })),
      arrows: cols.slice(1).map(() => [false, false]) }] };
};
api = async (name, body) => { asked.push([name, JSON.parse(JSON.stringify(body.cols)), body.three]); return answer(); };
const press = (node, key) => node.dispatchEvent({ type: "keydown", key });
const heads = () => $("content").querySelectorAll("button.cmp-head");
const stops = () => heads().map((b) => b.getAttribute("tabindex")).join(" ");
const on = () => document.activeElement.dataset.col || document.activeElement.textContent;
const settle = async () => { for (let i = 0; i < 4; i++) await tick(); };
"""


@needs_node
def test_compare_collapse_by_the_keys_gives_the_focus_to_the_tabs_heading(tmp_path):
    """The reviewer's finding 3: in Compare, Collapse all by the keys while a cell has the keyboard takes that cell
    out of sight; its tab's heading takes the keyboard, so the arrows and a screen reader have somewhere to be."""
    got = run(tmp_path, MATRIX + """
const key = (k) => ({ key: k, ctrlKey: true, metaKey: false, shiftKey: true, altKey: false, preventDefault() {} });
cmp.cols = [["a", 0], ["a", 3]]; cmp.folded.clear();
cmp.last = answer();
$("content").replaceChildren(...drawCompare());
const rows = () => $("content").querySelectorAll("tr").filter((tr) => tr.dataset.key === "k:a");
const cell = rows()[0].querySelectorAll("button, [tabindex]")[0];
cell.focus();
const before = document.activeElement === cell;
shortcut(key("ArrowUp"));
const a = document.activeElement;
console.log(JSON.stringify({ before, rows: rows().length, head: a.classList.contains("cmp-fold"), fold: a.dataset.fold, inside: $("content").contains(a) }));
""")
    assert got == {"before": True, "rows": 0, "head": True, "fold": "t\u0000Shoot", "inside": True}


@needs_node
def test_a_memory_only_row_is_never_the_live_settings(tmp_path):
    """A setting only the memories keep (`live: false` on its row): its name opens it in Edit in the first column of
    file A that keeps it, a memory's, never the live settings; a memory cell's menu copies into the other memory, never
    into the live column; Open in Edit from a memory column opens that memory."""
    got = run(tmp_path, MATRIX + """
cmp.cols = [["a", 0], ["a", 3], ["a", 4]];
setName[4] = "Memory 2";
const j = answer();
const memRow = { ...j.rows[0], key: "set:0x019c", name: "AF point position X (current)", live: false, in_sets: true,
  cells: [{ text: "—", stored: false, editable: false, differs: false }, { text: "320", stored: true, editable: true, differs: false }, { text: "330", stored: true, editable: true, differs: true }] };
j.rows = [memRow];
cmp.last = j;
const opened = [];
cmpOpenInEdit = async (r, section) => { opened.push(section); };
const tr = cmpRow(j, memRow, 0);
tr.querySelector(".cmp-link").click();
const items = cmpCellMenu(j, memRow, 1).filter((it) => Array.isArray(it)).map((it) => it[0]);
const live = cmpCellMenu(j, memRow, 0);
console.log(JSON.stringify({ opened, items, live: live.length }));
""")
    assert got["opened"] == [3], "the name opens the first memory column, never the live settings"
    assert any("Memory 2" in i for i in got["items"]) and not any("Live" in i and "Copy" in i for i in got["items"]), got["items"]
    assert got["live"] == 0, "the live column's cell keeps none of it: no menu"


@needs_node
def test_compare_column_headers_are_one_tab_stop_the_arrows_move_along(tmp_path):
    """Compare's column headers are one Tab stop (a roving tabindex): Tab lands on one, the arrows move to the header
    beside it (stopping at either end), Home and End to the first and the last, and the stop goes with the focus, which
    the page's help line says. Each header is named in words (its column, whether it is never changed, how many rows
    differ) and opens its menu as a button does: Enter, Space on its release, a click (a second one closes it, the
    press on the header not closing it first). Enter held down chooses nothing in the menu. An item chosen with the
    keys gives the focus back, so the compare drawn anew for its new columns keeps it on the same column's header, now
    first; so do the next poll and a fold, and a header focused another way takes the stop and keeps the focus though
    its name changed. A column removed hands the focus to the header now in its place, the last one's to the new last;
    the columns cut down to one (no header left) hand it to the removed column's toggle in the column picker."""
    got = run(tmp_path, MATRIX + """
const toggle = (label) => $("content").querySelectorAll(".cmp-pick button").find((b) => b.getAttribute("aria-label") === label);
const choose = async (label) => { cmpMenuBox.querySelectorAll("button").find((x) => x.textContent === label).click(); await settle(); };
const tap = (n) => { for (const f of document.listeners.pointerdown) f({ target: n }); n.click(); };
const head = () => document.activeElement.classList.contains("cmp-head") && $("content").contains(document.activeElement);
const plain = api;
(async () => {
  const out = {};
  await drawContent(contentKey());
  out.first = { stops: stops(), names: heads().map((b) => b.getAttribute("aria-label")), popup: heads()[0].getAttribute("aria-haspopup") };
  out.help = $("content").querySelector("p").textContent.includes("a click on a column header ▾ opens its menu (← and → move between the headers)");
  viaKeys(); heads()[0].focus();
  out.moves = ["ArrowRight", "ArrowRight", "ArrowRight", "Home", "ArrowLeft", "End"].map((k) => { press(document.activeElement, k); return [k, on(), stops()]; });
  press(document.activeElement, "Home"); press(document.activeElement, "ArrowRight");
  const b = document.activeElement;
  press(b, "Enter");
  out.menu = { items: cmpMenuBox.querySelectorAll("button").map((x) => x.textContent), inMenu: cmpMenuBox.contains(document.activeElement), expanded: b.getAttribute("aria-expanded") };
  const n = asked.length;
  document.activeElement.dispatchEvent({ type: "keydown", key: "Enter", repeat: true });
  await settle();
  out.held = { open: !!cmpMenuBox, asked: asked.length - n };
  await choose("Make baseline");
  out.baseline = { cols: asked[asked.length - 1][1], on: on(), stops: stops(), anew: document.activeElement !== b, expanded: document.activeElement.getAttribute("aria-expanded") };
  const was = document.activeElement;
  state.rev = 2;
  await drawContent(contentKey());
  out.poll = { on: on(), anew: document.activeElement !== was };
  redrawCompare();
  out.fold = on();
  const h0 = document.activeElement;
  press(h0, " ");
  const onPress = !!cmpMenuBox;
  h0.dispatchEvent({ type: "keyup", key: " " });
  const open = !!cmpMenuBox;
  for (const f of document.listeners.keydown) f({ key: "Escape", defaultPrevented: false, preventDefault() { this.defaultPrevented = true; } });
  out.space = { onPress, open, closed: cmpMenuBox === null, on: on(), expanded: document.activeElement.getAttribute("aria-expanded") };
  heads()[2].focus();
  const taken = stops();
  api = async (name, body) => { const j = await plain(name, body); j.counts = j.counts.map((c) => c + 5); return j; };
  state.rev = 3;
  await drawContent(contentKey());
  out.other = { taken, on: on(), head: head(), name: document.activeElement.getAttribute("aria-label") };
  api = plain;
  press(document.activeElement, "Enter");
  await choose("Remove column");
  out.last = { cols: asked[asked.length - 1][1], on: on(), head: head(), stops: stops() };
  press(document.activeElement, "Home");
  press(document.activeElement, "Enter");
  await choose("Remove column");
  const t = document.activeElement;
  out.one = { cols: asked[asked.length - 1][1], heads: heads().length, on: t.getAttribute("aria-label"), pressed: t.getAttribute("aria-pressed"), shown: $("content").contains(t) };
  press(t, "Enter");
  await settle();
  out.back = { cols: asked[asked.length - 1][1], on: document.activeElement.getAttribute("aria-label"), pressed: document.activeElement.getAttribute("aria-pressed") };
  toggle("A M1").focus(); toggle("A M1").click();
  await settle();
  heads()[0].focus();
  press(document.activeElement, "Enter");
  await choose("Remove column");
  out.place = { cols: asked[asked.length - 1][1], on: on(), head: head(), stops: stops() };
  viaPointer();
  const h = heads()[1];
  tap(h);
  const opened = !!cmpMenuBox && cmpMenuFrom === h;
  cmpMenuAt = 0;
  tap(h);
  out.click = { opened, closed: cmpMenuBox === null, stops: stops() };
  console.log(JSON.stringify(out));
})();
""")
    assert got["first"] == {"stops": "0 -1 -1", "popup": "menu",
                            "names": ["A · Live: baseline", "B · Live, view only: 1 differ", "A · Memory 1: 2 differ"]}
    assert got["help"]
    assert got["moves"] == [["ArrowRight", "b:0", "-1 0 -1"], ["ArrowRight", "a:3", "-1 -1 0"], ["ArrowRight", "a:3", "-1 -1 0"],
                            ["Home", "a:0", "0 -1 -1"], ["ArrowLeft", "a:0", "0 -1 -1"], ["End", "a:3", "-1 -1 0"]]
    assert got["menu"] == {"items": ["Make baseline", "Move left", "Move right", "Remove column",
                                     "Copy all shown rows to A · Live", "Copy ALL settings to A · Live",
                                     "Copy all shown rows to A · Memory 1", "Copy ALL settings to A · Memory 1"],
                           "inMenu": True, "expanded": "true"}
    assert got["held"] == {"open": True, "asked": 0}, "Enter held down on the header must not choose the menu's first item"
    # Make baseline: B's live settings first, the keyboard on its header, drawn anew
    assert got["baseline"] == {"cols": [["b", 0], ["a", 0], ["a", 3]], "on": "b:0", "stops": "0 -1 -1", "anew": True, "expanded": "false"}
    assert got["poll"] == {"on": "b:0", "anew": True} and got["fold"] == "b:0"
    assert got["space"] == {"onPress": False, "open": True, "closed": True, "on": "b:0", "expanded": "false"}
    assert got["other"] == {"taken": "-1 -1 0", "on": "a:3", "head": True, "name": "A · Memory 1: 7 differ"}
    assert got["last"] == {"cols": [["b", 0], ["a", 0]], "on": "a:0", "head": True, "stops": "-1 0"}
    assert got["one"] == {"cols": [["a", 0]], "heads": 0, "on": "B Live", "pressed": "false", "shown": True}
    assert got["back"] == {"cols": [["a", 0], ["b", 0]], "on": "B Live", "pressed": "true"}
    assert got["place"] == {"cols": [["b", 0], ["a", 3]], "on": "b:0", "head": True, "stops": "0 -1"}
    assert got["click"] == {"opened": True, "closed": True, "stops": "-1 0"}


@needs_node
def test_greyed_out_toolbar_buttons_stay_reachable_and_say_why(tmp_path):
    """A greyed-out button of the toolbar, the Compare bar and the compare page is not disabled (Tab would skip it): it
    says it is unavailable (`aria-disabled`) and, pressed, says why in the toast instead of acting; Undo folded into
    More is greyed out there too, takes the focus as any item does, and says why when chosen. The column picker's
    toggles are told apart by their file's letter, Previous and Next name their keys, and Next and Merge keep the
    keyboard when the compare is drawn anew (Merge's words hold a count that changed). The three-way list draws the
    compare at once, keeping the focus, though a list of the page has it; a poll then leaves it alone."""
    got = run(tmp_path, MATRIX + """
(async () => {
  const out = {};
  const said = (b) => { $("toast").textContent = ""; b.click(); return $("toast").textContent; };
  state = { ...state, tabs: ["Shoot"], link: { up: null, text: "USB", state: "idle" }, job: null, can_undo: false, can_redo: true, report: null, recent: [], history: 0, camera: null, status: "" };
  api = async () => answer();
  pageRender();
  out.undo = { disabled: $("b-undo").disabled, aria: $("b-undo").getAttribute("aria-disabled"), said: said($("b-undo")), redo: $("b-redo").getAttribute("aria-disabled") };
  const undo = $("b-undo");
  undo.classList.add("folded"); bar1.append(undo);
  openMore(true);
  const item = $("moremenu").querySelector("button");
  out.more = { off: item.classList.contains("off"), aria: item.getAttribute("aria-disabled"), disabled: item.disabled, focused: document.activeElement === item, said: said(item) };
  undo.classList.remove("folded");
  const savedB = state.compare.b;
  state.compare.b = null;
  drawCompareBar(state, state.file);
  const swap = $("b-swap");
  out.swap = { disabled: swap.disabled, aria: swap.getAttribute("aria-disabled"), off: swap.classList.contains("off"), said: said(swap) };
  out.swapLabelWithA = swap.textContent === plain("⇄ Swap A ↔ B");
  drawCompareBar(state, null);
  out.swapEmpty = said(swap);
  state.compare.b = savedB;
  drawCompareBar(state, null);
  out.moveBA = { hidden: swap.hidden, aria: swap.getAttribute("aria-disabled"), moveLabel: swap.textContent === plain("Move B → A") };
  state.edits = 2;
  drawCompareBar(state, state.file);
  said(swap);
  await tick();
  out.swapOn = swap.getAttribute("aria-disabled");
  state.edits = 0;
  cmp.cols = [["a", 0]];
  drawCompareBar(state, state.file);
  out.csv = said($("b-csv-cmp"));
  setFontScale(1.6);
  out.font = { said: said($("b-font-inc")), pct: $("font-scale-pct").textContent };
  setFontScale(1.0);
  cmp.cols = [["a", 0], ["b", 0]];
  api = async () => answer(false);
  await drawContent(contentKey());
  const button = (label) => $("content").querySelectorAll("button").find((b) => b.getAttribute("aria-label") === label);
  out.next = { disabled: button("Next difference").disabled, aria: button("Next difference").getAttribute("aria-disabled"),
    keys: [button("Previous difference").getAttribute("aria-keyshortcuts"), button("Next difference").getAttribute("aria-keyshortcuts")], said: said(button("Next difference")) };
  viaKeys(); button("Next difference").focus();
  state.rev = 3;
  await drawContent(contentKey());
  out.nextKept = $("content").contains(document.activeElement) && document.activeElement.getAttribute("aria-label");
  out.picker = $("content").querySelectorAll(".cmp-pick button").map((b) => b.getAttribute("aria-label"));
  const three = { cols: [["base", 0], ["a", 0], ["b", 0]], a: 1, b: 3, both: 0, conflict: 0, against: "", tags: {}, filters: [["all", "All rows"], ["conflict", "Conflicts"]] };
  api = async (name, body) => { asked.push([name, null, body.three]); return answer(false, three); };
  cmp.three = "all";
  state.rev = 4;
  await drawContent(contentKey());
  const mergeOf = () => $("content").querySelectorAll("button").find((b) => b.textContent.startsWith("Merge B into A"));
  viaKeys(); mergeOf().focus(); mergeOf().click();
  three.b = 0;
  state.rev = 5;
  await drawContent(contentKey());
  const m = document.activeElement;
  out.merge = { kept: $("content").contains(m) && m.textContent, aria: m.getAttribute("aria-disabled"), said: said(m) };
  const list = $("content").querySelector("select");
  viaKeys(); list.focus();
  const before = asked.length;
  list.value = "conflict"; list.dispatchEvent({ type: "change" });
  await settle();
  const now = document.activeElement;
  out.three = { asked: asked.slice(before).map((a) => a[2]), kept: now.tagName === "SELECT" && now !== list && $("content").contains(now) };
  const n = asked.length;
  state.rev = 6;
  maybeDraw();
  await settle();
  out.pollLeaves = asked.length === n && document.activeElement === now;
  out.sent = sent.map(([w]) => w);
  console.log(JSON.stringify(out));
})();
""")
    assert got["undo"] == {"disabled": False, "aria": "true", "said": "There is no edit to undo.", "redo": "false"}
    # folded into More, it is greyed out there too, takes the focus as any item does, and says why when chosen
    assert got["more"] == {"off": True, "aria": "true", "disabled": False, "focused": True, "said": "There is no edit to undo."}
    assert got["swap"] == {"disabled": False, "aria": "true", "off": True,
                           "said": "Open both file A and file B to swap them."}
    assert got["swapLabelWithA"] is True
    assert got["swapEmpty"] == "Open file B in Compare to swap or move it to file A."
    assert got["moveBA"] == {"hidden": False, "aria": "false", "moveLabel": True}
    assert got["swapOn"] == "false" and got["sent"] == ["swap_ab", "merge"], "only what was pressed while on was sent"
    assert got["csv"] == "Pick at least two columns first: the export is the comparison as shown."
    assert got["font"] == {"said": "The text is at its largest size (160 %).", "pct": "160%"}
    assert got["next"] == {"disabled": False, "aria": "true", "keys": ["Shift+F3 Alt+ArrowUp", "F3 Alt+ArrowDown"],
                           "said": "No row shown differs from the baseline: there is no difference to step to."}
    assert got["picker"] == ["A Live", "A M1", "B Live", "B M1"]
    assert got["nextKept"] == "Next difference"
    # merged with the keys: drawn anew with nothing left to merge, the keyboard stays on Merge, now greyed out
    assert got["merge"] == {"kept": "Merge B into A (0)", "aria": "true",
                            "said": "B made no change where A kept the base value: there is nothing to merge."}
    assert got["three"] == {"asked": ["conflict"], "kept": True}
    assert got["pollLeaves"], "a poll must not draw the compare under the three-way list that has the focus"


def test_only_the_status_bar_and_the_toast_speak_and_each_open_is_named():
    """The page's live regions are the status bar's (its edits and its message), the toast and the editor-closed
    notice: the toolbar's spinner says nothing to a screen reader (the status bar says in words what the camera is
    doing), the change map is for the pointer only, and the script makes no live region of its own. The Compare bar's
    three file menu buttons are told apart by their file."""
    page, script = PAGE.read_text(encoding="utf-8"), app_text()
    speaking = re.findall(r'<[^>]*\bid="([^"]+)"[^>]*(?:role="(?:status|alert)"|aria-live=)', page)
    assert sorted(speaking) == ["edits", "offline", "status", "toast"]
    busy = re.search(r'<span id="busy"[^>]*>', page).group(0)
    assert 'aria-hidden="true"' in busy and "role=" not in busy
    assert 'aria-hidden="true"' in re.search(r'<div id="cmp-map"[^>]*>', page).group(0)
    assert not re.search(r'aria-live|role: "(?:status|alert)"', script)
    opens = [re.search(rf'<button id="b-menu-{w}"[^>]*aria-label="([^"]+)"', page).group(1) for w in ("a", "b", "base")]
    assert opens == ["File A menu", "File B menu", "Base file menu"]


# the editor's six Settings tabs as the state gives them (`settings_tabs`), About the last (`SETTINGS_ABOUT`)
SETTINGS_TABS = """[["Appearance", "Theme."], ["Camera link", "USB."], ["Editing & Compare", "Compare."], ["Backups & start-up", "Copies."],
  ["Camera support & web page", "Definitions."], ["ℹ About", "Which editor this is."]]"""


@needs_node
def test_the_window_opened_last_stacks_first(tmp_path):
    """The page's windows stack from the top by when they were opened or asked for, the newest first, under the
    questions (ask, send, report), which keep their place first: #windows does not scroll and each window is as tall
    as the screen at most, so one that landed below another could be out of sight. Backups from the toolbar, then
    Settings: Settings first. Changes from Settings > About: Changes first. Then the status bar's version: Settings
    first again, and on top for Escape, which closes it and leaves Changes, with the focus left where it was. Backups
    from Settings > Backups & start-up: Backups first. The page itself opens with its sections in that order."""
    page = PAGE.read_text(encoding="utf-8")
    sections = re.findall(r'<section id="([^"]+)"', re.search(r'<div id="windows">(.*?)\n</div>', page, re.S).group(1))
    assert sections[:4] == ["ask", "send", "unlock", "report"], sections
    got = run(tmp_path, """
(async () => {
  api = async (name) => (name === "backups" ? { list: [] } : { blocks: [] });
  state = { ...state, version: "0.2.0", version_short: "0.2.0", not_sony: "Not Sony's.", settings_tabs: """ + SETTINGS_TABS + """,
    about: { links: [], details: "d" }, dirs: { originals: "o", camera: "c" }, prefs: { prefs_path: "prefs.json", theme: "dark", zoom: 1, density: 1 } };
  // #windows as the page has it (the harness makes each element on its first use, outside it)
  for (const id of ["backdrop", ...""" + json.dumps(sections) + """]) $("windows").append($(id));
  $("mymenu").hidden = true;
  const order = () => $("windows").children.map((n) => n.id).filter((id) => id !== "backdrop");
  const esc = () => { const e = { key: "Escape", shiftKey: false, defaultPrevented: false, preventDefault() { this.defaultPrevented = true; } };
    for (const f of document.listeners.keydown) f(e); };
  const button = (box, words) => $(box).querySelectorAll("button").find((b) => b.textContent === words);
  drawVersion(state);
  const seen = { start: order() };
  // A: Backups from the toolbar, then Settings from the toolbar
  $("b-backups").click(); await tick();
  $("b-settings").click(); await tick();
  seen.a = order();
  // Changes from Settings > About
  $("foot-version").click();
  button("settings", "Changes").click(); await tick();
  seen.changes = order();
  // B: then the version, the focus in Changes
  const kept = button("changelog", "✖\ufe0e") || $("changelog").querySelector("button");
  kept.focus();
  $("foot-version").click();
  seen.b = { order: order(), tab: xp.settingsTab, focus: document.activeElement === kept };
  esc();
  seen.esc = { settings: xp.windows.settings, changes: xp.windows.changelog, backups: xp.windows.backups };
  esc();
  seen.esc2 = { changes: xp.windows.changelog };
  // Backups from Settings > Backups & start-up, Backups open already: to the front
  openSettings(3);
  button("settings", "📂 View backups…").click(); await tick();
  seen.fromSettings = order();
  console.log(JSON.stringify(seen));
})();
""")
    fixed = ["ask", "send", "unlock", "report"]
    assert got["start"] == sections
    assert got["a"][:6] == fixed + ["settings", "backups"], got["a"]
    assert got["changes"][:7] == fixed + ["changelog", "settings", "backups"], got["changes"]
    assert got["b"] == {"order": got["b"]["order"], "tab": 5, "focus": True} and got["b"]["order"][:7] == fixed + ["settings", "changelog", "backups"], got["b"]
    assert got["esc"] == {"settings": False, "changes": True, "backups": True}, "Escape closes the window on top, Settings"
    assert got["esc2"] == {"changes": False}
    assert got["fromSettings"][:6] == fixed + ["backups", "settings"], got["fromSettings"]
    assert sorted(got["fromSettings"]) == sorted(sections), "every window kept, none added"


@needs_node
def test_the_status_bar_version_opens_settings_on_about_and_its_changes(tmp_path):
    """As in the window: the status bar's right end names the editor and its short version, the whole version on
    hover, and a click opens Settings on its last tab, About, from wherever Settings was (closed, or open on another
    tab). About gives the version, the build (when there is one), the cameras it works with and the not-affiliated
    line; its Changes asks the editor for the changelog and shows it, release by release; the licences, a page on the
    editor's computer, are greyed out with where they are. The welcome page names no version of its own: the status
    bar's is the only one on that screen."""
    got = run(tmp_path, """
(async () => {
  const asked = [];
  api = async (name) => { asked.push(name); return { blocks: [[2, "Unreleased"], [3, "The editor"], [1, "A point."]] }; };
  state = { ...state, version: "0.2.0 (build 1a2b3c4)", version_short: "0.2.0", build: "1a2b3c4", works_with: ["ILCE-1M2"], not_sony: "Not Sony's.",
    settings_tabs: """ + SETTINGS_TABS + """, prefs: { prefs_path: "prefs.json", theme: "dark", zoom: 1, density: 1 } };
  drawVersion(state);
  const b = $("foot-version");
  const label = { text: b.textContent, title: b.title, aria: b.getAttribute("aria-label") };
  const welcomeLinks = welcome().querySelectorAll("button, a").map((n) => n.textContent).filter((t) => t.includes("0.2.0"));
  const welcomeText = welcome().textContent;
  b.click();
  const settings = $("settings");
  const texts = settings.querySelectorAll("p, div").map((n) => n.textContent);
  const buttons = settings.querySelectorAll("button").map((n) => [n.textContent, !!n.disabled]);
  const shown = { open: xp.windows.settings, tab: xp.settingsTab, about: SETTINGS_ABOUT, hidden: settings.hidden, title: settings.querySelector(".title > span").textContent,
    on: settings.querySelectorAll(".set-tabs button.on").map((n) => n.textContent), windows: Object.keys(xp.windows) };
  settings.querySelectorAll("button").find((n) => n.textContent === "Changes").click();
  await tick(); await tick();
  const changes = { open: xp.windows.changelog, settings: xp.windows.settings, asked, title: $("changelog").querySelector(".title > span").textContent,
    heads: $("changelog").querySelectorAll("h1").map((n) => n.textContent), text: $("changelog").textContent,
    clickable: $("changelog").querySelectorAll("button, a").map((n) => n.textContent).filter((t) => t.includes("0.2.0")) };
  delete state.build;
  xp.keys.settings = null;
  drawSettings();
  const noBuild = $("settings").textContent;
  // from another tab: the version turns Settings to About
  settings.querySelectorAll(".set-tabs button").find((n) => n.textContent === "Appearance").click();
  const away = xp.settingsTab;
  b.click();
  console.log(JSON.stringify({ label, welcomeLinks, welcomeText, texts, buttons, shown, changes, noBuild, away, back: xp.settingsTab }));
})();
""")
    assert got["label"] == {"text": "Camset Editor 0.2.0", "title": "Camset Editor 0.2.0 (build 1a2b3c4)\nClick for Settings > About", "aria": "Camset Editor 0.2.0"}
    assert "0.2.0" not in got["welcomeText"] and got["welcomeLinks"] == [], "no version on the welcome page"
    assert "Works with:" not in got["welcomeText"], "welcome page omits Works with wall"
    assert got["shown"] == {"open": True, "tab": 5, "about": 5, "hidden": False, "title": "Settings", "on": ["ℹ About"],
                            "windows": ["backups", "samples", "history", "settings", "connect", "changelog"]}, "no About window of its own"
    for t in ["Camset Editor", "Version 0.2.0", "Build 1a2b3c4", "Supported cameras: 1 supported", "Supported camera list", "Not Sony's.", "Which editor this is."]:
        assert t in got["texts"] or any(t in x for x in got["texts"]), (t, got["texts"])
    assert ["Changes", False] in got["buttons"] and ["View supported cameras…", False] in got["buttons"] and ["Third-party licences", True] in got["buttons"]
    assert got["changes"]["open"] is True and got["changes"]["settings"] is True and got["changes"]["asked"] == ["changelog"]
    assert got["changes"]["title"] == "Changes" and got["changes"]["clickable"] == []
    assert got["changes"]["heads"] == ["Unreleased"] and "A point." in got["changes"]["text"] and "Camset Editor 0.2.0 (build 1a2b3c4)" in got["changes"]["text"]
    assert "Build" not in got["noBuild"] and "Version 0.2.0" in got["noBuild"]
    assert (got["away"], got["back"]) == (0, 5)


@needs_node
def test_welcome_toggles_inline_samples_beside_recent_files(tmp_path):
    """The welcome screen omits the sample list initially; clicking Explore a sample toggles the inline Sample
    cameras link column below the cards (to the right of Recent files inside .welcome-lower, styled like Recent files
    without modal tables/buttons) instead of opening #samples, supports Escape and repeated-click collapsing, and
    requests the chosen sample."""
    got = run(tmp_path, """
(async () => {
  const calls = [];
  api = async (name, body) => { calls.push([name, body]); return {}; };
  refresh = async () => {};
  state = {
    ...state,
    file: null,
    ftp: null,
    compare: null,
    sample: true,
    recent: [{ name: "CAMSET01.DAT", path: "/cards/CAMSET01.DAT" }],
    samples: [
      { model: "ILCE-1M2", model_words: "ILCE-1M2 · α1 II", firmware: "4.00", draft: false },
      { model: "ILCE-7M4", model_words: "ILCE-7M4 · α7 IV", firmware: "6.02", draft: true },
    ],
  };
  $("login").hidden = true;
  $("app").hidden = false;
  $("code").blur();
  xp.welcomeSamples = false;
  maybeDraw();
  const w = $("content").children[0];
  const initialText = w.textContent;
  const exploreBtn = w.querySelectorAll("button.card").find((b) => b.textContent.includes("Explore a sample"));
  const initialExpanded = exploreBtn.getAttribute("aria-expanded");

  exploreBtn.click();
  const lower = w.querySelector(".welcome-lower");
  const panel = w.querySelector(".welcome-samples");
  const opened = {
    modalOpen: xp.windows.samples,
    modalHidden: $("samples").hidden,
    flag: xp.welcomeSamples,
    expanded: exploreBtn.getAttribute("aria-expanded"),
    cardOn: exploreBtn.classList.contains("on"),
    lowerHidden: lower.hidden,
    lowerCols: lower.children.map((c) => c.className),
    title: panel.querySelector(".strong").textContent,
    tiers: panel.querySelectorAll(".small.weak").map((n) => n.textContent),
    links: panel.querySelectorAll("a").map((a) => a.textContent),
    tables: panel.querySelectorAll("table").length,
    buttons: panel.querySelectorAll("button").length,
  };

  exploreBtn.click();
  const afterSecondClick = {
    flag: xp.welcomeSamples,
    expanded: exploreBtn.getAttribute("aria-expanded"),
    hasPanel: !!w.querySelector(".welcome-samples"),
    lowerCols: lower.children.map((c) => c.className),
  };

  exploreBtn.click();
  exploreBtn.focus();
  const esc = { key: "Escape", shiftKey: false, defaultPrevented: false, preventDefault() { this.defaultPrevented = true; } };
  for (const f of document.listeners.keydown) f(esc);
  const afterEsc = {
    flag: xp.welcomeSamples,
    hasPanel: !!$("content").querySelector(".welcome-samples"),
  };

  $("b-samples").click();
  const afterToolbarOpen = {
    flag: xp.welcomeSamples,
    modalOpen: xp.windows.samples,
    hasPanel: !!$("content").querySelector(".welcome-samples"),
  };

  const draftLink = $("content").querySelectorAll(".welcome-samples a")
    .find((a) => a.textContent === "ILCE-7M4 · α7 IV (fw 6.02)");
  draftLink.click();
  await tick();
  console.log(JSON.stringify({
    initialText,
    initialExpanded,
    opened,
    afterSecondClick,
    afterEsc,
    afterToolbarOpen,
    afterOpen: { flag: xp.welcomeSamples, modalOpen: xp.windows.samples },
    calls,
  }));
})();
""")
    assert "Recent files" in got["initialText"] and "CAMSET01.DAT" in got["initialText"], got["initialText"]
    assert "Sample cameras" not in got["initialText"] and "Draft — view-only" not in got["initialText"], got["initialText"]
    assert got["initialExpanded"] == "false"

    assert got["opened"]["modalOpen"] is False and got["opened"]["modalHidden"] is True
    assert got["opened"]["flag"] is True and got["opened"]["expanded"] == "true" and got["opened"]["cardOn"] is True
    assert got["opened"]["lowerHidden"] is False
    assert got["opened"]["lowerCols"] == ["welcome-recent", "welcome-samples"]
    assert got["opened"]["title"] == "Sample cameras"
    assert got["opened"]["tiers"] == ["Verified", "Draft — view-only"]
    assert got["opened"]["links"] == ["ILCE-1M2 · α1 II (fw 4.00)", "ILCE-7M4 · α7 IV (fw 6.02)"]
    assert got["opened"]["tables"] == 0 and got["opened"]["buttons"] == 0

    assert got["afterSecondClick"] == {
        "flag": False,
        "expanded": "false",
        "hasPanel": False,
        "lowerCols": ["welcome-recent"],
    }
    assert got["afterEsc"] == {"flag": False, "hasPanel": False}
    assert got["afterToolbarOpen"] == {"flag": True, "modalOpen": False, "hasPanel": True}
    assert got["afterOpen"] == {"flag": False, "modalOpen": False}
    assert got["calls"] == [["sample", {"model": "ILCE-7M4", "firmware": "6.02"}]]


@needs_node
def test_the_version_turns_settings_to_about_with_a_settings_field_focused(tmp_path):
    """Settings open on another tab with the focus in one of its text fields, which `drawWindows` leaves alone so
    that a poll does not draw it away from under the cursor: the status bar's version still turns Settings to About,
    drawn there and then, as a click on a tab draws it."""
    got = run(tmp_path, """
(async () => {
  api = async () => ({ blocks: [] });
  state = { ...state, version: "0.2.0", version_short: "0.2.0", not_sony: "Not Sony's.", settings_tabs: """ + SETTINGS_TABS + """,
    about: { links: [], details: "d" }, prefs: { prefs_path: "prefs.json", theme: "dark", zoom: 1, density: 1 } };
  drawVersion(state);
  openSettings(0);
  const field = el("input", { type: "text" });
  field.type = "text";
  $("settings").querySelector(".wbody").append(field);
  field.focus();
  xp.keys.settings = null;
  drawWindows();
  const left = $("settings").contains(field);
  const before = $("settings").textContent.includes("Version 0.2.0");
  $("foot-version").click();
  console.log(JSON.stringify({ left, before, tab: xp.settingsTab, about: $("settings").textContent.includes("Version 0.2.0"),
    on: $("settings").querySelectorAll(".set-tabs button.on").map((n) => n.textContent) }));
})();
""")
    assert got["left"] is True, "a poll leaves Settings alone under the cursor"
    assert {k: got[k] for k in ("before", "tab", "about", "on")} == {"before": False, "tab": 5, "about": True, "on": ["ℹ About"]}


@needs_node
def test_changes_says_when_the_editor_could_not_be_asked_and_asks_again(tmp_path):
    """The page's Changes window, its request failed: it says so in plain words and how to try again, and keeps
    nothing, so closing and opening it again asks the editor again and shows the changelog."""
    got = run(tmp_path, """
(async () => {
  const asked = [];
  let fail = true;
  api = async (name) => { asked.push(name); if (fail) throw new Error("The editor did not answer."); return { blocks: [[2, "Unreleased"], [1, "A point."]] }; };
  state = { ...state, version: "0.2.0" };
  openWindow("changelog");
  await tick(); await tick();
  const failedText = $("changelog").textContent;
  const kept = xp.changelog;
  fail = false;
  closeWindow("changelog");
  openWindow("changelog");
  await tick(); await tick();
  console.log(JSON.stringify({ asked, failedText, kept, again: $("changelog").textContent, toast: $("toast").textContent }));
})();
""")
    assert "could not be asked" in got["failedText"] and "open it again to try again" in got["failedText"]
    assert "Asking the editor" not in got["failedText"] and got["kept"] is None
    assert got["toast"] == "The editor did not answer."
    assert got["asked"] == ["changelog", "changelog"]
    assert "A point." in got["again"] and "could not be asked" not in got["again"]


@needs_node
def test_settings_foot_names_where_settings_are_kept_and_nothing_of_abouts(tmp_path):
    """As in the window: Settings end with where the settings are kept, on every tab; the version, the not-affiliated
    line, Changes and a way into About are the About tab's alone, so the foot has no button and no version."""
    got = run(tmp_path, """
(async () => {
  api = async () => ({ blocks: [] });
  state = { ...state, version: "0.2.0 (build 1a2b3c4)", version_short: "0.2.0", not_sony: "Not Sony's.", settings_tabs: """ + SETTINGS_TABS + """,
    about: { links: [], details: "d" }, prefs: { prefs_path: "prefs.json", theme: "dark", zoom: 1, density: 1 } };
  const feet = [];
  for (const tab of [0, 2, 3, SETTINGS_ABOUT]) {
    xp.settingsTab = tab;
    openWindow("settings");
    const foot = $("settings").querySelector(".set-foot");
    feet.push({ tab, buttons: foot.querySelectorAll("button, a").length, text: foot.textContent, title: foot.querySelector("span").title });
  }
  console.log(JSON.stringify({ feet }));
})();
""")
    for f in got["feet"]:
        assert f == {"tab": f["tab"], "buttons": 0, "text": "⚙\ufe0e Preferences", "title": "Preferences file: prefs.json"}, f


@needs_node
def test_about_has_the_windows_lines_links_and_copy_details(tmp_path):
    """The page's Settings > About draws what the editor sends (`state.about`, the window's words): the system, the
    camera link program and the licence lines; the project's pages as links that open in a new tab and tell those
    pages nothing of the page; and Copy details, which puts the editor's details on the clipboard and says so."""
    got = run(tmp_path, """
(async () => {
  const copied = [];
  navigator.clipboard.writeText = async (t) => { copied.push(t); };
  state = { ...state, version: "0.2.0", version_short: "0.2.0", works_with: ["ILCE-1M2 (firmware 4.00)"], not_sony: "Not Sony's.",
    about: { system: "System: macOS 15.2 (aarch64)", helper: "Camera link program: found", licence: "MIT licence. Copyright (c) X.",
      links: [{ text: "Project page", url: "https://example.com/p", title: "P" }, { text: "Report a problem", url: "https://example.com/p/issues", title: "R" }],
      details: "Camset Editor 0.2.0\\nSystem: macOS 15.2 (aarch64)" }, settings_tabs: """ + SETTINGS_TABS + """, prefs: { prefs_path: "prefs.json" } };
  openSettings(SETTINGS_ABOUT);
  const about = $("settings");
  const links = about.querySelectorAll("a").map((n) => [n.textContent, n.getAttribute("href"), n.getAttribute("target"), n.getAttribute("rel")]);
  about.querySelectorAll("button").find((b) => b.textContent === "Copy details").click();
  await tick(); await tick();
  console.log(JSON.stringify({ texts: about.querySelectorAll("p, .set-row > span, summary, li").map((n) => n.textContent), links, copied, toast: $("toast").textContent }));
})();
""")
    for line in ["System: macOS 15.2 (aarch64)", "Supported cameras: 1 supported", "Supported camera list", "ILCE-1M2 (firmware 4.00) Verified", "Camera link program: found", "MIT licence. Copyright (c) X."]:
        assert line in got["texts"], got["texts"]
    assert got["links"] == [["Project page", "https://example.com/p", "_blank", "noopener noreferrer"],
                            ["Report a problem", "https://example.com/p/issues", "_blank", "noopener noreferrer"]]
    assert got["copied"] == ["Camset Editor 0.2.0\nSystem: macOS 15.2 (aarch64)"]
    assert got["toast"] == "About's details copied, to paste into a message about a problem"


@needs_node
def test_copy_details_falls_back_to_the_copy_command(tmp_path):
    """On the page's plain http address a browser has no Clipboard API: Copy details then copies with the older copy
    command from a text box it takes away again, whether the command copies or fails; a failure says to select the
    lines instead."""
    got = run(tmp_path, """
(async () => {
  Object.defineProperty(navigator, "clipboard", { value: undefined, configurable: true });
  const make = document.createElement.bind(document);
  document.createElement = (tag) => { const n = make(tag); if (tag === "textarea") n.setSelectionRange = () => {}; return n; };
  const ran = [];
  const before = document.body.children.length;
  document.execCommand = (c) => { ran.push(c); return true; };
  const copied = await copyText("details");
  const kept = document.body.children.length;
  document.execCommand = () => { throw new Error("refused"); };
  state = { ...state, version: "0.2.0", version_short: "0.2.0", not_sony: "Not Sony's.", about: { links: [], details: "details" },
    settings_tabs: """ + SETTINGS_TABS + """, prefs: { prefs_path: "prefs.json" } };
  openSettings(SETTINGS_ABOUT);
  $("settings").querySelectorAll("button").find((b) => b.textContent === "Copy details").click();
  await tick(); await tick();
  console.log(JSON.stringify({ copied, ran, left: [kept - before, document.body.children.length - before], toast: $("toast").textContent }));
})();
""")
    assert got["copied"] is True and got["ran"] == ["copy"]
    assert got["left"] == [0, 0], "the text box is taken away both times"
    assert got["toast"] == "This browser did not let the page copy: select the lines above and copy them"


# the camera's menus as the editor's state names them (`menus`, `menu`, the selector's words), on a definition with three;
# the page's own `api` runs (it says where the page is: `placed`), and the editor behind `fetch` keeps each request's name
# and the body it went out with (`bodies`, `sentTo`), answering from `replies` by name
MENUS = """
state = { ...state, menus: [{ name: "Still", title: "" }, { name: "Movie", title: "Movies. This file was saved in Movie mode." }, { name: "S&Q", title: "Slow" }],
  menu: "Movie", menus_label: "Camera menu:", menus_hover: "The camera's menu shows other settings in each shooting mode.", edits: 0, known: 1 };
drawSide = pageDrawSide;
const bodies = [];
const replies = {};
fetch = async (url, init) => {
  const name = String(url).replace("/api/", "");
  bodies.push([name, typeof init.body === "string" ? JSON.parse(init.body) : null]);
  const j = (replies[name] || (() => ({ groups: [], sets: [], tiles: [], rows: [] })))();
  return { status: 200, ok: true, statusText: "OK", headers: { get: (k) => (k === "Content-Type" ? "application/json" : null) }, json: async () => j };
};
const sentTo = (name) => bodies.filter(([n]) => n === name).map(([, b]) => b);
let refreshed = 0;
refresh = async () => { refreshed += 1; };
const menuHost = () => $(view.mode === "compare" ? "cmp-menus" : "edit-menus");
const selector = () => menuHost().children[0] || $("side").children[0];
const buttons = () => selector().querySelectorAll("button");
const pressed = () => buttons().map((b) => [b.textContent, b.getAttribute("aria-pressed"), b.title]);
"""


@needs_node
def test_the_camera_menu_selector_heads_the_menu_column(tmp_path):
    """The camera's menus head the Menu column (the window's selector): a group named by the definition's words, its
    words seen but not read twice, one button per menu in the definition's order with its hover (the selector's where
    the menu has none of its own, as the window), the one shown pressed (`aria-pressed`). A click shows that menu: the
    state is asked for again and each page that lists rows asks in it, and nothing that changes the file is sent; Enter
    on a button does the same, as the buttons are in the Tab order. Another set picked on the Editing row follows its
    own menu again. With fewer than two menus there is no selector."""
    got = run(tmp_path, MENUS + """
(async () => {
  const out = {};
  pageDrawSide();
  const g = selector();
  out.group = { tag: g.tagName, role: g.getAttribute("role"), label: g.getAttribute("aria-label"), title: g.title,
    words: g.children[0].textContent, hidden: g.children[0].getAttribute("aria-hidden"), first: $("side").children[0].textContent };
  out.before = pressed();
  buttons()[2].click();
  out.after = { menu: view.menu, cur: curMenu(), refreshed, pressed: pressed().map((p) => p[1]), sent: sent.length };
  await pages.tab.load(); await pages.main.load(); await pages.search.load(); await pages.mymenu.load();
  out.asked = bodies.map(([n, b]) => [n, b.menu]);
  // the keyboard: each button in the Tab order, Enter on it picks it
  out.reach = buttons().map((b) => [b.tagName, b.disabled, b.getAttribute("tabindex")]);
  viaKeys(); buttons()[0].focus(); buttons()[0].dispatchEvent({ type: "keydown", key: "Enter" });
  out.enter = { menu: view.menu, pressed: pressed().map((p) => p[1]) };
  // the same one again asks for nothing more
  const n = refreshed; buttons()[0].click(); out.again = refreshed - n;
  // another set edited: its own menu again (the editor's, `state.menu`)
  state.targets = [[0, "Live", true], [4, "Memory 4", true]];
  drawTargets();
  $("targets").querySelectorAll("button").find((b) => b.textContent === "Memory 4").click();
  out.target = { target: view.target, menu: view.menu, cur: curMenu() };
  // one menu, or none: no selector
  state.menus = [{ name: "Still", title: "" }]; $("side").dataset.key = ""; pageDrawSide();
  out.one = menuHost().children[0] ? menuHost().children[0].getAttribute("role") : null;
  delete state.menus; $("side").dataset.key = ""; pageDrawSide();
  out.none = menuHost().children[0] ? menuHost().children[0].getAttribute("role") : null;
  console.log(JSON.stringify(out));
})();
""")
    assert got["group"] == {"tag": "SPAN", "role": "group", "label": "Camera menu", "title": "The camera's menu shows other settings in each shooting mode.",
                            "words": "Camera menu:", "hidden": "true", "first": "Menu"}
    assert got["before"] == [["Still", "false", "The camera's menu shows other settings in each shooting mode."],
                             ["Movie", "true", "Movies. This file was saved in Movie mode."], ["S&Q", "false", "Slow"]]
    assert got["after"] == {"menu": "S&Q", "cur": "S&Q", "refreshed": 1, "pressed": ["false", "false", "true"], "sent": 0}
    assert got["asked"] == [["tab", "S&Q"], ["main", "S&Q"], ["tab", "S&Q"], ["mymenu_page", "S&Q"]]
    assert got["reach"] == [["BUTTON", False, None]] * 3
    assert got["enter"] == {"menu": "Still", "pressed": ["true", "false", "false"]}
    assert got["again"] == 0
    assert got["target"] == {"target": 4, "menu": None, "cur": "Movie"}
    assert got["one"] != "group" and got["none"] != "group"


@needs_node
def test_compare_has_the_menu_column_of_edit(tmp_path):
    """Compare shows the Menu column as Edit has it, the window's Compare bar: the camera's menus first, each saying how
    many of its rows differ, then the entries the editor sends (All settings, Main, My Menu, the tabs), each with its
    rows and how many differ, the one shown marked; a click shows that entry's rows: the compare is asked for again with
    the entry and the camera's menu, nothing else is sent. The entry the editor showed is the page's next one. Copies
    from Compare's rows name the entry and the menu. As the window draws it: an entry's words say how many rows it lists
    whatever "Only rows that differ" says, the badges' hovers are the window's ("rows that differ in the Movie menu",
    "rows that differ between the columns"), and the record map has no Menu column."""
    got = run(tmp_path, MENUS + """
view.mode = "compare";
cmp.cols = [["a", 0], ["b", 0]];
cmp.last = { entries: [{ key: "all", name: "All settings", color: null, count: 20, differ: 3, title: null },
  { key: "main", name: "Main", color: null, count: 5, differ: 1, title: null },
  { key: "tab:Shooting", name: "Shooting", color: "#d64550", count: 12, differ: 2, title: null },
  { key: "tab:Not in the menus", name: "Not in the menus", color: "#a0a0a0", count: 3, differ: 0, title: "Settings the file holds that Camset can't place in the camera's menus." }],
  menus: [{ name: "Still", differ: 0 }, { name: "Movie", differ: 3 }, { name: "S&Q", differ: 1 }] };
const entries = () => $("side").querySelectorAll(".mi button").map((b) => [b.textContent, b.classList.contains("on"), b.title]);
let drawn = 0;
maybeDraw = () => { drawn += 1; };
(async () => {
  const out = {};
  pageDrawSide();
  out.menus = pressed().map((p) => [p[0], p[1]]);
  out.entries = entries();
  out.badges = menuHost().querySelectorAll(".badge").concat($("side").querySelectorAll(".badge")).map((b) => b.title);
  $("side").querySelectorAll(".mi button").find((b) => b.textContent.startsWith("Shooting")).click();
  out.picked = { entry: cmp.entry, drawn, sent: sent.length, on: entries().filter((e) => e[1]).map((e) => e[0]) };
  cmp.filter = "diff"; pageDrawSide();
  out.onlyDiffer = entries().map((e) => e[0]);
  cmp.filter = null;
  view.menu = "S&Q";
  await pages.compare.load();
  out.body = sentTo("compare")[0];
  await api("copy", cmpWhere({ from: ["a", 0], to: ["a", 3], key: "k:a" }));
  out.where = sentTo("copy")[0];
  // the record map: no Menu column
  cmp.records = true; cmpRender(state, state.file);
  out.records = $("app").classList.contains("cmp-records");
  cmp.records = false; cmpRender(state, state.file);
  out.back = $("app").classList.contains("cmp-records");
  // the entry the editor showed (one the menu does not list gives All settings)
  drawCompare = () => [];
  drawCompareAnswer({ ...cmp.last, entry: "all", rows: [] });
  out.answered = cmp.entry;
  // a column of another menu's set stays: the Editing row offers this menu's sets, a column any (`column_sets`)
  state.targets = [[0, "Live", true]];
  state.column_sets = [0, 1, 4];
  cmp.files = { a: undefined, b: null, base: null };
  cmp.cols = [["a", 0], ["a", 4]];
  cmpSync(state);
  out.columns = cmp.cols;
  delete state.column_sets;
  cmpSync(state);
  out.without = cmp.cols;
  console.log(JSON.stringify(out));
})();
""")
    assert got["menus"] == [["Still", "false"], ["Movie3", "true"], ["S&Q1", "false"]]
    assert [e[0] for e in got["entries"]] == ["All settings  (20)3", "Main  (5)1", "Shooting  (12)2", "Not in the menus  (3)"]
    assert got["entries"][0][1] is True and got["entries"][3][2] == "Settings the file holds that Camset can't place in the camera's menus."
    assert got["badges"] == ["rows that differ in the Movie menu", "rows that differ in the S&Q menu"] + ["rows that differ between the columns"] * 3
    assert got["picked"] == {"entry": "tab:Shooting", "drawn": 1, "sent": 0, "on": ["Shooting  (12)2"]}
    assert got["onlyDiffer"] == ["All settings  (20)3", "Main  (5)1", "Shooting  (12)2", "Not in the menus  (3)"], "the rows each lists, as the window"
    assert (got["body"]["entry"], got["body"]["menu"], got["body"]["target"]) == ("tab:Shooting", "S&Q", 0)
    assert "tab" not in got["body"]
    assert got["where"] == {"from": ["a", 0], "to": ["a", 3], "key": "k:a", "entry": "tab:Shooting", "target": 0, "menu": "S&Q"}
    assert got["answered"] == "all"
    assert (got["records"], got["back"]) == (True, False)
    assert "#app.cmp-records #side { display: none; }" in PAGE.read_text(encoding="utf-8")
    assert got["columns"] == [["a", 0], ["a", 4]] and got["without"] == [["a", 0]]


def test_the_compare_bar_has_no_tab_list_and_the_toggles_say_so():
    """The Compare bar's tab list is gone (the Menu column's entries do its work) and the Menu column shows in Compare;
    the page's toggles say whether they are on: the camera's menus, Main's own tile pages and the layout switch
    (`aria-pressed`)."""
    page, script = PAGE.read_text(encoding="utf-8"), app_text()
    assert 'id="cmp-tab"' not in page and '"cmp-tab"' not in script and "cmp.tab" not in script
    assert "#app.compare #side" not in page, "the Menu column shows in Compare"
    assert '"aria-pressed": String(on), "data-menu"' in script
    assert '"aria-pressed": String(id === j.set)' in script


@needs_node
def test_main_pages_and_the_layout_switch_say_which_is_shown(tmp_path):
    """Main's buttons for its tile pages and the layout switch's two buttons each say whether they are the one shown
    (`aria-pressed`); in a camera's menu that names its tiles the editor sends no pages, Main has no buttons, and the
    tile set last picked with them stays the page's choice for a menu without tiles of its own (the window's
    `main_set`): the menu's own set does not take its place."""
    got = run(tmp_path, """
const main = drawMain({ sets: ["Stills", "Movie"], set: 1, tiles: [], rows: [] })[0].querySelectorAll("button").map((b) => [b.textContent, b.getAttribute("aria-pressed")]);
const tied = drawMain({ sets: [], set: 2, tiles: [], rows: [] })[0].querySelectorAll("button").length;
const layout = layoutSwitch(false).querySelectorAll("button").map((b) => [b.textContent, b.getAttribute("aria-pressed")]);
const flat = layoutSwitch(true).querySelectorAll("button").map((b) => b.getAttribute("aria-pressed"));
console.log(JSON.stringify({ main, tied, layout, flat, set: view.set }));
""")
    assert got["main"] == [["Stills", "false"], ["Movie", "true"]]
    assert got["tied"] == 0 and got["set"] == 1, "a menu's own tiles leave the set picked with Main's buttons"
    assert got["layout"] == [["As on the camera", "true"], ["Flat list", "false"]] and got["flat"] == ["false", "true"]


@needs_node
def test_a_link_opens_the_camera_menu_that_shows_the_setting(tmp_path):
    """A link the editor names a camera's menu for (`open_menu`: a search's hit, Compare's Open in Edit, a page link)
    shows that menu, asks for the state again once the page is drawn, and finds the row that shows the setting there
    (`open_key`: a copy shown in its setting's row); a link in the menu shown changes no menu. A row titled as the
    camera draws it in a menu has the setting's full name in its details, and a search's hit the way into its menu."""
    got = run(tmp_path, MENUS + LAYOUT + """
drawContent = async () => {
  const where = view.page === "tab" ? view.tab : view.page;
  $("content").replaceChildren(...drawGroups([drive, other], where, false));
};
(async () => {
  const out = {};
  const before = refreshed;
  const at = await openSetting({ key: "k:copy", open_key: "k:b", open_menu: "S&Q", open_tab: "Shoot", open_group: "Drive" });
  out.moved = { menu: view.menu, tab: view.tab, row: at && at.dataset.key, detail: xp.detail.has("k:b"), refreshed: refreshed - before };
  const n = refreshed;
  await openSetting({ key: "k:a", open_menu: "S&Q", open_tab: "Shoot", open_group: "Drive" });
  out.same = { menu: view.menu, refreshed: refreshed - n };
  const d = rowDetail(row("k:a", "SteadyShot", { full_name: "SteadyShot (Movie)",
    open: { key: "k:a", open_menu: "Movie", open_tab: "Shoot", open_group: "Drive", where: "Movie > Shoot > Drive" } }));
  out.detail = d.map((x) => x.textContent);
  console.log(JSON.stringify(out));
})();
""")
    assert got["moved"] == {"menu": "S&Q", "tab": "Shoot", "row": "k:b", "detail": True, "refreshed": 1}
    assert got["same"] == {"menu": "S&Q", "refreshed": 0}
    assert got["detail"][:2] == ["SteadyShot (Movie)", "Open in Movie > Shoot > Drive"]


@needs_node
def test_every_request_names_the_camera_menu_the_page_drew_with_and_its_set(tmp_path):
    """Every request but the state's goes out naming the camera's menu the page drew with (`curMenu`: the editor's when
    none was picked) and the set it edits, unless it names its own set (a row's, a cell's column), so the editor never
    works a menu out for itself for rows the page showed (the review's case: editing a Movie memory, no menu picked,
    Compare on a tab, Recall of only the rows shown). A change, a Revert, a page of rows, Recall of the rows shown, a
    merge, the comparison's export and the picker's row each say it; Recall, the merge and the export also name the
    Menu column's entry. The state names only a menu picked (none here: the editor then names the set's own)."""
    got = run(tmp_path, MENUS + """
act = pageAct;
view.target = 4; view.menu = null;
state.targets = [[0, "Live", true], [1, "Memory 1", true], [4, "Memory 4", true]];
replies.set = () => ({ row: row("k:a", "Alpha"), rows: [], rev: "r2" });
replies.compare_cell = () => ({ row: row("k:a", "Alpha", { target: 1 }) });
replies.state = () => ({ ...state });
const settle = async () => { for (let i = 0; i < 6; i++) await tick(); };
(async () => {
  await setSetting(row("k:a", "Alpha", { target: 0 }), { value: 2 });
  await act("revert", { target: rowTarget({}), key: "k:a" });
  await pages.tab.load();
  // Compare on a tab, only the rows shown: Recall, a merge, the export, the picker's row
  view.mode = "compare"; cmp.entry = "tab:Shooting"; cmp.q = ""; cmp.cols = [["a", 0], ["a", 1]];
  wholeSets.onlyShown = true;
  cmp.last = { cols: [{ src: "a", section: 0, name: "A · Live", editable: true }, { src: "a", section: 1, name: "A · M1", editable: true }], editable: true,
    dial: [[1, "Memory 1"]], whole_sets: [{ section: 1, recall: "Recall Memory 1", recall_tip: "", register: "Register Memory 1", register_tip: "" }],
    sections: [], rows: [], shown: 0, total: 0, entries: [], counts: [0, 2],
    three: { cols: [["base", 0], ["a", 0], ["b", 0]], a: 0, b: 2, both: 0, conflict: 0, against: "", tags: {}, filters: [["all", "All rows"]] } };
  $("content").replaceChildren(...drawCompare());
  const button = (t) => $("content").querySelectorAll("button").find((b) => b.textContent.startsWith(t));
  button("Copy all").click();
  document.querySelectorAll(".cmp-menu button").find((b) => b.textContent.startsWith("Recall Memory 1")).click();
  await settle();
  button("Merge B into A").click(); await settle();
  $("b-csv-cmp").click(); await settle();
  cmp.pick = { box: el("div"), key: "k:a", col: ["a", 1], name: "A · M1", x: 0, y: 0, keys: false, from: null, focused: false };
  await cmpPickRefresh();
  $("app").hidden = false;
  await poll();
  const one = (name) => sentTo(name)[0];
  console.log(JSON.stringify({ set: one("set"), revert: one("revert"), tab: one("tab"), recall: one("recall"), merge: one("merge"), csv: one("csv"),
    cell: one("compare_cell"), state: sentTo("state").pop() }));
})();
""")
    assert got["set"] == {"target": 0, "key": "k:a", "value": 2, "menu": "Movie"}, "a change names the menu, its row its own set"
    assert got["revert"] == {"target": 4, "key": "k:a", "menu": "Movie"}
    assert (got["tab"]["menu"], got["tab"]["target"]) == ("Movie", 4)
    assert got["recall"] == {"memory": 1, "q": "", "entry": "tab:Shooting", "shown": True, "target": 4, "menu": "Movie"}, "the rows shown, in the menu shown"
    assert (got["merge"]["entry"], got["merge"]["menu"], got["merge"]["target"], got["merge"]["kind"]) == ("tab:Shooting", "Movie", 4, "b_into_a")
    assert (got["csv"]["entry"], got["csv"]["menu"], got["csv"]["target"], got["csv"]["compare"]) == ("tab:Shooting", "Movie", 4, True)
    assert got["cell"] == {"target": 1, "key": "k:a", "menu": "Movie"}, "the picker's row in the cell's set, its links in the menu shown"
    assert got["state"] == {"target": 4}, "the state names only a menu picked"


@needs_node
def test_a_menu_picked_lasts_for_its_file_and_while_the_definition_has_it(tmp_path):
    """A camera menu picked on the page is kept for the file it was picked for: polls of the same opening keep it; a
    file opened since (another `opened`, the flat list on or not) lets go of it, and the state is asked for again
    without it so the page opens on the set's own menu, as the window does. A pick the camera's menus no longer hold
    (another definition) is not the menu shown (`curMenu` gives the editor's), and the next state lets go of it."""
    got = run(tmp_path, MENUS + """
$("app").hidden = false;
const base = { ...state };
(async () => {
  const out = {};
  replies.state = () => ({ ...base, opened: "7:1" });
  await poll();
  view.menu = "S&Q";
  replies.state = () => ({ ...base, opened: "7:1", menu: "S&Q" });
  await poll();
  out.kept = view.menu;
  replies.state = () => ({ ...base, opened: "7:2", menu: "Still" });
  await poll();
  out.reset = view.menu;
  out.asks = sentTo("state").map((b) => b.menu ?? null);
  view.menu = "Gone";
  out.cur = curMenu();
  await poll();
  out.gone = view.menu;
  // the flat list: no menus in the state, the file's opening told all the same
  view.menu = "S&Q";
  replies.state = () => ({ ...base, menus: undefined, menu: undefined, opened: "7:3" });
  await poll();
  out.flat = view.menu;
  console.log(JSON.stringify(out));
})();
""")
    assert got["kept"] == "S&Q"
    assert got["reset"] is None and got["asks"] == [None, "S&Q", "S&Q", None], "another file: asked again without the pick"
    assert got["cur"] == "Still" and got["gone"] is None
    assert got["flat"] is None, "a file opened while no menu is shown lets go of the pick too"


@needs_node
def test_compares_open_in_edit_and_a_page_link_go_where_the_editor_names(tmp_path):
    """Compare's Open in Edit and the link to the page an option opens hand `openSetting` the place the editor named:
    the camera's menu (`open_menu`) and the row that shows the setting there (`open_key`), besides its tab and group."""
    got = run(tmp_path, MENUS + """
const opened = [];
openSetting = async (s) => { opened.push(s); return null; };
cmp.last = { cols: [{ editable: true, section: 0 }] };
(async () => {
  await cmpOpenInEdit({ key: "k:copy", tab: "Shoot", group: "Drive", in_sets: true, open_tab: "Shoot", open_group: "Drive", open_menu: "S&Q", open_key: "k:b", cells: [{ edited: false }] }, 0);
  const r = row("k:own", "Picture Profile", { label: "PP1", pages: [{ option: "PP1", count: 9, key: "k:pp1", open_tab: "Shoot", open_group: "PP1", open_menu: "Movie", open_key: "k:pp1m", words: "Open the PP1 page" }] });
  pageLinks(r).querySelector("a").click();
  await tick();
  const place = (s) => [s.key, s.open_menu, s.open_key, s.open_tab, s.open_group];
  console.log(JSON.stringify({ edit: place(opened[0]), page: place(opened[1]) }));
})();
""")
    assert got["edit"] == ["k:copy", "S&Q", "k:b", "Shoot", "Drive"]
    assert got["page"] == ["k:pp1", "Movie", "k:pp1m", "Shoot", "PP1"]


@needs_node
def test_the_menu_column_keeps_the_keyboard_and_its_place_in_the_strip(tmp_path):
    """The Menu column drawn anew after a camera menu or a Compare entry is pressed keeps the keyboard on that button
    (as the window keeps its focus), named by what it is, not its words, which hold a count. On a phone the strip brings
    the page shown into view, the entry's pressed button, not the camera menu's, which heads the strip."""
    got = run(tmp_path, MENUS + """
const out = {};
pageDrawSide();
viaKeys(); buttons()[2].focus();
buttons()[2].click();
const a = document.activeElement;
out.menu = { on: a.getAttribute("data-menu"), inTop: menuHost().contains(a), pressed: a.getAttribute("aria-pressed") };
view.mode = "compare";
cmp.last = { entries: [{ key: "all", name: "All settings", count: 20, differ: 3 }, { key: "tab:Shooting", name: "Shooting", color: "#d64550", count: 12, differ: 2 }],
  menus: [{ name: "Still", differ: 0 }, { name: "Movie", differ: 3 }, { name: "S&Q", differ: 1 }] };
maybeDraw = () => {};
pageDrawSide();
const shooting = () => $("side").querySelectorAll(".mi button").find((b) => b.textContent.startsWith("Shooting"));
viaKeys(); shooting().focus(); shooting().click();
const b = document.activeElement;
out.entry = { on: b.textContent, inSide: $("side").contains(b), chosen: b.classList.contains("on") };
// the strip: the entry shown in view (a phone's offsets: the menu buttons at the start, the chosen entry far along)
Object.defineProperty(__Element.prototype, "offsetLeft", { configurable: true, get() { return this.getAttribute("data-menu") ? 10 : this.classList.contains("on") ? 500 : 0; } });
const side = $("side");
side.scrollWidth = 2000; side.clientWidth = 300; side.dataset.at = "elsewhere"; side.dataset.key = "";
view.mode = "edit"; view.page = "tab"; view.tab = "Shoot"; view.q = "";
state.tab_info = [{ name: "Shoot", color: "#123456", count: 3, edited: 0 }];
pageDrawSide();
out.scroll = side.scrollLeft;
console.log(JSON.stringify(out));
""")
    assert got["menu"] == {"on": "S&Q", "inTop": True, "pressed": "true"}
    assert got["entry"] == {"on": "Shooting  (12)2", "inSide": True, "chosen": True}
    assert got["scroll"] == 400, "the chosen entry brought into view, not the camera menu's pressed button"


@needs_node
def test_the_page_is_fetched_again_for_the_menu_shown(tmp_path):
    """The page's content is drawn for the camera's menu it shows, picked or the editor's: when the editor's changes
    (an edit that moves the set into another mode, another set) the page is fetched again, though nothing was picked."""
    got = run(tmp_path, MENUS + """
view.menu = null; view.page = "tab"; view.tab = "Shoot";
state.menu = "Still";
const a = contentKey();
state.menu = "Movie";
const b = contentKey();
view.menu = "S&Q";
const c = contentKey();
console.log(JSON.stringify({ a, b, c }));
""")
    assert got["a"] != got["b"], "the editor's menu changed: fetched again"
    assert got["b"] != got["c"] and got["c"].endswith("|S&Q")


@needs_node
def test_picking_another_menu_keeps_the_set_edited(tmp_path):
    """A camera menu picked while a memory set of another menu is edited keeps that set: the editor lists it on the
    Editing row (as the window's, `editing_sets`), the page keeps editing it (`keepViewValid`), and the next requests
    name the menu picked and that set."""
    got = run(tmp_path, MENUS + """
view.target = 4; view.menu = null; $("app").hidden = false;
state.targets = [[0, "Live", true], [4, "Memory 4", true]];
replies.state = () => ({ ...state, tabs: ["Shoot"], menu: "Still", targets: [[0, "Live", true], [1, "Memory 1", true], [4, "Memory 4", true]] });
(async () => {
  pickMenu("Still");
  await poll();
  keepViewValid(state);
  await pages.tab.load();
  console.log(JSON.stringify({ target: view.target, menu: curMenu(), state: sentTo("state").pop(), tab: sentTo("tab").pop() }));
})();
""")
    assert (got["target"], got["menu"]) == (4, "Still")
    assert got["state"] == {"target": 4, "menu": "Still"}
    assert (got["tab"]["target"], got["tab"]["menu"]) == (4, "Still")


@needs_node
def test_search_renders_memory_only_note_with_or_without_hits(tmp_path):
    """drawSearch renders memory_note whether live settings also matched or nothing matched."""
    got = run(tmp_path, """
view.mode = "edit"; view.q = "slot";
const note = "2 setting(s) that match are kept only in the memories: pick a memory in Editing to see them.";
const empty = drawSearch([], { memory_note: note }).map((n) => n.textContent || "").join("\\n");
const memRow = { key: "global:0x0001", name: "Drive Mode", value: 0, values: [[0, "Single"]],
                 raw: "00", bytes: 1, editable: true, changed: false };
const withHits = drawSearch([{ name: "Shoot", color: "#555", tab: "Shooting", rows: [memRow] }], { memory_note: note })
  .map((n) => n.textContent || "").join("\\n");
console.log(JSON.stringify({ empty, withHits }));
""")
    assert "kept only in the memories" in got["empty"]
    assert "kept only in the memories" in got["withHits"]


@needs_node
def test_base_left_also_fold_and_proof_viewer_card(tmp_path):
    """Compare places Base left of A and B in HTML, cmpPicker and legends; foldAll collapses/expands a screen's
    also-kept sub-folder; and Settings renders the Proof viewer card only when state.proof_viewer is present."""
    html = PAGE.read_text(encoding="utf-8")
    bar = html[html.index('id="bar-compare"'):html.index('id="cmp-letters"')]
    assert bar.index('class="cmp-src-base"') < bar.index('class="cmp-src-a"') < bar.index('class="cmp-src-b"')
    got = run(tmp_path, """
state.file = { name: "A.DAT", editable: true, saved: "today", model: "ILCE-1M2" };
state.compare = { b: { name: "B.DAT", model: "ILCE-1M2", saved: "today" }, base: { name: "BASE.DAT", model: "ILCE-1M2", saved: "today" } };
const pick = cmpPicker({ sections: [[0, "Live", "Live"]], cols: [] });
const sources = [...pick.querySelectorAll("strong")].map((s) => s.textContent.split(" ")[0]);
const scrGroup = { name: "Focus Area", color: "#123", rows: [row("fa", "Focus Area"), row("x", "Extra")],
  layout: [{ screen: "fa", depth: 0, panes: [], also: ["x"], also_words: "Saved AF box & tracking positions" }] };
const drawn = drawTab([scrGroup], { places: true, flat: false });
$("content").replaceChildren(...drawn);
xp.screenAlso.clear();
foldAll(false);
const expanded = xp.screenAlso.size;
foldAll(true);
const collapsed = xp.screenAlso.size;
state.proof_viewer = null;
state.prefs = { expert: true };
const noPv = settingsDefinitions().some((c) => c.textContent.includes("Proof viewer"));
state.proof_viewer = { ready: true, camera: "ILCE-1M2_fw4.00" };
state.prefs = { expert: false };
const noPvNonExpert = settingsDefinitions().some((c) => c.textContent.includes("Proof viewer"));
state.prefs = { expert: true };
const withPv = settingsDefinitions().find((c) => c.textContent.includes("Proof viewer"))?.textContent || "";
console.log(JSON.stringify({ sources, expanded, collapsed, noPv, noPvNonExpert, withPv }));
""")
    assert got["sources"] == ["All", "Base", "A", "B"]
    assert got["expanded"] == 1 and got["collapsed"] == 0
    assert not got["noPv"] and not got["noPvNonExpert"] and "Open proof viewer" in got["withPv"]


@needs_node
def test_found_cameras_table_columns_are_resizable(tmp_path):
    """The 'Cameras found' table (starting with 'Use this one') sets fixed table layout with explicit total
    table width matching its <col> widths, attaches resize grips to all 6 columns, and updates both the <col>
    width and total table width on keyboard arrows and double-click reset."""
    got = run(tmp_path, """
const wrap = foundTable({}, [{
  index: 0, model: "", own_name: "", link: "Network 192.168.1.50 (authenticated)",
  link_note: "answered at its address", link_hover: "hover", name: "", can_name: true,
  serial: "", serial_why: "why", mac: "", mac_why: "why"
}]);
const t = wrap.querySelector("table.conn-found");
const cols = t.querySelectorAll("colgroup col");
const grips = t.querySelectorAll(".colgrip");
const initW = cols.map((c) => c.style.width);
const initTotal = t.style.width;
// Resize column 0 ("Use this one") and last column (5, MAC address) via keyboard grips
t.dispatchEvent({ type: "keydown", key: "ArrowRight", target: grips[0], preventDefault() {} });
const afterCol0 = [cols[0].style.width, t.style.width];
t.dispatchEvent({ type: "keydown", key: "ArrowLeft", target: grips[5], preventDefault() {} });
const afterCol5 = [cols[5].style.width, t.style.width];
// Double-click resets column 0 back to its default width
t.dispatchEvent({ type: "dblclick", target: grips[0] });
const afterReset = [cols[0].style.width, t.style.width];
console.log(JSON.stringify({ layout: t.style.tableLayout, grips: grips.length, initW, initTotal, afterCol0, afterCol5, afterReset }));
""")
    assert got["layout"] == "fixed"
    assert got["grips"] == 6
    assert got["initW"] == ["120px", "100px", "210px", "160px", "110px", "140px"]
    assert got["initTotal"] == "840px"
    assert got["afterCol0"] == ["136px", "856px"]
    assert got["afterCol5"] == ["124px", "840px"]
    assert got["afterReset"] == ["120px", "824px"]


@needs_node
def test_exposure_color_drill_down_and_table(tmp_path):
    """Resting Color/Tone renders the Compare-in-table strip and unified drill buttons;
    drawSubOption renders the back bar, quick-switcher, headings, and Collapse/Expand all;
    drawSubTable renders the family table with switcher; Escape exits view.sub."""
    got = run(tmp_path, """
view.mode = "edit"; view.page = "tab"; view.tab = "Exposure/Color";
const pp = { ...row("global:0x0053", "Picture Profile", 0, [[0, "Off"], [1, "PP1"]]),
  pages: [
    { option: "PP1", count: 25, edited: 1, key: "global:0x04e9[0]", owner_key: "global:0x0053", owner_name: "Picture Profile", group: "Color/Tone", family_title: "Picture Profiles (PP1\\u2013PP11)", drill: true, words: "Edit PP1 parameters \\u203a", open_tab: "Exposure/Color", open_group: "Color/Tone" },
    { option: "PP2", count: 25, edited: 0, key: "global:0x04e9[1]", owner_key: "global:0x0053", owner_name: "Picture Profile", group: "Color/Tone", family_title: "Picture Profiles (PP1\\u2013PP11)", drill: true, words: "Edit PP2 parameters \\u203a", open_tab: "Exposure/Color", open_group: "Color/Tone" },
  ] };
const grp = { name: "Color/Tone", color: "#555", tab: "Exposure/Color", rows: [pp], beside: true,
  drill_count: 50, drill_edited: 1,
  group_families: [{ title: "Creative Looks", count: 144, edited: 0 }, { title: "Picture Profiles (PP1\\u2013PP11)", count: 250, edited: 1 }] };
const rest = drawTab([grp], { places: true, flat: false });
const restText = rest.map((n) => n.textContent || "").join("\\n");
const rowEl = drawRow(pp);
const pills = rowEl.querySelectorAll(".page-pill").map((b) => b.textContent);
const optNodes = drawSubOption({
  sub_kind: "option", tab: "Exposure/Color", group: "Color/Tone", color: "#555",
  owner_key: "global:0x0053", owner_name: "Picture Profile", option: "PP1",
  options: [{ option: "PP1", count: 25, edited: 1 }, { option: "PP2", count: 25, edited: 0 }],
  family_title: "Picture Profiles (PP1\\u2013PP11)",
  rows: [row("global:0x04e9[0]", "Black Level", 0), row("global:0x056d[0]", "Range", 0)],
  layout: [{ key: "global:0x04e9[0]", depth: 0 }, { head: "Black Gamma", depth: 0, path: ["Black Gamma"], at: [2] }, { key: "global:0x056d[0]", depth: 1 }],
  places: true, flat: false,
});
$("content").replaceChildren(...optNodes);
foldAll(true);
const hiddenAfterCollapse = $("content").querySelector('[data-key="global:0x056d[0]"]').hidden;
foldAll(false);
const hiddenAfterExpand = $("content").querySelector('[data-key="global:0x056d[0]"]').hidden;
view.sub = { kind: "option", tab: "Exposure/Color", group: "Color/Tone", owner_key: "global:0x0053", owner_name: "Picture Profile", option: "PP1" };
$("mymenu").hidden = true;
document.activeElement = document.body;
let redrawn = 0; maybeDraw = () => { redrawn += 1; };
const ev = { type: "keydown", key: "Escape", defaultPrevented: false, preventDefault() { this.defaultPrevented = true; } };
for (const fn of document.listeners.keydown || []) fn(ev);
const subAfterEsc = view.sub;
const tblNodes = drawSubTable({
  sub_kind: "table", tab: "Exposure/Color", group: "Color/Tone", color: "#555",
  title: "Creative Looks",
  families: [{ title: "Creative Looks", count: 144, edited: 0 }, { title: "Picture Profiles (PP1\\u2013PP11)", count: 250, edited: 1 }],
  family: { name: "Creative Looks", family: true, color: "#555", note: "Each column is one look.", params: ["Contrast"], profiles: ["ST"], cells: [["k1"]], rows: [row("k1", "Contrast", 0)] },
  places: true, flat: false,
});
console.log(JSON.stringify({
  hasStrip: restText.includes("Compare in table:"),
  restHasCount: restText.includes("Color/Tone  (51)"),
  inlineBtn: rowEl.querySelector(".more button")?.textContent || "",
  pills,
  subHasBack: optNodes[0].textContent.includes("\\u2190 Color/Tone"),
  subHasTableBtn: optNodes[0].textContent.includes("Compare all in table"),
  hiddenAfterCollapse, hiddenAfterExpand, subAfterEsc, redrawn,
  tblHasBack: tblNodes[0].textContent.includes("\\u2190 Color/Tone"),
}));
""")
    assert got["hasStrip"] and got["restHasCount"]
    assert got["inlineBtn"] == "Edit PP1 › (1)"
    assert got["pills"] == ["PP1 › (1)", "PP2 ›"]
    assert got["subHasBack"] and got["subHasTableBtn"]
    assert got["hiddenAfterCollapse"] is True and got["hiddenAfterExpand"] is False
    assert got["subAfterEsc"] is None and got["redrawn"] == 1
    assert got["tblHasBack"]


@needs_node
def test_settings_menu_layout_switch(tmp_path):
    """Settings -> Appearance -> Menu renders the layout switch whenever state.places is true
    and lets users switch back to 'As on the camera' from 'Flat list'."""
    got = run(tmp_path, """
state.places = true;
state.settings_tabs = [["Appearance", ""]];
state.dirs = {}; state.recent = []; state.schemas = [];
state.prefs = { ...state.prefs, flat_list: true, show_no_record: true, page_sets: ["flat_list", "show_no_record"], desktop: [] };
xp.settingsTab = 0;
drawSettings();
const menuCard = $("settings").querySelectorAll(".set-card").find((c) => (c.textContent || "").includes("Flat list"));
const btns = menuCard ? menuCard.querySelectorAll("button.sel").map((b) => [b.textContent, b.classList.contains("on")]) : [];
const asCam = menuCard ? menuCard.querySelectorAll("button.sel").find((b) => b.textContent === "As on the camera") : null;
if (asCam) asCam.click();
console.log(JSON.stringify({ btns, sent }));
""")
    assert got["btns"] == [
        ["As on the camera", False],
        ["Flat list", True],
        ["Move between panes (Sony camera)", True],
        ["Collapse / expand first (Tree view)", False],
        ["Brief", True],
        ["Detailed", False],
        ["Off", False],
    ]
    assert got["sent"] == [["prefs", {"name": "flat_list", "value": False}]]


@needs_node
def test_hybrid_inline_inspector_in_row_detail(tmp_path):
    """Expanding a drillable family row in Web renders the inline parameter inspector below the pills,
    fetches option_page lazily, switches options when clicking a pill, and offers Expand / Compare all."""
    got = run(tmp_path, """
view.mode = "edit"; view.page = "tab"; view.tab = "Exposure/Color";
const pp = row("global:0x0053", "Picture Profile", {
  kind: "choice", value: 0, label: "Off",
  options: [[0, "Off", true, null], [1, "PP1", true, null], [2, "PP2", true, null]],
  pages: [
    { option: "PP1", count: 25, edited: 1, key: "global:0x04e9[0]", owner_key: "global:0x0053", owner_name: "Picture Profile", group: "Color/Tone", family_title: "Picture Profiles (PP1\\u2013PP11)", drill: true, words: "Edit PP1 parameters \\u203a", open_tab: "Exposure/Color", open_group: "Color/Tone" },
    { option: "PP2", count: 25, edited: 0, key: "global:0x04e9[1]", owner_key: "global:0x0053", owner_name: "Picture Profile", group: "Color/Tone", family_title: "Picture Profiles (PP1\\u2013PP11)", drill: true, words: "Edit PP2 parameters \\u203a", open_tab: "Exposure/Color", open_group: "Color/Tone" },
  ],
});
const fetched = [];
api = async (name, body) => {
  fetched.push([name, body]);
  if (name === "option_page") {
    const opt = body.option;
    const k = opt === "PP2" ? "global:0x04e9[1]" : "global:0x04e9[0]";
    return {
      sub_kind: "option", tab: "Exposure/Color", group: "Color/Tone", color: "#555",
      owner_key: "global:0x0053", owner_name: "Picture Profile", option: opt,
      options: [{ option: "PP1", count: 25, edited: 1 }, { option: "PP2", count: 25, edited: 0 }],
      family_title: "Picture Profiles (PP1\\u2013PP11)",
      rows: [row(k, `Black Level (${opt})`, { kind: "range", value: 0, lo: -15, hi: 15, step: 1, label: "0" })],
      layout: [{ key: k, depth: 0 }], places: true, flat: false,
    };
  }
  return {};
};
(async () => {
  const rowEl = drawRow(pp);
  $("content").replaceChildren(el("div", { class: "grid" }, rowEl));
  const fetchedBeforeOpen = fetched.length;
  rowEl.querySelector(".name").click();
  await tick();
  await tick();
  const paramsAfterOpen = rowEl.querySelector(".inline-params")?.textContent || "";
  const hasExpand = !!rowEl.querySelectorAll(".inline-inspector-head button").find((b) => b.textContent.includes("Expand"));
  const hasCompare = !!rowEl.querySelectorAll(".inline-inspector-head button").find((b) => b.textContent.includes("Compare all in table"));
  const pp2Pill = rowEl.querySelectorAll(".page-pill").find((b) => b.textContent.startsWith("PP2"));
  pp2Pill.click();
  await tick();
  await tick();
  const paramsAfterPP2 = rowEl.querySelector(".inline-params")?.textContent || "";
  const pp2Inspecting = pp2Pill.classList.contains("inspecting");
  const grip = rowEl.querySelector(".split-grip");
  const pills = rowEl.querySelector(".page-pills");
  let hAfterDown = "", hAfterUp = "", hAfterReset = "";
  if (grip) {
    grip.dispatchEvent({ type: "keydown", key: "ArrowDown", preventDefault() {} });
    hAfterDown = pills.style.height;
    grip.dispatchEvent({ type: "keydown", key: "ArrowUp", preventDefault() {} });
    hAfterUp = pills.style.height;
    grip.dispatchEvent({ type: "dblclick" });
    hAfterReset = pills.style.height || "";
  }
  console.log(JSON.stringify({ fetchedBeforeOpen, fetchedOpts: fetched.map((x) => [x[0], x[1].option]), paramsAfterOpen, paramsAfterPP2, hasExpand, hasCompare, pp2Inspecting, hasGrip: !!grip, hAfterDown, hAfterUp, hAfterReset }));
})();
""")
    assert got["fetchedBeforeOpen"] == 0
    assert got["fetchedOpts"] == [["option_page", "PP1"], ["option_page", "PP2"]]
    assert "Black Level (PP1)" in got["paramsAfterOpen"]
    assert "Black Level (PP2)" in got["paramsAfterPP2"]
    assert got["hasExpand"] and got["hasCompare"] and got["pp2Inspecting"]
    assert got["hasGrip"] and got["hAfterDown"] == "96px" and got["hAfterUp"] == "80px" and got["hAfterReset"] == ""


@needs_node
def test_net_health_memories_upgrade_and_compact_copy_badge(tmp_path):
    """cameraCards renders Wi-Fi health badge; Compare & Memories render dedicated ⇄ gutters,
    noRecordRow opens Memories 1-3, Memories renders banks/summary/tabs/editable cells, and drawRow
    renders compact .copy-bar + expandable details + inline share_switch toggle."""
    got = run(tmp_path, """
// 1. Network health badge + Check Wi-Fi / LAN button in cameraCards
xp.camera = {
  link: "network", ip: "192.168.1.50", busy: false, net_checking: false,
  net_health: { ip: "192.168.1.50", grade: "weak", summary: "Weak Wi-Fi (1/3 lost)", detail: "Move closer" },
  found: [], known: [], steps: ["Step 1"], checks: [false], steps_open: true,
  helper: "(found) camset_probe", credentials_note: "", login_saved: true,
};
const camNodes = cameraCards("settings");
const healthEl = camNodes.flatMap((n) => [n, ...n.querySelectorAll("*")]).find((n) => n.classList && n.classList.contains("net-health"));
const netBtn = camNodes.flatMap((n) => n.querySelectorAll("button")).find((b) => b.textContent === "Check Wi-Fi / LAN");

// 2. Camera Set. Memory open_memories row in noRecordRow
state.memories = "Memories 1, 2, 3";
const openMemRow = noRecordRow({ no_record: "Camera Set. Memory", depth: 0, open_memories: true, open_label: "Open Memories 1, 2, 3 ›" });
const openMemBtn = openMemRow.querySelector("button");

// 3. Upgraded drawMemories: bank switcher, summary cards, category chips, dedicated ⇄ gutter, editable cell
const memPayload = {
  title: "Memories 1, 2, 3", intro: "Memories intro",
  dial: [[1, "Memory 1"]], others: [[4, "Movie Memory 1"]], all: false,
  cols: [[1, "Memory 1"]], editable: true, only_diff: false,
  mode: "bank", bank: "dial",
  banks: [
    { id: "dial", mode: "Stills", label: "Stills (M1–M3)", active: true, is_dial: true, sections: [1] },
    { id: "mode:Movie", mode: "Movie", label: "Movie (M1–M3)", active: false, is_dial: false, sections: [4] },
  ],
  tabs: [{ name: "Exposure", count: 1, color: "#58a6ff" }, { name: "Shooting", count: 1, color: "#7ee787" }],
  total_rows: 2, tab: null,
  summary: [{ section: 1, name: "Memory 1", short: "M1", edited_count: 1, hud: [{ caption: "ISO", text: "AUTO", differs: true, edited: true }] }],
  buttons: [{ section: 1, recall: "Recall Memory 1 ➡ Live", recall_tip: "", register: "Register Live ➡ Memory 1", register_tip: "" }],
  groups: [{
    tab: "Exposure", group: "ISO", color: "#58a6ff",
    rows: [{
      key: "global:0x0df2", name: "ISO", in_sets: true,
      live: { section: 0, text: "100", value: 1, stored: true, edited: false, editable: true },
      cells: [{ section: 1, text: "AUTO", value: 0, stored: true, differs: true, edited: true, editable: true, takes: [true, true] }],
    }],
  }],
};
const memNodes = drawMemories(memPayload);
const memWrap = el("div", {}, ...memNodes);
const hasBankMovie = !!memWrap.querySelectorAll(".mem-banks button").find((b) => b.textContent.includes("Movie"));
const hasSummaryCard = !!memWrap.querySelector(".mem-card");
const hasTabChip = !!memWrap.querySelector(".mem-tabs .mem-tab-btn");
const memGaps = memWrap.querySelectorAll("th.cmp-gap").length;
const memEditableCells = memWrap.querySelectorAll("td.mem-td.take").length;

// 4. Compact copy badge + expandable ⓘ + inline share_switch toggle
const swRow = drawRow(row("global:0x0053", "Picture Profile", {
  kind: "choice", value: 0, options: [[0, "Off", true, null], [1, "PP1", true, null]],
  copy_note: "Full long explanation.",
  copy_note_why: "Details.",
  copy_badge: { kind: "split_on_camera", short: "🔗 Linked here · Split on camera" },
  share_switch: { key: "global:0x0188", name: "Different Set", separate: true, separate_val: 1, shared_val: 0, now_label: "Ticked", next_label: "Unticked", editable: true },
}));
const chipText = swRow.querySelector(".copy-chip")?.textContent || "";
const fullHiddenBefore = !!swRow.querySelector("[data-copy-note]")?.hidden;
swRow.querySelector(".copy-info-btn").click();
const fullHiddenAfter = !!swRow.querySelector("[data-copy-note]")?.hidden;
const swCheckbox = swRow.querySelector(".share-toggle input");
sent.length = 0;
(async () => {
  swCheckbox.checked = false;
  swCheckbox.dispatchEvent({ type: "change" });
  await tick();
  const swSent = sent[sent.length - 1];
  console.log(JSON.stringify({
    healthGrade: healthEl && healthEl.className,
    healthText: healthEl && healthEl.textContent,
    hasNetBtn: !!netBtn,
    openMemText: openMemBtn && openMemBtn.textContent,
    hasBankMovie, hasSummaryCard, hasTabChip, memGaps, memEditableCells,
    chipText, fullHiddenBefore, fullHiddenAfter,
    swSentName: swSent && swSent[0],
    swSentKey: swSent && swSent[1] && swSent[1].key,
    swSentVal: swSent && swSent[1] && swSent[1].value,
  }));
})();
""")
    assert got["hasNetBtn"] and "Weak Wi-Fi" in got["healthText"] and "weak" in got["healthGrade"]
    assert "Memories" in got["openMemText"]
    assert got["hasBankMovie"] and got["hasSummaryCard"] and got["hasTabChip"]
    assert got["memGaps"] == 1 and got["memEditableCells"] == 2
    assert "Linked here" in got["chipText"]
    assert got["fullHiddenBefore"] is True and got["fullHiddenAfter"] is False
    assert (got["swSentName"], got["swSentKey"], got["swSentVal"]) == ("set", "global:0x0188", 0)


@needs_node
def test_granular_expert_toggles_and_memories_overview(tmp_path):
    """Settings > Editing renders the master + all 11 individual Expert toggles (with `show_raw` in Menu settings),
    honors independent `expert_record_pages` and `expert_tech_details` flags (while `{ expert: true }` keeps backward
    compat), and Memories wraps Slot overview cards cleanly while hiding empty overviews."""
    got = run(tmp_path, """
state.prefs = {
  expert: true,
  expert_mode_copies: true, expert_all_memories: true, expert_hidden_settings: true,
  expert_record_pages: false, expert_tech_details: false, expert_unlock_edits: false, expert_quiet_link: false,
  expert_skip_pre_write_read: false, expert_skip_post_write_verify: false,
  show_record_ids: true, show_proof: false, show_raw: false,
  allow_unobserved: false, allow_raw_edits: false,
  page_sets: ["show_record_ids", "show_proof", "show_raw", "flat_list", "show_no_record", "matrix_only_diff", "all_memory_cols", "search_all_tabs",
              "expert_all_memories", "expert_hidden_settings", "expert_record_pages", "expert_tech_details", "expert_quiet_link",
              "expert_skip_pre_write_read", "expert_skip_post_write_verify"],
  desktop: ["expert", "expert_mode_copies", "expert_unlock_edits", "allow_unobserved", "allow_raw_edits"],
};
const editBox = el("div", {}, ...settingsEditing());
const appearBox = el("div", {}, ...settingsAppearance());
const labels = editBox.querySelectorAll("label").map((l) => l.textContent);
const appearLabels = appearBox.querySelectorAll("label").map((l) => l.textContent);
const headers = editBox.querySelectorAll(".set-indent > .small.strong").map((h) => h.textContent);

// Side bar & detail behavior with record_pages=false, tech_details=false
pageDrawSide();
const sideHidden = $("side").textContent;
const detailOff = rowDetail(row("k:a", "Alpha", { note: "Mapping note", records: "Record 0x0123", record_hex: "0x0123" })).map((n) => n.textContent).join("|");

// Turn on record_pages only -> Unmapped / Record map & Show in record map appear even while tech_details=false
state.prefs.expert_record_pages = true;
$("side").dataset.key = "";
pageDrawSide();
const sideWithPages = $("side").textContent;
const detailPagesOnly = rowDetail(row("k:a", "Alpha", { note: "Mapping note", records: "Record 0x0123", record_hex: "0x0123" })).map((n) => n.textContent).join("|");

// Explicit sub-flags only (ADR 31): `{ expert: true }` without sub-flags leaves sub-features disabled
state.prefs = { expert: true };
$("side").dataset.key = "";
pageDrawSide();
const sideNoSubFlags = $("side").textContent;
const detailNoSubFlags = rowDetail(row("k:a", "Alpha", { note: "Mapping note", records: "Record 0x0123", record_hex: "0x0123" })).map((n) => n.textContent).join("|");

// Memories Slot overview wrapper & empty-card omission
const memWithCards = el("div", {}, ...drawMemories({
  title: "Memories", intro: "", dial: [[1, "M1"]], others: [], cols: [[1, "M1"]],
  summary: [{ section: 1, name: "Memory 1", short: "M1", edited_count: 0, hud: [{ caption: "ISO", text: "AUTO", differs: false, edited: false }] }],
  buttons: [{ section: 1, recall: "Recall", recall_tip: "", register: "Register", register_tip: "" }],
  groups: [],
}));
const memEmptySummary = el("div", {}, ...drawMemories({
  title: "Memories", intro: "", dial: [[1, "M1"]], others: [], cols: [[1, "M1"]],
  summary: [{ section: 1, name: "Memory 1", short: "M1", edited_count: 0, hud: [] }],
  buttons: [{ section: 1, recall: "Recall", recall_tip: "", register: "Register", register_tip: "" }],
  groups: [],
}));
console.log(JSON.stringify({
  labelsCount: labels.length, labels, appearLabels, headers, sideHidden, detailOff, sideWithPages, detailPagesOnly, sideNoSubFlags, detailNoSubFlags,
  hasOverview: !!memWithCards.querySelector("details.mem-overview > summary"),
  overviewSummary: memWithCards.querySelector("details.mem-overview > summary")?.textContent || "",
  emptyOverviewOmitted: !memEmptySummary.querySelector("details.mem-overview"),
}));
""")
    assert got["labelsCount"] == 12
    assert any("Unlock unverified and view-only settings" in s for s in got["labels"])
    assert any("Offer untested option values" in s for s in got["labels"])
    assert any("Allow raw numeric edits on unnamed records" in s for s in got["labels"])
    assert any("Show off-menu & internal camera records" in s for s in got["labels"])
    assert any("Show camera verification badges" in s for s in got["labels"])
    assert any("Show raw values" in s for s in got["appearLabels"])
    assert got["headers"] == ["Editing overrides (use with care)", "Mapping & diagnostics"]
    assert "Unmapped records" not in got["sideHidden"] and "known settings" not in got["sideHidden"]
    assert "Mapping note" not in got["detailOff"] and "Show in record map" not in got["detailOff"]
    assert "Unmapped records" in got["sideWithPages"] and "Record map" in got["sideWithPages"]
    assert "Show in record map" in got["detailPagesOnly"] and "Mapping note" not in got["detailPagesOnly"]
    assert "Unmapped records" not in got["sideNoSubFlags"] and "Mapping note" not in got["detailNoSubFlags"]
    assert got["hasOverview"] and "Slot overview" in got["overviewSummary"] and got["emptyOverviewOmitted"]


@needs_node
def test_compare_copy_all_menu_and_live_modes_session(tmp_path):
    """Unified Compare uses `.cmp-presets` (`Live vs Dial`, `Live modes (...)`, `All modes & memories`), inline per-mode
    `[Live]` toggles supporting 3-tuple mode+section columns without extra `×` pills or a `Mode:` filter bar,
    header-menu column reordering (without duplicate inline `◀`/`▶` buttons), Beyond Compare `← Copy Left` / `Copy Right →`
    toolbar buttons, per-group `Copy group ▾`, and compact `Copy all ▾` menus; Memories uses plain `Entire memory (all settings):`."""
    got = run(tmp_path, MENUS + """
act = pageAct;
const settle = async () => { for (let i = 0; i < 6; i++) await tick(); };
state.file = { name: "CAMSET01.DAT", editable: true };
state.menus = [{ name: "Still" }, { name: "Movie" }, { name: "S&Q" }];
state.menu = "Still";
state.tabs = ["Shooting"];
state.targets = [[0, "Live", true], [1, "Memory 1", true]];
state.all_column_sets = [0, 1, 4];
view.mode = "compare";
view.page = "compare";
cmp.cols = [["a", 0], ["a", 1]];

const filesPayload = {
  cols: [{ src: "a", section: 0, mode: null, name: "Live", editable: true }, { src: "a", section: 1, mode: null, name: "Memory 1", editable: true }],
  files: { a: { name: "CAMSET01.DAT" }, b: null, base: null },
  sections: [[0, "Live", "Live"], [1, "M1", "Memory 1"]],
  all_sections: [[0, "Live", "Live"], [1, "M1", "Memory 1"], [4, "S4", "Memory S4"]],
  section_groups: [
    { mode: "Stills", live_menu: "Still", sections: [[1, "1"]] },
    { mode: "Movie", live_menu: "Movie", sections: [] },
    { mode: "S&Q", live_menu: "S&Q", sections: [[4, "1"]] },
  ],
  standalone_live: false,
  modes: ["Still", "Movie", "S&Q"],
  dial: [[1, "Memory 1"]],
  editable: true, editable_a: true, editable_b: false,
  whole_sets: [{ section: 1, recall: "Recall Memory 1", recall_tip: "", register: "Register Memory 1", register_tip: "" }],
  entries: [{ key: "all", name: "All settings", count: 10, differ: 2 }],
  entry: "all",
  menus: [{ name: "Still", differ: 2 }, { name: "Movie", differ: 1 }, { name: "S&Q", differ: 1 }],
  total: 10, shown: 2, diffs: 2, counts: [0, 2],
  rows: [
    { tab: "Shooting", group: "Exposure", color: "#58a6ff", key: "k:iso", name: "ISO", where: "Shooting", differs: true, mark: "differs",
      arrows: [[true, true]], cells: [{ text: "AUTO", stored: true, present: true, differs: false, editable: true }, { text: "400", stored: true, present: true, differs: true, editable: true }] },
    { tab: "Shooting", group: "Exposure", color: "#58a6ff", key: "k:wb", name: "White Balance", where: "Shooting", differs: true, mark: "differs",
      arrows: [[true, true]], cells: [{ text: "AWB", stored: true, present: true, differs: false, editable: true }, { text: "Daylight", stored: true, present: true, differs: true, editable: true }] },
  ],
};

const mkModesPayload = (colsReq) => {
  const cols = colsReq.map(([src, sec, mode]) => ({
    src, section: sec, mode: mode || null,
    name: mode ? `${mode} · ${sec === 0 ? "Live" : sec === 1 ? "M1" : "S4"}` : (sec === 0 ? "Live" : sec === 1 ? "M1" : "S4"),
    editable: true,
  }));
  const counts = cols.map((_, ci) => (ci === 0 ? 0 : 1));
  return {
    cols,
    files: { a: { name: "CAMSET01.DAT" }, b: null, base: null },
    sections: [[0, "Live", "Live"], [1, "M1", "Memory 1"]],
    all_sections: [[0, "Live", "Live"], [1, "M1", "Memory 1"], [4, "S4", "Memory S4"]],
    section_groups: [
      { mode: "Stills", live_menu: "Still", sections: [[1, "1"]] },
      { mode: "Movie", live_menu: "Movie", sections: [] },
      { mode: "S&Q", live_menu: "S&Q", sections: [[4, "1"]] },
    ],
    standalone_live: false,
    modes: ["Still", "Movie", "S&Q"],
    dial: [[1, "Memory 1"]],
    editable: true, editable_a: true, editable_b: false,
    whole_sets: [{ section: 1, recall: "Recall Memory 1", recall_tip: "", register: "Register Memory 1", register_tip: "" }],
    entries: [
      { key: "all", name: "All settings", count: 2, differ: 1 },
      { key: "tab:Shooting", name: "Shooting", color: "#58a6ff", count: 2, differ: 1 },
    ],
    entry: "all",
    total: 2, shown: 2, diffs: 1, counts,
    rows: [
      {
        tab: "Shooting", group: "Exposure", color: "#58a6ff", key: "k:iso", name: "ISO", where: "Shooting",
        differs: true, mark: "differs",
        arrows: cols.slice(1).map((_, ci) => ci === 0 ? [true, true] : [false, false]),
        cells: cols.map((c, ci) => ({
          present: true, stored: true, section: c.section, key: c.mode === "Still" ? "k:iso" : "k:iso_m",
          text: ci === 0 ? "100" : "800", differs: ci > 0, edited: false, editable: true,
          shared_with: c.mode === "Movie" ? ["S&Q · Live"] : [],
        })),
      },
      {
        tab: "Shooting", group: "Drive", color: "#58a6ff", key: "k:sq_fps", name: "Frame Rate", where: "Shooting",
        differs: false, mark: "same",
        arrows: cols.slice(1).map(() => [false, false]),
        cells: cols.map((c) => ({
          present: c.mode === "S&Q", stored: c.mode === "S&Q", section: c.section, key: "k:sq_fps",
          text: c.mode === "S&Q" ? "120p" : "—", differs: false, edited: false, editable: c.mode === "S&Q",
        })),
      },
    ],
  };
};

replies.compare = () => {
  const req = bodies[bodies.length - 1] && bodies[bodies.length - 1][1];
  if (req && Array.isArray(req.cols) && req.cols.some((c) => c.length > 2 && c[2])) {
    return mkModesPayload(req.cols);
  }
  return filesPayload;
};
replies.copy = () => ({ ok: true, n: 1, left: 0, message: "" });
replies.copy_rows = () => ({ ok: true, n: 2, left: 0, message: "" });
replies.recall = () => ({ ok: true, n: 2, left: 0, message: "" });

(async () => {
  await drawContent(contentKey());
  const presetTabs = $("content").querySelectorAll(".cmp-presets button").map((b) => b.textContent);
  const stillsAllOnInit = $("content").querySelectorAll(".cmp-presets button").find((b) => b.textContent === "Stills all")?.classList.contains("on") || false;
  const hasOldSessionBar = !!$("content").querySelector(".cmp-session-bar");
  const inlineWholeSets = $("content").textContent.includes("Whole sets:");
  const headChevCount = $("content").querySelectorAll(".cmp-head-chev").length;
  $("content").querySelector('[data-ctl="cmp-copy-all"]').click();
  const copyMenuItems = [...document.querySelectorAll(".cmp-menu button")].map((b) => b.textContent.replace(/\ufe0e/g, ""));
  cmpHideMenu();

  // Select cursor row 0 -> test Beyond Compare Copy Right toolbar button and Copy group menu
  $("content").querySelector('tr[data-i="0"] td[data-c="1"]').click();
  $("content").querySelector('[data-ctl="cmp-copy-right"]').click();
  await settle();
  $("content").querySelector(".cmp-group-copy").click();
  const groupCopyItems = [...document.querySelectorAll(".cmp-menu button")].map((b) => b.textContent.replace(/\ufe0e/g, ""));
  document.querySelector(".cmp-menu button").click();
  await settle();

  const extraInit = $("content").querySelectorAll(".cmp-extra-col").length;
  const stillLiveInitPressed = $("content").querySelector('button[data-col="a:0:Still"]')?.getAttribute("aria-pressed");
  const movieLiveInitPressed = $("content").querySelector('button[data-col="a:0:Movie"]')?.getAttribute("aria-pressed");

  // Click Live modes preset -> 3-tuple mode columns, hides sidebar menu selector, and leaves no extra pills or Mode filter
  $("content").querySelectorAll(".cmp-presets button").find((b) => b.textContent.startsWith("Live modes")).click();
  await settle();
  const hasModeFilter = !!$("content").querySelector('[data-ctl="cmp-mode-pick"]');
  const extraAfterLiveModes = $("content").querySelectorAll(".cmp-extra-col").length;
  const sideHasMenuSel = !!$("side").querySelector(".menus");
  const modeCols = $("content").querySelectorAll("button.cmp-head").map((b) => b.textContent);
  const arrowsCount = $("content").querySelectorAll("button.cmp-arrow").length;

  // Toggle S4 memory column directly in its mode group (no Mode filter pill needed), then reorder columns via header menu
  $("content").querySelector('button[data-col="a:4"]').click();
  await settle();
  const colsWithS4 = cmp.cols.slice();
  const extraAfterS4 = $("content").querySelectorAll(".cmp-extra-col").length;
  const inlineMoveBtns = $("content").querySelectorAll("button.cmp-move").length;
  $("content").querySelector('th[data-c="1"] button.cmp-head').click();
  const moveLeftBtn = [...document.querySelectorAll(".cmp-menu button")].find((b) => b.textContent === "Move left");
  if (moveLeftBtn) moveLeftBtn.click();
  await settle();
  const reorderedCols = cmp.cols.slice();

  // Click All modes & memories preset -> selects every mode's Live and every memory bank with zero extra pills
  $("content").querySelectorAll(".cmp-presets button").find((b) => b.textContent === "All modes & memories").click();
  await settle();
  const allModesAndMemCols = cmp.cols.slice();
  const extraAfterAll = $("content").querySelectorAll(".cmp-extra-col").length;

  // Start from unpinned Live + M1 and toggle Movie Live -> upgrades unpinned Live into Still Live + adds Movie Live
  cmpApplyCols([["a", 0], ["a", 1]]);
  await settle();
  $("content").querySelector('button[data-col="a:0:Movie"]').click();
  await settle();
  const upgradedCols = cmp.cols.slice();
  const extraAfterUpgrade = $("content").querySelectorAll(".cmp-extra-col").length;

  // Check Memories Revamp A: Live (Reference) + selectable slot cards + per-card actions + Compare ↗ + focused 2-col table
  let compareOpened = false;
  const origSetMode = cmpSetMode;
  cmpSetMode = (m) => { if (m === "compare") compareOpened = true; return origSetMode(m); };
  const mkItem = (cap, txt, differs) => ({ caption: cap, text: txt, differs, edited: false });
  const memPayload = {
    title: "Memories 1, 2, 3", intro: "", dial: [[1, "Memory 1"], [2, "Memory 2"]], others: [],
    cols: [[1, "Memory 1"], [2, "Memory 2"]], selected: 1, editable: true, only_diff: false,
    mode: "bank", bank: "dial",
    banks: [{ id: "dial", mode: "Stills", label: "Stills (M1–M2)", active: true, sections: [1, 2] }],
    live_summary: { section: 0, name: "Live", short: "Live", diff_count: 0, edited_count: 0, hud: [mkItem("ISO", "100", false)] },
    summary: [
      { section: 1, name: "Memory 1", short: "M1", diff_count: 2, edited_count: 0, hud: [mkItem("ISO", "AUTO", true)] },
      { section: 2, name: "Memory 2", short: "M2", diff_count: 1, edited_count: 0, hud: [mkItem("ISO", "400", true)] },
    ],
    buttons: [{ section: 1, recall: "Recall Memory 1", recall_tip: "", register: "Register Memory 1", register_tip: "" }],
    groups: [{
      tab: "Exposure", group: "ISO", color: "#58a6ff",
      rows: [{
        key: "global:0x0df2", name: "ISO", in_sets: true,
        live: { section: 0, text: "100", value: 1, stored: true, edited: false, editable: true },
        cells: [
          { section: 1, text: "AUTO", value: 0, stored: true, differs: true, edited: false, editable: true, takes: [true, true] },
          { section: 2, text: "400", value: 2, stored: true, differs: true, edited: false, editable: true, takes: [true, true] },
        ],
      }],
    }],
  };
  const memWrap = el("div", {}, ...drawMemories(memPayload));
  const hasLiveRefCard = !!memWrap.querySelector(".mem-card.live-ref");
  const slotCards = memWrap.querySelectorAll(".mem-card.slot");
  const selCardName = memWrap.querySelector(".mem-card.slot.selected .mem-card-head")?.textContent || "";
  const tableHeaders = memWrap.querySelectorAll("table.egrid.mem thead th").map((th) => th.textContent);
  const recallBtn = slotCards[1].querySelectorAll(".mem-card-actions button").find((b) => b.textContent.includes("Load into Live"));
  const beforeRecall = bodies.length;
  recallBtn.click();
  await tick();
  const recallSent = bodies.slice(beforeRecall).find(([u]) => u === "recall");
  // Click Compare all slots in Compare ↗
  const cmpHandoff = memWrap.querySelectorAll(".mem-banks button").find((b) => b.textContent.includes("Compare all slots"));
  cmpHandoff.click();
  const handoffCols = cmp.cols.slice();
  cmpSetMode = origSetMode;

  console.log(JSON.stringify({
    presetTabs, stillsAllOnInit, hasOldSessionBar, inlineWholeSets, headChevCount, inlineMoveBtns, copyMenuItems,
    copyReqs: sentTo("copy"), copyRowsReqs: sentTo("copy_rows"), groupCopyItems,
    sideHasMenuSel, hasModeFilter, extraInit, stillLiveInitPressed, movieLiveInitPressed,
    extraAfterLiveModes, modeCols, arrowsCount, colsWithS4, extraAfterS4, reorderedCols,
    allModesAndMemCols, extraAfterAll, upgradedCols, extraAfterUpgrade,
    hasLiveRefCard, slotCardCount: slotCards.length, selCardName, tableHeaders,
    recallMem: recallSent && recallSent[1] && recallSent[1].memory,
    compareOpened, handoffCols,
  }));
})();
""")
    assert got["presetTabs"] == [
        "Live modes (Still · Movie · S&Q)",
        "Stills all",
        "S&Q all",
        "All modes & memories",
        "+ Save preset…",
        "Solo",
        "Clear",
    ]
    assert got["stillsAllOnInit"] is True
    assert not got["hasOldSessionBar"]
    assert not got["inlineWholeSets"]
    assert got["headChevCount"] == 2
    assert got["inlineMoveBtns"] == 0, "column move actions live in the header ▾ menu rather than duplicate inline buttons"
    assert any("Copy shown rows (2): Live → Memory 1" in x for x in got["copyMenuItems"])
    assert any("Copy ALL settings: Live → Memory 1" in x for x in got["copyMenuItems"])
    assert any("Recall Memory 1" in x for x in got["copyMenuItems"])
    assert got["copyReqs"][0]["from"] == ["a", 0] and got["copyReqs"][0]["to"] == ["a", 1]
    assert "Live → Memory 1" in got["groupCopyItems"]
    assert len(got["copyRowsReqs"]) == 1
    assert not got["hasModeFilter"], "Mode filter bar is removed in favor of per-mode Live toggles"
    assert got["extraInit"] == 0 and got["stillLiveInitPressed"] == "true" and got["movieLiveInitPressed"] == "false"
    assert got["extraAfterLiveModes"] == 0
    assert not got["sideHasMenuSel"], "Mode-pinned columns hide single-mode switcher in sidebar"
    assert len(got["modeCols"]) == 3
    assert got["arrowsCount"] == 2, "Only distinct records get transfer arrows; shared Movie/S&Q gets none"
    assert ["a", 4] in got["colsWithS4"] and got["extraAfterS4"] == 0
    assert got["reorderedCols"][0] == ["a", 0, "Movie"] and got["reorderedCols"][1] == ["a", 0, "Still"]
    assert got["allModesAndMemCols"] == [["a", 0, "Still"], ["a", 1], ["a", 0, "Movie"], ["a", 0, "S&Q"], ["a", 4]]
    assert got["extraAfterAll"] == 0
    assert got["upgradedCols"] == [["a", 0, "Still"], ["a", 1], ["a", 0, "Movie"]] and got["extraAfterUpgrade"] == 0
    assert got["hasLiveRefCard"] and got["slotCardCount"] == 2
    assert "Memory 1" in got["selCardName"] and "Selected" in got["selCardName"]
    assert got["tableHeaders"] == ["Setting", "Live", "⇄", "Memory 1"]
    assert got["recallMem"] == 2
    assert got["compareOpened"] and got["handoffCols"] == [["a", 0], ["a", 1], ["a", 2]]


@needs_node
def test_wave2a_foldall_nodelist_structural_hold_matrix_and_live_section_copy(tmp_path):
    """foldAll(true) works when querySelectorAll returns a NodeList without .find(), groupRows renders clean_mode
    + memories_banner + structural hold matrix without hardcoded Reg. Custom Shoot Set names, and cmpCellMenu
    offers cross-section copy targets even when two mode cells share the same key."""
    got = run(tmp_path, MENUS + """
(async () => {
state.file = { name: "CAMSET01.DAT", editable: true };
state.memories = "Memories 1, 2, 3";
state.prefs = {};
view.mode = "compare";
view.page = "compare";
view.only = false;
cmp.cols = [["a", 0], ["a", 1]];

const filesPayload = {
  cols: [{ src: "a", section: 0, name: "Live", editable: true }, { src: "a", section: 1, name: "Memory 1", editable: true }],
  files: { a: { name: "CAMSET01.DAT" }, b: null, base: null },
  sections: [[0, "Live", "Live"], [1, "M1", "Memory 1"]],
  all_sections: [[0, "Live", "Live"], [1, "M1", "Memory 1"]],
  modes: [],
  dial: [[1, "Memory 1"]],
  editable: true, editable_a: true, editable_b: false,
  whole_sets: [],
  entries: [{ key: "all", name: "All settings", count: 1, differ: 1 }],
  entry: "all",
  menus: [],
  total: 1, shown: 1, diffs: 1, counts: [0, 1],
  rows: [{
    tab: "Shooting", group: "Exposure", color: "#58a6ff", key: "k:iso", name: "ISO", where: "Shooting", differs: true, mark: "differs",
    arrows: [[true, true]], cells: [{ text: "AUTO", stored: true, present: true, differs: false, editable: true }, { text: "400", stored: true, present: true, differs: true, editable: true }],
  }],
};
replies.compare = () => filesPayload;
await drawContent(contentKey());

// 1. Replace content.querySelectorAll with a browser-like NodeList lacking .find()
const contentEl = $("content");
const origQsa = contentEl.querySelectorAll.bind(contentEl);
contentEl.querySelectorAll = (sel) => {
  const arr = origQsa(sel);
  const nl = { length: arr.length, item: (i) => arr[i], [Symbol.iterator]: () => arr.values() };
  arr.forEach((v, i) => { nl[i] = v; });
  return nl;
};
origQsa('tr[data-key="k:iso"] button.cmp-arrow')[0].focus();
const foldOk = foldAll(true);
const activeFoldKey = document.activeElement && document.activeElement.dataset ? document.activeElement.dataset.fold : null;

// Restore array-backed querySelectorAll so subsequent harness calls behave normally
contentEl.querySelectorAll = origQsa;

// 2. groupRows with clean_mode, memories_banner, and a structural hold matrix not named Reg. Custom Shoot Set
const mkReg = (key, name, val = 1) => row(key, name, {
  kind: "choice", editable: true, value: val, label: val === 1 ? "Registered" : "Not Registered",
  options: [[1, "Registered"], [0, "Not Registered"]],
});
const holdGrp = {
  name: "Custom Holds", color: "#58a6ff", tab: "Shooting", clean_mode: true,
  memories_banner: { text: "Memory slots store copies.", button: "Open Slots", hover: "Open memory slots" },
  ui: {
    custom_holds: {
      heading: ["Custom Recall Holds"],
      slots: [{ index: 1, label: "Custom Hold 1" }, { index: 2, label: "Custom Hold 2" }],
      rows: [
        { canon: "ISO", label: "ISO", cells: [{ slot: 1, reg_key: "k:h1_iso_reg", val_key: "k:h1_iso_val", on_value: 1, off_value: 0 }, { slot: 2, reg_key: "k:h2_iso_reg", val_key: "k:h2_iso_val", on_value: 1, off_value: 0 }] },
        { canon: "Shutter Speed", label: "Shutter Speed", cells: [{ slot: 1, reg_key: "k:h1_ss_reg", val_key: "k:h1_ss_val", on_value: 1, off_value: 0 }, { slot: 2, reg_key: "k:h2_ss_reg", val_key: "k:h2_ss_val", on_value: 1, off_value: 0 }] },
      ],
    },
  },
  rows: [
    mkReg("k:h1_iso_reg", "ISO: registered", 1),
    row("k:h1_iso_val", "ISO", { kind: "choice", editable: true, value: 100, options: [[100, "100"], [200, "200"]] }),
    mkReg("k:h1_ss_reg", "Shutter Speed: registered", 0),
    row("k:h1_ss_val", "Shutter Speed", { kind: "choice", editable: true, value: 1, options: [[1, "1/125"], [2, "1/250"]] }),
    mkReg("k:h2_iso_reg", "ISO: registered", 0),
    row("k:h2_iso_val", "ISO", { kind: "choice", editable: true, value: 200, options: [[100, "100"], [200, "200"]] }),
    mkReg("k:h2_ss_reg", "Shutter Speed: registered", 1),
    row("k:h2_ss_val", "Shutter Speed", { kind: "choice", editable: true, value: 2, options: [[1, "1/125"], [2, "1/250"]] }),
  ],
  layout: [
    { head: "Custom Recall Holds", depth: 0, path: ["Custom Recall Holds"] },
    { head: "Custom Hold 1", depth: 1, path: ["Custom Recall Holds", "Custom Hold 1"] },
    { key: "k:h1_iso_reg", depth: 2 }, { key: "k:h1_iso_val", depth: 2 },
    { key: "k:h1_ss_reg", depth: 2 }, { key: "k:h1_ss_val", depth: 2 },
    { head: "Custom Hold 2", depth: 1, path: ["Custom Recall Holds", "Custom Hold 2"] },
    { key: "k:h2_iso_reg", depth: 2 }, { key: "k:h2_iso_val", depth: 2 },
    { key: "k:h2_ss_reg", depth: 2 }, { key: "k:h2_ss_val", depth: 2 },
  ],
};
const drawnGood = drawGroups([holdGrp], "tab:Shooting", true)[0];
const bannerSpan = drawnGood.querySelector(".shooting-links span");
const bannerBtn = drawnGood.querySelector(".shooting-links button");
const matrixHeads = drawnGood.querySelectorAll(".hold-matrix thead th").map((th) => th.textContent);

// Missing declarative on_value/off_value disables the hold matrix rather than guessing [0, 1]
const badHoldGrp = {
  ...holdGrp,
  name: "Bad Holds",
  ui: {
    custom_holds: {
      ...holdGrp.ui.custom_holds,
      rows: [
        { ...holdGrp.ui.custom_holds.rows[0], cells: [{ slot: 1, reg_key: "k:h1_iso_reg", val_key: "k:h1_iso_val" }, holdGrp.ui.custom_holds.rows[0].cells[1]] },
        ...holdGrp.ui.custom_holds.rows.slice(1),
      ],
    },
  },
  rows: [
    row("k:h1_iso_reg", "ISO: registered", { kind: "choice", editable: true, value: 1, options: [[1, "Yes"]] }),
    ...holdGrp.rows.slice(1),
  ],
};
const drawnBad = drawGroups([badHoldGrp], "tab:Shooting", true)[0];
const hasBadMatrix = !!drawnBad.querySelector(".hold-matrix");

// 3. Unified cmpCellMenu cross-section copy targets even when two mode cells share the same key
const liveCrossPayload = {
  cols: [
    { src: "a", mode: "Still", name: "Still · M1", section: 1, editable: true },
    { src: "a", mode: "Movie", name: "Movie · M1", section: 12, editable: true },
    { src: "a", mode: "S&Q", name: "S&Q · M1", section: 1, editable: true },
  ],
  rows: [{
    key: "k:same", name: "ISO", in_sets: true,
    cells: [
      { stored: true, present: true, section: 1, key: "k:same", editable: true },
      { stored: true, present: true, section: 12, key: "k:same", editable: true },
      { stored: true, present: true, section: 1, key: "k:same", editable: true },
    ],
  }],
};
const menuLabels = cmpCellMenu(liveCrossPayload, liveCrossPayload.rows[0], 0)
  .filter((x) => Array.isArray(x))
  .map((x) => x[0]);

// 2b. Show hidden keeps clean_mode (photographer-friendly banner/panel) and reveals internal rows in place
const internalGrp = {
  ...holdGrp,
  rows: [...holdGrp.rows, row("k:internal_flag", "Internal Flag", { internal: true, changed: false, kind: "choice", editable: true, value: 0, options: [[0, "Off"], [1, "On"]] })],
  layout: [...holdGrp.layout, { key: "k:internal_flag", depth: 0 }],
};
state.prefs = { ...state.prefs, expert: false, expert_hidden_settings: false };
const nodesHideInt = groupRows(internalGrp, "tab:Shooting");
const intHiddenWhenOff = !nodesHideInt.some((n) => n && n.dataset && n.dataset.key === "k:internal_flag");
state.prefs = { ...state.prefs, expert: true, expert_hidden_settings: true };
const nodesShowInt = groupRows(internalGrp, "tab:Shooting");
const bannerKeptWhenHiddenOn = nodesShowInt.some((n) => n && n.classList && n.classList.contains("shooting-links"));
const intShownWhenOn = nodesShowInt.some((n) => n && n.dataset && n.dataset.key === "k:internal_flag");
state.prefs = { ...state.prefs, expert: false, expert_hidden_settings: false };

console.log(JSON.stringify({
  foldOk,
  activeFoldKey,
  bannerText: bannerSpan ? bannerSpan.textContent : null,
  bannerBtn: bannerBtn ? bannerBtn.textContent : null,
  matrixHeads,
  hasBadMatrix,
  intHiddenWhenOff,
  bannerKeptWhenHiddenOn,
  intShownWhenOn,
  menuLabels,
}));
})();
""")
    assert got["foldOk"] is True
    assert got["activeFoldKey"] == "t\u0000Shooting"
    assert got["bannerText"] == "Memory slots store copies."
    assert got["bannerBtn"] == "Open Slots"
    assert got["matrixHeads"] == ["Setting", "Hold 1", "Hold 2"]
    assert got["hasBadMatrix"] is False
    assert got["intHiddenWhenOff"] is True
    assert got["bannerKeptWhenHiddenOn"] is True
    assert got["intShownWhenOn"] is True
    assert any("Movie · M1" in lbl for lbl in got["menuLabels"])
    assert not any("S&Q · M1" in lbl for lbl in got["menuLabels"])


@needs_node
def test_operation_customize_grids_surface_map_and_categorized_picker(tmp_path):
    """Setup > Operation Customize Option A: renders 2x6 Fn Menu tile grid with mode tabs, Custom Key Surface Map
    with surface filter pills + preserved non-control rows, and 2-column Categorized Function Picker (`Browse…`)."""
    got = run(tmp_path, """
state.targets = [[0, "Live settings"]];
view.mode = "edit"; view.page = "tab"; view.tab = "Setup"; view.target = 0; view.only = false;
xp.rowFolds.clear();

const bigOpts = Array.from({ length: 30 }, (_, i) => [i, i < 10 ? `Focus Option ${i}` : i < 20 ? `ISO Option ${i}` : `Drive Option ${i}`, true, null]);
const bigCats = [
  { name: "Focus", color: "#58a6ff", values: bigOpts.slice(0, 10).map((o) => o[0]) },
  { name: "Exposure", color: "#d29922", values: bigOpts.slice(10, 20).map((o) => o[0]) },
  { name: "Shooting", color: "#3fb950", values: bigOpts.slice(20, 30).map((o) => o[0]) },
];
const fnRows = [];
const fnLayout = [{ head: "Fn Menu Settings", depth: 0, path: ["Fn Menu Settings"], at: [8] }];
for (const [pfx, base] of [["Fn Menu (Still)", 0], ["Fn Menu (Movie)", 12]]) {
  for (let i = 1; i <= 6; i++) {
    const uk = `k:fn_u_${base + i}`, lk = `k:fn_l_${base + i}`;
    fnRows.push(row(uk, `${pfx}: Upper ${i}`, { kind: "choice", editable: true, value: i, options: bigOpts, categories: bigCats, label: bigOpts[i][1] }));
    fnRows.push(row(lk, `${pfx}: Lower ${i}`, { kind: "choice", editable: true, value: i + 6, options: bigOpts, categories: bigCats, label: bigOpts[i + 6][1] }));
    fnLayout.push({ key: uk, depth: 1 }, { key: lk, depth: 1 });
  }
}
const keyCtrls = [
  ["k:ck_c1", "Custom Key (Still): Custom Button 1"],
  ["k:ck_c3", "Custom Key (Still): Custom Button 3"],
  ["k:ck_afon", "Custom Key (Still): AF-ON Button"],
  ["k:ck_center", "Custom Key (Still): Center Button"],
  ["k:ck_left", "Custom Key (Still): Left Button"],
  ["k:ck_lens", "Custom Key (Still): Focus Hold Button"],
];
const keyRows = keyCtrls.map(([k, n], idx) => row(k, n, { kind: "choice", editable: true, value: idx, options: bigOpts, categories: bigCats, label: bigOpts[idx][1] }));
keyRows.push(row("k:sep_m", "Dial/Wheel: Separate M mode and other modes", { kind: "choice", editable: true, value: 0, options: [[0, "Off", true, null], [1, "On", true, null]] }));
const keyLayout = [
  { head: "Custom Key/Dial Set.", depth: 0, path: ["Custom Key/Dial Set."], at: [5] },
  ...keyCtrls.map(([k]) => ({ key: k, depth: 1 })),
  { head: "Dial/Wheel", depth: 1, path: ["Custom Key/Dial Set.", "Dial/Wheel"], at: [5, 0] },
  { key: "k:sep_m", depth: 2 },
];

const opGrp = {
  name: "Operation Customize", color: "#888", clean_mode: true,
  ui: {
    panels: [
      {
        kind: "fn_menu",
        heading: ["Fn Menu Settings"],
        fn_groups: [
          {
            label: "Fn Menu (Still)",
            short_label: "Still",
            upper: [1, 2, 3, 4, 5, 6].map((i) => `k:fn_u_${i}`),
            lower: [1, 2, 3, 4, 5, 6].map((i) => `k:fn_l_${i}`),
          },
          {
            label: "Fn Menu (Movie)",
            short_label: "Movie",
            upper: [13, 14, 15, 16, 17, 18].map((i) => `k:fn_u_${i}`),
            lower: [13, 14, 15, 16, 17, 18].map((i) => `k:fn_l_${i}`),
          },
        ],
      },
      {
        kind: "custom_keys",
        heading: ["Custom Key/Dial Set."],
        controls: [
          { key: "k:ck_c1", surface: "top", short_label: "C1" },
          { key: "k:ck_c3", surface: "rear", short_label: "C3" },
          { key: "k:ck_afon", surface: "rear", short_label: "AF-ON" },
          { key: "k:ck_center", surface: "dpad", short_label: "Center" },
          { key: "k:ck_left", surface: "dpad", short_label: "Left" },
          { key: "k:ck_lens", surface: "lens", short_label: "Focus Hold" },
        ],
      },
    ],
  },
  rows: [...fnRows, ...keyRows], layout: [...fnLayout, ...keyLayout],
};
const drawn = drawTab([opGrp], { places: true, flat: false });
$("content").replaceChildren(...drawn);
const grpEl = $("content").querySelector("details.grp");
grpEl.open = true;
grpEl.dispatchEvent({ type: "toggle" });

const fnTileCount = $("content").querySelectorAll(".fn-grid .fn-tile").length;
const fnTabBtns = $("content").querySelectorAll(".fn-tabs button.sel").map((b) => b.textContent);
fnTabBtns.length && $("content").querySelectorAll(".fn-tabs button.sel")[1].click();
const movieTileText = $("content").querySelector(".fn-grid .fn-tile")?.textContent || "";

const ckDiagrams = $("content").querySelectorAll(".ck-diagram").length;
const ckSurfs = $("content").querySelectorAll(".ck-surfaces button.sel").map((b) => b.textContent);
const hasExtraSep = !!$("content").querySelector('[data-key="k:sep_m"]');
const ckListBefore = $("content").querySelectorAll(".ck-list .ck-list-row").length;
const ckTags = $("content").querySelectorAll(".ck-list .ck-surf-tag").map((s) => s.textContent);
const surfBtn = $("content").querySelectorAll(".ck-surfaces button.sel").find((b) => b.textContent.startsWith("Lens"));
surfBtn.click();
const filteredListCount = $("content").querySelectorAll(".ck-list .ck-list-row").length;

// Open Categorized Function Picker by clicking a tile, filter by category and text, and click option -> sends set
$("content").querySelector(".fn-grid .fn-tile").click();
const picker = document.querySelector(".func-picker");
const pickerCats = picker.querySelectorAll(".fp-cat-btn").map((b) => b.textContent);
picker.querySelectorAll(".fp-cat-btn").find((b) => b.textContent.startsWith("Exposure")).click();
const expCount = picker.querySelectorAll(".fp-opt").length;
const searchIn = picker.querySelector(".fp-search-in");
searchIn.value = "Option 15";
searchIn.dispatchEvent({ type: "input" });
const searchMatched = picker.querySelectorAll(".fp-opt").map((b) => b.textContent);
sent.length = 0;
(async () => {
  picker.querySelector(".fp-opt").click();
  await tick();
  const setCall = sent.find(([u]) => u === "set");
  const pickerClosedAfterClick = !document.querySelector(".func-picker");
  console.log(JSON.stringify({
    fnTileCount, fnTabBtns, movieTileText, ckDiagrams, ckSurfs, ckListBefore, ckTags, hasExtraSep, filteredListCount,
    pickerCatsCount: pickerCats.length, expCount, searchMatched,
    setKey: setCall && setCall[1] && setCall[1].key,
    setVal: setCall && setCall[1] && setCall[1].value,
    pickerClosedAfterClick,
  }));
})();
""")
    assert got["fnTileCount"] == 12
    assert got["fnTabBtns"] == ["Still", "Movie"]
    assert "Focus Option 1" in got["movieTileText"]
    assert got["ckDiagrams"] == 0
    assert got["ckSurfs"] == ["All (6)", "Rear (2)", "D-Pad (2)", "Top (1)", "Lens (1)"]
    assert got["ckListBefore"] == 6
    assert got["ckTags"] == ["Top", "Rear", "Rear", "D-Pad", "D-Pad", "Lens"]
    assert got["hasExtraSep"] is True
    assert got["filteredListCount"] == 1
    assert got["pickerCatsCount"] == 4
    assert got["expCount"] == 10
    assert got["searchMatched"] == ["ISO Option 15"]
    assert (got["setKey"], got["setVal"]) == ("k:fn_u_13", 15)
    assert got["pickerClosedAfterClick"] is True


@needs_node
def test_ftp_page_renders_servers_masked_fields_and_edits(tmp_path):
    """drawFtp renders server profile tabs, masks sensitive fields by default with per-field Show toggle, and
    dispatches ftp_set, ftp_revert and ftp_revert_all actions."""
    got = run(tmp_path, """
redraw = () => {};
const payload = {
  open: true,
  name: "FTPSET.DAT",
  model: "Camera",
  firmware: "1.00",
  records: 5,
  edits: 1,
  slot: 0,
  record_ids: true,
  has_helper: false,
  busy: false,
  servers: [
    { index: 0, label: "Server 1", summary: "Studio1", edits: 1 },
    { index: 1, label: "Server 2", summary: "(empty)", edits: 0 },
  ],
  server_fields: [
    { record_id: 2968, id_hex: "0x0b98", slot: 0, label: "Display Name", kind: "text", max_bytes: 16, sensitive: false, bytes: null, text: "Studio1", uint: null, raw_hex: "", changed: false, choices: [] },
    { record_id: 2977, id_hex: "0x0ba1", slot: 0, label: "Password", kind: "text", max_bytes: 256, sensitive: true, bytes: null, text: "hunter2", uint: null, raw_hex: "", changed: true, choices: [] },
    { record_id: 2986, id_hex: "0x0baa", slot: 0, label: "Port", kind: "uint", max_bytes: null, sensitive: false, bytes: 4, text: "", uint: 21, raw_hex: "", changed: false, choices: [] },
  ],
  general_fields: [
    { record_id: 994, id_hex: "0x03e2", slot: 0, label: "Transfer mode", kind: "flag", max_bytes: null, sensitive: false, bytes: 1, text: "", uint: 0, raw_hex: "", changed: false, choices: [[0, "Off"], [1, "On"]] },
  ],
};
(async () => {
  $("content").replaceChildren(...drawFtp(payload));
  const serverLabels = $("content").querySelectorAll(".ftp-servers button.sel").map((b) => b.textContent);
  const pwInputBefore = $("content").querySelectorAll("input[aria-label='Password']")[0];
  const maskedBefore = pwInputBefore && pwInputBefore.getAttribute("type");
  const showBtn = $("content").querySelectorAll(".ftp-field button").find((b) => b.textContent === "Show");
  showBtn.click();
  const revealedHasKey = ftpView.revealed.has("2977:0");
  $("content").replaceChildren(...drawFtp(payload));
  const pwInputAfter = $("content").querySelectorAll("input[aria-label='Password']")[0];
  const maskedAfter = pwInputAfter && pwInputAfter.getAttribute("type");

  const nameInput = $("content").querySelectorAll(".ftp-field input").find((i) => i.getAttribute("aria-label") === "Display Name");
  nameInput.value = "StudioX";
  nameInput.dispatchEvent({ type: "change" });
  const revertFieldBtn = $("content").querySelectorAll("button").find((b) => b.title === "Revert this field");
  revertFieldBtn.click();
  const revertAllBtn = $("content").querySelectorAll(".ftp-bar button").find((b) => b.textContent.includes("Revert all"));
  revertAllBtn.click();
  $("content").querySelectorAll(".ftp-servers button.sel")[1].click();
  await tick();
  console.log(JSON.stringify({ serverLabels, maskedBefore, revealedHasKey, maskedAfter, slotAfter: ftpView.slot, sent }));
})();
""")
    assert got["serverLabels"] == ["Server 1: Studio1 (1)", "Server 2: (empty)"]
    assert got["maskedBefore"] == "password"
    assert got["revealedHasKey"] is True
    assert got["maskedAfter"] == "text"
    assert got["slotAfter"] == 1
    assert got["sent"][0] == ["ftp_set", {"server": 0, "record": 2968, "slot": 0, "text": "StudioX"}]
    assert got["sent"][1] == ["ftp_revert", {"server": 0, "record": 2977, "slot": 0}]
    assert got["sent"][2] == ["ftp_revert_all", None]


@needs_node
def test_ftp_page_renders_encrypted_blobs_and_live_server_form(tmp_path):
    """drawFtp renders camera-encrypted disk records read-only and renders the 12-field live server form with
    ftp_set_server / ftp_revert_server dispatches and write_error blocking."""
    got = run(tmp_path, """
redraw = () => {};
const diskPayload = {
  open: true,
  name: "FTPSET.DAT",
  model: "Camera",
  firmware: "1.00",
  records: 4,
  edits: 0,
  slot: 0,
  live_servers: false,
  record_ids: false,
  has_helper: true,
  busy: false,
  servers: [{ index: 0, label: "Server 1", summary: "Lab", edits: 0 }],
  server_fields: [
    { record_id: 2977, id_hex: "0x0ba1", slot: 0, label: "Host Name", kind: "encrypted", max_bytes: null, sensitive: true, bytes: 257, populated: true, text: "", uint: null, raw_hex: "", changed: false, choices: [] },
    { record_id: 2980, id_hex: "0x0bc5", slot: 0, label: "Password", kind: "encrypted", max_bytes: null, sensitive: true, bytes: 65, populated: false, text: "", uint: null, raw_hex: "", changed: false, choices: [] },
  ],
  general_fields: [],
};
$("content").replaceChildren(...drawFtp(diskPayload));
const diskText = $("content").textContent;

const livePayload = {
  open: true,
  name: "FTPSET.DAT",
  model: "Camera",
  firmware: "1.00",
  records: 4,
  edits: 1,
  live_servers: true,
  write_error: "Server 1 has Use Password turned on — enter password.",
  live_choices: {
    passive_mode: [[2, "On"], [1, "Off"]],
    secure_protocol: [[1, "Off"], [2, "On"]],
    directory_hierarchy: [[1, "Standard"], [2, "Same as in Camera"]],
    overwrite: [[1, "Overwrite"], [2, "Do Not Overwrite"]],
    root_cert_error: [[1, "Connect"], [2, "Does Not Connect"]],
  },
  live_server: {
    slot: 0,
    server_id: 1,
    display_name: "Lab",
    host_name: "192.0.2.50",
    port: 21,
    destination_dir: "/incoming",
    user_name: "cam",
    password_exists: true,
    password_entered: false,
    password_len: 0,
    passive_mode: 2,
    secure_protocol: 1,
    directory_hierarchy: 1,
    overwrite: 1,
    root_cert_error: 2,
    changed_fields: ["host_name"],
  },
  slot: 0,
  record_ids: false,
  has_helper: true,
  busy: false,
  servers: [{ index: 0, label: "Server 1", summary: "Lab •", edits: 1 }],
  server_fields: [],
  general_fields: [],
};
$("content").replaceChildren(...drawFtp(livePayload));
const badText = ($("content").querySelector(".bad") || {}).textContent || "";
const writeBtn = $("content").querySelectorAll(".ftp-bar button").find((b) => b.textContent.includes("Write FTP"));
const writeDisabled = !!(writeBtn && writeBtn.disabled);
const hostInput = $("content").querySelectorAll("input").find((i) => i.getAttribute("aria-label") === "Host Name");
hostInput.value = "ftp.example.test";
hostInput.dispatchEvent({ type: "change" });
const usePwChk = $("content").querySelectorAll("input").find((i) => i.getAttribute("aria-label") === "Use Password");
usePwChk.checked = false;
usePwChk.dispatchEvent({ type: "change" });
const passiveSel = $("content").querySelectorAll("select").find((s) => s.getAttribute("aria-label") === "Passive Mode");
passiveSel.value = "1";
passiveSel.dispatchEvent({ type: "change" });
const revFieldBtn = $("content").querySelectorAll("button").find((b) => b.title === "Revert this field");
revFieldBtn.click();
const revSrvBtn = $("content").querySelectorAll("button").find((b) => b.textContent.includes("Revert server 1"));
revSrvBtn.click();
console.log(JSON.stringify({ diskText, badText, writeDisabled, sent }));
""")
    assert "Camera-encrypted (set)" in got["diskText"]
    assert "Camera-encrypted (empty)" in got["diskText"]
    assert "Use Password" in got["badText"]
    assert got["writeDisabled"] is True
    assert got["sent"][0] == ["ftp_set_server", {"slot": 0, "field": "host_name", "text": "ftp.example.test"}]
    assert got["sent"][1] == ["ftp_set_server", {"slot": 0, "field": "password_exists", "flag": False}]
    assert got["sent"][2] == ["ftp_set_server", {"slot": 0, "field": "passive_mode", "uint": 1}]
    assert got["sent"][3] == ["ftp_revert_server", {"slot": 0, "field": "host_name"}]
    assert got["sent"][4] == ["ftp_revert_server", {"slot": 0}]


@needs_node
def test_edit_mode_active_file_banner_and_swap(tmp_path):
    """When both A and B (or Base) are open, Edit mode renders `#edit-file-bar` identifying File A and offering a
    one-click Swap to File B button, prefixes `#file` with `A · `, updates `document.title`, and hides `#edit-file-bar`
    when switching back to Compare mode."""
    got = run(tmp_path, """
state = {
  ...state,
  tabs: ["Shoot"],
  link: { up: null, text: "USB", state: "idle" },
  job: null,
  can_undo: false,
  can_redo: false,
  report: null,
  recent: [],
  history: 0,
  camera: null,
  status: "",
  file: { name: "CAMSET01.DAT", source: "disk", model: "ILCE-1M2", saved: "12:00", editable: true, changes: 2 },
  compare: {
    b: { name: "CAMSET01.DAT", source: "camera", model: "ILCE-1M2", saved: "12:30", editable: true, changes: 0 },
    base: { name: "BASE.DAT" },
    cols: [["a", 0], ["b", 0]],
  },
};
view.mode = "edit";
pageRender();
const editHidden = $("edit-file-bar").hidden;
const editText = $("edit-file-bar").textContent;
const fileText = $("file").textContent;
const editTitle = document.title;
const swapBtn = $("edit-file-bar").querySelector("button");
swapBtn.click();

view.mode = "compare";
pageRender();
const cmpHidden = $("edit-file-bar").hidden;
const cmpTitle = document.title;

console.log(JSON.stringify({ editHidden, editText, fileText, editTitle, cmpHidden, cmpTitle, sent }));
""")
    assert got["editHidden"] is False
    assert "Editing File A: CAMSET01.DAT (12:00)" in got["editText"]
    assert "⇄ Swap to File B (CAMSET01.DAT (from camera))" in got["editText"]
    assert "Base: BASE.DAT (read-only)" in got["editText"]
    assert "A · CAMSET01.DAT (12:00)" in got["fileText"]
    assert "Editing File A: CAMSET01.DAT (12:00)" in got["editTitle"]
    assert got["sent"] == [["swap_ab", None]]
    assert got["cmpHidden"] is True
    assert "Compare: A (CAMSET01.DAT (12:00)) vs B (CAMSET01.DAT (from camera))" in got["cmpTitle"]


@needs_node
def test_camera_identity_chips_and_same_source_nickname_disambiguation(tmp_path):
    """Web header and Compare bar show model_words + camera_name and disambiguate duplicate camera reads by camera_name."""
    got = run(tmp_path, MENUS + """
state = {
  ...state,
  tabs: ["Shoot"],
  link: { up: null, text: "USB", state: "idle" },
  job: null,
  can_undo: false,
  can_redo: false,
  report: null,
  recent: [],
  history: 0,
  camera: null,
  status: "",
  file: { name: "CAMSET01.DAT", source: "camera", model: "ILCE-1M2", model_words: "ILCE-1M2 · α1 II", camera_name: "Studio A", link: "usb", read_at: "12:00", saved: "12:00", editable: true, changes: 0 },
  compare: {
    b: { name: "CAMSET01.DAT", source: "camera", model: "ILCE-1M2", model_words: "ILCE-1M2 · α1 II", camera_name: "Field B", saved: "12:05", editable: true, changes: 0 },
    base: null,
    cols: [["a", 0], ["b", 0]],
  },
};
view.mode = "compare";
pageRender();
console.log(JSON.stringify({
  fileText: $("file").textContent,
  cmpA: $("cmp-a").textContent,
  cmpB: $("cmp-b").textContent,
  letters: $("cmp-letters").textContent,
}));
""")
    assert "A · CAMSET01.DAT (Studio A)" in got["fileText"]
    assert "ILCE-1M2 · α1 II · Studio A" in got["fileText"]
    assert "CAMSET01.DAT (Studio A)" in got["cmpA"] and "ILCE-1M2 · α1 II · Studio A" in got["cmpA"]
    assert "CAMSET01.DAT (Field B)" in got["cmpB"] and "ILCE-1M2 · α1 II · Field B" in got["cmpB"]
    assert "A = CAMSET01.DAT (Studio A)" in got["letters"] and "B = CAMSET01.DAT (Field B)" in got["letters"]


@needs_node
def test_grouped_memory_pickers_and_expert_section_tooltips(tmp_path):
    """Compare's column picker clusters sections by shooting mode (`.cmp-pick-grp`) with `1/2/3` slot buttons and
    unambiguous `aria-label`s, Edit's `Other sets` list groups slots in `<optgroup>`, and `(section N)` tooltips only
    appear when Expert technical details are enabled."""
    got = run(tmp_path, MENUS + """
state = {
  ...state,
  tabs: ["Shoot"],
  prefs: { expert: false, expert_all_memories: true, expert_tech_details: false },
  file: { name: "CAMSET01.DAT", editable: true },
  targets: [
    [0, "Live settings", true],
    [1, "Still Memory 1", true],
    [4, "Movie Memory 1", false],
    [10, "Time-lapse Memory 1", false],
  ],
  memory_modes: [["Stills", [1]], ["Movie", [4]], ["Time-lapse", [10]]],
  all_column_sets: [0, 1, 4, 10],
};
drawTargets();
const nonExpSelectTip = $("targets").querySelector('optgroup[label="Movie"] option').title;
const optgroups = $("targets").querySelector(".combo select").querySelectorAll("optgroup").map((g) => g.getAttribute("label"));

const pickerPayload = {
  cols: [{ src: "a", section: 0, mode: null, name: "Live settings", editable: true }, { src: "a", section: 4, mode: null, name: "Movie Memory 1", editable: true }],
  all_sections: [[0, "Live", "Live settings"], [1, "Still 1", "Still Memory 1"], [4, "Movie 1", "Movie Memory 1"], [10, "TL 1", "Time-lapse Memory 1"]],
  section_groups: [
    { mode: "Stills", sections: [[1, "1"]] },
    { mode: "Movie", sections: [[4, "1"]] },
    { mode: "Time-lapse", sections: [[10, "1"]] },
  ],
  modes: [],
  entries: [{ key: "all", name: "All settings", count: 1, differ: 1 }],
  entry: "all", total: 1, shown: 1, diffs: 1, counts: [0, 1],
  rows: [{ tab: "Shoot", group: "Exposure", key: "k:iso", name: "ISO", where: "Shoot", differs: true, mark: "differs",
    arrows: [[true, true]], cells: [{ text: "100", present: true, stored: true, editable: true }, { text: "400", present: true, stored: true, differs: true, editable: true }] }],
};
const boxNonExp = el("div", {}, cmpPicker(pickerPayload));
const grpModes = boxNonExp.querySelectorAll(".cmp-pick-grp .cmp-pick-mode").map((e) => e.textContent);
const slotTexts = boxNonExp.querySelectorAll(".cmp-pick-grp button").map((b) => b.textContent);
const ariaLabels = boxNonExp.querySelectorAll(".cmp-pick-grp button").map((b) => b.getAttribute("aria-label"));
const nonExpPickTip = boxNonExp.querySelector('[data-col="a:4"]').title;

state.prefs = { expert: true, expert_all_memories: true, expert_tech_details: true };
drawTargets();
const expSelectTip = $("targets").querySelector('optgroup[label="Movie"] option').title;
const boxExp = el("div", {}, cmpPicker(pickerPayload));
const expPickTip = boxExp.querySelector('[data-col="a:4"]').title;

console.log(JSON.stringify({ optgroups, nonExpSelectTip, expSelectTip, grpModes, slotTexts, ariaLabels, nonExpPickTip, expPickTip }));
""")
    assert got["optgroups"] == ["Movie", "Time-lapse"]
    assert got["nonExpSelectTip"] == "Movie Memory 1"
    assert got["expSelectTip"] == "Movie Memory 1 (section 4)"
    assert got["grpModes"] == ["Stills:", "Movie:", "Time-lapse:"]
    assert got["slotTexts"] == ["1", "1", "1"]
    assert got["ariaLabels"] == ["A Still 1", "A Movie 1", "A TL 1"]
    assert got["nonExpPickTip"].startswith("Movie Memory 1") and "(section 4)" not in got["nonExpPickTip"]
    assert got["expPickTip"].startswith("Movie Memory 1 (section 4)")


@needs_node
def test_cmp_picker_shared_grid_structure_for_mixed_filenames(tmp_path):
    """cmpPicker wraps Base/A/B rows in .cmp-picks > .cmp-pick > strong[title] + .cmp-pick-btns for aligned columns."""
    got = run(tmp_path, MENUS + """
state = {
  ...state,
  file: { name: "very_long_camera_profile_filename_2026.DAT", editable: true },
  compare: { base: { name: "base.DAT" }, b: { name: "b.DAT" } },
};
const box = cmpPicker({
  cols: [{ src: "base", section: 0, mode: null, name: "Base" }, { src: "a", section: 0, mode: null, name: "A" }, { src: "b", section: 0, mode: null, name: "B" }],
  all_sections: [[0, "Live", "Live settings"], [1, "Still 1", "Still Memory 1"]],
  section_groups: [{ mode: "Stills", sections: [[1, "1"]] }],
  modes: [],
});
const rows = box.querySelectorAll(".cmp-pick");
const titles = rows.map((r) => r.querySelector("strong").title);
const hasBtnsWrap = rows.every((r) => r.querySelectorAll(".cmp-pick-btns").length === 1);
const liveLabels = box.querySelectorAll(".cmp-pick button").map((b) => b.getAttribute("aria-label"));
console.log(JSON.stringify({ cls: box.className, rowCount: rows.length, titles, hasBtnsWrap, liveLabels }));
""")
    assert got["cls"] == "cmp-picks"
    assert got["rowCount"] == 3
    assert got["titles"] == [
        "Base base.DAT:",
        "A very_long_camera_profile_filename_2026.DAT:",
        "B b.DAT:",
    ]
    assert got["hasBtnsWrap"] is True
    assert "Base Still 1" in got["liveLabels"] and "A Still 1" in got["liveLabels"] and "B Still 1" in got["liveLabels"]


@needs_node
def test_compare_two_axis_scope_all_files_modifiers_and_saved_presets(tmp_path):
    """2-axis Files x Presets, Pair-by-slot vs Group-by-file, All files row, clickable mode labels, Solo/Shift, and saved presets."""
    got = run(tmp_path, MENUS + """
state = {
  ...state,
  file: { name: "A.DAT", editable: true },
  compare: { base: { name: "BASE.DAT" }, b: { name: "B.DAT" } },
  menus: [{ name: "Still" }, { name: "Movie" }],
  menu: "Still",
  prefs: { compare_presets: [] },
};
cmp.cols = [["base", 0], ["a", 0], ["b", 0]];
cmp.scope = "auto";
cmp.pairBySlot = true;
cmp.solo = false;
cmp.savingPreset = false;
const payload = {
  cols: [
    { src: "base", section: 0, mode: null, name: "Base Live", editable: false },
    { src: "a", section: 0, mode: null, name: "A Live", editable: true },
    { src: "b", section: 0, mode: null, name: "B Live", editable: true },
  ],
  files: { base: { name: "BASE.DAT" }, a: { name: "A.DAT" }, b: { name: "B.DAT" } },
  all_sections: [[0, "Live", "Live"], [1, "M1", "Memory 1"], [2, "M2", "Memory 2"], [3, "M3", "Memory 3"]],
  section_groups: [
    { mode: "Still", live_menu: "Still", sections: [[1, "1"], [2, "2"], [3, "3"]] },
    { mode: "Movie", live_menu: "Movie", sections: [] },
  ],
  standalone_live: false,
  modes: ["Still", "Movie"],
  dial: [[1, "Memory 1"], [2, "Memory 2"], [3, "Memory 3"]],
  saved_presets: [],
};
cmp.last = payload;
let savedCalls = [];
api = async (name, body) => {
  savedCalls.push([name, body]);
  if (name === "compare_preset" && body.op === "save") {
    const entry = { name: body.name, cols: body.cols.map((c) => ({ src: c[0], section: c[1], ...(c[2] ? { mode: c[2] } : {}) })) };
    payload.saved_presets = [entry];
    state.prefs.compare_presets = [entry];
    return { ok: true, saved_presets: [entry], prefs: state.prefs };
  }
  if (name === "compare_preset" && body.op === "delete") {
    payload.saved_presets = [];
    state.prefs.compare_presets = [];
    return { ok: true, saved_presets: [], prefs: state.prefs };
  }
  return {};
};
redrawCompare = () => {};
maybeDraw = () => {};

(async () => {
  const bar1 = cmpPresetsBar(payload);
  bar1.querySelectorAll("button").find((b) => b.textContent === "Dial 1–3").click();
  const pairedDial = cmp.cols.slice();
  bar1.querySelectorAll("button").find((b) => b.textContent === "Group by file").click();
  const groupedDial = cmp.cols.slice();
  bar1.querySelectorAll("button").find((b) => b.textContent === "Pair by slot").click();
  bar1.querySelectorAll("button").find((b) => b.textContent === "A ↔ B").click();
  const abDial = cmp.cols.slice();

  // All files row toggles slot 2 across Base, A, B
  const picker1 = cmpPicker(payload);
  picker1.querySelector('.cmp-pick-all button[data-col="all:2"]').click();
  const afterAllRow2 = cmp.cols.slice();

  // Shift-click on A's slot 3 toggles slot 3 across all open files
  picker1.querySelector('.cmp-pick button[data-col="a:3"]').dispatchEvent({ type: "click", shiftKey: true, altKey: false });
  const afterShift3 = cmp.cols.slice();

  // Alt-click on All files Still 2 isolates only Base 2, A 2, B 2
  picker1.querySelector('.cmp-pick-all button[data-col="all:2"]').dispatchEvent({ type: "click", shiftKey: false, altKey: true });
  const afterAltSolo2 = cmp.cols.slice();

  // Clickable Movie mode label toggles Movie Live across A & B when Shift-clicked
  picker1.querySelector('[data-mode-grp="a:Movie"]').click();
  const afterMovieA = cmp.cols.slice();

  // Save custom preset & delete it via API
  cmp.cols = [["base", 2], ["a", 2], ["b", 2]];
  cmp.savingPreset = true;
  cmp.presetDraft = "Bank 2 All";
  const barSave = cmpPresetsBar(payload);
  barSave.querySelectorAll("button").find((b) => b.textContent === "Save").click();
  await tick(); await tick();
  const savedAfter = payload.saved_presets.slice();
  const barWithSaved = cmpPresetsBar(payload);
  const starBtn = barWithSaved.querySelectorAll("button").find((b) => b.textContent === "★ Bank 2 All");
  cmp.cols = [];
  starBtn.click();
  const recalledCols = cmp.cols.slice();
  barWithSaved.querySelector('.cmp-saved-del').click();
  await tick(); await tick();
  const savedAfterDel = payload.saved_presets.slice();

  console.log(JSON.stringify({
    pairedDial, groupedDial, abDial, afterAllRow2, afterShift3, afterAltSolo2, afterMovieA,
    savedAfter, recalledCols, savedAfterDel, calls: savedCalls.map(([n, b]) => [n, b.op, b.name]),
  }));
})();
""")
    assert got["pairedDial"] == [
        ["base", 1], ["a", 1], ["b", 1],
        ["base", 2], ["a", 2], ["b", 2],
        ["base", 3], ["a", 3], ["b", 3],
    ]
    assert got["groupedDial"] == [
        ["base", 1], ["base", 2], ["base", 3],
        ["a", 1], ["a", 2], ["a", 3],
        ["b", 1], ["b", 2], ["b", 3],
    ]
    assert got["abDial"] == [["a", 1], ["b", 1], ["a", 2], ["b", 2], ["a", 3], ["b", 3]]
    assert ["base", 2] in got["afterAllRow2"] and ["a", 2] in got["afterAllRow2"] and ["b", 2] in got["afterAllRow2"]
    assert ["base", 3] in got["afterShift3"] and ["a", 3] in got["afterShift3"] and ["b", 3] in got["afterShift3"]
    assert got["afterAltSolo2"] == [["base", 2], ["a", 2], ["b", 2]]
    assert ["a", 0, "Movie"] in got["afterMovieA"]
    assert len(got["savedAfter"]) == 1 and got["savedAfter"][0]["name"] == "Bank 2 All"
    assert got["recalledCols"] == [["base", 2], ["a", 2], ["b", 2]]
    assert got["savedAfterDel"] == []
    assert got["calls"] == [["compare_preset", "save", "Bank 2 All"], ["compare_preset", "delete", "Bank 2 All"]]


@needs_node
def test_beyond_compare_filter_drag_reorder_quick_save_and_beforeunload(tmp_path):
    """Segmented `All | Diffs | Same` filter buttons, drag-and-drop column header reordering, `Cmd/Ctrl+U` Swap,
    Compare per-slot `Save A` / `Save B` & `Save All` controls, and `beforeunload` warning work end to end."""
    got = run(tmp_path, MATRIX + """
(async () => {
  const out = {};
  state = {
    ...state,
    tabs: ["Shoot"],
    targets: [[0, "Live settings", true], [1, "Still Memory 1", true]],
    link: { up: null, text: "USB", state: "idle" },
    job: null,
    can_undo: false,
    can_redo: false,
    report: null,
    recent: [],
    history: 0,
    camera: null,
    status: "",
    edits: 1,
    total_edits: 3,
    all_column_sets: [0, 1],
    file: { name: "CAMSET01.DAT", editable: true, changes: 1, can_save: true, source: "disk" },
    compare: {
      b: { name: "CAMSET02.DAT", editable: true, changes: 2, can_save: true, source: "disk" },
      base: null,
      cols: [["a", 0], ["b", 0], ["a", 1]],
      only_diff_default: true,
    },
  };
  $("app").hidden = false;
  cmp.cols = [["a", 0], ["b", 0], ["a", 1]];
  view.mode = "compare";
  api = async (name, body) => {
    asked.push([name, body]);
    if (name === "swap_ab") return { ok: true };
    return {
      cols: [
        { src: "a", section: 0, mode: null, name: "A Live", editable: true },
        { src: "b", section: 0, mode: null, name: "B Live", editable: true },
        { src: "a", section: 1, mode: null, name: "A Still 1", editable: true },
      ],
      sections: [[0, "Live", "Live settings"], [1, "Still 1", "Still Memory 1"]],
      all_sections: [[0, "Live", "Live settings"], [1, "Still 1", "Still Memory 1"]],
      section_groups: [{ mode: "Stills", sections: [[1, "1"]] }],
      modes: [],
      dial: [[1, "Still Memory 1"]],
      entries: [{ key: "all", name: "All settings", count: 2, differ: 1 }],
      entry: "all",
      total: 2,
      shown: 1,
      diffs: 1,
      counts: [0, 1, 0],
      rows: [
        { tab: "Shoot", group: "Exposure", key: "k:iso", name: "ISO", where: "Shoot", differs: true, mark: "differs",
          arrows: [[true, true], [true, true]],
          cells: [{ text: "100", stored: true, editable: true }, { text: "400", stored: true, differs: true, editable: true }, { text: "100", stored: true, editable: true }] },
      ],
    };
  };

  pageRender();
  await drawContent(contentKey());
  out.initFilter = cmpFilter();
  out.initBodyFilter = cmpBody().diff_filter;

  $("cmp-f-same").click();
  out.same = {
    filter: cmpFilter(),
    body: cmpBody().diff_filter,
    pressed: [$("cmp-f-all").getAttribute("aria-pressed"), $("cmp-f-diff").getAttribute("aria-pressed"), $("cmp-f-same").getAttribute("aria-pressed")],
  };
  $("cmp-f-all").click();
  out.all = { filter: cmpFilter(), body: cmpBody().diff_filter, pressed: $("cmp-f-all").getAttribute("aria-pressed") };

  // Quick Save buttons in Compare
  out.saveA = !!$("cmp-a").querySelector('[data-ctl="cmp-save-a"]');
  out.saveB = !!$("cmp-b").querySelector('[data-ctl="cmp-save-b"]');
  out.saveAllShown = !$("b-save-all-cmp").hidden;

  // Drag column header 2 onto column header 0 (drop leaves resize grips untouched)
  const th0 = $("content").querySelector('th[data-c="0"]');
  const h2 = $("content").querySelector('th[data-c="2"] button.cmp-head');
  const set = new Set();
  h2.dispatchEvent({ type: "dragstart", dataTransfer: { effectAllowed: "", setData() {} } });
  th0.dispatchEvent({ type: "dragover", dataTransfer: { dropEffect: "" } });
  out.dropClassOnDragOver = th0.classList.contains("cmp-drop-left");
  th0.dispatchEvent({ type: "drop" });
  h2.dispatchEvent({ type: "dragend" });
  void set;
  out.draggedCols = cmp.cols;

  // Cmd+U triggers swap_ab in Compare (blur active login input first)
  if (document.activeElement && document.activeElement.blur) document.activeElement.blur();
  const sentBefore = sent.length;
  shortcut({ ctrlKey: true, metaKey: false, altKey: false, shiftKey: false, key: "u", preventDefault() {} });
  await tick();
  out.swapCmd = sent.slice(sentBefore).some(([n]) => n === "swap_ab");

  // beforeunload warning guard reflects total_edits
  out.warnDirty = shouldWarnBeforeUnload();
  state.edits = 0;
  state.total_edits = 0;
  out.warnClean = shouldWarnBeforeUnload();

  console.log(JSON.stringify(out));
})();
""")
    assert got["initFilter"] == "diff"
    assert got["initBodyFilter"] == "diff"
    assert got["same"] == {"filter": "same", "body": "same", "pressed": ["false", "false", "true"]}
    assert got["all"] == {"filter": "all", "body": "all", "pressed": "true"}
    assert got["saveA"] and got["saveB"] and got["saveAllShown"]
    assert got["dropClassOnDragOver"] is True
    assert got["draggedCols"] == [["a", 1], ["a", 0], ["b", 0]]
    assert got["swapCmd"] is True
    assert got["warnDirty"] is True and got["warnClean"] is False


@needs_node
def test_sq_timelapse_label_save_all_shortcut_and_cross_mode_matrix(tmp_path):
    """`S&Q / Time-lapse` display label keeps `data-menu='S&Q'`, `Cmd/Ctrl+Alt+S` invokes `cmpSaveAll()`,
    and `Operation Customize` renders the cross-mode Custom Key comparison matrix with filters and cell edits."""
    got = run(tmp_path, MATRIX + """
(async () => {
  const out = {};
  state = {
    ...state,
    tabs: ["Setup"],
    targets: [[0, "Live settings", true]],
    link: { up: null, text: "USB", state: "idle" },
    job: null,
    can_undo: false,
    can_redo: false,
    report: null,
    recent: [],
    history: 0,
    camera: null,
    status: "",
    edits: 1,
    total_edits: 2,
    all_column_sets: [0, 1],
    menus: [
      { name: "Still", label: "Still", title: "Still settings" },
      { name: "Movie", label: "Movie", title: "Movie settings" },
      { name: "S&Q", label: "S&Q / Time-lapse", title: "Slow & Quick settings" },
    ],
    menu: "Still",
    file: { name: "CAMSET01.DAT", editable: true, changes: 1, can_save: true, source: "disk" },
    compare: { b: { name: "CAMSET02.DAT", editable: true, changes: 1, can_save: true, source: "disk" }, base: null, cols: [["a", 0], ["b", 0]] },
  };
  $("app").hidden = false;
  view.mode = "edit"; view.page = "tab"; view.tab = "Setup"; view.target = 0; view.only = false;
  drawSide = pageDrawSide;
  pageDrawSide();
  const sqBtn = $("edit-menus").querySelector('button[data-menu="S&Q"]');
  out.sqText = sqBtn && sqBtn.textContent;
  sqBtn.click();
  out.sqPickedMenu = view.menu;

  view.mode = "compare";
  cmp.cols = [["a", 0], ["b", 0]];
  api = async () => ({
    cols: [{ src: "a", section: 0, mode: null, name: "A Live", editable: true }, { src: "b", section: 0, mode: null, name: "B Live", editable: true }],
    sections: [[0, "Live", "Live settings"]],
    all_sections: [[0, "Live", "Live settings"]],
    section_groups: [],
    modes: [],
    dial: [],
    entries: [{ key: "all", name: "All settings", count: 0, differ: 0 }],
    entry: "all",
    total: 0, shown: 0, diffs: 0, counts: [0, 0], rows: [],
  });
  pageRender();
  await drawContent(contentKey());

  let saveAllCalls = 0;
  cmpSaveAll = async () => { saveAllCalls += 1; };
  if (document.activeElement && document.activeElement.blur) document.activeElement.blur();
  shortcut({ ctrlKey: true, metaKey: false, altKey: true, shiftKey: false, key: "s", preventDefault() {} });
  out.saveAllCalls = saveAllCalls;

  // Edit view: Setup > Operation Customize with 2 Custom Key sections (Still + Movie)
  view.mode = "edit"; view.page = "tab"; view.tab = "Setup"; view.target = 0; view.only = false;
  xp.rowFolds.clear(); xp.ckCrossMode.clear(); xp.ckCrossDiffOnly.clear(); xp.ckSurface.clear();
  const bigOpts = Array.from({ length: 30 }, (_, i) => [i, i < 10 ? `Focus Option ${i}` : `ISO Option ${i}`, true, null]);
  const bigCats = [
    { name: "Focus", color: "#58a6ff", values: bigOpts.slice(0, 10).map((o) => o[0]) },
    { name: "Exposure", color: "#d29922", values: bigOpts.slice(10, 30).map((o) => o[0]) },
  ];
  const ctrls = [
    ["c1", "Custom Button 1", 1, 1],
    ["c3", "Custom Button 3", 2, 2],
    ["afon", "AF-ON Button", 3, 15],
    ["center", "Center Button", 4, 4],
    ["left", "Left Button", 5, 5],
    ["lens", "Focus Hold Button", 6, null],
    ["front", "Front Dial", 7, 7],
  ];
  const rows = [];
  const layout = [
    { head: "Custom Key/Dial Set. (Still)", depth: 0, path: ["Custom Key/Dial Set."], at: [5] },
  ];
  for (const [slug, label, vStill] of ctrls) {
    const k = `k:still_${slug}`;
    rows.push(row(k, `Custom Key (Still): ${label}`, { kind: "choice", editable: true, value: vStill, options: bigOpts, categories: bigCats, label: bigOpts[vStill][1] }));
    layout.push({ key: k, depth: 1 });
  }
  layout.push({ head: "Custom Key/Dial Set. (Movie)", depth: 0, path: ["Custom Key/Dial Set."], at: [6] });
  for (const [slug, label, , vMovie] of ctrls) {
    if (vMovie == null) continue;
    const k = `k:mv_${slug}`;
    rows.push(row(k, `Custom Key (Movie): ${label}`, { kind: "choice", editable: true, value: vMovie, options: bigOpts, categories: bigCats, label: bigOpts[vMovie][1] }));
    layout.push({ key: k, depth: 1 });
  }
  const ckMeta = [
    ["c1", "top", "C1"], ["c3", "rear", "C3"], ["afon", "rear", "AF-ON"],
    ["center", "dpad", "Center"], ["left", "dpad", "Left"], ["lens", "lens", "Focus Hold"], ["front", "dials", "Front Dial"],
  ];
  const opGrp = {
    name: "Operation Customize", color: "#888", clean_mode: true,
    ui: {
      panels: [
        { kind: "custom_keys", heading: ["Custom Key/Dial Set. (Still)"], display_label: "Still", controls: ckMeta.map(([sl, sf, lbl]) => ({ key: `k:still_${sl}`, surface: sf, short_label: lbl })) },
        { kind: "custom_keys", heading: ["Custom Key/Dial Set. (Movie)"], display_label: "Movie", controls: ckMeta.filter(([sl]) => sl !== "lens").map(([sl, sf, lbl]) => ({ key: `k:mv_${sl}`, surface: sf, short_label: lbl })) },
      ],
    },
    rows, layout,
  };
  $("content").replaceChildren(...drawTab([opGrp], { places: true, flat: false }));
  const grpEl = $("content").querySelector("details.grp");
  grpEl.open = true;
  grpEl.dispatchEvent({ type: "toggle" });

  out.modeButtons = $("content").querySelectorAll(".ck-mode-bar button.sel").map((b) => b.textContent);
  $("content").querySelectorAll(".ck-mode-bar button.sel")[1].click();
  out.headers = $("content").querySelectorAll("table.ck-matrix thead th").map((th) => th.textContent);
  out.allRowsCount = $("content").querySelectorAll("table.ck-matrix tbody tr").length;
  out.diffRowCount = $("content").querySelectorAll("table.ck-matrix tbody tr.diff").length;
  out.hasDashForAbsent = $("content").querySelectorAll("table.ck-matrix tbody td").some((td) => td.textContent === "—");

  const lensPill = $("content").querySelectorAll(".ck-cross-tools button.sel").find((b) => b.textContent.startsWith("Lens"));
  lensPill.click();
  out.lensFilterCount = $("content").querySelectorAll("table.ck-matrix tbody tr").length;
  $("content").querySelectorAll(".ck-cross-tools button.sel")[0].click();

  const diffBox = $("content").querySelector('.ck-cross-tools input[type="checkbox"]');
  diffBox.checked = true;
  diffBox.dispatchEvent({ type: "change" });
  out.diffOnlyCount = $("content").querySelectorAll("table.ck-matrix tbody tr").length;

  sent.length = 0;
  $("content").querySelector("table.ck-matrix tbody tr.diff button.ck-cell").click();
  const picker = document.querySelector(".func-picker");
  out.pickerOpened = !!picker;
  if (picker) picker.querySelector(".fp-opt").click();
  await tick();
  out.sentSet = sent.some(([u]) => u === "set");

  console.log(JSON.stringify(out));
})();
""")
    assert got["sqText"] == "S&Q / Time-lapse"
    assert got["sqPickedMenu"] == "S&Q"
    assert got["saveAllCalls"] == 1
    assert got["modeButtons"] == ["By section", "Compare across modes (1 differ)"]
    assert got["headers"] == ["Control", "Surface", "Still", "Movie"]
    assert got["allRowsCount"] == 7
    assert got["diffRowCount"] == 1
    assert got["hasDashForAbsent"] is True
    assert got["lensFilterCount"] == 1
    assert got["diffOnlyCount"] == 1
    assert got["pickerOpened"] is True and got["sentSet"] is True


@needs_node
def test_strips_and_fn_grid_keyboard_navigation(tmp_path):
    """WAI-ARIA roving toolbar navigation on Fn set, Custom Key Surface, View, and CrossFilter strips plus 2D FnMenu tile arrows."""
    got = run(tmp_path, """
  const bigOpts = Array.from({ length: 30 }, (_, i) => [i, `Func ${i}`, true, null]);
  const bigCats = [{ name: "Focus", color: "#58a6ff", values: bigOpts.map((o) => o[0]) }];
  const fnRows = [];
  const fnLayout = [{ head: "Fn Menu Settings", depth: 0, path: ["Fn Menu Settings"], at: [1] }];
  for (const [pfx, base] of [["Fn Menu (Still)", 0], ["Fn Menu (Movie)", 12]]) {
    for (let i = 1; i <= 6; i++) {
      const ku = `k:${pfx}_u${i}`;
      fnRows.push(row(ku, `${pfx}: Upper ${i}`, { kind: "choice", editable: true, value: base + i, options: bigOpts, label: `Func ${base + i}` }));
      fnLayout.push({ key: ku, depth: 1 });
      const kl = `k:${pfx}_l${i}`;
      fnRows.push(row(kl, `${pfx}: Lower ${i}`, { kind: "choice", editable: true, value: base + i + 6, options: bigOpts, label: `Func ${base + i + 6}` }));
      fnLayout.push({ key: kl, depth: 1 });
    }
  }

  const ckCtrls = [
    ["c1", "Custom Button 1", 1, 1],
    ["c3", "Custom Button 3", 2, 2],
    ["afon", "AF-ON Button", 3, 15],
    ["center", "Center Button", 4, 4],
    ["left", "Left Button", 5, 5],
    ["lens", "Focus Hold Button", 6, null],
    ["front", "Front Dial", 7, 7],
  ];
  const ckRows = [];
  const ckLayout = [{ head: "Custom Key/Dial Set. (Still)", depth: 0, path: ["Custom Key/Dial Set."], at: [5] }];
  for (const [slug, label, vStill] of ckCtrls) {
    const k = `k:s_${slug}`;
    ckRows.push(row(k, `Custom Key (Still): ${label}`, { kind: "choice", editable: true, value: vStill, options: bigOpts, categories: bigCats, label: bigOpts[vStill][1] }));
    ckLayout.push({ key: k, depth: 1 });
  }
  ckLayout.push({ head: "Custom Key/Dial Set. (Movie)", depth: 0, path: ["Custom Key/Dial Set."], at: [6] });
  for (const [slug, label, , vMovie] of ckCtrls) {
    if (vMovie == null) continue;
    const k = `k:m_${slug}`;
    ckRows.push(row(k, `Custom Key (Movie): ${label}`, { kind: "choice", editable: true, value: vMovie, options: bigOpts, categories: bigCats, label: bigOpts[vMovie][1] }));
    ckLayout.push({ key: k, depth: 1 });
  }

  state = { ...state, rev: 1, file: { editable: true }, prefs: {}, targets: [[0, "Live"]], menu: "Still" };
  view.mode = "edit"; view.page = "tab"; view.tab = "Setup"; view.target = 0; view.only = false;
  xp.rowFolds.clear(); xp.fnTab.clear(); xp.ckSurface.clear(); xp.ckCrossMode.clear(); xp.ckCrossDiffOnly.clear();

  const fnGrp = {
    name: "Fn Menu", color: "#888", clean_mode: true,
    ui: {
      panels: [{
        kind: "fn_menu",
        heading: ["Fn Menu Settings"],
        fn_groups: ["Fn Menu (Still)", "Fn Menu (Movie)"].map((pfx) => ({
          label: pfx,
          short_label: pfx.includes("Movie") ? "Movie" : "Still",
          upper: [1, 2, 3, 4, 5, 6].map((i) => `k:${pfx}_u${i}`),
          lower: [1, 2, 3, 4, 5, 6].map((i) => `k:${pfx}_l${i}`),
        })),
      }],
    },
    rows: fnRows, layout: fnLayout,
  };
  const ckMeta = [
    ["c1", "top", "C1"], ["c3", "rear", "C3"], ["afon", "rear", "AF-ON"],
    ["center", "dpad", "Center"], ["left", "dpad", "Left"], ["lens", "lens", "Focus Hold"], ["front", "dials", "Front Dial"],
  ];
  const opGrp = {
    name: "Operation Customize", color: "#888", clean_mode: true,
    ui: {
      panels: [
        { kind: "custom_keys", heading: ["Custom Key/Dial Set. (Still)"], display_label: "Still", controls: ckMeta.map(([sl, sf, lbl]) => ({ key: `k:s_${sl}`, surface: sf, short_label: lbl })) },
        { kind: "custom_keys", heading: ["Custom Key/Dial Set. (Movie)"], display_label: "Movie", controls: ckMeta.filter(([sl]) => sl !== "lens").map(([sl, sf, lbl]) => ({ key: `k:m_${sl}`, surface: sf, short_label: lbl })) },
      ],
    },
    rows: ckRows, layout: ckLayout,
  };
  $("content").replaceChildren(...drawTab([fnGrp, opGrp], { places: true, flat: false }));
  const details = $("content").querySelectorAll("details.grp");
  details.forEach((d) => { d.open = true; d.dispatchEvent({ type: "toggle" }); });

  const key = (el, k) => el.dispatchEvent({ type: "keydown", key: k, preventDefault() {} });

  // 1. Fn set strip roving toolbar
  const fnTabBar = $("content").querySelector(".fn-tabs");
  const fnBtns = fnTabBar.querySelectorAll("button.sel");
  const out = {
    fnRole: fnTabBar.getAttribute("role"),
    fnInitTabs: fnBtns.map((b) => b.getAttribute("tabindex")),
  };
  fnBtns[0].focus();
  key(fnBtns[0], "ArrowRight");
  out.fnRightActive = document.activeElement === fnBtns[1];
  out.fnRightOn = fnBtns.map((b) => b.classList.contains("on"));
  out.fnRightTabs = fnBtns.map((b) => b.getAttribute("tabindex"));
  key(fnBtns[1], "ArrowLeft");
  out.fnLeftOn = fnBtns[0].classList.contains("on") && document.activeElement === fnBtns[0];
  key(fnBtns[0], "End");
  out.fnEndOn = fnBtns[1].classList.contains("on") && document.activeElement === fnBtns[1];
  key(fnBtns[1], "Home");
  out.fnHomeOn = fnBtns[0].classList.contains("on") && document.activeElement === fnBtns[0];

  // 2. 2D .fn-grid tile arrow navigation
  const tiles = $("content").querySelectorAll(".fn-grid button.fn-tile");
  tiles[0].focus();
  key(tiles[0], "ArrowRight");
  out.tileRight = document.activeElement === tiles[1] && tiles[1].getAttribute("tabindex") === "0";
  key(tiles[1], "ArrowDown");
  out.tileDownRow = document.activeElement.dataset.row;
  out.tileDownSlot = document.activeElement.dataset.slot;
  key(document.activeElement, "ArrowUp");
  out.tileUpRow = document.activeElement.dataset.row;
  out.tileUpSlot = document.activeElement.dataset.slot;
  key(document.activeElement, "End");
  out.tileEnd = document.activeElement === tiles[tiles.length - 1];
  key(document.activeElement, "Home");
  out.tileHome = document.activeElement === tiles[0];

  // 3. Custom Key Surface strip live filter + roving tabindex
  const surfBar = $("content").querySelector(".ck-surfaces");
  const surfBtns = surfBar.querySelectorAll("button.sel");
  out.surfRole = surfBar.getAttribute("role");
  const rowsBefore = $("content").querySelectorAll(".ck-list-row").length;
  surfBtns[0].focus();
  key(surfBtns[0], "ArrowRight");
  out.surfRightOn = document.activeElement === surfBtns[1] && surfBtns[1].classList.contains("on");
  const rowsTop = $("content").querySelectorAll(".ck-list-row").length;
  key(surfBtns[1], "ArrowRight");
  const rowsRear = $("content").querySelectorAll(".ck-list-row").length;
  out.surfFiltered = rowsTop < rowsBefore && rowsRear < rowsBefore;
  key(surfBtns[2], "Home");
  out.surfHomeRows = $("content").querySelectorAll(".ck-list-row").length === rowsBefore;

  // 4. Compare across modes View + CrossFilter focus preservation
  const modeBtns0 = $("content").querySelectorAll(".ck-mode-bar button.sel");
  modeBtns0[0].focus();
  key(modeBtns0[0], "ArrowRight");
  const modeBtns1 = $("content").querySelectorAll(".ck-mode-bar button.sel");
  out.crossFocusKept = document.activeElement === modeBtns1[1] && modeBtns1[1].classList.contains("on");

  const crossCtrls = $("content").querySelectorAll('.ck-cross-tools button.sel, .ck-cross-tools input[type="checkbox"]');
  crossCtrls[0].focus();
  for (let i = 0; i < crossCtrls.length - 1; i++) {
    const curEl = document.activeElement;
    key(curEl, "ArrowRight");
  }
  const chkAfterRight = $("content").querySelector('.ck-cross-tools input[type="checkbox"]');
  out.chkFocusedWithoutToggle = document.activeElement === chkAfterRight && chkAfterRight.checked === false;
  chkAfterRight.checked = true;
  chkAfterRight.dispatchEvent({ type: "change" });
  const chkAfterChange = $("content").querySelector('.ck-cross-tools input[type="checkbox"]');
  out.chkFocusKeptAfterChange = document.activeElement === chkAfterChange && chkAfterChange.checked === true;

  console.log(JSON.stringify(out));
""")
    assert got["fnRole"] == "toolbar"
    assert got["fnInitTabs"] == ["0", "-1"]
    assert got["fnRightActive"] is True and got["fnRightOn"] == [False, True] and got["fnRightTabs"] == ["-1", "0"]
    assert got["fnLeftOn"] is True and got["fnEndOn"] is True and got["fnHomeOn"] is True
    assert got["tileRight"] is True
    assert (got["tileDownRow"], got["tileDownSlot"]) == ("1", "1")
    assert (got["tileUpRow"], got["tileUpSlot"]) == ("0", "1")
    assert got["tileEnd"] is True and got["tileHome"] is True
    assert got["surfRole"] == "toolbar" and got["surfRightOn"] is True
    assert got["surfFiltered"] is True and got["surfHomeRows"] is True
    assert got["crossFocusKept"] is True
    assert got["chkFocusedWithoutToggle"] is True and got["chkFocusKeptAfterChange"] is True


@needs_node
def test_settings_reset_display_defaults(tmp_path):
    """Settings -> Appearance -> Reset to defaults clears browser display/layout/column-width keys,
    keeps auth session/code, confirms before acting, dispatches reset_display_prefs, and also offers
    confirmed Reset all preferences."""
    got = run(tmp_path, """
state.settings_tabs = [["🎨 Appearance", "Theme, text size..."]];
state.dirs = {}; state.recent = []; state.schemas = [];
state.prefs = { ...state.prefs, theme: "dark", zoom: 1.3, density: 2, prefs_path: "prefs.json",
  page_sets: ["show_raw", "flat_list", "show_no_record"], desktop: [] };
xp.settingsTab = 0;
xp.folds.add("step_1");

localStorage.setItem("camset_theme", "dracula");
localStorage.setItem("camset_font_scale", "1.30");
localStorage.setItem("camset_density", "2");
localStorage.setItem("camset_drill_split", "260");
localStorage.setItem("camset_cw_cmp", "[120,240]");
localStorage.setItem("camset_cw_edits", "[100,150]");
localStorage.setItem("camset_session", "tok123");
localStorage.setItem("camset_code", "abc999");

drawSettings();
const resetBtn = () => $("settings").querySelectorAll("button").find((b) => b.textContent === "Reset display & layout defaults…");
const allBtn = () => $("settings").querySelectorAll("button").find((b) => b.textContent === "Reset all preferences…");
const out = {
  initialEnabled: !!resetBtn() && !resetBtn().disabled,
  allEnabled: !!allBtn() && !allBtn().disabled,
};

// Cancel leaves storage and sent actions intact
resetBtn().click();
const cancelBtn = $("settings").querySelectorAll("button").find((b) => b.textContent === "Cancel");
const confirmBeforeCancel = $("settings").querySelectorAll("button").find((b) => b.textContent === "Confirm reset");
out.askVisible = !!cancelBtn && !!confirmBeforeCancel;
cancelBtn.click();
out.afterCancel = {
  theme: localStorage.getItem("camset_theme"),
  scale: localStorage.getItem("camset_font_scale"),
  cw: localStorage.getItem("camset_cw_cmp"),
  sent: sent.length,
};

// Confirm resets display/layout localStorage, keeps session/code, and posts reset_display_prefs
resetBtn().click();
$("settings").querySelectorAll("button").find((b) => b.textContent === "Confirm reset").click();
out.afterConfirm = {
  theme: localStorage.getItem("camset_theme"),
  scale: localStorage.getItem("camset_font_scale"),
  density: localStorage.getItem("camset_density"),
  split: localStorage.getItem("camset_drill_split"),
  cwCmp: localStorage.getItem("camset_cw_cmp"),
  cwEdits: localStorage.getItem("camset_cw_edits"),
  session: localStorage.getItem("camset_session"),
  code: localStorage.getItem("camset_code"),
  foldsSize: xp.folds.size,
  askOpen: xp.settingsResetAsk,
  sent: [...sent],
};

// Confirm Reset all preferences dispatches reset_all_prefs
allBtn().click();
$("settings").querySelectorAll("button").find((b) => b.textContent === "Confirm reset all").click();
out.afterResetAll = [...sent];
console.log(JSON.stringify(out));
""")
    assert got["initialEnabled"] is True and got["allEnabled"] is True
    assert got["askVisible"] is True
    assert got["afterCancel"] == {"theme": "dracula", "scale": "1.30", "cw": "[120,240]", "sent": 0}
    assert got["afterConfirm"] == {
        "theme": "system",
        "scale": "1.00",
        "density": "1",
        "split": None,
        "cwCmp": None,
        "cwEdits": None,
        "session": "tok123",
        "code": "abc999",
        "foldsSize": 0,
        "askOpen": False,
        "sent": [["reset_display_prefs", {}]],
    }
    assert got["afterResetAll"] == [["reset_display_prefs", {}], ["reset_all_prefs", {}]]


@needs_node
def test_compare_omits_bottom_selected_row_dock_and_shows_help_on_hover(tmp_path):
    """Compare omits the bottom Selected row text-copy box and includes setting help in the row name tooltip."""
    got = run(tmp_path, """
view.mode = "compare";
cmp.cols = [["a", 0], ["b", 0]];
cmp.last = {
  cols: [{ src: "a", section: 0, name: "File A", editable: true }, { src: "b", section: 0, name: "File B", editable: false }],
  sections: [],
  counts: [0, 1],
  entries: [],
  files: { a: "A.DAT", b: "B.DAT" },
  rows: [{
    tab: "Shoot", group: "Exposure", color: "#123456", key: "k:iso", name: "ISO",
    where: "Exposure › ISO", help: "Adjusts sensor sensitivity.",
    differs: true, mark: "differs", arrows: [[false, false]],
    cells: [{ text: "Auto", editable: true }, { text: "100", editable: false }],
  }],
};
$("content").replaceChildren(...drawCompare());
const detail = $("content").querySelector("#cmp-detail");
const nameSpan = $("content").querySelector("tbody td.cmp-name > span");
const title = nameSpan ? nameSpan.getAttribute("title") : "";
console.log(JSON.stringify({ hasDetail: !!detail, hasSelectedText: ($("content").textContent || "").includes("Selected row"), title }));
""")
    assert got["hasDetail"] is False and got["hasSelectedText"] is False
    assert "Adjusts sensor sensitivity." in got["title"] and "Exposure › ISO" in got["title"]


@needs_node
def test_edit_all_settings_sidebar_tabs_fold_and_filter(tmp_path):
    """Web Edit mode omits All settings from Menu sidebar (kept in Compare), while the All settings renderer
    still shows collapsible colored tab sections + groups, supports foldAll(true/false), and filters with Only edited."""
    got = run(tmp_path, """
drawSide = pageDrawSide;
state = {
  rev: 1,
  file: { editable: true },
  prefs: {},
  targets: [[0, "Live"]],
  memories: "Memories 1, 2, 3",
  all_settings: { count: 3, edited: 1 },
  tabs: ["Shoot", "Setup"],
  tab_info: [
    { name: "Shoot", color: "#c0392b", count: 2, edited: 1 },
    { name: "Setup", color: "#2980b9", count: 1, edited: 0 },
  ],
  routes: {},
  row_hovers: {},
  menus: [],
};
api = async (name, body) => {
  sent.push([name, body]);
  if (name === "all_settings") {
    return {
      editable: true,
      places: true,
      flat: false,
      groups: [
        { name: "Quality", menu_tab: "Shoot", tab: "Shoot", tab_color: "#c0392b", color: "#c0392b", rows: [row("k:raw", "File Format"), row("k:iso", "ISO", { changed: true, original: "Auto" })] },
        { name: "Display", menu_tab: "Setup", tab: "Setup", tab_color: "#2980b9", color: "#2980b9", rows: [row("k:disp", "Monitor Brightness")] },
      ],
    };
  }
  return {};
};
(async () => {
  drawSide();
  const sideBtns = [...$("side").querySelectorAll(".mi button")].map((b) => [b.dataset.ctl, b.textContent]);
  view.page = "all";
  await drawContent(contentKey());
  const tabs = [...$("content").querySelectorAll("details.all-tab")].map((d) => ({ tab: d.dataset.tab, open: d.open, text: d.querySelector(":scope > summary").textContent }));
  const groups = [...$("content").querySelectorAll("details.grp")].map((d) => ({ grp: d.dataset.group, open: d.open }));
  foldAll(true);
  const afterCollapse = { tabsOpen: [...$("content").querySelectorAll("details.all-tab")].map((d) => d.open), groupsOpen: [...$("content").querySelectorAll("details.grp")].map((d) => d.open) };
  foldAll(false);
  const afterExpand = { tabsOpen: [...$("content").querySelectorAll("details.all-tab")].map((d) => d.open), groupsOpen: [...$("content").querySelectorAll("details.grp")].map((d) => d.open) };
  view.only = true;
  await drawContent(contentKey());
  const onlyTabs = [...$("content").querySelectorAll("details.all-tab")].map((d) => d.dataset.tab);
  console.log(JSON.stringify({ firstCtl: sideBtns[0], allCtlIndex: sideBtns.findIndex(([c]) => c === "page:all"), memoriesCtlIndex: sideBtns.findIndex(([c]) => c === "page:memories"), mainCtlIndex: sideBtns.findIndex(([c]) => c === "page:main"), allBtnText: sideBtns.find(([c]) => c === "page:all")?.[1] ?? null,
    apiCalled: sent.filter(([n]) => n === "all_settings").length, tabs, groups, afterCollapse, afterExpand, onlyTabs }));
})();
""")
    assert got["mainCtlIndex"] == 0 and got["allCtlIndex"] == -1 and got["memoriesCtlIndex"] > 0
    assert got["allBtnText"] is None
    assert got["apiCalled"] >= 1
    assert [t["tab"] for t in got["tabs"]] == ["Shoot", "Setup"]
    assert got["tabs"][0]["text"] == "Shoot  (2)1" and got["tabs"][1]["text"] == "Setup  (1)"
    assert got["groups"] == [{"grp": "Quality", "open": True}, {"grp": "Display", "open": True}]
    assert got["afterCollapse"] == {"tabsOpen": [False, False], "groupsOpen": [False, False]}
    assert got["afterExpand"] == {"tabsOpen": [True, True], "groupsOpen": [True, True]}
    assert got["onlyTabs"] == ["Shoot"]


@needs_node
def test_missing_main_sets_hides_main_sidebar_and_redirects(tmp_path):
    """Bodies without camera.main_tiles (such as ILCE-7M5) send main_sets: [], so Web Edit hides Main from the
    sidebar and keepViewValid redirects view.page = 'main' to the first tab (or 'all' when no tabs exist)."""
    got = run(tmp_path, """
drawSide = pageDrawSide;
state = {
  rev: 1,
  file: { editable: true },
  prefs: {},
  targets: [[0, "Live"]],
  all_settings: { count: 2, edited: 0 },
  main_sets: [],
  tabs: ["Shoot", "Setup"],
  tab_info: [{ name: "Shoot", color: "#c0392b", count: 2, edited: 0 }],
  routes: {},
  row_hovers: {},
  menus: [],
};
view.page = "main";
keepViewValid(state);
const pageAfterTab = view.page, tabAfter = view.tab;
drawSide();
const sideWithEmptyMainSets = [...$("side").querySelectorAll(".mi button")].map((b) => b.dataset.ctl);

state.tabs = [];
state.tab_info = [];
view.page = "main";
keepViewValid(state);
const pageWithNoTabs = view.page;

console.log(JSON.stringify({ pageAfterTab, tabAfter, pageWithNoTabs, sideWithEmptyMainSets }));
""")
    assert got["pageAfterTab"] == "tab" and got["tabAfter"] == "Shoot"
    assert got["pageWithNoTabs"] == "all"
    assert "page:main" not in got["sideWithEmptyMainSets"]
    assert "page:all" not in got["sideWithEmptyMainSets"]
    assert got["sideWithEmptyMainSets"][:1] == ["tab:Shoot"]


@needs_node
def test_activate_uses_off_button_toast_and_forwards_compare_col(tmp_path):
    """Disabled Activate stays focusable via offButton and shows its reason toast on click, while Compare-cell
    Activate and share_switch forward `src` and `col`."""
    got = run(tmp_path, MENUS + """
act = pageAct;
state.menu = "S&Q";
view.menu = "S&Q";
view.target = 0;
const toasts = [];
toast = (m) => toasts.push(m);
replies.activate = () => ({ row: row("k:zr", "Zoom Range"), rows: [], rev: "r2", message: "done" });
replies.set = () => ({ row: row("k:pp", "Picture Profile"), rows: [], rev: "r3", message: "done" });
const settle = async () => { for (let i = 0; i < 6; i++) await tick(); };

const blocked = drawRow(row("k:blk", "Zoom Range", {
  inactive: { text: "Greyed out.", unlock: "Activate (set Blocker to On)", unlock_why: "View only outside Expert mode", menu: "S&Q", clause: 0 },
}));
const blockedBtn = blocked.querySelector(".under button");
blockedBtn.click();

const cmpCell = drawRow(row("k:cmp", "Zoom Range", {
  col: ["b", 2, null],
  inactive: { text: "Greyed out.", unlock: "Activate (set S&Q Frame Rate to 60fps)", menu: "S&Q", clause: 0 },
  share_switch: { key: "global:0x0188", name: "Different Set", separate: false, separate_val: 1, shared_val: 0, now_label: "Not ticked", next_label: "Ticked", editable: true },
}));
const cmpActBtn = cmpCell.querySelector(".under button");
const cmpSwBox = cmpCell.querySelector(".share-toggle input");

(async () => {
  cmpActBtn.click();
  await settle();
  cmpSwBox.checked = true;
  cmpSwBox.dispatchEvent({ type: "change" });
  await settle();
  console.log(JSON.stringify({
    ariaDisabled: blockedBtn.getAttribute("aria-disabled"),
    nativeDisabled: !!blockedBtn.disabled,
    toasts,
    actSent: sentTo("activate"),
    setSent: sentTo("set"),
  }));
})();
""")
    assert got["ariaDisabled"] == "true" and got["nativeDisabled"] is False
    assert got["toasts"] == ["View only outside Expert mode"]
    assert got["actSent"] == [{"target": 2, "key": "k:cmp", "src": "b", "col": ["b", 2, None], "menu": "S&Q", "clause": 0}]
    assert got["setSent"] == [{"target": 2, "menu": "S&Q", "key": "global:0x0188", "src": "b", "col": ["b", 2, None], "value": 1}]


@needs_node
def test_wave1_compare_subs_patchrows_ck_matrix_and_setsetting_guards(tmp_path):
    """Findings 11-12: subs inherit r.col & suppress Edit-only details; patchRows skips non-.row nodes;
    ck-cell implements _patchRow; setSetting skips drawn fast-forward on drill/matrix containers."""
    got = run(tmp_path, MENUS + """
const sentCalls = [];
act = async (what, body) => {
  sentCalls.push([what, body]);
  return { rev: "r2", rows: [row("k:sub", "Sub", { kind: "choice", value: 2, label: "two", options: [[1, "one", true, null], [2, "two", true, null]] })] };
};
const owner = row("k:own", "Owner", {
  col: ["b", 0, null],
  mymenu_on: true,
  open: { where: "Shooting", open_tab: "Shoot", open_group: "Drive" },
  pages: [{ option: "one", open_tab: "Shoot", group: "G", words: "Open page", count: 2 }],
  beside: { open_tab: "Shoot", open_group: "G", name: "X", option: "Y" },
  record_hex: "0x0100",
  kind: "choice", value: 1, label: "one", options: [[1, "one", true, null]],
  subs: { options: ["one"], now: "one", edited: 0, rows: [row("k:sub", "Sub", { option: "one", kind: "choice", value: 1, options: [[1, "one", true, null], [2, "two", true, null]] })] },
});
xp.detail.add("k:own");
const cmpRowEl = drawRow(owner);
const subSel = cmpRowEl.querySelector(".subs select");
const subOpt = cmpRowEl.querySelector(".subs .row");
let ctxFired = false;
cmpRowEl.querySelector(".name").dispatchEvent({ type: "contextmenu", preventDefault() { ctxFired = true; } });
const hasOpenLink = !!cmpRowEl.querySelector("[data-open]");
const hasPagesDiv = !!cmpRowEl.querySelector(".pages");
const hasMyMenuMeta = cmpRowEl.querySelectorAll("button").some((b) => b.textContent.includes("My Menu"));
const subCol = subOpt && subOpt._row && subOpt._row.col;

// patchRows must not replace a non-.row <tr data-key> with <div class="row">
const tr = el("tr", { "data-key": "k:own" }, el("td", {}, "orig"));
$("content").replaceChildren(el("table", {}, el("tbody", {}, tr)), el("div", { class: "page-drill-wrap" }));
patchRows([row("k:own", "Owner", { label: "two" })], "k:own");
const trPreserved = $("content").querySelector("table tr") === tr && tr.tagName === "TR";

// ck-cell _patchRow updates text, title, disabled, class, and active closure
let pickedRow = null;
openRowChoiceOrPicker = (r) => { pickedRow = r; };
const mkMat = drawTab([{ name: "G", color: "#000", rows: [], layout: [] }], { groups: [] });
// Directly test ck-cell inside extractable custom key matrix via page_script DOM helpers:
const ckGroup = {
  name: "CK", color: "#000",
  layout: [{ head: "Dial", count: 1 }, { key: "k:c1", row: ["Rear Dial 1", "Custom"], row_at: [1], row_mode: "Still" }],
  rows: [row("k:c1", "Custom Key (Rear1)", { kind: "choice", value: 1, label: "AF", options: [[1, "AF", true, null], [2, "ISO", true, null]] })],
};
const tabNodes = drawTab([ckGroup], { groups: [ckGroup] });
$("content").replaceChildren(...tabNodes);
drawn = "r1|tab:Shoot";
shownPage = { name: "tab", data: { groups: [ckGroup] } };
// Simulate setSetting while .page-drill-wrap is present -> drawn must NOT advance to r2
$("content").append(el("div", { class: "page-drill-wrap" }));
pageAct;
const rDrill = row("k:sub", "Sub", { kind: "shown", sub_kind: "option", value: 1 });
(async () => {
  await setSetting(rDrill, { value: 2 });
  console.log(JSON.stringify({ subCol, hasOpenLink, hasPagesDiv, hasMyMenuMeta, ctxFired, trPreserved, drawnAfterDrill: drawn }));
})();
""")
    assert got["subCol"] == ["b", 0, None]
    assert got["hasOpenLink"] is False and got["hasPagesDiv"] is False and got["hasMyMenuMeta"] is False and got["ctxFired"] is False
    assert got["trPreserved"] is True
    assert got["drawnAfterDrill"] == "r1|tab:Shoot"


@needs_node
def test_wave1_picker_lifecycle_cmpsync_toolbar_and_keyboard(tmp_path):
    """Findings 13-15: pointerdown/Escape precedence for child popups over cmp.pick, stale seq drop,
    cell focus restoration by data-cell-key/data-col, cmpSync opened-id disambiguation, cmpOpenInEdit
    src==='a' + keepViewValid n_sections, toolbar without File A, and func-picker/#mymenu arrows."""
    got = run(tmp_path, """
// 1. cmpSync with two files both named CAMSET01.DAT but different opened IDs must NOT mark swapped
cmp.files = null; cmp.cols = null;
state = {
  ...state,
  file: { name: "CAMSET01.DAT", opened: 101, editable: true },
  compare: { b: { name: "CAMSET01.DAT", opened: 202, editable: true }, base: null, cols: [["a", 0], ["b", 0]] },
  n_sections: 6,
};
cmpSync(state);
cmp.cols = [["a", 0], ["b", 0]];
state.compare.b = { name: "CAMSET01.DAT", opened: 202, editable: true };
cmpSync(state);
const colsSameName = cmp.cols.slice();

// 2. cmpOpenInEdit checks c.src === "a", forwards open_sub, and keeps view.target < n_sections
cmp.last = { cols: [{ src: "a", editable: true, section: 0 }, { src: "b", editable: true, section: 4 }, { src: "a", editable: false, section: 4 }], rows: [] };
state.targets = [[0, "Live", true]];
(async () => {
  let openedArg = null;
  openSetting = async (s) => { openedArg = s; };
  await cmpOpenInEdit({
    key: "k:m4", tab: "Shoot", group: "G", open_tab: "Shoot", open_group: "G",
    open_sub: { kind: "option", group: "G", owner_key: "k:pp", owner_name: "PP", option: "PP1" },
    in_sets: true, cells: [{ edited: false }, { edited: true }, { edited: false }],
  }, 4, null);
  const targetBeforeValidate = view.target;
  keepViewValid({ ...state, tabs: ["Shoot"], targets: [[0, "Live", true]], n_sections: 6 });
  const targetAfterValidate = view.target;

  // 3. Toolbar & cmpKey with File A closed and File B open in compare
  state.file = null;
  state.compare = { b: { name: "B.DAT", opened: 3, editable: true, changes: 2, can_save: true } };
  state.link = { text: "USB", state: "idle", up: null };
  state.tabs = ["Shoot"];
  state.edits = 0; state.edits_b = 2; state.total_edits = 2; state.history = true;
  view.mode = "compare"; cmp.records = false;
  document.body.focus();
  pageRender();
  drawMore(state, null);
  const histHidden = $("b-history").hidden;
  const histText = $("b-history").textContent;
  const dlDisabled = $("b-download").classList.contains("off");
  const keyHandled = cmpKey({ key: "F3", shiftKey: false, ctrlKey: false, metaKey: false, altKey: false, defaultPrevented: false, preventDefault() { this.defaultPrevented = true; } });
  // Fix up document.activeElement cleanly before next test
  const dlCalls = [];
  api = async (name, body) => {
    dlCalls.push([name, body]);
    return { headers: { get: () => 'attachment; filename="B.DAT"' }, blob: async () => new Blob(["x"]) };
  };
  await cmpSaveAll();

  // 4. cmpPickRefresh seq drop, Escape closing func-picker without closing cmp.pick, and data-cell-key focus recovery
  state.file = { name: "A.DAT", opened: 1, editable: true };
  const row0 = { key: "k:g", name: "Gamma", cells: [{ editable: true, stored: true, text: "v1", key: "k:g_cell" }], arrows: [] };
  const j0 = { cols: [{ src: "a", section: 0, name: "A Live", editable: true }], rows: [row0] };
  const tr0 = cmpRow(j0, row0, 0);
  const td0 = tr0.querySelector("td.cmp-v");
  $("content").replaceChildren(el("table", {}, el("tbody", {}, tr0)));
  let resolveOld;
  let callN = 0;
  api = async (name, body) => {
    callN++;
    if (callN === 1) return await new Promise((res) => { resolveOld = res; });
    return { row: row("k:g_cell", "Gamma", { kind: "choice", value: 2, categories: [{ name: "C1", color: "#111", values: [1] }, { name: "C2", color: "#222", values: [2] }], options: [[1, "One", true, null], [2, "Two", true, null]] }) };
  };
  viaKeys(); td0.focus();
  const p1 = cmpPick(j0, row0, 0, td0);
  await cmpPickRefresh();
  resolveOld({ row: row("k:g_cell", "Gamma", { kind: "choice", value: 1, label: "STALE", options: [[1, "STALE", true, null]] }) });
  await tick();
  const staleIgnored = !cmp.pick.box.textContent.includes("STALE");

  // Pointerdown inside .func-picker does not close cmp.pick, and Escape closes .func-picker first
  const fpTrigger = cmp.pick.box.querySelector(".fp-browse-btn");
  if (fpTrigger) fpTrigger.click();
  const fpInside = !!document.querySelector(".func-picker");
  const fpOptsBefore = [...document.querySelectorAll(".func-picker .fp-opt")];
  for (const f of document.listeners.keydown) f({ key: "ArrowDown", defaultPrevented: false, preventDefault() { this.defaultPrevented = true; }, stopPropagation() {} });
  const fpFocusedOpt = document.activeElement && document.activeElement.classList.contains("fp-opt");
  for (const f of document.listeners.pointerdown) f({ target: document.querySelector(".func-picker") });
  const pickKeptAfterFpDown = !!cmp.pick;
  for (const f of document.listeners.keydown) f({ key: "Escape", defaultPrevented: false, preventDefault() { this.defaultPrevented = true; }, stopPropagation() {} });
  const pickKeptAfterFpEsc = !!cmp.pick && !document.querySelector(".func-picker");

  // Detach original td0 and draw replacement table cell -> cmpPickClose refocuses replacement td via data-cell-key/data-col
  const ctlInPick = cmp.pick.box.querySelector('[data-ctl="value"]') || cmp.pick.box.querySelector("button");
  if (ctlInPick) ctlInPick.focus();
  const tr1 = cmpRow(j0, row0, 0);
  const td1 = tr1.querySelector("td.cmp-v");
  $("content").replaceChildren(el("table", {}, el("tbody", {}, tr1)));
  cmpPickClose();
  const refocusedReplacement = document.activeElement === td1;

  console.log(JSON.stringify({
    colsSameName, targetBeforeValidate, targetAfterValidate, openedSub: openedArg.open_sub.option,
    histHidden, histText, dlDisabled, keyHandled, dlCalls,
    staleIgnored, fpInside, fpFocusedOpt, fpOptsLen: fpOptsBefore.length,
    pickKeptAfterFpDown, pickKeptAfterFpEsc, refocusedReplacement,
  }));
})();
""")
    assert got["colsSameName"] == [["a", 0], ["b", 0]]
    assert got["targetBeforeValidate"] == 4 and got["targetAfterValidate"] == 4 and got["openedSub"] == "PP1"
    assert got["histHidden"] is False and "History (2)" in got["histText"]
    assert got["dlDisabled"] is False and got["keyHandled"] is True
    assert got["dlCalls"] == [["file", {"src": "b"}]]
    assert got["staleIgnored"] is True and got["fpInside"] is True and got["fpFocusedOpt"] is True and got["fpOptsLen"] == 2
    assert got["pickKeptAfterFpDown"] is True and got["pickKeptAfterFpEsc"] is True
    assert got["refocusedReplacement"] is True


@needs_node
def test_wave4_modal_focus_503_offline_and_compare_b_presets(tmp_path):
    """Modal close restores opener focus after clearing inertness, 503 respects json.closed,
    File-B-only Compare presets target 'b' without 'A vs B', and view.q does not hijack Compare mode."""
    got = run(tmp_path, """
(async () => {
  $("login").hidden = true;
  $("app").hidden = false;

  // 1. setDialog restores focus to opener inside #app after closing modal.
  const trigger = el("button", { id: "opener-btn" }, "Open Ask");
  $("content").replaceChildren(trigger);
  trigger.focus();
  const p = ask("Confirm", "Proceed?", "Yes");
  await tick();
  const appInertDuring = $("app").inert;
  $("ask").querySelectorAll("button").find((b) => b.textContent === "Cancel").click();
  await p;
  const focusedAfterClose = document.activeElement === trigger;
  const appInertAfter = $("app").inert;

  // 2. 503 with vs without closed:true.
  const savedFetch = fetch;
  fetch = async () => ({
    status: 503, ok: false, statusText: "Service Unavailable",
    headers: { get: () => "application/json" },
    json: async () => ({ error: "Busy" }),
  });
  let transientClosed = null;
  try { await api("state", {}); } catch (e) { transientClosed = e.closed; }
  fetch = async () => ({
    status: 503, ok: false, statusText: "Service Unavailable",
    headers: { get: () => "application/json" },
    json: async () => ({ error: "Closed", closed: true }),
  });
  let shutdownClosed = null;
  try { await api("state", {}); } catch (e) { shutdownClosed = e.closed; }
  fetch = savedFetch;

  // 3. Compare File-B-only presets and pageName with non-empty view.q.
  view.mode = "compare";
  view.page = "compare";
  view.q = "ISO";
  const pageInCmp = pageName();
  const bar = cmpPresetsBar({
    files: { a: null, b: { name: "B.DAT" }, base: null },
    dial: [[1, "M1"]],
    all_sections: [[0, "Live", "Live"], [1, "M1", "M1"], [2, "M2", "M2"]],
    modes: ["Stills", "Movie"],
    cols: [{ src: "b", section: 0, name: "B Live" }],
  });
  const labels = bar ? bar.querySelectorAll("button").map((b) => b.textContent) : [];
  bar.querySelectorAll("button").find((b) => b.textContent === "Live vs Dial").click();
  const chosenCols = cmp.cols;

  console.log(JSON.stringify({
    appInertDuring, focusedAfterClose, appInertAfter,
    transientClosed, shutdownClosed, pageInCmp, labels, chosenCols,
  }));
})();
""")
    assert got["appInertDuring"] is True and got["appInertAfter"] is False
    assert got["focusedAfterClose"] is True
    assert got["transientClosed"] is False and got["shutdownClosed"] is True
    assert got["pageInCmp"] == "compare"
    assert "A vs B" not in got["labels"] and "Live vs Dial" in got["labels"]
    assert got["chosenCols"] == [["b", 0], ["b", 1]]


@needs_node
def test_ux_parity_no_record_detail_ftp_slots_wb_grid_and_nav(tmp_path):
    """Web UI parity regressions: clickable noRecordRow (Version/NTSC/FTP), permanent page:ftp sidebar entry,
    single-caret Saved AF box & tracking positions, ArrowRight focus to index 0, multi-slot rows, and 2D WB pad."""
    got = run(tmp_path, LAYOUT + """
state.file = { name: "CAMSET.DAT", model: "ILCE-1M2", model_words: "Alpha 1 II", firmware: "4.00", video_system: "NTSC", edits: 0 };
state.no_record_notes = {
  version_row: "Version",
  version_note: "Read from this file's header.",
  ftp_rows: ["Server Setting", "Select on Cam & Send"],
  ftp_groups: ["ftp"],
  ftp_note: "FTP server profiles.",
};
state.ftp = null;
state.tabs = ["Setup", "Exposure/Color"];
state.tab_info = [{ name: "Setup", count: 1, edited: 0, color: "#909090" }, { name: "Exposure/Color", count: 2, edited: 0, color: "#c09040" }];
pageDrawSide();
const ftpNavVisible = !!$("side").querySelector('[data-ctl="page:ftp"]');

// 1. Clickable noRecordRow for Version & FTP -> Open FTP Settings
const verRow = noRecordRow({ no_record: "Version", depth: 0 });
const ftpNoRec = noRecordRow({ no_record: "FTP Transfer Func.", depth: 0 });
verRow.querySelector(".name").click();
const verDetailShown = !verRow.querySelector(".detail").hidden && verRow.querySelector(".detail").textContent.includes("4.00");
ftpNoRec.querySelector(".name").click();
ftpNoRec.querySelector(".detail button").click();
const ftpPageOpened = view.page === "ftp";
view.page = "tab";

// 2. screenBlock folded by default & single caret on Saved AF box & tracking positions
const scrGroup = { name: "Focus Area", color: "#aa55c7",
  rows: [row("fa", "Focus Area"), row("x", "Extra")],
  layout: [{ screen: "fa", depth: 0, panes: [], also: ["x"], also_words: "Saved AF box & tracking positions" }] };
xp.screenOpen.clear();
xp.screenAlso.clear();
const scrDom = drawGroups([scrGroup], "tab:Focus", false)[0];
const scrBodyBefore = scrDom.querySelector(".grid");
const foldedByDefault = !scrBodyBefore.querySelector("[data-also]");
scrBodyBefore.querySelector(".caret-btn").click();
const alsoHeadName = scrDom.querySelector('[data-also] .name').textContent;
const singleCaretClean = alsoHeadName.startsWith("Saved AF box");

// 3. ArrowRight on group summary focuses index 0 (including .rowhead)
const headGroup = { name: "Shutter/Silent", color: "#c04040",
  rows: [row("k:s1", "Auto Pixel Mapping")],
  layout: [{ head: "Target Function Settings", depth: 0, path: ["Target Function Settings"] }, { key: "k:s1", depth: 1 }] };
const headDom = drawGroups([headGroup], "tab:Shooting", false)[0];
headDom.open = false;
headDom.querySelector(":scope > summary").dispatchEvent({ type: "keydown", key: "ArrowRight", preventDefault() {} });
const focusIndex0 = document.activeElement && document.activeElement.textContent.trim();

// 4. Multi-slot array row dispatches { index, value } and renders preset_slots / orientations
const slotRow = row("global:0x0c05", "Recall Custom hold: ISO AUTO Minimum", {
  kind: "slots", editable: true, label: "3 slots",
  options: [[5, "ISO 100", true, ""], [8, "ISO 200", true, ""]],
  slots: [
    { index: 0, label: "Custom hold 1", value: 5, value_label: "ISO 100", original: 5, original_label: "ISO 100", changed: false },
    { index: 1, label: "Custom hold 2", value: 8, value_label: "ISO 200", original: 5, original_label: "ISO 100", changed: true },
  ],
  preset_slots: [{ slot: 1, status: "Registered", lens: "FE 50mm F1.2 GM", serial: "123", focal_length: "50 mm", focus_pos: "100", zoom_pos: "0" }],
  orientations: [{ name: "Focus Area memory", h: "Wide", up: "Spot", down: "Zone", current: true }],
});
const slotDom = drawRow(slotRow);
const slotSelects = slotDom.querySelectorAll(".slot-list select");
const presetTableOk = slotDom.textContent.includes("FE 50mm F1.2 GM") && slotDom.textContent.includes("Vertical (Grip Up)");

// 5. 2D WB Fine-Tune Grid Pad in sub-choices
const wbRow = row("global:0x0367", "White Balance", {
  subs: {
    now: "Daylight",
    options: ["Daylight"],
    rows: [
      row("global:0x0c4f", "WB fine-tune A-B (Daylight)", { kind: "range", lo: -7000, hi: 7000, step: 500, value: 1000, editable: true, option: "Daylight", grid_2d: { axis: "x", with: "global:0x0edf" } }),
      row("global:0x0edf", "WB fine-tune G-M (Daylight)", { kind: "range", lo: -7000, hi: 7000, step: 250, value: -500, editable: true, option: "Daylight", grid_2d: { axis: "y", with: "global:0x0c4f" } }),
    ],
  },
});
const wbDom = drawRow(wbRow);
const hasWbCanvas = !!wbDom.querySelector(".wb-pad-box canvas.wb-canvas");
const wbBadge = wbDom.querySelector(".wb-pad-head").textContent;

console.log(JSON.stringify({ ftpNavVisible, verDetailShown, ftpPageOpened, foldedByDefault, singleCaretClean, focusIndex0, slotCount: slotSelects.length, presetTableOk, hasWbCanvas, wbBadge }));
""")
    assert got["ftpNavVisible"] is True
    assert got["verDetailShown"] is True
    assert got["ftpPageOpened"] is True
    assert got["foldedByDefault"] is True
    assert got["singleCaretClean"] is True
    assert got["focusIndex0"] == "Target Function Settings"
    assert got["slotCount"] == 2
    assert got["presetTableOk"] is True
    assert got["hasWbCanvas"] is True
    assert "(A1, M0.5)" in got["wbBadge"]


@needs_node
def test_custom_hold_companion_and_bracket_rows_attach_inline(tmp_path):
    """Reg. Custom Shoot Set attaches ISO AUTO Min/Max, Spot size, and Cont./Single/WB/DRO Bracket sub-rows
    inline under ISO, Metering Mode, and Drive Mode instead of rendering .hold-extra or bracket sub-headings."""
    got = run(tmp_path, """
state.targets = [[0, "Live settings"]];
state.prefs = { ...state.prefs, expert: false, expert_hidden_settings: false };
view.mode = "edit"; view.page = "tab"; view.tab = "Shooting"; view.target = 0; view.only = false;
xp.rowFolds.clear();
xp.holdSubOpen.clear();

sent.length = 0;
let currentDom = null;
const drawIt = () => { currentDom = drawGroups([grp], "tab:Shooting", false)[0]; };
redraw = () => drawIt();

const mkReg = (key, name, val = 0) => row(key, name, {
  kind: "choice", editable: true, value: val, label: val === 0 ? "Registered" : "Not registered",
  options: [[0, "Registered"], [1, "Not registered"]],
});
const grp = {
  name: "Shooting Mode", tab: "Shooting", color: "#ca0c35", clean_mode: true,
  ui: {
    custom_holds: {
      heading: ["Reg. Custom Shoot Set"],
      slots: [{ index: 1, label: "Recall Custom hold 1" }, { index: 2, label: "Recall Custom hold 2" }],
      rows: [
        {
          canon: "ISO", label: "ISO",
          cells: [{ slot: 1, reg_key: "k:h1_iso_reg", val_key: "k:h1_iso", on_value: 0, off_value: 1 }, { slot: 2, reg_key: "k:h2_iso_reg", val_key: "k:h2_iso", on_value: 0, off_value: 1 }],
          subs: [{ label: "ISO AUTO Min", trigger_kind: "parent_values", trigger_values: [0], slots: [{ slot: 1, key: "global:0x0c05", elem: 0 }, { slot: 2, key: "global:0x0c05", elem: 1 }] }],
        },
        {
          canon: "Metering Mode", label: "Metering Mode",
          cells: [{ slot: 1, reg_key: "k:h1_met_reg", val_key: "k:h1_met", on_value: 0, off_value: 1 }, { slot: 2, reg_key: "k:h2_met_reg", val_key: "k:h2_met", on_value: 0, off_value: 1 }],
          subs: [{ label: "Spot size", trigger_kind: "parent_values", trigger_values: [2], slots: [{ slot: 1, key: "global:0x0c15", elem: 0 }, { slot: 2, key: "global:0x0c15", elem: 1 }] }],
        },
        {
          canon: "Drive Mode", label: "Drive Mode",
          cells: [{ slot: 1, reg_key: "k:h1_drv_reg", val_key: "k:h1_drv", on_value: 0, off_value: 1 }, { slot: 2, reg_key: "k:h2_drv_reg", val_key: "k:h2_drv", on_value: 0, off_value: 1 }],
          subs: [
            { label: "Cont. Bracket", trigger_kind: "parent_values", trigger_values: [5], slots: [{ slot: 1, key: "global:0x0e80", elem: 0 }, { slot: 2, key: "global:0x0e80", elem: 1 }] },
            { label: "Bracket Order", trigger_kind: "parent_values", trigger_values: [5], slots: [{ slot: 1, key: "global:0x0e90", elem: 0 }, { slot: 2, key: "global:0x0e90", elem: 1 }] },
          ],
        },
      ],
    },
  },
  rows: [
    mkReg("k:h1_iso_reg", "ISO: registered", 0),
    row("k:h1_iso", "ISO", { kind: "choice", editable: true, value: 0, label: "AUTO", options: [[0, "AUTO"], [5, "ISO 100"]] }),
    mkReg("k:h1_met_reg", "Metering Mode: registered", 0),
    row("k:h1_met", "Metering Mode", { kind: "choice", editable: true, value: 0, label: "Multi", options: [[0, "Multi"], [2, "Spot"]] }),
    mkReg("k:h1_drv_reg", "Drive Mode: registered", 0),
    row("k:h1_drv", "Drive Mode", { kind: "choice", editable: true, value: 5, label: "Cont. Bracket", options: [[0, "Single Shooting"], [5, "Cont. Bracket"]] }),
    mkReg("k:h2_iso_reg", "ISO: registered", 1),
    row("k:h2_iso", "ISO", { kind: "choice", editable: true, value: 5, label: "ISO 100", options: [[0, "AUTO"], [5, "ISO 100"]] }),
    mkReg("k:h2_met_reg", "Metering Mode: registered", 1),
    row("k:h2_met", "Metering Mode", { kind: "choice", editable: true, value: 0, label: "Multi", options: [[0, "Multi"], [2, "Spot"]] }),
    mkReg("k:h2_drv_reg", "Drive Mode: registered", 1),
    row("k:h2_drv", "Drive Mode", { kind: "choice", editable: true, value: 0, label: "Single Shooting", options: [[0, "Single Shooting"], [5, "Cont. Bracket"]] }),
    row("global:0x0c05", "Recall Custom hold: ISO AUTO Minimum", {
      kind: "slots", editable: true, options: [[4, "ISO 100", true, ""], [7, "ISO 200", true, ""]],
      slots: [
        { index: 0, label: "Custom hold 1", value: 4, value_label: "ISO 100", original: 4, original_label: "ISO 100", changed: false },
        { index: 1, label: "Custom hold 2", value: 7, value_label: "ISO 200", original: 7, original_label: "ISO 200", changed: false },
      ],
    }),
    row("global:0x0c15", "Recall Custom hold: Spot size", {
      kind: "slots", editable: true, options: [[0, "Standard", true, ""], [1, "Large", true, ""]],
      slots: [
        { index: 0, label: "Custom hold 1", value: 0, value_label: "Standard", original: 0, original_label: "Standard", changed: false },
        { index: 1, label: "Custom hold 2", value: 1, value_label: "Large", original: 1, original_label: "Large", changed: false },
      ],
    }),
    row("global:0x0e80", "Recall Custom hold: Cont. Bracket setting", {
      kind: "slots", editable: true, options: [[2, "0.3 EV 3 Img.", true, ""], [3, "0.3 EV 5 Img.", true, ""]],
      slots: [
        { index: 0, label: "Custom hold 1", value: 2, value_label: "0.3 EV 3 Img.", original: 2, original_label: "0.3 EV 3 Img.", changed: false },
        { index: 1, label: "Custom hold 2", value: 3, value_label: "0.3 EV 5 Img.", original: 3, original_label: "0.3 EV 5 Img.", changed: false },
      ],
    }),
    row("global:0x0e90", "Recall Custom hold: Bracket Order", {
      kind: "slots", editable: true, options: [[0, "0→-→+", true, ""], [1, "-→0→+", true, ""]],
      slots: [
        { index: 0, label: "Custom hold 1", value: 0, value_label: "0→-→+", original: 0, original_label: "0→-→+", changed: false },
        { index: 1, label: "Custom hold 2", value: 1, value_label: "-→0→+", original: 1, original_label: "-→0→+", changed: false },
      ],
    }),
  ],
  layout: [
    { head: "Reg. Custom Shoot Set", depth: 0, path: ["Reg. Custom Shoot Set"], at: [32] },
    { head: "Recall Custom hold 1", depth: 1, path: ["Reg. Custom Shoot Set", "Recall Custom hold 1"] },
    { key: "k:h1_iso_reg", depth: 2 }, { key: "k:h1_iso", depth: 2 },
    { key: "global:0x0c05", depth: 2 }, { key: "global:0x0c15", depth: 2 },
    { key: "k:h1_met_reg", depth: 2 }, { key: "k:h1_met", depth: 2 },
    { key: "k:h1_drv_reg", depth: 2 }, { key: "k:h1_drv", depth: 2 },
    { head: "Recall Custom hold 2", depth: 1, path: ["Reg. Custom Shoot Set", "Recall Custom hold 2"] },
    { key: "k:h2_iso_reg", depth: 2 }, { key: "k:h2_iso", depth: 2 },
    { key: "k:h2_met_reg", depth: 2 }, { key: "k:h2_met", depth: 2 },
    { key: "k:h2_drv_reg", depth: 2 }, { key: "k:h2_drv", depth: 2 },
    { head: "Recall Custom hold (Drive Mode: Cont./Single Bracket)", depth: 1, path: ["Reg. Custom Shoot Set", "Recall Custom hold (Drive Mode: Cont./Single Bracket)"] },
    { key: "global:0x0e80", depth: 2 },
    { head: "Recall Custom hold (Drive Mode: Bracket)", depth: 1, path: ["Reg. Custom Shoot Set", "Recall Custom hold (Drive Mode: Bracket)"] },
    { key: "global:0x0e90", depth: 2 },
  ],
};

drawIt();
const hasExtraBefore = !!currentDom.querySelector(".hold-extra");
const hasBracketHeadBefore = currentDom.querySelectorAll(".rowhead").some((h) => h.textContent.includes("Drive Mode:"));
const subNamesInitial = currentDom.querySelectorAll("tr.hold-sub-row td.hold-sub-name").map((td) => td.textContent);

// Toggle Metering Mode sub-row open to reveal Spot size
const metBtn = currentDom.querySelectorAll("button.hold-parent-btn").find((b) => b.textContent.includes("Metering Mode"));
metBtn.click();
const subNamesAfterToggle = currentDom.querySelectorAll("tr.hold-sub-row td.hold-sub-name").map((td) => td.textContent);

// Edit Cont. Bracket inline in Hold 1 -> dispatches indexed set for global:0x0e80 index 0
const brkSelect = currentDom.querySelectorAll("select").find((s) => s.getAttribute("aria-label") === "Recall Custom hold 1: Cont. Bracket");
brkSelect.value = "3";
brkSelect.dispatchEvent({ type: "change" });

console.log(JSON.stringify({ hasExtraBefore, hasBracketHeadBefore, subNamesInitial, subNamesAfterToggle, sent }));
""")
    assert got["hasExtraBefore"] is False
    assert got["hasBracketHeadBefore"] is False
    assert got["subNamesInitial"] == ["↳ ISO AUTO Min", "↳ Cont. Bracket", "↳ Bracket Order"]
    assert "↳ Spot size" in got["subNamesAfterToggle"]
    assert got["sent"] == [["set", {"target": 0, "key": "global:0x0e80", "index": 0, "value": 3}]]


@needs_node
def test_keyboard_fold_varshutter_wb_pfz_focus_and_dial_wheel_panels(tmp_path) -> None:
    got = run(tmp_path, r"""
state.prefs = { ...state.prefs, expert: false, expert_hidden_settings: false };
view.mode = "edit";
view.page = "tab";
view.tab = "Focus";
view.only = false;
xp.rowFolds.clear();
xp.screenOpen.clear();
sent.length = 0;

const bigOpts = Array.from({ length: 12 }, (_, i) => [i, `Dial Fn ${i}`, true, null]);

// 1. Var. Shutter Set. camera-only drawer
const noRec = noRecordRow({ no_record: "Var. Shutter Set.", depth: 1, guide: { brief: "Not saved in camera settings files." } });
noRec.querySelector(".name").click();
const varShutterText = noRec.querySelector(".detail").textContent;

// 2. Fixed-card WB Fine-Tune Grid
const wbMain = row("k:wb", "White Balance", {
  kind: "choice", editable: true, value: 0, label: "Auto",
  options: [[0, "Auto"]],
  subs: {
    now: "Auto",
    edited: 0,
    options: ["Auto"],
    rows: [
      row("k:wb_ab", "White Balance: Auto A-B", { option: "Auto", kind: "range", editable: true, lo: -7000, hi: 7000, step: 500, value: 1000, label: "A1", grid_2d: { axis: "x", with: "k:wb_gm" } }),
      row("k:wb_gm", "White Balance: Auto G-M", { option: "Auto", kind: "range", editable: true, lo: -7000, hi: 7000, step: 250, value: -500, label: "M2", grid_2d: { axis: "y", with: "k:wb_ab" } }),
    ],
  },
});
xp.detail.add("k:wb");
const wbDom = drawRow(wbMain);
const wbTitle = wbDom.querySelector(".wb-pad-title")?.textContent || "";
const wbCoords = wbDom.querySelector(".wb-pad-coords")?.textContent || "";

// 3. Own-row ArrowRight/ArrowLeft folding + Preset Focus/Zoom + Focus Area Limit + Focus Area orientation grid
const drvFid = JSON.stringify(["Focus", "Focus Area", "own:Drive Mode"]);
xp.rowFolds.add(drvFid);
const faId = JSON.stringify(["Focus", "Focus Area", "k:fa"]);
xp.screenOpen.add(faId);
const orientMeta = [
  { name: "Focus Area", h: "Wide", up: "Spot: M", down: "Spot: L", h_key: "k:fa_h", up_key: "k:fa_u", down_key: "k:fa_d", current: true },
];
const focusGrp = {
  name: "Focus Area", color: "#a56", clean_mode: true,
  ui: { panels: [
    { kind: "focus_area_limit", heading: ["Focus Area Limit"], slots: [
      { key: "k:fal_1", label: "Wide", group: "standard", on_value: 1, off_value: 0 },
      { key: "k:fal_2", label: "Zone", group: "standard", on_value: 1, off_value: 0 },
      { key: "k:fal_3", label: "Spot", group: "standard", on_value: 1, off_value: 0 },
      { key: "k:fal_4", label: "Tracking: Wide", group: "tracking", on_value: 1, off_value: 0 },
    ] },
    { kind: "preset_focus_zoom", heading: ["Preset Focus/Zoom"], keys: ["k:pfz"] },
  ] },
  rows: [
    row("k:drv", "Drive Mode", { kind: "choice", editable: true, value: 1, label: "Single", options: [[1, "Single"], [2, "Cont."]] }),
    row("k:drv_sub", "Self-timer Type", { kind: "choice", editable: true, value: 1, label: "Off", options: [[1, "Off"], [2, "On"]] }),
    row("k:fa", "Focus Area", { kind: "choice", editable: true, value: 1, label: "Wide", options: [[1, "Wide"], [2, "Spot"]], orientations: orientMeta, switch_vh_note: "Switch V/H AF Area is Area + AF Pt" }),
    row("k:fa_h", "Focus Area (horizontal)", { kind: "choice", editable: true, value: 1, label: "Wide", options: [[1, "Wide"], [2, "Spot: M"]] }),
    row("k:fa_u", "Focus Area (vertical, grip up)", { kind: "choice", editable: true, value: 2, label: "Spot: M", options: [[1, "Wide"], [2, "Spot: M"]] }),
    row("k:fa_d", "Focus Area (vertical, grip down)", { kind: "choice", editable: true, value: 1, label: "Wide", options: [[1, "Wide"], [2, "Spot: L"]] }),
    row("k:fal_1", "Focus Area Limit: Wide", { kind: "choice", editable: true, value: 1, label: "Allow", options: [[1, "Allow", true, null], [0, "Restrict", true, null]] }),
    row("k:fal_2", "Focus Area Limit: Zone", { kind: "choice", editable: true, value: 1, label: "Allow", options: [[1, "Allow", true, null], [0, "Restrict", true, null]] }),
    row("k:fal_3", "Focus Area Limit: Spot", { kind: "choice", editable: true, value: 1, label: "Allow", options: [[1, "Allow", true, null], [0, "Restrict", true, null]] }),
    row("k:fal_4", "Focus Area Limit: Tracking: Wide", { kind: "choice", editable: true, value: 0, label: "Restrict", options: [[0, "Restrict", true, null], [1, "Allow", true, null]] }),
    row("k:pfz", "Preset Focus/Zoom", {
      kind: "fixed", editable: false, label: "Preset 1",
      preset_slots: Array.from({ length: 6 }, (_, i) => ({
        slot: i + 1, registered: i === 0, status: i === 0 ? "Registered" : "Empty",
        lens: i === 0 ? "FE 50mm" : "—", serial: "—", focal_length: i === 0 ? "50mm" : "—", focus_pos: "—", zoom_pos: "—",
      })),
    }),
  ],
  layout: [
    { key: "k:drv", depth: 0, fold_id: "own:Drive Mode" },
    { key: "k:drv_sub", depth: 1 },
    { screen: "k:fa", depth: 0, panes: [{ label: "Standard", rows: ["k:fa_h", "k:fa_u", "k:fa_d"] }], also: [], also_words: "Saved" },
    { head: "Focus Area Limit", depth: 0, path: ["Focus Area Limit"], at: [1] },
    { key: "k:fal_1", depth: 1 }, { key: "k:fal_2", depth: 1 }, { key: "k:fal_3", depth: 1 }, { key: "k:fal_4", depth: 1 },
    { head: "Preset Focus/Zoom", depth: 0, path: ["Preset Focus/Zoom"], at: [2] },
    { key: "k:pfz", depth: 1 },
  ],
};
$("content").replaceChildren(...drawGroups([focusGrp], "Focus", true));
const grpBody = $("content").querySelector("details.grp > .grid");
const drvRow = grpBody.querySelector('[data-key="k:drv"]');
const drvName = drvRow.querySelector(".name");
const foldedBeforeRight = drvRow.classList.contains("folded");
grpBody.dispatchEvent({ type: "keydown", key: "ArrowRight", target: drvName });
const foldedAfterRight = grpBody.querySelector('[data-key="k:drv"]').classList.contains("folded");
grpBody.dispatchEvent({ type: "keydown", key: "ArrowLeft", target: drvName });
const foldedAfterCameraLeft = grpBody.querySelector('[data-key="k:drv"]').classList.contains("folded");
state.prefs = { ...(state.prefs || {}), fold_arrow_mode: "tree" };
grpBody.dispatchEvent({ type: "keydown", key: "ArrowLeft", target: drvName });
const foldedAfterLeft = grpBody.querySelector('[data-key="k:drv"]').classList.contains("folded");
state.prefs.fold_arrow_mode = "camera";

const orientSelects = $("content").querySelectorAll(".af-orient-inline select").length;
drawDetailPane(focusGrp.rows[2]);
const orientDetailSelects = $("detail").querySelectorAll(".af-orient-table select").length;
const pfzRows = $("content").querySelectorAll(".pfz-wrap tbody tr").length;
const falCols = $("content").querySelectorAll(".fal-col .strong").map((e) => e.textContent);
const falSummary = $("content").querySelectorAll(".head-summary").map((e) => e.textContent);

// 4. Dial Customize: Dial/Wheel + My Dial grid + Cross-Mode comparison normalizing ", movie)"
const mkDial = (k, n, v = 0) => row(k, n, { kind: "choice", editable: true, value: v, options: bigOpts, label: bigOpts[v][1] });
state.movie_menus = ["Movie", "S&Q"];
const dialGrp = {
  name: "Dial Customize", color: "#58a", clean_mode: true,
  ui: { panels: [
    {
      kind: "dial_wheel", heading: ["Custom Key/Dial Set. (Still)"], display_label: "Still", separate_key: "k:sep_s",
      slots: [
        { label: "Front Dial", m_key: "k:s_fd_m", other_key: "k:s_fd_o" },
        { label: "Rear Dial L", m_key: "k:s_rl_m", other_key: "k:s_rl_o" },
      ],
      controls: [
        { key: "k:s_fd_m", surface: "dials", short_label: "Front Dial (M mode)" },
        { key: "k:s_fd_o", surface: "dials", short_label: "Front Dial (other modes)" },
        { key: "k:s_rl_m", surface: "dials", short_label: "Rear Dial L (M mode)" },
        { key: "k:s_rl_o", surface: "dials", short_label: "Rear Dial L (other modes)" },
      ],
    },
    {
      kind: "dial_wheel", heading: ["Custom Key/Dial Set. (Movie)"], display_label: "Movie", separate_key: "k:sep_m",
      slots: [
        { label: "Front Dial", m_key: "k:m_fd_m", other_key: "k:m_fd_o" },
        { label: "Rear Dial L", m_key: "k:m_rl_m", other_key: "k:m_rl_o" },
      ],
      controls: [
        { key: "k:m_fd_m", surface: "dials", short_label: "Front Dial (M mode)" },
        { key: "k:m_fd_o", surface: "dials", short_label: "Front Dial (other modes)" },
        { key: "k:m_rl_m", surface: "dials", short_label: "Rear Dial L (M mode)" },
        { key: "k:m_rl_o", surface: "dials", short_label: "Rear Dial L (other modes)" },
      ],
    },
    {
      kind: "my_dial", heading: ["My Dial Settings"],
      my_dial_sets: [
        { label: "My Dial 1", slots: [{ slot_label: "Front Dial", key: "k:md1_f" }, { slot_label: "Rear Dial L", key: "k:md1_r" }] },
        { label: "My Dial 2", slots: [{ slot_label: "Front Dial", key: "k:md2_f" }, { slot_label: "Rear Dial L", key: "k:md2_r" }] },
        { label: "My Dial 3", slots: [{ slot_label: "Front Dial", key: "k:md3_f" }, { slot_label: "Rear Dial L", key: "k:md3_r" }] },
      ],
    },
  ] },
  rows: [
    row("k:sep_s", "Separate M mode and other modes", { kind: "choice", editable: true, value: 1, label: "On", options: [[0, "Off", true, null], [1, "On", true, null]] }),
    mkDial("k:s_fd_m", "Dial/Wheel (Still): Front Dial (M mode)", 1),
    mkDial("k:s_fd_o", "Dial/Wheel (Still): Front Dial (other modes)", 2),
    mkDial("k:s_rl_m", "Dial/Wheel (Still): Rear Dial L (M mode)", 3),
    mkDial("k:s_rl_o", "Dial/Wheel (Still): Rear Dial L (other modes)", 4),
    row("k:sep_m", "Separate M mode and other modes", { kind: "choice", editable: true, value: 0, label: "Off", options: [[0, "Off", true, null], [1, "On", true, null]] }),
    mkDial("k:m_fd_m", "Dial/Wheel (Movie): Front Dial (M mode, movie)", 1),
    mkDial("k:m_fd_o", "Dial/Wheel (Movie): Front Dial (other modes, movie)", 2),
    mkDial("k:m_rl_m", "Dial/Wheel (Movie): Rear Dial L (M mode, movie)", 5),
    mkDial("k:m_rl_o", "Dial/Wheel (Movie): Rear Dial L (other modes, movie)", 4),
    mkDial("k:md1_f", "My Dial 1: Front Dial", 1),
    mkDial("k:md2_f", "My Dial 2: Front Dial", 2),
    mkDial("k:md3_f", "My Dial 3: Front Dial", 3),
    mkDial("k:md1_r", "My Dial 1: Rear Dial L", 4),
    mkDial("k:md2_r", "My Dial 2: Rear Dial L", 5),
    mkDial("k:md3_r", "My Dial 3: Rear Dial L", 6),
  ],
  layout: [
    { head: "Custom Key/Dial Set. (Still)", depth: 0, path: ["Custom Key/Dial Set. (Still)"], at: [0] },
    { key: "k:sep_s", depth: 1 },
    { key: "k:s_fd_m", depth: 1 }, { key: "k:s_fd_o", depth: 1 },
    { key: "k:s_rl_m", depth: 1 }, { key: "k:s_rl_o", depth: 1 },
    { head: "Custom Key/Dial Set. (Movie)", depth: 0, path: ["Custom Key/Dial Set. (Movie)"], at: [1] },
    { key: "k:sep_m", depth: 1 },
    { key: "k:m_fd_m", depth: 1 }, { key: "k:m_fd_o", depth: 1 },
    { key: "k:m_rl_m", depth: 1 }, { key: "k:m_rl_o", depth: 1 },
    { head: "My Dial Settings", depth: 0, path: ["My Dial Settings"], at: [2] },
    { key: "k:md1_f", depth: 1 }, { key: "k:md2_f", depth: 1 }, { key: "k:md3_f", depth: 1 },
    { key: "k:md1_r", depth: 1 }, { key: "k:md2_r", depth: 1 }, { key: "k:md3_r", depth: 1 },
  ],
};
$("content").replaceChildren(...drawGroups([dialGrp], "Setup", true));
const dialTblRows = $("content").querySelectorAll(".dial-wheel-tbl tbody tr").length;
const myDialRows = $("content").querySelectorAll(".mydial-tbl tbody tr").length;
const crossCompareText = $("content").querySelectorAll(".ck-mode-bar button.sel")[1]?.textContent || "";

console.log(JSON.stringify({
  varShutterText, wbTitle, wbCoords,
  foldedBeforeRight, foldedAfterRight, foldedAfterCameraLeft, foldedAfterLeft,
  orientSelects, orientDetailSelects, pfzRows, falCols, falSummary,
  dialTblRows, myDialRows, crossCompareText,
}));
""")
    assert "not saved in camera settings files" in got["varShutterText"].lower()
    assert got["wbTitle"] == "For Auto: White Balance Fine-Tune Grid"
    assert got["wbCoords"] == "(A1, M0.5)"
    assert got["foldedBeforeRight"] is True
    assert got["foldedAfterRight"] is False
    assert got["foldedAfterCameraLeft"] is False
    assert got["foldedAfterLeft"] is True
    assert got["orientSelects"] == 0
    assert got["orientDetailSelects"] == 3
    assert got["pfzRows"] == 6
    assert got["falCols"] == ["Standard AF Areas", "Tracking AF Areas"]
    assert "3 of 4 allowed" in got["falSummary"]
    assert "1 of 6 registered" in got["falSummary"]
    assert got["dialTblRows"] == 4
    assert got["myDialRows"] == 2
    assert got["crossCompareText"] == "Compare across modes (1 differ)"


@needs_node
def test_white_balance_custom_1_3_fine_tune_grid_js(tmp_path) -> None:
    got = run(tmp_path, r"""
(async () => {
  state.prefs = { ...state.prefs, expert: false, expert_hidden_settings: false };
  view.mode = "edit";
  view.page = "tab";
  view.tab = "Shoot";
  view.only = false;

  // 1. Live settings (target 0): Custom 1 has only G-M in Section 0
  view.target = 0;
  sent.length = 0;
  xp.detail.clear();
  xp.detail.add("k:wb_c1");
  const wbLive = row("k:wb_c1", "White Balance", {
    kind: "choice", editable: true, value: 13, label: "Custom 1",
    options: [[13, "Custom 1"]],
    subs: {
      now: "Custom 1",
      edited: 0,
      options: ["Custom 1"],
      rows: [
        row("global:0x1006", "WB fine-tune G-M (Custom 1)", {
          option: "Custom 1", kind: "choice", editable: true,
          lo: -7000, hi: 7000, step: 250, value: 500, label: "G0.5",
          grid_2d: {
            axis: "y",
            live_only_note: "For Custom WB 1–3, Live settings in a settings file store only the G–M shift (the A–B shift stays with the custom WB reading on the camera body; Memory slots store both axes). Base Kelvin (K) is captured optically via [Custom Setup] — choose C.Temp./Filter to dial a K value.",
          },
          options: [[-7000, "M7"], [500, "G0.5"], [7000, "G7"]],
        }),
      ],
    },
  });
  const liveDom = drawRow(wbLive);
  const liveTitle = liveDom.querySelector(".wb-pad-title")?.textContent || "";
  const liveCoords = liveDom.querySelector(".wb-pad-coords")?.textContent || "";
  const liveNote = liveDom.querySelector(".wb-pad-note")?.textContent || "";
  const liveReset = liveDom.querySelectorAll(".wb-pad-toolbar button").find((b) => b.textContent === "Pos. Reset");
  liveReset.click();
  await tick();
  const liveSent = sent.slice();

  // 2. Memory slot (target 3): full 2D A-B + G-M grid with mirror_gm_key sync to global G-M
  view.target = 3;
  sent.length = 0;
  const wbMem = row("k:wb_c1", "White Balance", {
    kind: "choice", editable: true, value: 13, label: "Custom 1",
    options: [[13, "Custom 1"]],
    subs: {
      now: "Custom 1",
      edited: 0,
      options: ["Custom 1"],
      rows: [
        row("set:0x0c65", "WB fine-tune A-B (Custom 1)", {
          option: "Custom 1", kind: "range", editable: true,
          lo: -7000, hi: 7000, step: 500, value: 1000, label: "A1",
          grid_2d: { axis: "x", with: "set:0x0c83" },
        }),
        row("set:0x0c83", "WB fine-tune G-M (Custom 1)", {
          option: "Custom 1", kind: "choice", editable: true,
          lo: -7000, hi: 7000, step: 250, value: -500, label: "M0.5",
          mirror_gm_key: "global:0x1006",
          grid_2d: { axis: "y", with: "set:0x0c65" },
          options: [[-7000, "M7"], [-500, "M0.5"], [7000, "G7"]],
        }),
      ],
    },
  });
  const memDom = drawRow(wbMem);
  const memTitle = memDom.querySelector(".wb-pad-title")?.textContent || "";
  const memCoords = memDom.querySelector(".wb-pad-coords")?.textContent || "";
  const memNote = memDom.querySelector(".wb-pad-note")?.textContent || "";
  const memReset = memDom.querySelectorAll(".wb-pad-toolbar button").find((b) => b.textContent === "Pos. Reset");
  memReset.click();
  await tick();
  await tick();
  const memSent = sent.slice();

  console.log(JSON.stringify({ liveTitle, liveCoords, liveNote, liveSent, memTitle, memCoords, memNote, memSent }));
})();
""")
    assert got["liveTitle"] == "For Custom 1: White Balance Fine-Tune Grid"
    assert got["liveCoords"] == "(G-M: G0.5; A-B kept on camera)"
    assert "For Custom WB 1–3, Live settings in a settings file store only the G–M shift" in got["liveNote"]
    assert got["liveSent"] == [["set", {"target": 0, "key": "global:0x1006", "value": 0}]]
    assert got["memTitle"] == "For Custom 1: White Balance Fine-Tune Grid"
    assert got["memCoords"] == "(A1, M0.5)"
    assert got["memNote"] == ""
    assert got["memSent"] == [
        ["set", {"target": 3, "key": "set:0x0c65", "value": 0}],
        ["set", {"target": 3, "key": "set:0x0c83", "value": 0}],
        ["set", {"target": 3, "key": "global:0x1006", "value": 0}],
    ]


@needs_node
def test_wave_a_checklists_disp_playback_filter_and_ctemp_js(tmp_path) -> None:
    got = run(tmp_path, r"""
state.prefs = { ...state.prefs, expert: false, expert_hidden_settings: false };
view.mode = "edit";
view.page = "tab";
view.tab = "Setup";
view.only = false;
xp.rowFolds.clear();
sent.length = 0;

// 1. Focus Area Limit across all 3 definition label encodings (+ raw value suffix)
const falCases = [
  ["Allowed (ticked)", "Excluded"],
  ["Ticked  [0]", "Not ticked  [1]"],
  ["Not limited", "Limited"],
];
const falCounts = falCases.map(([onLbl, offLbl], idx) => {
  const grp = {
    name: `FAL ${idx}`, color: "#a56", clean_mode: true,
    ui: { panels: [{ kind: "focus_area_limit", heading: ["Focus Area Limit"], slots: [
      { key: "k:f1", label: "Wide", group: "standard", on_value: 0, off_value: 1 },
      { key: "k:f2", label: "Zone", group: "standard", on_value: 0, off_value: 1 },
      { key: "k:f3", label: "Spot", group: "standard", on_value: 0, off_value: 1 },
      { key: "k:f4", label: "Tracking: Wide", group: "tracking", on_value: 0, off_value: 1 },
    ] }] },
    rows: [
      row("k:f1", "Focus Area Limit: Wide", { kind: "choice", editable: true, value: 0, label: onLbl, options: [[0, onLbl, true, null], [1, offLbl, true, null]] }),
      row("k:f2", "Focus Area Limit: Zone", { kind: "choice", editable: true, value: 0, label: onLbl, options: [[0, onLbl, true, null], [1, offLbl, true, null]] }),
      row("k:f3", "Focus Area Limit: Spot", { kind: "choice", editable: true, value: 1, label: offLbl, options: [[0, onLbl, true, null], [1, offLbl, true, null]] }),
      row("k:f4", "Focus Area Limit: Tracking: Wide", { kind: "choice", editable: true, value: 0, label: onLbl, options: [[0, onLbl, true, null], [1, offLbl, true, null]] }),
    ],
    layout: [
      { head: "Focus Area Limit", depth: 0, path: ["Focus Area Limit"], at: [0] },
      { key: "k:f1", depth: 1 }, { key: "k:f2", depth: 1 }, { key: "k:f3", depth: 1 }, { key: "k:f4", depth: 1 },
    ],
  };
  $("content").replaceChildren(...drawGroups([grp], "Focus", true));
  return $("content").querySelectorAll(".fal-grid input").length;
});

// 2. Drive Mode Limit + Different Set + DISP (Monitor with last-checked guard & inline TimeOut) + Rating Set + Playback Filter Condition
const chk = (k, n, onV, onL, offV, offL, v) => row(k, n, { kind: "choice", editable: true, value: v, label: v === onV ? onL : offL, options: [[onV, onL, true, null], [offV, offL, true, null]] });
const waveGrp = {
  name: "Wave A", color: "#58a", clean_mode: true,
  ui: { panels: [
    { kind: "checklist", heading: ["Drive Mode Limit"], summary_word: "allowed", slots: [
      { key: "k:dml1", label: "Single Shooting", on_value: 0, off_value: 1 },
      { key: "k:dml2", label: "Cont. Hi", on_value: 0, off_value: 1 },
      { key: "k:dml3", label: "Self-timer", on_value: 0, off_value: 1 },
      { key: "k:dml4", label: "Cont. Bracket", on_value: 0, off_value: 1 },
    ] },
    { kind: "checklist", heading: ["Different Set for Still/Mv"], summary_word: "separate", caption: "Checked settings keep separate values between Still and Movie/S&Q", slots: [
      { key: "k:diff1", label: "Aperture", on_value: 1, off_value: 0 },
      { key: "k:diff2", label: "Shutter Speed", on_value: 1, off_value: 0 },
      { key: "k:diff3", label: "ISO", on_value: 1, off_value: 0 },
      { key: "k:diff4", label: "White Balance", on_value: 1, off_value: 0 },
    ] },
    { kind: "disp_cycle", heading: ["DISP (Screen Disp) Set", "Monitor"], slots: [
      { key: "k:dm1", label: "Display All Info.", tag: "Monitor", on_value: 0, off_value: 1 },
      { key: "k:dm2", label: "No Disp. Info.", tag: "Monitor", on_value: 0, off_value: 1, timeout_key: "k:dm2_to" },
      { key: "k:dm3", label: "Histogram", tag: "Monitor", on_value: 0, off_value: 1 },
    ] },
    { kind: "star_rating", heading: ["Rating Set(Custom Key)"], slots: [
      { key: "k:rat1", tag: "★", on_value: 1, off_value: 0 },
      { key: "k:rat2", tag: "★★", on_value: 1, off_value: 0 },
      { key: "k:rat3", tag: "★★★", on_value: 1, off_value: 0 },
      { key: "k:rat4", tag: "★★★★", on_value: 1, off_value: 0 },
      { key: "k:rat5", tag: "★★★★★", on_value: 1, off_value: 0 },
    ] },
  ] },
  rows: [
    chk("k:dml1", "Drive Mode Limit: Single Shooting", 0, "Allowed (ticked)", 1, "Excluded", 0),
    chk("k:dml2", "Drive Mode Limit: Cont. Hi", 0, "Allowed (ticked)", 1, "Excluded", 0),
    chk("k:dml3", "Drive Mode Limit: Self-timer", 0, "Allowed (ticked)", 1, "Excluded", 1),
    chk("k:dml4", "Drive Mode Limit: Cont. Bracket", 0, "Allowed (ticked)", 1, "Excluded", 0),
    chk("k:diff1", "Different Set for Still/Mv: Aperture", 1, "Ticked", 0, "Not ticked", 1),
    chk("k:diff2", "Different Set for Still/Mv: Shutter Speed", 1, "Ticked", 0, "Not ticked", 0),
    chk("k:diff3", "Different Set for Still/Mv: ISO", 1, "Ticked", 0, "Not ticked", 1),
    chk("k:diff4", "Different Set for Still/Mv: White Balance", 1, "Ticked", 0, "Not ticked", 0),
    chk("k:dm1", "Monitor: Display All Info.", 0, "Included in DISP cycle", 1, "Not included", 0),
    chk("k:dm2", "Monitor: No Disp. Info.", 0, "Included in DISP cycle", 1, "Not included", 1),
    row("k:dm2_to", "Monitor: No Disp. Info. exposure display", { kind: "choice", editable: true, value: 0, label: "On", options: [[0, "On", true, null], [1, "TimeOut", true, null]] }),
    chk("k:dm3", "Monitor: Histogram", 0, "Included in DISP cycle", 1, "Not included", 1),
    chk("k:rat1", "Rating Set(Custom Key): ★", 1, "Ticked", 0, "Not ticked", 1),
    chk("k:rat2", "Rating Set(Custom Key): ★★", 1, "Ticked", 0, "Not ticked", 0),
    chk("k:rat3", "Rating Set(Custom Key): ★★★", 1, "Ticked", 0, "Not ticked", 1),
    chk("k:rat4", "Rating Set(Custom Key): ★★★★", 1, "Ticked", 0, "Not ticked", 0),
    chk("k:rat5", "Rating Set(Custom Key): ★★★★★", 1, "Ticked", 0, "Not ticked", 0),
  ],
  layout: [
    { head: "Drive Mode Limit", depth: 0, path: ["Drive Mode Limit"], at: [0] },
    { key: "k:dml1", depth: 1 }, { key: "k:dml2", depth: 1 }, { key: "k:dml3", depth: 1 }, { key: "k:dml4", depth: 1 },
    { head: "Different Set for Still/Mv", depth: 0, path: ["Different Set for Still/Mv"], at: [1] },
    { key: "k:diff1", depth: 1 }, { key: "k:diff2", depth: 1 }, { key: "k:diff3", depth: 1 }, { key: "k:diff4", depth: 1 },
    { head: "DISP (Screen Disp) Set", depth: 0, path: ["DISP (Screen Disp) Set"], at: [2] },
    { head: "Monitor", depth: 1, path: ["DISP (Screen Disp) Set", "Monitor"], at: [2, 0] },
    { key: "k:dm1", depth: 2 }, { key: "k:dm2", depth: 2 }, { key: "k:dm2_to", depth: 2 }, { key: "k:dm3", depth: 2 },
    { head: "Rating Set(Custom Key)", depth: 0, path: ["Rating Set(Custom Key)"], at: [3] },
    { key: "k:rat1", depth: 1 }, { key: "k:rat2", depth: 1 }, { key: "k:rat3", depth: 1 }, { key: "k:rat4", depth: 1 }, { key: "k:rat5", depth: 1 },
  ],
};
$("content").replaceChildren(...drawGroups([waveGrp], "Setup", true));
const summaries = $("content").querySelectorAll(".head-summary").map((e) => e.textContent);
const dispInputs = $("content").querySelectorAll(".disp-wrap input");
const dispGuardDisabled = !!(dispInputs[0] && dispInputs[0].checked && dispInputs[0].disabled && dispInputs[1] && !dispInputs[1].disabled);
const dispInlineSelects = $("content").querySelectorAll(".disp-wrap select").length;
const starPills = $("content").querySelectorAll(".star-wrap button.star-pill").length;

// 3. Playback Filter Condition card (hides never-set & 4x100 raw array slots)
const pfcGrp = {
  name: "Playback Target", color: "#58a", clean_mode: true,
  ui: { panels: [{ kind: "playback_filter", heading: ["Playback Filter Condition"], slots: [
    { key: "k:pf_db", group: "Date", role: "enable", on_value: 1, off_value: 0 },
    { key: "k:pf_dn", role: "internal" },
    { key: "k:pf_da", group: "Date", role: "card_array" },
    { key: "k:pf_rb", group: "Rating", role: "enable", on_value: 1, off_value: 0 },
    { key: "k:pf_r1", group: "Rating", role: "star", tag: "★", on_value: 1, off_value: 0 },
    { key: "k:pf_r2", group: "Rating", role: "star", tag: "★★", on_value: 1, off_value: 0 },
    { key: "k:pf_pb", group: "Protect", role: "enable", on_value: 1, off_value: 0 },
    { key: "k:pf_pv", group: "Protect", role: "value" },
  ] }] },
  rows: [
    chk("k:pf_db", "Playback Filter Condition: Date (box)", 1, "Ticked", 0, "Not ticked", 0),
    row("k:pf_dn", "Playback Filter Condition: Date never set", { kind: "choice", editable: true, value: 1, label: "Never set", options: [[0, "Set once", true, null], [1, "Never set", true, null]] }),
    row("k:pf_da", "Playback Filter Condition: Date", { kind: "slots", editable: true, label: "100 slots", slots: Array.from({ length: 100 }, (_, i) => ({ index: i, label: String(i), value: 0 })) }),
    chk("k:pf_rb", "Playback Filter Condition: Rating (box)", 1, "Ticked", 0, "Not ticked", 1),
    chk("k:pf_r1", "Playback Filter Condition: Rating ★ (box)", 1, "Ticked", 0, "Not ticked", 1),
    chk("k:pf_r2", "Playback Filter Condition: Rating ★★ (box)", 1, "Ticked", 0, "Not ticked", 0),
    chk("k:pf_pb", "Playback Filter Condition: Protect (box)", 1, "Ticked", 0, "Not ticked", 0),
    row("k:pf_pv", "Playback Filter Condition: Protect", { kind: "choice", editable: true, value: 0, label: "Yes", options: [[0, "Yes", true, null], [1, "No", true, null]] }),
  ],
  layout: [
    { head: "Playback Filter Condition", depth: 0, path: ["Playback Filter Condition"], at: [0] },
    { key: "k:pf_db", depth: 1 }, { key: "k:pf_dn", depth: 1 }, { key: "k:pf_da", depth: 1 },
    { key: "k:pf_rb", depth: 1 }, { key: "k:pf_r1", depth: 1 }, { key: "k:pf_r2", depth: 1 },
    { key: "k:pf_pb", depth: 1 }, { key: "k:pf_pv", depth: 1 },
  ],
};
$("content").replaceChildren(...drawGroups([pfcGrp], "Playback", true));
const pfcSummary = $("content").querySelector(".head-summary")?.textContent || "";
const pfcRowsCount = $("content").querySelectorAll("table.pfc-tbl tbody tr").length;
const pfcStarPills = $("content").querySelectorAll("table.pfc-tbl button.star-pill").length;
const pfcHasNeverSet = $("content").textContent.includes("never set");
const pfcSlotInputs = $("content").querySelectorAll(".slot-list").length;

// 4. C.Temp./Filter inline pill + Kelvin bar inside WB pad
xp.detail.clear();
xp.detail.add("k:wb_ct");
const kelvinOpts = Array.from({ length: 75 }, (_, i) => [i, `${2500 + i * 100} K`, true, null]);
const wbCt = row("k:wb_ct", "White Balance", {
  kind: "choice", editable: true, value: 11, label: "C.Temp./Filter",
  wb_ctemp_summary: "5500 K · A1, G0.5",
  options: [[11, "C.Temp./Filter"]],
  subs: {
    now: "C.Temp./Filter",
    edited: 0,
    options: ["C.Temp./Filter"],
    rows: [
      row("global:0x0b91", "WB Color Temp. (C.Temp./Filter)", { option: "C.Temp./Filter", kind: "choice", editable: true, value: 30, label: "5500 K", options: kelvinOpts }),
      row("global:0x0c63", "WB fine-tune A-B (C.Temp./Filter)", { option: "C.Temp./Filter", kind: "range", editable: true, lo: -7000, hi: 7000, step: 500, value: 1000, label: "A1", grid_2d: { axis: "x", with: "global:0x0c81", kelvin_key: "global:0x0b91" } }),
      row("global:0x0c81", "WB fine-tune G-M (C.Temp./Filter)", { option: "C.Temp./Filter", kind: "range", editable: true, lo: -7000, hi: 7000, step: 250, value: 500, label: "G0.5", grid_2d: { axis: "y", with: "global:0x0c63" } }),
    ],
  },
});
const wbCtDom = drawRow(wbCt);
const wbCtPill = wbCtDom.querySelector(".wb-ctemp-pill")?.textContent || "";
const wbCtTitle = wbCtDom.querySelector(".wb-pad-coords")?.textContent || "";
const hasKelvinSlider = !!wbCtDom.querySelector(".wb-kelvin-box input.wb-kelvin-range");

console.log(JSON.stringify({
  falCounts, summaries, dispGuardDisabled, dispInlineSelects, starPills,
  pfcSummary, pfcRowsCount, pfcStarPills, pfcHasNeverSet, pfcSlotInputs,
  wbCtPill, wbCtTitle, hasKelvinSlider,
}));
""")
    assert got["falCounts"] == [4, 4, 4]
    assert got["summaries"] == ["3 of 4 allowed", "2 of 4 separate", "1 of 3 screens", "2 of 5 active"]
    assert got["dispGuardDisabled"] is True
    assert got["dispInlineSelects"] == 1
    assert got["starPills"] == 5
    assert got["pfcSummary"] == "1 active"
    assert got["pfcRowsCount"] == 3
    assert got["pfcStarPills"] == 2
    assert got["pfcHasNeverSet"] is False
    assert got["pfcSlotInputs"] == 0
    assert got["wbCtPill"] == "(5500 K · A1, G0.5)"
    assert got["wbCtTitle"] == "5500 K · (A1, G0.5)"
    assert got["hasKelvinSlider"] is True


@needs_node
def test_wave_b_memories_hud_gauges_image_quality_and_sq_speed_js(tmp_path) -> None:
    got = run(tmp_path, r"""
state.prefs = { ...state.prefs, expert: false, expert_hidden_settings: false };
view.mode = "edit";
view.page = "tab";
view.tab = "Shoot";
view.only = false;
xp.rowFolds.clear();
xp.iqAll.clear();
xp.codecAll.clear();
sent.length = 0;

// 1. Memories HUD cards (mode box, 4-cell exposure strip, 2-col HUD grid)
const memLive = {
  section: 0, name: "Live", diff_count: 0, edited_count: 0,
  items: [["Shoot Mode", "Aperture Priority", false, false]],
  shoot_mode: { caption: "A", text: "Aperture Priority", differs: false, edited: false },
  exposure: [
    { caption: "Shutter", text: "1/500", differs: false, edited: false },
    { caption: "Aperture", text: "F4.0", differs: false, edited: false },
    { caption: "ISO", text: "Auto", differs: false, edited: false },
    { caption: "EV", text: "0.0", differs: false, edited: false },
  ],
  hud: [
    { caption: "Drive", text: "Single", differs: false, edited: false },
    { caption: "WB", text: "Auto", differs: false, edited: false },
  ],
};
const memSlot1 = {
  section: 1, name: "M1", diff_count: 2, edited_count: 0,
  items: [["Shoot Mode", "Manual Exposure", true, false]],
  shoot_mode: { caption: "M", text: "Manual Exposure", differs: true, edited: false },
  exposure: [
    { caption: "Shutter", text: "1/250", differs: false, edited: false },
    { caption: "Aperture", text: "F2.8", differs: false, edited: false },
    { caption: "ISO", text: "100", differs: false, edited: false },
    { caption: "EV", text: "0.0", differs: false, edited: false },
  ],
  hud: [
    { caption: "Drive", text: "Cont. Hi+", differs: true, edited: false },
    { caption: "WB", text: "Auto", differs: false, edited: false },
  ],
};
$("content").replaceChildren(...drawMemories({
  mode: "edit",
  title: "Memories",
  intro: "Memories",
  editable: true,
  dial: [[1, "M1"]],
  others: [],
  cols: [[1, "M1"]],
  banks: [{ id: "dial", label: "M1-M3", active: true, sections: [1] }],
  selected: 1,
  live_summary: memLive,
  summary: [memSlot1],
  buttons: [],
  groups: [],
}));
const memSlotCard = $("content").querySelector(".mem-card.slot");
const memModeBox = memSlotCard?.querySelector(".mem-hud-hero .mem-mode-box")?.textContent || "";
const memExpCells = memSlotCard?.querySelectorAll(".mem-exp-strip .mem-exp-cell").length || 0;
const memHudCells = memSlotCard?.querySelectorAll(".mem-hud-grid .mem-hud-cell").length || 0;

// 2. Bounded range gauge + % unit badge with single number input
const kneeDom = drawRow(row("k:knee", "Knee Manual Set Point", {
  kind: "range", editable: true, lo: 7500, hi: 10500, step: 250, value: 9500,
  label: "95%", unit: "%", shown_as: { divide: 100, decimals: 0 },
}));
const kneeUnit = kneeDom.querySelector(".drag-unit")?.textContent || "";
const hasKneeGauge = !!kneeDom.querySelector(".range-gauge .range-gauge-fill");
const kneeInputs = kneeDom.querySelectorAll("input");
const kneeInputCount = kneeInputs.length;
const kneeInputType = kneeInputs[0]?.getAttribute("type") || "";

// 3. Dual-card Image Quality Settings: Slot 1 -> Slot 1, Sort Recording -> Slot 1 / Slot 2
const rmRow = (val, lbl) => row("k:rm", "Recording Media", {
  kind: "choice", editable: true, value: val, label: lbl,
  options: [[0, "Slot 1", true, null], [1, "Slot 2", true, null], [2, "Sort Recording", true, null]],
});
const makeIqGrp = (rmVal, rmLbl) => ({
  name: "Image Quality/Rec", color: "#58a", clean_mode: true,
  ui: { image_quality: { heading: "Image Quality Settings", rec_media_still_key: "k:rm", sort_value: 2, slot1_value: 0, slot2_value: 1, standard_label: "Single / Simult.", slot1_label: "Slot 1", slot2_label: "Slot 2", rows: [
    { label: "File Format", standard_key: "k:ff0", slot1_key: "k:ff1", slot2_key: "k:ff2", gate: "always", raw_values: [0], jh_values: [0] },
    { label: "RAW File Type", standard_key: "k:rt0", slot1_key: "k:rt1", slot2_key: "k:rt2", gate: "raw" },
  ] } },
  recording_media: rmRow(rmVal, rmLbl),
  rows: [
    row("k:ff0", "File Format (one slot)", { kind: "choice", editable: true, value: 0, label: "RAW & JPEG", options: [[0, "RAW & JPEG", true, null]] }),
    row("k:ff1", "File Format (Slot 1)", { kind: "choice", editable: true, value: 0, label: "RAW", options: [[0, "RAW", true, null]] }),
    row("k:ff2", "File Format (Slot 2)", { kind: "choice", editable: true, value: 0, label: "JPEG", options: [[0, "JPEG", true, null]] }),
    row("k:rt0", "RAW File Type (one slot)", { kind: "choice", editable: true, value: 0, label: "Lossless Comp (L)", options: [[0, "Lossless Comp (L)", true, null]] }),
    row("k:rt1", "RAW File Type (Slot 1)", { kind: "choice", editable: true, value: 0, label: "Uncompressed", options: [[0, "Uncompressed", true, null]] }),
    row("k:rt2", "RAW File Type (Slot 2)", { kind: "choice", editable: true, value: 0, label: "Compressed", options: [[0, "Compressed", true, null]] }),
  ],
  layout: [
    { head: "Image Quality Settings", depth: 0, path: ["Image Quality Settings"], at: [0] },
    { key: "k:ff0", depth: 1 }, { key: "k:ff1", depth: 1 }, { key: "k:ff2", depth: 1 },
    { key: "k:rt0", depth: 1 }, { key: "k:rt1", depth: 1 }, { key: "k:rt2", depth: 1 },
  ],
});
$("content").replaceChildren(...drawGroups([makeIqGrp(0, "Slot 1")], "Shoot", true));
const iqStdHeaders = $("content").querySelectorAll("table.iq-tbl thead th").map((n) => n.textContent);
$("content").replaceChildren(...drawGroups([makeIqGrp(2, "Sort Recording")], "Shoot", true));
const iqSortHeaders = $("content").querySelectorAll("table.iq-tbl thead th").map((n) => n.textContent);

// 4. Active-codec S&Q Settings + speed pill
const sqGrp = {
  name: "Image Quality/Rec", color: "#58a", clean_mode: true,
  ui: { codec_groups: [{
    kind: "sq", heading: ["S&Q Settings"], file_format_key: "k:ff", capture_fps_key: "k:cap",
    formats: [
      { label: "XAVC HS 4K", match_values: [0], fps_key: "k:rec_hs", record_setting_key: "k:rs_hs" },
      { label: "XAVC S 4K", match_values: [1], fps_key: "k:rec_s4", record_setting_key: "k:rs_s4" },
    ],
  }] },
  rows: [
    row("k:ff", "File Format", { kind: "choice", editable: true, value: 1, label: "XAVC S 4K", options: [[0, "XAVC HS 4K", true, null], [1, "XAVC S 4K", true, null]] }),
    row("k:rec_hs", "Rec Frame Rate (XAVC HS 4K)", { kind: "choice", editable: true, value: 0, label: "23.98p", options: [[0, "23.98p", true, null]] }),
    row("k:rec_s4", "Rec Frame Rate (XAVC S 4K)", { kind: "choice", editable: true, value: 0, label: "23.98p", options: [[0, "23.98p", true, null]] }),
    row("k:cap", "S&Q Frame Rate", { kind: "choice", editable: true, value: 0, label: "120fps", options: [[0, "120fps", true, null]] }),
    row("k:rs_hs", "Record Setting (XAVC HS 4K, 24p)", { kind: "choice", editable: true, value: 0, label: "100M 4:2:2 10bit", options: [[0, "100M 4:2:2 10bit", true, null]] }),
    row("k:rs_s4", "Record Setting (XAVC S 4K, 24p)", { kind: "choice", editable: true, value: 0, label: "100M 4:2:2 10bit", options: [[0, "100M 4:2:2 10bit", true, null]] }),
  ],
  layout: [
    { key: "k:ff", depth: 0 },
    { head: "S&Q Settings", depth: 0, path: ["S&Q Settings"], at: [1] },
    { key: "k:rec_hs", depth: 1 }, { key: "k:rec_s4", depth: 1 },
    { key: "k:cap", depth: 1 }, { key: "k:rs_hs", depth: 1 }, { key: "k:rs_s4", depth: 1 },
  ],
};
$("content").replaceChildren(...drawGroups([sqGrp], "Shoot", true));
const sqSpeedPill = $("content").querySelector(".sq-speed-pill")?.textContent || "";
const sqRowKeys = $("content").querySelectorAll("table.codec-tbl tbody tr").map((n) => n.dataset.key);

console.log(JSON.stringify({
  memModeBox, memExpCells, memHudCells,
  kneeUnit, hasKneeGauge, kneeInputCount, kneeInputType,
  iqStdHeaders, iqSortHeaders,
  sqSpeedPill, sqRowKeys,
}));
""")
    assert got["memModeBox"] == "M"
    assert got["memExpCells"] == 4
    assert got["memHudCells"] == 2
    assert got["kneeUnit"] == "%"
    assert got["hasKneeGauge"] is True
    assert got["kneeInputCount"] == 1
    assert got["kneeInputType"] == "number"
    assert got["iqStdHeaders"] == ["Parameter", "Slot 1"]
    assert got["iqSortHeaders"] == ["Parameter", "Slot 1", "Slot 2"]
    assert got["sqSpeedPill"] == "120fps → 23.98p · 5× slower (0.20×)"
    assert got["sqRowKeys"] == ["k:rec_s4", "k:cap", "k:rs_s4"]


@needs_node
def test_wave_c_tcub_interval_flash_zebra_touchpad_bracket_af_and_file_preview_js(tmp_path) -> None:
    got = run(tmp_path, r"""
state.prefs = { ...state.prefs, expert: false, expert_hidden_settings: false };
view.mode = "edit";
view.page = "tab";
view.tab = "Setup";
view.only = false;
xp.rowFolds.clear();
sent.length = 0;

// 1. Time Code Preset (DF ';') & User Bit Preset (hex bytes)
const tcubGrp = {
  name: "TC/UB", color: "#58a", clean_mode: true,
  ui: { panels: [
    { kind: "timecode", heading: ["Time Code Preset"], keys: ["k:tch", "k:tcm", "k:tcs", "k:tcfr"], format_key: "k:tcf", df_values: [0] },
    { kind: "user_bit", heading: ["User Bit Preset"], keys: ["k:ub1", "k:ub2", "k:ub3", "k:ub4"] },
  ] },
  rows: [
    row("k:tcf", "Time Code Format", { kind: "choice", editable: true, value: 0, label: "DF", options: [[0, "DF", true, null], [1, "NDF", true, null]] }),
    row("k:tch", "Time Code Preset: hours", { kind: "range", editable: true, lo: 0, hi: 23, step: 1, value: 1, label: "1" }),
    row("k:tcm", "Time Code Preset: minutes", { kind: "range", editable: true, lo: 0, hi: 59, step: 1, value: 2, label: "2" }),
    row("k:tcs", "Time Code Preset: seconds", { kind: "range", editable: true, lo: 0, hi: 59, step: 1, value: 3, label: "3" }),
    row("k:tcfr", "Time Code Preset: frames", { kind: "range", editable: true, lo: 0, hi: 29, step: 1, value: 4, label: "4" }),
    row("k:ub1", "User Bit Preset: byte 1", { kind: "range", editable: true, lo: 0, hi: 255, step: 1, value: 10, label: "10" }),
    row("k:ub2", "User Bit Preset: byte 2", { kind: "range", editable: true, lo: 0, hi: 255, step: 1, value: 27, label: "27" }),
    row("k:ub3", "User Bit Preset: byte 3", { kind: "range", editable: true, lo: 0, hi: 255, step: 1, value: 44, label: "44" }),
    row("k:ub4", "User Bit Preset: byte 4", { kind: "range", editable: true, lo: 0, hi: 255, step: 1, value: 61, label: "61" }),
  ],
  layout: [
    { key: "k:tcf", depth: 0 },
    { head: "Time Code Preset", depth: 0, path: ["Time Code Preset"], at: [0] },
    { key: "k:tch", depth: 1 }, { key: "k:tcm", depth: 1 }, { key: "k:tcs", depth: 1 }, { key: "k:tcfr", depth: 1 },
    { head: "User Bit Preset", depth: 0, path: ["User Bit Preset"], at: [1] },
    { key: "k:ub1", depth: 1 }, { key: "k:ub2", depth: 1 }, { key: "k:ub3", depth: 1 }, { key: "k:ub4", depth: 1 },
  ],
};
$("content").replaceChildren(...drawGroups([tcubGrp], "Setup", true));
const tcubDisplays = $("content").querySelectorAll(".tcub-display").map((n) => n.textContent);

// 2. Interval Shoot Func. & Reg. Flash Shooting Set
const ivFlashGrp = {
  name: "Drive & Flash", color: "#c44", clean_mode: true,
  ui: { panels: [
    { kind: "interval_bulb", sub_kind: "interval", heading: ["Interval Shoot Func."], slots: [
      { key: "k:iv_on", label: "Interval Shooting", role: "toggle", on_value: 1, off_value: 0 },
      { key: "k:iv_st", label: "Interval Rec Shooting Start Time", role: "start_time" },
      { key: "k:iv_int", label: "Interval Rec Shooting Interval", role: "interval" },
      { key: "k:iv_num", label: "Interval Rec Number Of Shots", role: "shots" },
    ] },
    { kind: "reg_flash", heading: ["Reg. Flash Shooting Set"], slots: [
      { key: "k:rf_sst", label: "Shutter Speed Range", role: "ss_toggle", on_value: 1, off_value: 0 },
      { key: "k:rf_ssmin", label: "Shutter Speed Min", role: "ss_min" },
      { key: "k:rf_ssmax", label: "Shutter Speed Max", role: "ss_max" },
      { key: "k:rf_isot", label: "ISO", role: "iso_toggle", on_value: 1, off_value: 0 },
    ] },
  ] },
  rows: [
    row("k:iv_on", "Interval Shooting", { kind: "choice", editable: true, value: 0, label: "Off", options: [[0, "Off", true, null], [1, "On", true, null]] }),
    row("k:iv_st", "Interval Rec Shooting Start Time", { kind: "range", editable: true, lo: 0, hi: 3600, step: 1, value: 1, label: "1" }),
    row("k:iv_int", "Interval Rec Shooting Interval", { kind: "range", editable: true, lo: 1, hi: 60, step: 1, value: 3, label: "3" }),
    row("k:iv_num", "Interval Rec Number Of Shots", { kind: "range", editable: true, lo: 1, hi: 9999, step: 1, value: 30, label: "30" }),
    row("k:iv_ae", "AE Tracking Sensitivity", { kind: "choice", editable: true, dim: false, value: 1, label: "Mid", options: [[0, "High", true, null], [1, "Mid", true, null], [2, "Low", true, null]] }),
    row("k:iv_sh", "Shutter Type in Interval", { kind: "choice", editable: true, dim: false, value: 0, label: "Mechanical Shutter", options: [[0, "Mechanical Shutter", true, null], [1, "Electronic Shutter", true, null]] }),
    row("k:iv_pr", "Shoot Interval Priority", { kind: "choice", editable: true, dim: true, value: 0, label: "Off", options: [[0, "Off", true, null], [1, "On", true, null]] }),
    row("k:rf_sst", "Reg. Flash Shooting Set: Shutter Speed Range", { kind: "choice", editable: true, value: 1, label: "On", options: [[0, "Off", true, null], [1, "On", true, null]] }),
    row("k:rf_ssmin", "Reg. Flash Shooting Set: Shutter Speed Min", { kind: "choice", editable: true, value: 0, label: "1/60", options: [[0, "1/60", true, null], [1, "1/125", true, null], [2, "1/250", true, null]] }),
    row("k:rf_ssmax", "Reg. Flash Shooting Set: Shutter Speed Max", { kind: "choice", editable: true, value: 0, label: "1/250", options: [[0, "1/250", true, null], [1, "1/500", true, null], [2, "1/1000", true, null]] }),
    row("k:rf_isot", "Reg. Flash Shooting Set: ISO", { kind: "choice", editable: true, value: 1, label: "On", options: [[0, "Off", true, null], [1, "On", true, null]] }),
  ],
  layout: [
    { head: "Interval Shoot Func.", depth: 0, path: ["Interval Shoot Func."], at: [0] },
    { key: "k:iv_on", depth: 1 }, { key: "k:iv_st", depth: 1 }, { key: "k:iv_int", depth: 1 }, { key: "k:iv_num", depth: 1 },
    { key: "k:iv_ae", depth: 1 }, { key: "k:iv_sh", depth: 1 }, { key: "k:iv_pr", depth: 1 },
    { head: "Reg. Flash Shooting Set", depth: 0, path: ["Reg. Flash Shooting Set"], at: [1] },
    { key: "k:rf_sst", depth: 1 }, { key: "k:rf_ssmin", depth: 1 }, { key: "k:rf_ssmax", depth: 1 }, { key: "k:rf_isot", depth: 1 },
  ],
};
$("content").replaceChildren(...drawGroups([ivFlashGrp], "Shoot", true));
const ivWrap = $("content").querySelector(".iv-wrap");
const ivFooterLast = !!ivWrap && ivWrap.lastElementChild?.classList.contains("iv-span-pill");
const ivSpanText = $("content").querySelector(".iv-span-pill")?.textContent || "";
const ivSpanDim = !!$("content").querySelector(".iv-span-pill")?.classList.contains("dim");
const ivRowState = (k) => {
  const tr = $("content").querySelector(`.iv-row[data-key="${k}"]`);
  const th = tr?.querySelector("th");
  const sel = tr?.querySelector("select");
  return { rowDim: !!tr?.classList.contains("dim"), thDim: !!th?.classList.contains("dim"), disabled: !!sel?.disabled };
};
const ivAeState = ivRowState("k:iv_ae");
const ivShState = ivRowState("k:iv_sh");
const ivPrState = ivRowState("k:iv_pr");
const ivStartNumCount = $("content").querySelector('[data-key="k:iv_st"]')?.querySelectorAll("input.iv-num").length || 0;
const ivIntNumCount = $("content").querySelector('[data-key="k:iv_int"]')?.querySelectorAll("input.iv-num").length || 0;
const rflashRows = $("content").querySelectorAll(".rflash-card .rflash-row").length;

// 3. Zebra Level > Custom 1 inline path + heading path
const zbRows = [
  row("k:zbt", "Zebra Level > Custom 1 > Type", { kind: "choice", editable: true, value: 0, label: "Standard + Range", options: [[0, "Standard + Range", true, null], [1, "Lower Limit", true, null]] }),
  row("k:zbs", "Zebra Level > Custom 1 > Standard", { kind: "range", editable: true, lo: 0, hi: 100, step: 1, value: 70, label: "70%" }),
  row("k:zbr", "Zebra Level > Custom 1 > Range", { kind: "range", editable: true, lo: 1, hi: 10, step: 1, value: 5, label: "5%" }),
  row("k:zbl", "Zebra Level > Custom 1 > Lower Limit", { kind: "range", editable: true, lo: 0, hi: 109, step: 1, value: 100, label: "100+" }),
];
const zbInlineNodes = groupRows({
  name: "Zebra Display", clean_mode: true,
  ui: { panels: [{ kind: "zebra_custom", heading: ["Zebra Level", "Custom 1"], mode_key: "k:zbt", std_key: "k:zbs", range_key: "k:zbr", lower_key: "k:zbl", lower_values: [1], option_label: "Custom 1" }] },
  rows: zbRows, layout: zbRows.map((x) => ({ key: x.key, depth: 0 })),
}, "inline:Exposure/Color:Zebra Display:Custom 1");
$("content").replaceChildren(...zbInlineNodes);
const zebraInlineSummary = $("content").querySelector(".zebra-band-head strong")?.textContent || "";
const zebraInlineKeys = $("content").querySelectorAll(".row[data-key]").map((n) => n.dataset.key);

// 4. File/Folder Settings (Stills) & Cinema Line File Settings
const fileGrp = {
  name: "File", color: "#58a", clean_mode: true,
  ui: {
    panels: [
      {
        kind: "file_preview",
        heading: ["File/Folder Settings"],
        preview: { kind: "still", default_folder: "100MSDCF", date_folder: "100YMMDD", default_prefix: "DSC", sample_stem: "00001", sample_ext: ".ARW", prefix_key: "k:fpfx", folder_form_key: "k:ffld", number_key: "k:fnum" },
      },
      {
        kind: "file_preview",
        heading: ["File Settings"],
        preview: { kind: "movie", format_key: "k:mfmt", cam_id_key: "k:mcid", reel_key: "k:mreel", cam_pos_key: "k:mpos", movie_formats: [{ match_values: [0], match_token: "cam id", template: "{cam_id}{reel:03}{cam_pos}0001_YYMMDD_0000.MP4" }] },
      },
    ],
  },
  rows: [
    row("k:fnum", "File Number", { kind: "choice", editable: true, value: 0, label: "Series", options: [[0, "Series", true, null], [1, "Reset", true, null]] }),
    row("k:fpfx", "File Name (prefix)", { kind: "text", editable: true, label: "DSC", max_len: 3, uppercase: true }),
    row("k:ffld", "Folder Name", { kind: "choice", editable: true, value: 0, label: "Standard Form", options: [[0, "Standard Form", true, null], [1, "Date Form", true, null]] }),
    row("k:mfmt", "File Name Format", { kind: "choice", editable: true, value: 0, label: "Cam ID+Reel#+...", options: [[0, "Cam ID+Reel#+...", true, null], [1, "Standard", true, null]] }),
    row("k:mcid", "Camera ID", { kind: "choice", editable: true, value: 0, label: "A", options: [[0, "A", true, null], [1, "B", true, null]] }),
    row("k:mreel", "Reel Number", { kind: "range", editable: true, lo: 1, hi: 999, step: 1, value: 1, label: "1" }),
    row("k:mpos", "Camera Position", { kind: "choice", editable: true, value: 0, label: "C", options: [[0, "C", true, null], [1, "L", true, null]] }),
  ],
  layout: [
    { head: "File/Folder Settings", depth: 0, path: ["File/Folder Settings"], at: [0] },
    { key: "k:fnum", depth: 1 }, { key: "k:fpfx", depth: 1 }, { key: "k:ffld", depth: 1 },
    { head: "File Settings", depth: 0, path: ["File Settings"], at: [1] },
    { key: "k:mfmt", depth: 1 }, { key: "k:mcid", depth: 1 }, { key: "k:mreel", depth: 1 }, { key: "k:mpos", depth: 1 },
  ],
};
$("content").replaceChildren(...drawGroups([fileGrp], "Setup", true));
const filePreviews = $("content").querySelectorAll(".fileprev-pill .strong").map((n) => n.textContent);

// 5. Touch Pad Operation Area 9-zone picker, Cont. Bracket 2D matrix, and 640x480 AF canvas
const tpadDom = drawRow(row("k:op", "Operation Area", {
  kind: "choice", editable: true, value: 0, label: "Whole Screen",
  touch_pad_zones: [{ value: 0, mask: 0xff }, { value: 1, mask: 0xcc }, { value: 2, mask: 0x88 }, { value: 3, mask: 0x0c }, { value: 4, mask: 0xc0 }, { value: 5, mask: 0x33 }, { value: 6, mask: 0x11 }, { value: 7, mask: 0x03 }, { value: 8, mask: 0x30 }],
  options: [
    [0, "Whole Screen", true, null], [1, "Right 1/2", true, null], [2, "Right 1/4", true, null],
    [3, "Upper Right", true, null], [4, "Lower Right", true, null], [5, "Left 1/2", true, null],
    [6, "Left 1/4", true, null], [7, "Upper Left", true, null], [8, "Lower Left", true, null],
  ],
}));
const tpadBtns = tpadDom.querySelectorAll(".tpad-btn").length;

const brkOpts = [];
const brkCellSpecs = [];
let bvi = 0;
for (const ev of ["0.3 EV", "0.5 EV", "0.7 EV", "1.0 EV"]) {
  for (const col of ["3", "5", "7"]) {
    brkCellSpecs.push({ row: ev, col, value: bvi });
    brkOpts.push([bvi++, `${ev.replace(" ", "")} ${col}`, true, null]);
  }
}
const brkDom = drawRow(row("k:brk", "Cont. Bracket", {
  kind: "choice", editable: true, value: 0, label: "0.3EV 3", options: brkOpts,
  bracket_grid: { rows: ["0.3 EV", "0.5 EV", "0.7 EV", "1.0 EV"], cols: ["3", "5", "7"], cells: brkCellSpecs },
}));
const brkCells = brkDom.querySelectorAll("table.brk-tbl button.brk-cell").length;

const afDom = drawRow(row("k:afx", "AF point position X (current)", {
  kind: "range", editable: true, lo: 0, hi: 639, step: 1, value: 160, label: "160",
  af_frame: {
    focus_is_x: true, x_key: "k:afx", y_key: "k:afy",
    x: 160, y: 120, x_lo: 0, x_hi: 639, y_lo: 0, y_hi: 479,
    box_w: 120, box_h: 90, editable: true,
  },
}));
const afCenterTxt = afDom.querySelector(".af-center-btn")?.textContent || "";
const afInputs = afDom.querySelectorAll("input");
const afInputCount = afInputs.length;
const afInputType = afInputs[0]?.getAttribute("type") || "";

console.log(JSON.stringify({
  tcubDisplays, ivFooterLast, ivSpanText, ivSpanDim, ivAeState, ivShState, ivPrState, ivStartNumCount, ivIntNumCount, rflashRows,
  zebraInlineSummary, zebraInlineKeys,
  filePreviews, tpadBtns, brkCells,
  afCenterTxt, afInputCount, afInputType,
}));
""")
    assert got["tcubDisplays"] == ["01:02:03;04", "0A 1B 2C 3D"]
    assert got["ivFooterLast"] is True
    assert got["ivSpanText"] == "Shooting Time: 0h 01min 27sec  (30 shots × 00:03, + 00:01 start)"
    assert got["ivSpanDim"] is True
    assert got["ivAeState"] == {"rowDim": False, "thDim": False, "disabled": False}
    assert got["ivShState"] == {"rowDim": False, "thDim": False, "disabled": False}
    assert got["ivPrState"] == {"rowDim": True, "thDim": True, "disabled": False}
    assert got["ivStartNumCount"] == 2
    assert got["ivIntNumCount"] == 1
    assert got["rflashRows"] == 2
    assert got["zebraInlineSummary"] == "65% – 75% IRE (70% ± 5%)"
    assert got["zebraInlineKeys"] == ["k:zbt", "k:zbs", "k:zbr"]
    assert got["filePreviews"] == ["DCIM/100MSDCF/DSC00001.ARW  (Series)", "A001C0001_YYMMDD_0000.MP4"]
    assert got["tpadBtns"] == 9
    assert got["brkCells"] == 12
    assert got["afCenterTxt"] == "Center (320, 240)"
    assert got["afInputCount"] == 1
    assert got["afInputType"] == "number"


@needs_node
def test_appearance_font_selector_switches_and_resets_js(tmp_path) -> None:
    """Web Settings > Appearance renders the 4-option Font selector defaulting to Inter and resets cleanly."""
    got = run(tmp_path, """
state.settings_tabs = [["🎨 Appearance", "Theme, font, text size..."]];
state.dirs = {}; state.recent = []; state.schemas = [];
state.prefs = { ...state.prefs, theme: "dark", font: "inter", zoom: 1.0, density: 1, prefs_path: "prefs.json",
  page_sets: ["show_raw", "flat_list", "show_no_record"], desktop: [] };
xp.settingsTab = 0;

const initFont = pageFont();
drawSettings();
const pickFont = (lbl) => $("settings").querySelectorAll(".set-row button").find((b) => b.textContent === lbl);
const chosen = {};
for (const lbl of ["System UI", "Ubuntu", "Hack"]) {
  pickFont(lbl).click();
  chosen[lbl] = {
    stored: localStorage.getItem("camset_font"),
    attr: document.documentElement.dataset.font || null,
  };
}
const resetBtn = $("settings").querySelectorAll("button").find((b) => b.textContent === "Reset display & layout defaults…");
resetBtn.click();
$("settings").querySelectorAll("button").find((b) => b.textContent === "Confirm reset").click();
console.log(JSON.stringify({
  initFont,
  chosen,
  afterResetStored: localStorage.getItem("camset_font"),
  afterResetAttr: document.documentElement.dataset.font || null,
}));
""")
    assert got["initFont"] == "inter"
    assert got["chosen"] == {
        "System UI": {"stored": "system", "attr": "system"},
        "Ubuntu": {"stored": "ubuntu", "attr": "ubuntu"},
        "Hack": {"stored": "hack", "attr": "hack"},
    }
    assert got["afterResetStored"] == "inter"
    assert got["afterResetAttr"] is None


@needs_node
def test_all_shipped_definitions_interval_and_bulb_panels_web_dom_invariants(tmp_path) -> None:
    """Across every shipped camera definition that includes Interval Shoot Func. or BULB Timer Settings,
    verify Web panel DOM keeps the Shooting Time pill footer last after the table and renders <=60s bounds as seconds-only."""
    defs_dir = ROOT / "editor" / "definitions"
    cases = []
    for p in sorted(defs_dir.glob("*.json")):
        data = json.loads(p.read_text(encoding="utf-8"))
        for head in ("Interval Shoot Func.", "BULB Timer Settings"):
            raw = [
                s for s in data.get("settings", [])
                if not s.get("copy_of")
                and (s.get("row") or [])[:1] == [head]
                and isinstance(s.get("range"), list) and len(s["range"]) == 2
                or (not s.get("copy_of") and (s.get("row") or [])[:1] == [head] and any(x in s.get("name", "").lower() for x in ("interval shooting", "bulb timer")))
            ]
            if not raw:
                continue
            rows_js = []
            layout_js = [{"head": head, "depth": 0, "path": [head], "at": [0]}]
            seen_keys = set()
            expected = []
            for s in raw:
                k = s["key"]
                if k in seen_keys:
                    continue
                seen_keys.add(k)
                name = s["name"]
                low = name.lower()
                rng = s.get("range")
                if isinstance(rng, list) and len(rng) == 2:
                    lo, hi = int(rng[0]), int(rng[1])
                    step = int(s.get("step") or 1)
                    val = max(lo, min(hi, lo + step))
                    rows_js.append({
                        "key": k, "name": name, "kind": "range", "editable": True,
                        "lo": lo, "hi": hi, "step": step, "value": val, "label": str(val),
                    })
                    is_dur = any(tok in low for tok in ("start time", "shooting interval", "exposure time"))
                    if is_dur:
                        expected.append({"key": k, "name": name, "expectNums": 1 if hi <= 60 else 2})
                else:
                    vals = s.get("values") or []
                    pairs = vals.items() if isinstance(vals, dict) else vals
                    opts = [[int(vk), str(vl), True, None] for vk, vl in list(pairs)[:2]]
                    if not opts:
                        continue
                    rows_js.append({
                        "key": k, "name": name, "kind": "choice", "editable": True,
                        "value": opts[-1][0], "label": opts[-1][1], "options": opts,
                    })
                layout_js.append({"key": k, "depth": 1})
            if any("interval" in e["name"].lower() or "start time" in e["name"].lower() or "exposure time" in e["name"].lower() for e in expected):
                cases.append({"model": p.stem, "head": head, "ui": data.get("camera", {}).get("ui"), "rows": rows_js, "layout": layout_js, "expected": expected})

    assert len(cases) >= 1, "expected at least 1 shipped definition with Interval/BULB timer rows"
    payload = json.dumps(cases)
    got = run(tmp_path, f"""
const cases = {payload};
const results = [];
for (const c of cases) {{
  const grp = {{ name: c.head, color: "#c44", clean_mode: true, ui: c.ui, rows: c.rows, layout: c.layout }};
  $("content").replaceChildren(...drawGroups([grp], "Shooting", true));
  const wrap = $("content").querySelector(".iv-wrap");
  const tbl = wrap?.querySelector("table.iv-tbl");
  const pill = wrap?.querySelector(".iv-span-pill");
  const counts = c.expected.map((e) => {{
    const rowEl = $("content").querySelector(`.iv-row[data-key="${{e.key}}"]`);
    return {{
      key: e.key,
      name: e.name,
      gotNums: rowEl ? rowEl.querySelectorAll("input.iv-num").length : -1,
      expectNums: e.expectNums,
    }};
  }});
  results.push({{
    model: c.model,
    head: c.head,
    hasWrap: !!wrap,
    tblFirst: !!wrap && wrap.firstElementChild === tbl,
    footerLastIfPill: !pill || wrap.lastElementChild === pill,
    counts,
  }});
}}
console.log(JSON.stringify(results));
""")
    for res in got:
        assert res["hasWrap"], f"{res['model']} ({res['head']}): missing .iv-wrap"
        assert res["tblFirst"], f"{res['model']} ({res['head']}): table.iv-tbl must precede footer inside .iv-wrap"
        assert res["footerLastIfPill"], f"{res['model']} ({res['head']}): .iv-span-pill must be last child inside .iv-wrap"
        for c in res["counts"]:
            assert c["gotNums"] == c["expectNums"], f"{res['model']} ({res['head']}) {c['name']}: expected {c['expectNums']} iv-num inputs, got {c['gotNums']}"


@needs_node
def test_16_def_js_panels_iq_rflash_tpad_and_open_memories(tmp_path) -> None:
    """Verify Web JS designer panels handle all 16-definition variants in Node DOM:
    - Movie Settings codec headings never trigger .ck-panel or .ck-mode-wrap
    - ILCE-7M5 3-part 'Fn Menu Settings / Still Upper / 1' renders .fn-grid
    - 3-button Playback Custom Key Setting (+ sampled fixed sibling) renders .ck-panel
    - 1-slot flat Stills Image Quality rows render a 1-column .iq-wrap card
    - Toggle-less Reg. Flash Shooting Set keeps SS Range Min/Max and ISO visible
    - 9-zone Touch Pad Picker renders .tpad-wrap purely from labels
    - Depth-0 internal Camera Set. Memory heading & visible Recall Camera Setting render one Open Memories button."""
    got = run(tmp_path, """
state.memories = "Memories 1, 2, 3";
state.menu = "Still";

const richOpts = Array.from({ length: 28 }, (_, i) => [i, `Bitrate ${i}`, true, null]);
const codecGrp = {
  name: "Image Quality/Rec",
  color: "#c44",
  clean_mode: true,
  ui: { codec_groups: [{
    kind: "movie", heading: ["Movie Settings"], file_format_key: "g:mff",
    formats: [{ label: "XAVC HS 4K", match_values: [0], fps_key: "g:mfr", record_setting_key: "g:mrs0" }],
  }] },
  rows: [
    { key: "g:mff", name: "Movie File Format", kind: "choice", label: "XAVC HS 4K", editable: true, options: [[0, "XAVC HS 4K", true, null], [1, "XAVC S 4K", true, null]] },
    { key: "g:mfr", name: "Rec Frame Rate (XAVC HS 4K)", kind: "choice", label: "24p", editable: true, options: richOpts },
    ...Array.from({ length: 6 }, (_, i) => ({
      key: `g:mrs${i}`, name: `Record Setting ${i} (XAVC HS 4K 24p)`, kind: "choice", label: `Bitrate ${i}`, editable: true, options: richOpts,
    })),
  ],
  layout: [
    { key: "g:mff", depth: 0 },
    { head: "Movie Settings", depth: 0, path: ["Movie Settings"], at: [10] },
    { key: "g:mfr", depth: 1 },
    ...Array.from({ length: 6 }, (_, i) => ({ key: `g:mrs${i}`, depth: 1 })),
  ],
};
$("content").replaceChildren(...drawGroups([codecGrp], "Shooting", true));
const codecResult = {
  codecWrap: !!$("content").querySelector(".codec-wrap"),
  ckPanel: !!$("content").querySelector(".ck-panel"),
  ckModeWrap: !!$("content").querySelector(".ck-mode-wrap"),
};

const fnRows = [];
const fnLayout = [{ head: "Fn Menu Settings (Still)", depth: 0, path: ["Fn Menu Settings (Still)"], at: [8] }];
for (const half of ["Upper", "Lower"]) {
  for (let s = 1; s <= 6; s++) {
    const key = `g:fn_${half}_${s}`;
    fnRows.push({
      key,
      name: `Fn Menu Settings / Still ${half} / ${s}`,
      kind: s === 1 && half === "Upper" ? "choice" : "fixed",
      label: `Fn ${half} ${s}`,
      editable: s === 1 && half === "Upper",
      sampled: !(s === 1 && half === "Upper"),
      options: s === 1 && half === "Upper" ? [[0, "AF", true, null], [1, "ISO", true, null]] : undefined,
    });
    fnLayout.push({ key, depth: 1 });
  }
}
$("content").replaceChildren(...drawGroups([{
  name: "Operation Customize", color: "#ba0", clean_mode: true,
  ui: { panels: [{
    kind: "fn_menu", heading: ["Fn Menu Settings (Still)"],
    fn_groups: [{
      label: "Still", short_label: "Still",
      upper: [1, 2, 3, 4, 5, 6].map((s) => `g:fn_Upper_${s}`),
      lower: [1, 2, 3, 4, 5, 6].map((s) => `g:fn_Lower_${s}`),
    }],
  }] },
  rows: fnRows, layout: fnLayout,
}], "Setup", true));
const hasFnGrid = !!$("content").querySelector(".fn-grid");

const ckOpts = Array.from({ length: 22 }, (_, i) => [i, `Fn ${i}`, true, null]);
const ckGrp = {
  name: "Operation Customize",
  color: "#ba0",
  clean_mode: true,
  ui: { panels: [{
    kind: "custom_keys", heading: ["Custom Key Setting"],
    controls: [
      { key: "g:c1", surface: "top", short_label: "C1" },
      { key: "g:fn", surface: "rear", short_label: "Fn" },
      { key: "g:mv", surface: "top", short_label: "MOVIE" },
    ],
  }] },
  rows: [
    { key: "g:c1", name: "Custom Key(Playback): Custom Button 1", kind: "choice", label: "Protect", editable: true, options: ckOpts },
    { key: "g:fn", name: "Custom Key(Playback): Fn Button", kind: "choice", label: "Send", editable: true, options: ckOpts },
    { key: "g:mv", name: "Custom Key(Playback): MOVIE Button", kind: "fixed", label: "FTP", editable: false, sampled: true },
  ],
  layout: [
    { head: "Custom Key Setting", depth: 0, path: ["Custom Key Setting"], at: [7] },
    { key: "g:c1", depth: 1 },
    { key: "g:fn", depth: 1 },
    { key: "g:mv", depth: 1 },
  ],
};
$("content").replaceChildren(...drawGroups([ckGrp], "Setup", true));
const hasCompactCkPanel = $("content").querySelectorAll(".ck-panel .ck-list-row").length === 3;

const iq1Grp = {
  name: "Image Quality/Rec",
  color: "#c44",
  clean_mode: true,
  ui: { image_quality: { rows: [
    { label: "File Format", standard_key: "g:ff", gate: "always", raw_values: [0, 1], jh_values: [1] },
    { label: "RAW File Type", standard_key: "g:rf", gate: "raw" },
    { label: "JPEG Quality", standard_key: "g:jq", gate: "jh" },
    { label: "JPEG Image Size", standard_key: "g:js", gate: "jh" },
  ] } },
  rows: [
    { key: "g:ff", name: "File Format", kind: "choice", label: "RAW & JPEG", editable: true, options: [[0, "RAW", true, null], [1, "RAW & JPEG", true, null]] },
    { key: "g:rf", name: "RAW File Type", kind: "choice", label: "Lossless Comp (L)", editable: true, options: [[0, "Uncompressed", true, null], [1, "Lossless Comp (L)", true, null]] },
    { key: "g:jq", name: "JPEG Quality", kind: "choice", label: "Fine", editable: true, options: [[0, "Fine", true, null], [1, "Extra fine", true, null]] },
    { key: "g:js", name: "JPEG Image Size", kind: "choice", label: "L: 26M", editable: true, options: [[0, "L: 26M", true, null], [1, "M: 11M", true, null]] },
  ],
  layout: [
    { key: "g:ff", depth: 0 },
    { key: "g:rf", depth: 0 },
    { key: "g:jq", depth: 0 },
    { key: "g:js", depth: 0 },
    { head: "Movie Settings", depth: 0, path: ["Movie Settings"], at: [9] },
  ],
};
$("content").replaceChildren(...drawGroups([iq1Grp], "Shooting", true));
const iq1 = {
  wrap: !!$("content").querySelector(".iq-wrap"),
  headers: [...$("content").querySelectorAll(".iq-tbl thead th")].map((x) => x.textContent),
  rows: $("content").querySelectorAll(".iq-tbl tbody tr").length,
};

const rfGrp = {
  name: "Flash",
  color: "#d29",
  clean_mode: true,
  ui: { panels: [{
    kind: "reg_flash", heading: ["Reg. Flash Shooting Set"],
    slots: [
      { key: "g:iso", label: "ISO", role: "flash_iso", on_value: 0 },
      { key: "g:smin", label: "Minimum Speed", role: "ss_min" },
      { key: "g:smax", label: "Maximum Speed", role: "ss_max" },
    ],
  }] },
  rows: [
    { key: "g:iso", name: "Reg. Flash Shooting Set: ISO", kind: "choice", label: "AUTO", editable: true, options: [["AUTO", 0], ["100", 1], ["200", 2], ["400", 3], ["800", 4], ["1600", 5], ["3200", 6], ["6400", 7], ["12800", 8], ["25600", 9]].map(([l, v]) => [v, l, true, null]) },
    { key: "g:smin", name: "Reg. Flash Shooting Set: Minimum Speed", kind: "choice", label: "1/125", editable: true, options: [[0, "1/125", true, null], [1, "1/250", true, null], [2, "1/500", true, null]] },
    { key: "g:smax", name: "Reg. Flash Shooting Set: Maximum Speed", kind: "choice", label: "1/1000", editable: true, options: [[0, "1/1000", true, null], [1, "1/2000", true, null], [2, "1/4000", true, null]] },
  ],
  layout: [
    { head: "Reg. Flash Shooting Set", depth: 0, path: ["Reg. Flash Shooting Set"], at: [5] },
    { key: "g:iso", depth: 1 },
    { key: "g:smin", depth: 1 },
    { key: "g:smax", depth: 1 },
  ],
};
$("content").replaceChildren(...drawGroups([rfGrp], "Exposure/Color", true));
const rf = {
  wrap: !!$("content").querySelector(".rflash-wrap"),
  rowCount: $("content").querySelectorAll(".rflash-row").length,
  hasMinSelect: !!$("content").querySelector('.rflash-row select'),
};

const tpGrp = {
  name: "Touch Operation",
  color: "#ba0",
  clean_mode: true,
  rows: [{
    key: "g:tp",
    name: "Touch Pad Active Area",
    kind: "choice",
    label: "Whole Screen",
    editable: true,
    touch_pad_zones: [{ value: 0, mask: 0xff }, { value: 1, mask: 0xcc }, { value: 2, mask: 0x88 }, { value: 3, mask: 0x0c }, { value: 4, mask: 0xc0 }, { value: 5, mask: 0x33 }, { value: 6, mask: 0x11 }, { value: 7, mask: 0x03 }, { value: 8, mask: 0x30 }],
    options: ["Whole Screen", "Right 1/2", "Right 1/4", "Upper Right", "Lower Right", "Left 1/2", "Left 1/4", "Upper Left", "Lower Left"]
      .map((l, idx) => [idx, l, true, null]),
  }],
  layout: [{ key: "g:tp", depth: 0 }],
};
$("content").replaceChildren(...drawGroups([tpGrp], "Setup", true));
const hasTpad = !!$("content").querySelector(".tpad-wrap");

const memGrp = {
  name: "Shooting Mode",
  color: "#c44",
  clean_mode: true,
  rows: [
    { key: "g:m1", name: "Recalled mode", kind: "fixed", label: "P", editable: false, internal: true },
    { key: "g:m2", name: "Registered mode", kind: "fixed", label: "A", editable: false, internal: true },
    { key: "g:rc", name: "Recall Camera Setting", kind: "choice", label: "Memory 1", editable: true, options: [[1, "Memory 1", true, null], [2, "Memory 2", true, null]] },
  ],
  layout: [
    { head: "Camera Set. Memory", depth: 0, path: ["Camera Set. Memory"], at: [2], open_memories: true, open_label: "Open Memories 1, 2, 3 ›" },
    { key: "g:m1", depth: 1, open_memories: true, menu_label: "Camera Set. Memory", open_label: "Open Memories 1, 2, 3 ›" },
    { key: "g:m2", depth: 1, open_memories: true, menu_label: "Camera Set. Memory", open_label: "Open Memories 1, 2, 3 ›" },
    { key: "g:rc", depth: 0, open_memories: true, menu_label: "Recall Camera Setting", open_label: "Open Memories 1, 2, 3 ›" },
  ],
};
$("content").replaceChildren(...drawGroups([memGrp], "Shooting", true));
const memBtnTexts = [...$("content").querySelectorAll("button")].filter((b) => b.textContent.includes("Open Memories")).map((b) => b.textContent);

console.log(JSON.stringify({ codecResult, hasFnGrid, hasCompactCkPanel, iq1, rf, hasTpad, memBtnTexts }));
""")
    assert got["codecResult"] == {"codecWrap": True, "ckPanel": False, "ckModeWrap": False}, got
    assert got["hasFnGrid"], got
    assert got["hasCompactCkPanel"], got
    assert got["iq1"]["wrap"] and got["iq1"]["headers"] == ["Parameter", "Value"] and got["iq1"]["rows"] == 4, got
    assert got["rf"] == {"wrap": True, "rowCount": 2, "hasMinSelect": True}, got
    assert got["hasTpad"], got
    assert len(got["memBtnTexts"]) == 2 and all("Open Memories 1, 2, 3" in t for t in got["memBtnTexts"]), got


@needs_node
def test_fn_playback_coalesce_compare_cat_picker_and_subsections(tmp_path) -> None:
    """Verify Web JS fixes for:
    1) Consecutive sibling Fn Menu headings (Still+Movie then Playback) coalesce into one card with all 3 tabs.
    2) High-option (>=15) categorized cell in cmpPick renders .cmp-picker-browser with rail + search and commits picks.
    3) Compare rows with sub_group render tr.cmp-subhead fold/unfold + Copy section ▾ menu."""
    got = run(tmp_path, """
state.file = { name: "A.DAT", opened: 1, editable: true };
state.menus = [];
state.menu = "Still";

// 1. Two-heading Fn Menu Settings (Still/Movie + Playback) coalesces into 1 grid with 3 tabs and unified heading
const mkFn = (key, name, label) => ({ key, name, kind: "choice", label: label || "ISO", editable: true, options: [[0, "ISO", true, null], [1, "AF", true, null]] });
const fn2Rows = [];
const fn2Layout = [{ head: "Fn Menu Settings (Still)", depth: 0, path: ["Fn Menu Settings"], at: [8] }];
for (const bank of ["Still", "Movie"]) {
  for (const half of ["Upper", "Lower"]) {
    for (let s = 1; s <= 6; s++) {
      const k = `g:fn_${bank}_${half}_${s}`;
      fn2Rows.push(mkFn(k, `Fn Menu Settings / ${bank} ${half} / ${s}`, `${bank} ${s}`));
      fn2Layout.push({ key: k, depth: 1 });
    }
  }
}
fn2Layout.push({ head: "Fn Menu Settings (Playback)", depth: 0, path: ["Fn Menu Settings"], at: [9] });
for (const half of ["Upper", "Lower"]) {
  for (let s = 1; s <= 6; s++) {
    const k = `g:fn_pb_${half}_${s}`;
    fn2Rows.push(mkFn(k, `Fn Menu Settings / Playback ${half} / ${s}`, `Pb ${s}`));
    fn2Layout.push({ key: k, depth: 1 });
  }
}
$("content").replaceChildren(...drawGroups([{
  name: "Operation Customize", color: "#ba0", clean_mode: true,
  ui: { panels: [{
    kind: "fn_menu", heading: ["Fn Menu Settings"],
    fn_groups: [
      { label: "Still", short_label: "Still", upper: [1, 2, 3, 4, 5, 6].map((s) => `g:fn_Still_Upper_${s}`), lower: [1, 2, 3, 4, 5, 6].map((s) => `g:fn_Still_Lower_${s}`) },
      { label: "Movie", short_label: "Movie", upper: [1, 2, 3, 4, 5, 6].map((s) => `g:fn_Movie_Upper_${s}`), lower: [1, 2, 3, 4, 5, 6].map((s) => `g:fn_Movie_Lower_${s}`) },
      { label: "Playback", short_label: "Playback", upper: [1, 2, 3, 4, 5, 6].map((s) => `g:fn_pb_Upper_${s}`), lower: [1, 2, 3, 4, 5, 6].map((s) => `g:fn_pb_Lower_${s}`) },
    ],
  }] },
  rows: fn2Rows, layout: fn2Layout,
}], "Setup", true));
const fnWraps = $("content").querySelectorAll(".fn-grid-wrap").length;
const fnTabs = [...$("content").querySelectorAll(".fn-tabs button.sel")].map((b) => b.textContent);
const fnHeads = [...$("content").querySelectorAll(".rowhead .name")].map((n) => n.textContent);
const pbTabBtn = [...$("content").querySelectorAll(".fn-tabs button.sel")].find((b) => b.textContent === "Playback");
if (pbTabBtn) pbTabBtn.click();
const pbTileVal = $("content").querySelector('.fn-tile[data-key="g:fn_pb_Upper_1"] .fn-val')?.textContent || "";

// 2. Compare sub-headings + Copy section + inline categorized browser inside cmpPick
const bigOpts = Array.from({ length: 18 }, (_, i) => [i, i < 6 ? `FocusOpt ${i}` : i < 12 ? `ExpOpt ${i}` : `SetupOpt ${i}`, true, null]);
const bigCats = [
  { name: "Focus", color: "#4a9", values: [0, 1, 2, 3, 4, 5] },
  { name: "Exposure/Color", color: "#c44", values: [6, 7, 8, 9, 10, 11] },
  { name: "Setup", color: "#ba0", values: [12, 13, 14, 15, 16, 17] },
];
const cmpJ = {
  editable: true,
  cols: [
    { src: "a", section: 0, name: "A Live", editable: true },
    { src: "a", section: 1, name: "A Mem 1", editable: true },
  ],
  counts: [0, 1],
  total: 2,
  shown: 2,
  diffs: 1,
  entry: "all",
  entries: [],
  sections: [[0, "Live"], [1, "Memory 1"]],
  rows: [
    {
      tab: "Setup", group: "Operation Customize", sub_group: "Custom Key/Dial Set. (Still)", color: "#ba0",
      key: "g:ck1", name: "Custom Key (Still): Custom Button 1", differs: true, mark: "differs",
      arrows: [[true, true]],
      cells: [{ text: "FocusOpt 0", stored: true, present: true, editable: true, key: "g:ck1" }, { text: "ExpOpt 6", stored: true, present: true, editable: true, key: "s:ck1", differs: true }],
    },
    {
      tab: "Setup", group: "Operation Customize", sub_group: "Fn Menu (Playback)", color: "#ba0",
      key: "g:fn1", name: "Fn Menu Settings / Playback Upper / 1", differs: false, mark: "same",
      arrows: [[false, false]],
      cells: [{ text: "AF", stored: true, present: true, editable: true, key: "g:fn1" }, { text: "AF", stored: true, present: true, editable: true, key: "s:fn1" }],
    },
  ],
};
cmp.last = cmpJ;
view.mode = "compare";
const { table } = cmpTable(cmpJ);
$("content").replaceChildren(table);
const subHeadsBefore = [...table.querySelectorAll("tr.cmp-subhead .cmp-fold")].map((x) => x.textContent);
const hasCopySectionBtn = [...table.querySelectorAll("tr.cmp-subhead button")].some((b) => b.textContent === "Copy section ▾");
const firstSubFold = table.querySelector("tr.cmp-subhead .cmp-fold");
if (firstSubFold) table.dispatchEvent({ type: "click", target: firstSubFold });
const rowsAfterSubFold = document.querySelectorAll('#content tr[data-key="g:ck1"]').length;
const rowsSiblingKept = document.querySelectorAll('#content tr[data-key="g:fn1"]').length;

// Open cmpPick on a high-option categorized cell
const calls = [];
api = async (name, body) => {
  calls.push({ name, body });
  if (name === "compare_cell") {
    return {
      row: {
        key: "g:ck1", name: "Custom Key (Still): Custom Button 1", kind: "choice", value: 0, label: "FocusOpt 0",
        editable: true, categories: bigCats, options: bigOpts,
      },
    };
  }
  return { ok: true };
};
const tdCell = document.querySelector('#content tr[data-key="g:fn1"] td.cmp-v');
(async () => {
  await cmpPick(cmpJ, cmpJ.rows[0], 0, tdCell);
  const hasBrowser = !!document.querySelector(".cmp-picker.cmp-picker-cat .cmp-picker-browser");
  const catBtn = [...document.querySelectorAll(".cmp-picker-browser .fp-cat-btn")].find((b) => b.textContent.includes("Exposure/Color"));
  if (catBtn) catBtn.click();
  const expCountAfterCat = document.querySelectorAll(".cmp-picker-browser .fp-opt").length;
  const searchIn = document.querySelector(".cmp-picker-browser .fp-search-in");
  if (searchIn) { searchIn.value = "ExpOpt 8"; searchIn.dispatchEvent({ type: "input" }); }
  const matchAfterSearch = [...document.querySelectorAll(".cmp-picker-browser .fp-opt")].map((b) => b.textContent);
  const pickBtn = document.querySelector(".cmp-picker-browser .fp-opt");
  if (pickBtn) await pickBtn.click();
  const setCall = (sent.find(([w]) => w === "set") || [])[1];

  console.log(JSON.stringify({
    fnWraps, fnTabs, fnHeads, pbTileVal,
    subHeadsBefore, hasCopySectionBtn, rowsAfterSubFold, rowsSiblingKept,
    hasBrowser, expCountAfterCat, matchAfterSearch, setVal: setCall ? setCall.value : null,
  }));
})();
""")
    assert got["fnWraps"] == 1, got
    assert got["fnTabs"] == ["Still", "Movie", "Playback"], got
    assert got["fnHeads"] == ["Fn Menu Settings"], got
    assert got["pbTileVal"] == "Pb 1", got
    assert len(got["subHeadsBefore"]) == 2 and got["hasCopySectionBtn"], got
    assert got["rowsAfterSubFold"] == 0 and got["rowsSiblingKept"] == 1, got
    assert got["hasBrowser"] and got["expCountAfterCat"] == 6, got
    assert got["matchAfterSearch"] == ["ExpOpt 8"] and got["setVal"] == 8, got


@needs_node
def test_web_sidebar_grid_and_table_resizing(tmp_path):
    """Web editor CSS keeps .egrid th unclipped and lets .sized tables ignore min/max clamps; #side-split and
    #grid-head update CSS custom properties and reset cleanly without inserting non-.row children into .grid."""
    page = PAGE.read_text(encoding="utf-8")
    assert "table.egrid th { position: relative; overflow: visible; }" in page
    assert "table.egrid.sized :is(th, td):not(.cmp-gap) { min-width: 0; max-width: none; }" in page
    assert "table.egrid.sized tbody td:first-child:not([colspan]) { min-width: 0; max-width: none; }" in page
    assert "table.egrid.sized .cmp-v > span { max-width: none; }" in page
    assert "#app.cmp-records #side { display: none; }" in page
    assert "#app.compare #side" not in page
    got = run(tmp_path, """
const app = $("app"), side = $("side"), sideSplit = $("side-split"), head = $("grid-head");
app.append(side, sideSplit, head);
const gName = el("span", { class: "colgrip", "data-gcol": "name" });
const gCtl = el("span", { class: "colgrip", "data-gcol": "ctl" });
head.append(el("span", { class: "colh" }, "Setting", gName), el("span", { class: "colh" }, "Value", gCtl));
sideSplit.dispatchEvent({ type: "keydown", key: "ArrowRight", preventDefault() {} });
const sideAfter = app.style.getPropertyValue("--side-w");
sideSplit.dispatchEvent({ type: "dblclick" });
const sideReset = app.style.getPropertyValue("--side-w");
gName.dispatchEvent({ type: "keydown", key: "ArrowRight", bubbles: true, preventDefault() {}, stopPropagation() {} });
gCtl.dispatchEvent({ type: "keydown", key: "ArrowLeft", bubbles: true, preventDefault() {}, stopPropagation() {} });
const gridAfter = [app.style.getPropertyValue("--grid-name-w"), app.style.getPropertyValue("--grid-ctl-w")];
gName.dispatchEvent({ type: "dblclick", bubbles: true });
gCtl.dispatchEvent({ type: "dblclick", bubbles: true });
const gridReset = [app.style.getPropertyValue("--grid-name-w"), app.style.getPropertyValue("--grid-ctl-w")];
const t = el("table", { class: "egrid cmp" },
  el("thead", {}, el("tr", {}, el("th", { class: "cmp-name" }, "Setting"), el("th", { class: "cmp-col" }, "A"))),
  el("tbody", {}, el("tr", {}, el("td", { class: "cmp-name" }, "ISO"), el("td", { class: "cmp-v" }, "100"))));
wireTableGrips(t, "test_sized", [200, 180]);
console.log(JSON.stringify({
  sideAfter, sideReset, gridAfter, gridReset,
  tableSized: t.classList.contains("sized"),
  gridHeadInsideContent: $("content").contains(head),
}));
""")
    assert got["sideAfter"] == "206px" and got["sideReset"] == ""
    assert got["gridAfter"] == ["236px", "204px"] and got["gridReset"] == ["", ""]
    assert got["tableSized"] is True and got["gridHeadInsideContent"] is False


@needs_node
def test_file_menu_close_and_open_with_override(tmp_path):
    """Edit mode's File menu opens .cmp-menu with Open…, Save / Download, Revert all edits, and Close file (posting
    close_all to return to Welcome), and Expert mode's Open with… button posts override_definition."""
    got = run(tmp_path, """
(async () => {
state = {
  rev: "1",
  file: { name: "CAMSET01.DAT", source: "disk", model: "ILCE-1M2", model_words: "ILCE-1M2 · α1 II",
    firmware: "4.00", editable: true, changes: 2, can_save: true, can_save_as: true,
    definition: { text: "ILCE-1M2 fw 4.00", tip: "tip", model: "ILCE-1M2", firmware: "4.00", source: "built-in", chosen: false } },
  compare: { b: null, base: null },
  prefs: { expert: true, expert_tech_details: true },
  targets: [[0, "Live", true]],
  tabs: ["Shoot"],
  recent: [{ name: "OLD.DAT", path: "OLD.DAT" }],
  sample: true,
  samples: [{ model: "ILCE-1M2", model_words: "ILCE-1M2", firmware: "4.00", draft: false, partly_verified: false }],
  schemas: [
    { model: "ILCE-1M2", firmwares: "4.00", origin: "built-in", overridden: false, active: true, src: "ILCE-1M2_fw4.00.json" },
    { model: "ILCE-1", firmwares: "4.00", origin: "built-in", overridden: false, active: false, src: "ILCE-1_fw4.00.json" },
  ],
  link: { text: "USB", state: "idle", up: null },
  camera: { link: true, button: { text: "USB", up: null, tip: "USB" } },
  edits: 2, total_edits: 2, history: 2,
};
view.mode = "edit";
$("b-file").click();
const menuLabels = [...document.querySelectorAll(".cmp-menu button")].map((b) => b.textContent.trim());
const closeBtn = [...document.querySelectorAll(".cmp-menu button")].find((b) => b.textContent.includes("Close file"));
const sentActions = [];
act = async (name, body) => {
  sentActions.push([name, body]);
  if (name === "close_all") { state.file = null; state.edits = 0; state.total_edits = 0; }
  return { ok: true };
};
ask = async () => true;
closeBtn.click();
await tick();
await tick();
const afterCloseWelcome = onWelcomePage();

// Test Expert Open with… menu
state.file = { name: "CAMSET01.DAT", source: "disk", model: "ILCE-1M2", firmware: "4.00", editable: true, changes: 0,
  definition: { text: "ILCE-1M2 fw 4.00", tip: "tip", model: "ILCE-1M2", firmware: "4.00", source: "built-in", chosen: false } };
drawFile(state.file);
const owBtn = $("file").querySelector("#b-open-with");
if (owBtn) owBtn.click();
const owLabels = [...document.querySelectorAll(".cmp-menu button")].map((b) => b.textContent.trim());
const pickAlt = [...document.querySelectorAll(".cmp-menu button")].find((b) => b.textContent.includes("ILCE-1 firmware 4.00"));
if (pickAlt) pickAlt.click();
await tick();
await tick();
console.log(JSON.stringify({ menuLabels, sentActions, afterCloseWelcome, hasOpenWith: !!owBtn, owLabels }));
})();
""")
    assert any("Open…" in x for x in got["menuLabels"]), got["menuLabels"]
    assert any("Read FTP from camera" in x for x in got["menuLabels"]), got["menuLabels"]
    assert any("Save / Download" in x for x in got["menuLabels"]), got["menuLabels"]
    assert any("Revert all edits (2)" in x for x in got["menuLabels"]), got["menuLabels"]
    assert any("Close file" in x for x in got["menuLabels"]), got["menuLabels"]
    assert got["afterCloseWelcome"] is True
    assert ["close_all", {"discard": True}] in got["sentActions"], got["sentActions"]
    assert got["hasOpenWith"] is True
    assert ["override_definition", {"index": 1}] in got["sentActions"], got["sentActions"]


@needs_node
def test_desktop_and_web_welcome_connect_and_file_menu_parity(tmp_path):
    """Decision 29 parity check: Web Welcome cards, Connect footer button, and File menu mirror Desktop
    (`main_page.rs`, `connect.rs`, `top_bar.rs`), and non-loopback `ftp_allowed: false` disables FTP items cleanly."""
    main_rs = (ROOT / "editor" / "src" / "pages" / "main_page.rs").read_text(encoding="utf-8")
    welcome_src = main_rs.split("pub(crate) fn welcome_view", 1)[1].split("pub(crate) fn sample_groups_by_tier", 1)[0]
    card_titles = list(dict.fromkeys(re.findall(r'Self::welcome_card\(ui,\s*"([^"]+)"', welcome_src)))
    assert card_titles == ["⬇ Read from camera", "📂 Open a settings file", "✨ Explore a sample"], card_titles
    assert "FTP" not in welcome_src
    missing_helper_sub = re.search(r'else\s*\{\s*"([^"]+)"\.to_string\(\)\s*\}', welcome_src).group(1)

    connect_rs = (ROOT / "editor" / "src" / "camera" / "connect.rs").read_text(encoding="utf-8")
    connect_src = connect_rs.split("fn connect_dialog_ui", 1)[1]
    assert "Connect and read from camera" in connect_src
    assert "Read FTP from camera" not in connect_src

    top_bar_rs = (ROOT / "editor" / "src" / "window" / "top_bar.rs").read_text(encoding="utf-8")
    file_menu_src = top_bar_rs.split("fn file_menu", 1)[1].split("fn recent_menu", 1)[0]
    for desktop_label in (
        "Open…",
        "FTP Settings (FTPSET.DAT)…",
        "⬇ Read FTP from camera",
        "Recent",
        "Samples",
        "Export CSV…",
        "📂 Backups…",
        "🕓 Edit history…",
        "Close file",
    ):
        assert desktop_label in file_menu_src, f"missing {desktop_label!r} in top_bar.rs:file_menu"

    ftp_rs = (ROOT / "editor" / "src" / "pages" / "ftp.rs").read_text(encoding="utf-8")
    ftp_empty_src = ftp_rs.split("pub(crate) fn ftp_page", 1)[1].split("let server_count =", 1)[0]
    assert "FTP Transfer Settings" in ftp_empty_src
    assert "Open FTPSET.DAT…" in ftp_empty_src
    assert "⬇ Read FTP from camera" in ftp_empty_src

    got = run(tmp_path, """
(async () => {
  const baseState = (hasHelper, ftpAllowed = true) => ({
    rev: "1",
    file: null,
    compare: { b: null, base: null },
    prefs: {},
    targets: [[0, "Live", true]],
    tabs: [],
    recent: [],
    sample: true,
    samples: [{ model: "ILCE-1M2", model_words: "ILCE-1M2", firmware: "4.00", draft: false, partly_verified: false }],
    link: { text: "USB", state: "idle", up: null, has_helper: hasHelper },
    camera: { link: hasHelper, button: hasHelper ? { text: "USB", up: null, tip: "USB" } : null },
    read_sub: "Studio camera over the network",
    open_sub: "A settings file the camera saved.",
    not_sony: "Not affiliated with Sony.",
    ftp_allowed: ftpAllowed,
    ftp_disabled_why: ftpAllowed ? null : "Encrypted FTP settings stay on the desktop.",
    edits: 0,
    total_edits: 0,
    can_undo: false,
    can_redo: false,
  });

  state = baseState(true);
  const wWith = welcome();
  const cardsWith = wWith.querySelectorAll(".cards .card .ct").map((n) => n.textContent.trim());

  state = baseState(false);
  const wWithout = welcome();
  const cardsWithout = wWithout.querySelectorAll(".cards .card .ct").map((n) => n.textContent.trim());
  const readCardWithout = wWithout.querySelectorAll(".cards .card")[1].textContent;

  // Connect dialog footer matches Desktop (no Read FTP from camera button)
  state = baseState(true);
  xp.camera = { link: "usb", found: [], known: [], steps: [], checks: [], steps_open: false, helper: "camset_probe" };
  drawConnect();
  const connectBtns = $("connect").querySelectorAll("button").map((b) => b.textContent.trim());

  // File menu parity (loopback allowed)
  state = baseState(true, true);
  view.mode = "edit";
  $("b-file").click();
  const menuLabel = (b) => {
    const k = b.querySelector(".menu-key");
    const t = b.textContent.trim();
    return k ? t.slice(0, t.length - k.textContent.length).trim() : t;
  };
  const menuAllowed = [...document.querySelectorAll(".cmp-menu button")].map((b) => ({
    text: menuLabel(b),
    off: b.classList.contains("off"),
    title: b.title || "",
  }));

  // File menu parity (LAN blocked): close the open trigger menu first so the click reopens it
  $("b-file").click();
  state = baseState(true, false);
  $("b-file").click();
  const menuBlocked = [...document.querySelectorAll(".cmp-menu button")].map((b) => ({
    text: menuLabel(b),
    off: b.classList.contains("off"),
    title: b.title || "",
  }));

  // pages.ftp.load avoids /api/ftp_state when ftp_allowed is false
  const ftpApiCalls = [];
  api = async (name, body) => { ftpApiCalls.push([name, body]); return { open: false }; };
  const ftpPayload = await pages.ftp.load();
  const ftpNodes = pages.ftp.draw(ftpPayload);
  $("content").replaceChildren(...ftpNodes);
  const ftpHeading = $("content").querySelector("h1").textContent;
  const ftpBtns = $("content").querySelectorAll("button").map((b) => ({ text: b.textContent.trim(), disabled: !!b.disabled }));
  const ftpWarn = $("content").querySelector(".warn").textContent;

  // Empty state with has_helper: false omits Read FTP button
  state = baseState(false, true);
  $("content").replaceChildren(...drawFtp({ open: false }));
  const ftpBtnsNoHelper = $("content").querySelectorAll("button").map((b) => b.textContent.trim());

  console.log(JSON.stringify({
    cardsWith,
    cardsWithout,
    readCardWithout,
    connectBtns,
    menuAllowed,
    menuBlocked,
    ftpApiCalls,
    ftpHeading,
    ftpBtns,
    ftpWarn,
    ftpBtnsNoHelper,
  }));
})();
""")

    norm = lambda s: s.replace("\ufe0e", "")
    cards_with = [norm(t) for t in got["cardsWith"]]
    cards_without = [norm(t) for t in got["cardsWithout"]]
    assert cards_with == card_titles, got["cardsWith"]
    assert cards_without == [card_titles[1], card_titles[0], card_titles[2]], got["cardsWithout"]
    assert missing_helper_sub in got["readCardWithout"], got["readCardWithout"]
    assert not any("FTP" in t for t in cards_with + cards_without)
    assert "Connect and read from camera" in got["connectBtns"], got["connectBtns"]
    assert not any("Read FTP" in t for t in got["connectBtns"]), got["connectBtns"]

    allowed_texts = [norm(x["text"]) for x in got["menuAllowed"]]
    for expected in (
        "Open…",
        "FTP Settings (FTPSET.DAT)…",
        "⬇ Read FTP from camera",
        "Recent",
        "Samples…",
        "Save / Download",
        "Export CSV…",
        "📂 Backups…",
        "🕓 Edit history…",
        "Close file",
    ):
        assert expected in allowed_texts, f"missing {expected!r} in {allowed_texts}"
    ftp_open_allowed = next(x for x in got["menuAllowed"] if norm(x["text"]) == "FTP Settings (FTPSET.DAT)…")
    ftp_read_allowed = next(x for x in got["menuAllowed"] if norm(x["text"]) == "⬇ Read FTP from camera")
    assert ftp_open_allowed["off"] is False and ftp_read_allowed["off"] is False

    ftp_open_blocked = next(x for x in got["menuBlocked"] if norm(x["text"]) == "FTP Settings (FTPSET.DAT)…")
    ftp_read_blocked = next(x for x in got["menuBlocked"] if norm(x["text"]) == "⬇ Read FTP from camera")
    assert ftp_open_blocked["off"] is True and ftp_read_blocked["off"] is True
    assert "desktop" in ftp_open_blocked["title"] and "desktop" in ftp_read_blocked["title"]

    assert got["ftpApiCalls"] == [], got["ftpApiCalls"]
    assert got["ftpHeading"] == "FTP Transfer Settings", got["ftpHeading"]
    assert got["ftpWarn"] == "Encrypted FTP settings stay on the desktop.", got["ftpWarn"]
    assert [{"text": norm(b["text"]), "disabled": b["disabled"]} for b in got["ftpBtns"]] == [
        {"text": "Open FTPSET.DAT…", "disabled": True},
        {"text": "⬇ Read FTP from camera", "disabled": True},
    ], got["ftpBtns"]
    assert [norm(t) for t in got["ftpBtnsNoHelper"]] == ["Open FTPSET.DAT…"], got["ftpBtnsNoHelper"]


@needs_node
def test_web_settings_shows_https_status_and_plain_http_warning(tmp_path):
    """Web Settings > Camera support & web page displays live HTTPS (TLS) controls and status summaries."""
    got = run(tmp_path, """
(() => {
  const renderTab = (tls, mode, summary, customPaths = false) => {
    state = {
      rev: "1",
      prefs: {
        web_port: 8642, web_running_port: 8642, web_local_only: false, web_running_local_only: false,
        web_at_start: false, web_allow_ftp: false, web_tls: tls, web_running_tls: tls,
        web_tls_custom: mode === "custom", web_running_tls_custom: mode === "custom",
        web_tls_has_custom_paths: customPaths, web_tls_mode: mode, web_tls_summary: summary,
      },
      ftp_allowed: tls,
      settings_tabs: [["Appearance", ""], ["Camera", ""], ["Editing", ""], ["Files", ""], ["Definitions", ""], ["About", ""]],
      schemas: [],
      dirs: { originals: "orig", camera: "cam" },
      web_url: tls ? "https://studio.local:8642" : "http://studio.local:8642",
    };
    xp.windows.settings = true;
    xp.settingsTab = 4;
    xp.keys.settings = null;
    drawSettings();
    return $("settings").textContent;
  };
  console.log(JSON.stringify({
    off: renderTab(false, "off", null),
    selfSigned: renderTab(true, "self-signed", "self-signed ECDSA P-256 (SHA-256 abcd)"),
    custom: renderTab(true, "custom", "custom certificate (cert.pem, SHA-256 1234)", true),
  }));
})();
""")
    assert "Use HTTPS (TLS)" in got["off"]
    assert "plain HTTP" in got["off"]
    assert "Active TLS: self-signed ECDSA P-256" in got["selfSigned"], got["selfSigned"]
    assert "encrypted on the network" in got["selfSigned"]
    assert "Active TLS: custom certificate (cert.pem" in got["custom"], got["custom"]
    assert "Custom PEM" in got["custom"]


@needs_node
def test_desktop_and_web_compare_ftp_settings_and_windows_parity(tmp_path):
    """Compare toolbar/menus, open FTP workspace, and Settings web-vs-desktop permissions stay coupled to Rust source."""
    import re

    top_bar_rs = (ROOT / "editor" / "src" / "window" / "top_bar.rs").read_text(encoding="utf-8")
    for label in (
        "Edit",
        "Compare",
        "File ⏷",
        "Save",
        "↺ Undo",
        "↻ Redo",
        "⬇ Read",
        "⬆ Write…",
        "⚙ Settings",
        "Editing:",
        "Compare ⏷",
        "Base ⏷",
        "{letter} ⏷",
        "⇄ Swap A ↔ B",
        "Save All",
        "Export CSV…",
        "Show raw values",
        "Record map",
        "Move B to File A (for Edit)",
        "Close all files",
        "Close Base",
        "⬇ Read from camera",
        "↩ Revert all edits",
        "Close {letter}",
    ):
        assert label in top_bar_rs, f"missing {label!r} in top_bar.rs"

    ftp_rs = (ROOT / "editor" / "src" / "pages" / "ftp.rs").read_text(encoding="utf-8")
    for label in (
        "FTP Settings",
        "⬇ Read FTP from camera",
        "⬆ Write FTP to camera…",
        "Revert all",
        "Close FTP",
        "Reveal masked fields",
        "FTP Server Profiles (",
    ):
        assert label in ftp_rs, f"missing {label!r} in ftp.rs"

    web_mod_rs = (ROOT / "editor" / "src" / "web" / "mod.rs").read_text(encoding="utf-8")
    m_page_sets = re.search(r"const WEB_EDITABLE_PREFS:\s*\[&str;\s*\d+\]\s*=\s*\[(.*?)\];", web_mod_rs, re.S)
    assert m_page_sets, "Could not parse WEB_EDITABLE_PREFS in editor/src/web/mod.rs"
    page_sets = re.findall(r'"([^"]+)"', m_page_sets.group(1))
    assert len(page_sets) >= 24, page_sets

    camera_prefs_rs = (ROOT / "editor" / "src" / "web" / "camera_prefs.rs").read_text(encoding="utf-8")
    m_desktop = re.search(r'"desktop":\s*\[(.*?)\]', camera_prefs_rs, re.S)
    assert m_desktop, "Could not parse desktop list in editor/src/web/camera_prefs.rs"
    desktop_prefs = re.findall(r'"([^"]+)"', m_desktop.group(1))
    assert set(desktop_prefs) == {"theme", "light", "highlight_mode", "highlight_color", "font", "zoom", "density"}, desktop_prefs

    got = run(tmp_path, f"""
(async () => {{
  const pageSets = {json.dumps(page_sets)};
  const desktopPrefs = {json.dumps(desktop_prefs)};
  const fileA = {{ name: "A.DAT", model: "ILCE-1M2", model_words: "ILCE-1M2", saved: "today", changes: 2, editable: true, send_blocked: false, source: "disk", badge: {{ kind: "ok", text: "ok" }} }};
  const fileB = {{ name: "B.DAT", model: "ILCE-1M2", model_words: "ILCE-1M2", saved: "today", changes: 1, editable: true, send_blocked: false, source: "disk", badge: {{ kind: "ok", text: "ok" }} }};
  const baseF = {{ name: "BASE.DAT", model: "ILCE-1M2", model_words: "ILCE-1M2", saved: "today", badge: {{ kind: "ok", text: "ok" }} }};
  state = {{
    rev: "1",
    file: fileA,
    compare: {{ b: fileB, base: baseF, cols: [["base", 0], ["a", 0], ["b", 0]] }},
    prefs: {{
      expert: true,
      expert_mode_copies: false,
      expert_all_memories: false,
      expert_hidden_settings: false,
      expert_record_pages: true,
      expert_tech_details: false,
      expert_unlock_edits: false,
      expert_quiet_link: false,
      expert_skip_pre_write_read: false,
      expert_skip_post_write_verify: false,
      show_record_ids: false,
      show_proof: false,
      show_raw: false,
      flat_list: false,
      show_no_record: false,
      matrix_only_diff: false,
      all_memory_cols: false,
      search_all_tabs: false,
      allow_unobserved: false,
      allow_raw_edits: false,
      backup_on_save: true,
      reopen_last: false,
      page_sets: pageSets,
      desktop: desktopPrefs,
      web_port: 8642,
      web_local_only: false,
      web_at_start: false,
      web_allow_ftp: false,
      web_tls: false,
      web_tls_mode: "off",
    }},
    targets: [[0, "Live", true]],
    all_column_sets: [0],
    tabs: [],
    recent: [{{ name: "CAMSET01.DAT", path: "CAMSET01.DAT" }}],
    history: 2,
    edits: 2,
    total_edits: 3,
    settings_tabs: {SETTINGS_TABS},
    schemas: [],
    dirs: {{ originals: "orig", camera: "cam" }},
    link: {{ text: "USB", state: "idle", up: null, has_helper: true }},
    camera: {{ link: true, button: {{ text: "USB", up: null, tip: "USB" }} }},
    places: true,
    ftp_allowed: true,
  }};

  cmpRender(state, fileA);
  view.mode = "compare";
  cmpRender(state, fileA);
  const grabMenu = (id) => {{
    const btn = $(id);
    btn.click();
    const items = [...document.querySelectorAll(".cmp-menu button")].map((b) => {{
      const k = b.querySelector(".menu-key");
      const t = b.textContent.trim();
      return k ? t.slice(0, t.length - k.textContent.length).trim() : t;
    }});
    btn.click();
    return items;
  }};
  const cmpMenu = grabMenu("b-cmp-menu");
  const baseMenu = grabMenu("b-menu-base");
  const aMenu = grabMenu("b-menu-a");
  const bMenu = grabMenu("b-menu-b");

  const ftpNodes = drawFtp({{
    open: true,
    name: "FTPSET01.DAT",
    model: "ILCE-1M2",
    firmware: "4.00",
    records: 12,
    edits: 1,
    has_helper: true,
    busy: false,
    live_servers: true,
    servers: [{{ index: 0, label: "Server 1", summary: "ftp.example.com", edits: 1 }}],
    live_server: {{
      slot: 0, server_id: 1, display_name: "Studio", host_name: "ftp.example.com", port: 21,
      destination_dir: "/", user_name: "cam", password_exists: true, password_entered: true,
      passive_mode: 1, secure_protocol: 0, directory_hierarchy: 0, overwrite: 0, root_cert_error: 0,
      changed_fields: ["host_name"],
    }},
    live_choices: {{}},
    general_fields: [{{ record_id: 1, id_hex: "0x0001", slot: 0, label: "Auto FTP", kind: "flag", uint: 1, changed: false, choices: [] }}],
  }});
  $("content").replaceChildren(...ftpNodes);
  const ftpButtons = $("content").querySelectorAll(".ftp-bar button").map((b) => b.textContent.trim());
  const ftpText = $("content").textContent;

  const settingsCheckboxes = [];
  const settingsButtons = [];
  xp.camera = {{ link: "usb", ip: "", busy: false, msg: "", detail: "", text: "", found: [], found_line: "", known: [], learned: "", steps: [], checks: [], steps_open: false, helper: "camset_probe", probe_custom: false, login_saved: false, login_allowed: false, sdk: null }};
  for (let tab = 0; tab < 6; tab++) {{
    xp.windows.settings = true;
    xp.settingsTab = tab;
    xp.keys.settings = null;
    drawSettings();
    for (const lbl of $("settings").querySelectorAll("label.check")) {{
      const input = lbl.querySelector("input[type=checkbox]");
      if (input) settingsCheckboxes.push({{ tab, label: lbl.textContent.trim(), disabled: !!input.disabled }});
    }}
    for (const btn of $("settings").querySelectorAll("button")) {{
      settingsButtons.push({{ tab, text: btn.textContent.trim(), disabled: !!btn.disabled }});
    }}
  }}
  view.page = "tab";
  view.tab = "Shooting";
  const scopeBtns = scopeSwitch({{ all_tabs: true }}).querySelectorAll("button").map((b) => ({{
    text: b.textContent.trim(),
    disabled: !!b.disabled,
  }}));

  console.log(JSON.stringify({{ cmpMenu, baseMenu, aMenu, bMenu, ftpButtons, ftpText, settingsCheckboxes, settingsButtons, scopeBtns }}));
}})();
""")

    norm = lambda s: s.replace("\ufe0e", "")
    cmp_menu = [norm(x) for x in got["cmpMenu"]]
    for want in ("Save All (download A & B)", "Swap A ↔ B", "Export CSV…", "📂 Backups…", "Close all files"):
        assert want in cmp_menu, f"missing {want!r} in Compare menu: {cmp_menu}"
    base_menu = [norm(x) for x in got["baseMenu"]]
    for want in ("Open…", "CAMSET01.DAT", "Close Base"):
        assert want in base_menu, f"missing {want!r} in Base menu: {base_menu}"
    for label, menu in (("A", got["aMenu"]), ("B", got["bMenu"])):
        normed = [norm(x) for x in menu]
        for want in ("Open…", "⬇ Read from camera", f"Download {label}", "⬆ Write to camera…", "🕓 Edit history…", f"Close {label}"):
            assert want in normed, f"missing {want!r} in {label} menu: {normed}"
        assert any(x.startswith("↩ Revert all edits (") for x in normed), normed

    ftp_btns = [norm(x) for x in got["ftpButtons"]]
    for want in ("Download Encrypted…", "⬇ Read FTP from camera", "⬆ Write FTP to camera…", "↩ Revert all", "Close FTP"):
        assert want in ftp_btns, f"missing {want!r} in FTP toolbar: {ftp_btns}"
    assert "Reveal masked fields" in got["ftpText"]
    assert "FTP Server Profiles (1 slots)" in got["ftpText"]
    assert "General FTP Settings (1)" in got["ftpText"]

    boxes = got["settingsCheckboxes"]
    def box_for(substr):
        matches = [b for b in boxes if substr in b["label"]]
        assert matches, f"missing Settings checkbox containing {substr!r}; saw {[b['label'] for b in boxes]}"
        return matches[0]

    # All 24 authenticated Web settings toggles are enabled in Settings when ftp_allowed is true.
    for substr in (
        "Show record IDs inline beside setting names",
        "Show camera verification badges",
        "Show raw values",
        "Show rows the file does not hold",
        "Compare starts with only the rows that differ",
        "Compare starts with a second shooting mode's memories",
        "Show off-menu & internal camera records",
        "Show Unmapped records and Record map pages",
        "Quiet camera status",
        "Skip pre-write camera read & backup",
        "Skip post-write verification",
        "Expert mode",
        "Separate shooting-mode copies in Edit",
        "Show mapping notes, Open with…, and diagnostic logs",
        "Unlock unverified and view-only settings",
        "Offer untested option values",
        "Allow raw numeric edits on unnamed records",
        "Keep a copy of a file before Save As",
        "Reopen the last files, mode and page at start",
        "Turn the web page on when the editor starts",
        "Allow FTP settings (FTPSET.DAT and live FTP) over plain HTTP on the local network",
    ):
        assert box_for(substr)["disabled"] is False, f"expected enabled Web toggle for {substr!r}"
    for text in ("As on the camera", "Flat list"):
        matches = [b for b in got["settingsButtons"] if b["text"] == text]
        assert matches and matches[0]["disabled"] is False, f"expected enabled {text!r} layoutSwitch button"
    assert got["scopeBtns"] == [
        {"text": "All tabs", "disabled": False},
        {"text": "This tab", "disabled": False},
    ], got["scopeBtns"]


@needs_node
def test_web_compare_setup_row_f6_and_fold_arrow_mode(tmp_path):
    """Web Compare supports 2D arrow nav across .cmp-setup-row, ArrowUp from table row 0 into setup row,
    F6 reaching .cmp-setup-row, and fold_arrow_mode ('camera' default vs 'tree') on .cmp-fold."""
    got = run(tmp_path, r"""
(() => {
  view.mode = "compare";
  $("app").hidden = false;
  $("app").classList.remove("nofile");
  state.prefs = { ...(state.prefs || {}), fold_arrow_mode: "camera" };
  let sideFocused = 0;
  const origSide = webFocusSideCurrent;
  webFocusSideCurrent = () => { sideFocused += 1; };

  const btnScope = el("button", { type: "button" }, "All");
  const btnOrder = el("button", { type: "button" }, "Pair");
  const btnPreset = el("button", { type: "button" }, "Live");
  const btnClear = el("button", { type: "button" }, "Clear");
  const scopeRow = el("div", { class: "cmp-presets-scope cmp-setup-row" }, btnScope, btnOrder);
  const presetRow = el("div", { class: "cmp-presets cmp-setup-row" }, btnPreset, btnClear);
  let foldClicks = 0;
  const foldSpan = el("span", { class: "cmp-fold", role: "button", tabindex: "0", "data-fold": "t\u0000Shoot", onclick: () => { foldClicks += 1; } }, "⏷ Shoot");
  const foldTr = el("tr", { class: "cmp-tabhead" }, el("td", {}, foldSpan));
  const dataCell = el("td", { class: "cmp-name", tabindex: "-1" }, "ISO");
  const dataTr = el("tr", { "data-i": "0" }, dataCell);
  const tbl = el("table", { class: "egrid cmp" }, el("tbody", {}, foldTr, dataTr));
  const central = $("central");
  central.replaceChildren(scopeRow, presetRow, tbl);

  const origFocus = (n) => {
    const old = n.focus.bind(n);
    n.focus = () => { document.activeElement = n; return old(); };
  };
  for (const n of [btnScope, btnOrder, btnPreset, btnClear, foldSpan, dataCell]) origFocus(n);
  cmp.folded.clear();

  // 1. webFocusCentralStart focuses first table stop (foldSpan).
  webFocusCentralStart();
  const startAt = document.activeElement === foldSpan ? "fold" : "other";

  // 2. ArrowUp from first Compare table row steps into last .cmp-setup-row (btnPreset).
  const sendKey = (key, target, shiftKey = false) => webPaneArrowKey({ key, target, shiftKey, preventDefault() {} });
  sendKey("ArrowUp", foldSpan);
  const upToSetup = document.activeElement === btnPreset;

  // 3. 2D roving inside .cmp-setup-row: Right -> btnClear, Up -> btnOrder, Left -> btnScope, Left -> #side.
  sendKey("ArrowRight", btnPreset);
  const setupRight = document.activeElement === btnClear;
  sendKey("ArrowUp", btnClear);
  const setupUp = document.activeElement === btnOrder;
  sendKey("ArrowLeft", btnOrder);
  const setupLeft = document.activeElement === btnScope;
  sendKey("ArrowLeft", btnScope);
  const leftToSide = sideFocused;

  // 4. Down from bottom setup row enters Compare table row 0 (foldSpan).
  sendKey("ArrowDown", btnPreset);
  const downToTable = document.activeElement === foldSpan;

  // 5. fold_arrow_mode: default "camera" moves straight to #side without folding.
  sendKey("ArrowLeft", foldSpan);
  const camFoldClicks = foldClicks;
  const camSideFocused = sideFocused;

  // 6. Opt-in "tree" folds open .cmp-fold without leaving.
  state.prefs.fold_arrow_mode = "tree";
  sendKey("ArrowLeft", foldSpan);
  const treeFoldClicks = foldClicks;
  const treeSideFocused = sideFocused;

  // 7. F6 reaches .cmp-setup-row when starting from workspace (Shift+F6 enters last region = cmp-setup).
  sendKey("F6", foldSpan, true);
  const shiftF6AtPreset = document.activeElement === btnPreset;

  // 8. When < 2 columns (no table rows), webFocusCentralStart lands on Presets row.
  central.replaceChildren(scopeRow, presetRow);
  webFocusCentralStart();
  const emptyLandsOnPreset = document.activeElement === btnPreset;

  webFocusSideCurrent = origSide;
  console.log(JSON.stringify({
    startAt, upToSetup, setupRight, setupUp, setupLeft, leftToSide,
    downToTable, camFoldClicks, camSideFocused, treeFoldClicks, treeSideFocused,
    shiftF6AtPreset, emptyLandsOnPreset,
  }));
})();
""")
    assert got == {
        "startAt": "fold",
        "upToSetup": True,
        "setupRight": True,
        "setupUp": True,
        "setupLeft": True,
        "leftToSide": 1,
        "downToTable": True,
        "camFoldClicks": 0,
        "camSideFocused": 2,
        "treeFoldClicks": 1,
        "treeSideFocused": 2,
        "shiftF6AtPreset": True,
        "emptyLandsOnPreset": True,
    }, got


@needs_node
def test_web_option3_camera_login_sdk_panel_and_definition_upload(tmp_path):
    """Unlocked Web UI renders 0 desktop-only badges in Editing, active Add definition, IP typing, write-only login, and inline SDK setup."""
    got = run(tmp_path, """
(() => {
  state = {
    ...state,
    prefs: {
      expert: true, expert_mode_copies: true, expert_all_memories: true, expert_hidden_settings: true,
      expert_record_pages: true, expert_tech_details: true, expert_unlock_edits: true, expert_quiet_link: false,
      expert_skip_pre_write_read: false, expert_skip_post_write_verify: false,
      show_record_ids: false, show_proof: false, show_raw: false, allow_unobserved: false, allow_raw_edits: false,
      backup_on_save: true, reopen_last: false, web_port: 8642, web_running_port: 8642,
      web_local_only: false, web_running_local_only: false, web_tls: true, web_running_tls: true,
      web_tls_custom: false, web_running_tls_custom: false, web_tls_has_custom_paths: false,
      web_at_start: false, web_allow_ftp: false,
      page_sets: ["show_record_ids","show_proof","show_raw","flat_list","show_no_record","matrix_only_diff","all_memory_cols","search_all_tabs","expert_all_memories","expert_hidden_settings","expert_record_pages","expert_quiet_link","expert_skip_pre_write_read","expert_skip_post_write_verify","expert","expert_mode_copies","expert_tech_details","expert_unlock_edits","allow_unobserved","allow_raw_edits","backup_on_save","reopen_last","web_at_start","web_allow_ftp"],
      desktop: ["theme","light","font","zoom","density"],
    },
    ftp_allowed: true,
    settings_tabs: [["Appearance", ""], ["Camera", ""], ["Editing", ""], ["Files", ""], ["Definitions", ""], ["About", ""]],
    schemas: [],
    dirs: { originals: "orig", camera: "cam" },
  };
  const editText = el("div", {}, ...settingsEditing()).textContent;
  xp.camera = {
    link: "network", ip: "192.0.2.10", busy: false, msg: "", detail: "", text: "",
    found: [], found_line: "", known: [], learned: "", steps: [], checks: [], steps_open: false,
    helper: "(found) camset_probe", probe_custom: true, credentials_note: "", login_saved: false,
    login_allowed: true, login_disabled_why: null,
    sdk: {
      want_os: "Mac", sony_url: "https://support.d-imaging.sony.co.jp/app/sdk/l/index.php",
      managed_dir: "~/camera_link", checking_tools: false,
      tools: { ready: true, cmake: { ok: true, name: "CMake", detail: "cmake 3.30" }, compiler: { ok: true, name: "C++ compiler", detail: "clang++" } },
      sdk_cached: true, probe_outdated: false, building: null, outcome: null, log: "",
    },
    button: { text: "Network", up: null, tip: "" },
  };
  xp.sdkSetupOpen = true;
  const camNodes = el("div", {}, ...cameraCards("connect"));
  const camText = camNodes.textContent;
  const camButtons = camNodes.querySelectorAll("button").map((b) => [b.textContent.trim(), !!b.disabled]);
  const ipInput = camNodes.querySelectorAll("input").find((i) => i.getAttribute("aria-label") === "Camera IP address");
  ipInput.value = "192.0.2.55";
  camNodes.querySelectorAll("button").find((b) => b.textContent.trim() === "Check").click();
  const uIn = camNodes.querySelectorAll("input").find((i) => i.getAttribute("aria-label") === "Camera user name");
  const pIn = camNodes.querySelectorAll("input").find((i) => i.getAttribute("aria-label") === "Camera password");
  uIn.value = "alice";
  pIn.value = "secret123";
  camNodes.querySelectorAll("button").find((b) => b.textContent.trim() === "Save").click();
  const defNodes = el("div", {}, ...settingsDefinitions());
  const addDefBtn = defNodes.querySelectorAll("button").find((b) => b.textContent.trim() === "Add definition…");
  console.log(JSON.stringify({ editHasDesktopBadge: editText.includes("set in the desktop app"), camText, camButtons, addDefEnabled: !!addDefBtn && !addDefBtn.disabled, sent }));
})();
""")
    assert got["editHasDesktopBadge"] is False
    assert got["addDefEnabled"] is True
    assert "Upload Sony SDK zip & build…" in got["camText"]
    assert "Rebuild with installed SDK" in got["camText"]
    assert ["Find automatically", False] in got["camButtons"]
    assert ["camera_link", {"link": "network", "ip": "192.0.2.55"}] in got["sent"]
    assert ["camera_login", {"user": "alice", "password": "secret123"}] in got["sent"]


@needs_node
def test_connect_camera_card_order_and_progressive_folding(tmp_path):
    """Compact Connect dialog uses one unified Cameras list with progressive disclosure for manual setup and
    Setup tips (open only when empty); Settings > Camera keeps full cards."""
    got = run(tmp_path, """
(() => {
  const titleOf = (n) => {
    const ct = n.querySelector(".ct");
    if (ct) return ct.textContent;
    const sum = n.querySelector("summary");
    return sum ? sum.textContent : "";
  };
  const btnTexts = (nodes) => nodes.flatMap((n) => n.querySelectorAll("button").map((b) => b.textContent.trim()));
  const baseCam = {
    link: "network", ip: "192.0.2.10", busy: false, msg: "", detail: "", text: "",
    found: [], found_line: "", known: [], learned: "", steps: ["Step 1"], checks: [false], steps_open: false,
    have_helper: true, helper: "(found) camset_probe", probe_custom: false, credentials_note: "", login_saved: true,
    login_allowed: true, login_disabled_why: null,
    sdk: { probe_outdated: false, checking_tools: false, building: null },
    button: { text: "Network", up: null, tip: "" },
  };
  xp.sdkSetupOpen = false;
  xp.connectLoginOpen = false;
  xp.connectManualOpen = null;
  xp.connectTipsOpen = null;
  xp.cardFolds.clear();
  xp.camera = baseCam;
  const connectEmptyNodes = cameraCards("connect");
  const connectEmptyBtns = btnTexts(connectEmptyNodes);
  const connectEmptyText = el("div", {}, ...connectEmptyNodes).textContent;
  const emptyHasManual = connectEmptyNodes.some((n) => n.classList && n.classList.contains("conn-manual"));
  const emptyHasTips = connectEmptyNodes.some((n) => n.classList && n.classList.contains("conn-tips"));
  xp.cardFolds.clear();
  const settingsEmpty = cameraCards("settings").map((n) => [titleOf(n), n.tagName === "DETAILS" ? !!n.open : null]);

  xp.camera = {
    ...baseCam,
    known: [{ index: 0, name: "A", model: "ILCE-1M2", serial: "123", mac: "02:00:00:00:00:01", ip: "192.0.2.10", link: "Network 192.0.2.10", last_seen: "now" }],
    found: [{ index: 0, model: "ILCE-7M5", link: "USB", serial: "999", mac: "", name: "", can_name: true, serial_why: "", mac_why: "", link_hover: "" }],
  };
  xp.connectManualOpen = null;
  xp.connectTipsOpen = null;
  xp.cardFolds.clear();
  const connectKnownNodes = cameraCards("connect");
  const connectKnownBtns = btnTexts(connectKnownNodes);
  const connectKnownText = el("div", {}, ...connectKnownNodes).textContent;
  const knownHasManual = connectKnownNodes.some((n) => n.classList && n.classList.contains("conn-manual"));
  const knownHasTips = connectKnownNodes.some((n) => n.classList && n.classList.contains("conn-tips"));
  const knownRowCount = connectKnownNodes.flatMap((n) => n.querySelectorAll(".conn-row")).length;
  xp.connectManualOpen = true;
  const manualNodes = cameraCards("connect");
  const manualBtns = btnTexts(manualNodes);
  xp.cardFolds.clear();
  const settingsKnown = cameraCards("settings").map((n) => [titleOf(n), n.tagName === "DETAILS" ? !!n.open : null]);
  console.log(JSON.stringify({
    connectEmptyBtns, connectEmptyText, emptyHasManual, emptyHasTips, settingsEmpty,
    connectKnownBtns, connectKnownText, knownHasManual, knownHasTips, knownRowCount,
    manualBtns, settingsKnown,
  }));
})();
""")
    assert got["emptyHasManual"] is True and got["emptyHasTips"] is True
    assert "Connect and read from camera" in got["connectEmptyBtns"]
    assert "Edit" in got["connectEmptyBtns"]
    assert "Target:" not in got["connectEmptyText"]
    assert "Target:" not in got["connectKnownText"]
    assert got["knownHasManual"] is False and got["knownHasTips"] is False
    assert got["knownRowCount"] == 2, got["knownRowCount"]
    assert got["connectKnownBtns"].count("Connect") == 2, got["connectKnownBtns"]
    assert "Connect and read from camera" not in got["connectKnownBtns"]
    assert "Connect and read from camera" in got["manualBtns"]
    assert "Edit" in got["manualBtns"]
    assert got["settingsEmpty"] == [
        ["Connection", None],
        ["Network address and camera login", None],
        ["Writing to the camera", None],
        ["Camera setup checklist", False],
        ["Known cameras", False],
        ["Camera link program · ✔\ufe0e Ready", False],
    ], got["settingsEmpty"]
    assert got["settingsKnown"] == [
        ["Connection", None],
        ["Network address and camera login", None],
        ["Writing to the camera", None],
        ["Camera setup checklist", False],
        ["Known cameras (1)", True],
        ["Camera link program · ✔\ufe0e Ready", False],
    ], got["settingsKnown"]


@needs_node
def test_view_menu_fold_entire_file_and_per_camera_open_policy(tmp_path):
    """View menu exposes whole-file expand/collapse, localStorage folds stay per-scope in remember mode, and Settings shows per-camera overrides."""
    got = run(tmp_path, """
(() => {
  state = {
    ...state,
    file: { name: "CAMSET01.DAT", model: "TST-1" },
    places: true,
    tabs: ["Shooting", "Setup"],
    effective_menu_open: "remember",
    fold_scope: "cam:0123456789abcdef:TST-1_fw1.00",
    prefs: {
      expert: true,
      flat_list: false,
      show_raw: false,
      expert_menu_open: "expanded",
      camera_menu_open: [
        { id: "cam:0123456789abcdef", label: "Studio Body (Network)", mode: "collapsed" },
      ],
    },
  };
  view.mode = "edit";
  const editLabels = viewMenuItems().filter((x) => Array.isArray(x)).map((x) => x[0]);
  view.mode = "compare";
  const cmpLabels = viewMenuItems().filter((x) => Array.isArray(x)).map((x) => x[0]);
  view.mode = "edit";

  // Save/restore per scope only when effective_menu_open === "remember".
  xp.foldScope = state.fold_scope;
  xp.foldMode = "normal";
  openGroups.set("Shooting", new Set(["Image Quality"]));
  saveWebFolds();
  state.effective_menu_open = "collapsed";
  openGroups.set("Shooting", new Set(["ShouldNotOverwrite"]));
  saveWebFolds();
  state.effective_menu_open = "remember";
  restoreWebFolds(state.fold_scope);
  const restored = [...(openGroups.get("Shooting") || [])];

  // One-shot whole-file collapse / expand updates foldMode and sends fold_entire_file.
  foldEntireFile(true, true);
  const afterCollapse = { mode: xp.foldMode, tabsClosed: [...allTabsClosed] };
  foldEntireFile(false, true);
  const afterExpand = { mode: xp.foldMode, tabsClosed: [...allTabsClosed] };

  // settingsEditing no longer renders removed Menu state when opening a file / per-camera overrides.
  const editNode = el("div", {}, ...settingsEditing());
  const editText = editNode.textContent;
  const appearNode = el("div", {}, ...settingsAppearance());
  const appearText = appearNode.textContent;
  const sel = editNode.querySelectorAll("select").find((s) => s.getAttribute("aria-label") === "Menu state for Studio Body (Network)");
  console.log(JSON.stringify({ editLabels, cmpLabels, restored, afterCollapse, afterExpand, editText, appearText, hasPerCamSelect: !!sel, sent }));
})();
""")
    assert "Expand entire file (all tabs)" in got["editLabels"]
    assert "Collapse entire file (all tabs)" in got["editLabels"]
    assert "Layout: As on the camera" in got["editLabels"]
    assert "Layout: As on the camera" not in got["cmpLabels"]
    assert "Expand entire file (all tabs)" in got["cmpLabels"]
    assert got["restored"] == ["Image Quality"]
    assert got["afterCollapse"] == {"mode": "all-closed", "tabsClosed": ["Shooting", "Setup"]}
    assert got["afterExpand"] == {"mode": "all-open", "tabsClosed": []}
    assert "Menu state when opening a file:" not in got["editText"]
    assert "Studio Body (Network)" not in got["editText"]
    assert got["hasPerCamSelect"] is False
    assert "Left / Right keys on collapsible rows:" in got["appearText"]
    assert ["fold_entire_file", {"collapse": True}] in got["sent"]
    assert ["fold_entire_file", {"collapse": False}] in got["sent"]


@needs_node
def test_design_one_ai_help_tabs_and_camera_separation(tmp_path):
    got = run(tmp_path, r"""
(() => {
  state = {
    prefs: { expert: false, expert_tech_details: false, expert_record_pages: false, ai_help_mode: "brief" },
    row_hovers: { help: "From the camera's own help", help_own: "Camset's own description (not the camera's own help)" },
    menus: [],
  };
  const r = {
    key: "k1", name: "Long Exposure NR",
    help: "Camera guide text.", help_from_file: true,
    ai_brief: "Subtracts a dark frame.", guide: "Doubles total shot time.", affects: "RAW & JPEG/HEIF",
  };
  const render = (mode) => {
    state.prefs.ai_help_mode = mode;
    const box = el("div", {}, ...rowDetail(r));
    return { text: box.textContent, hover: settingHoverHelp(r) };
  };
  const unset = render(undefined);
  const brief = render("brief");
  const detailed = render("detailed");
  const off = render("off");
  const items = viewMenuItems().map((x) => Array.isArray(x) ? x[0] : x);
  console.log(JSON.stringify({ unset, brief, detailed, off, items }));
})();
""")
    assert "Doubles total shot time." not in got["unset"]["text"]
    assert "Camera guide text." in got["brief"]["text"]
    assert "Subtracts a dark frame." not in got["brief"]["text"]
    assert "Affects: RAW & JPEG/HEIF" in got["brief"]["text"]
    assert "Doubles total shot time." not in got["brief"]["text"]
    assert "Doubles total shot time." in got["detailed"]["text"]
    assert "Subtracts a dark frame." not in got["detailed"]["text"]
    assert "Camera guide text." in got["off"]["text"]
    assert "Subtracts a dark frame." not in got["off"]["text"]
    assert "Affects: RAW & JPEG/HEIF" not in got["off"]["text"]
    assert "Camera guide text." in got["off"]["hover"]
    assert "Doubles total shot time." not in got["off"]["hover"]
    assert "Photographer guide: Detailed" in got["items"]
    assert "Photographer guide: Off" in got["items"]


@needs_node
def test_custom_hold_array_registered_and_collapse_edited_iso(tmp_path):
    """Web drawHoldMatrix pairs array-backed `Recall Custom hold: Aperture registered` rows and lets users collapse
    `⏷ ISO` even when an ISO AUTO sub-slot has `changed: true`."""
    got = run(tmp_path, """
state.targets = [[0, "Live settings"]];
state.prefs = { ...state.prefs, expert: false, expert_hidden_settings: false };
view.mode = "edit"; view.page = "tab"; view.tab = "Shooting"; view.target = 0; view.only = false;
xp.rowFolds.clear();
xp.holdSubOpen.clear();

let currentDom = null;
const drawIt = () => { currentDom = drawGroups([grp], "tab:Shooting", false)[0]; };
redraw = () => drawIt();

const mkReg = (key, name, val = 0) => row(key, name, {
  kind: "choice", editable: true, value: val, label: val === 0 ? "Registered" : "Not registered",
  options: [[0, "Registered"], [1, "Not registered"]],
});
const grp = {
  name: "Shooting Mode", tab: "Shooting", color: "#ca0c35", clean_mode: true,
  ui: {
    custom_holds: {
      heading: ["Reg. Custom Shoot Set"],
      slots: [{ index: 1, label: "Hold 1" }, { index: 2, label: "Hold 2" }],
      rows: [
        {
          canon: "ISO", label: "ISO",
          cells: [{ slot: 1, reg_key: "k:h1_iso_reg", val_key: "k:h1_iso", on_value: 0, off_value: 1 }, { slot: 2, reg_key: "k:h2_iso_reg", val_key: "k:h2_iso", on_value: 0, off_value: 1 }],
          subs: [{ label: "ISO AUTO Min", trigger_kind: "parent_values", trigger_values: [0], slots: [{ slot: 1, key: "global:0x0c05", elem: 0 }, { slot: 2, key: "global:0x0c05", elem: 1 }] }],
        },
        {
          canon: "Aperture", label: "Aperture",
          cells: [{ slot: 1, reg_key: "global:0x0bd6", reg_elem: 0, val_key: "k:h1_ap", on_value: 0, off_value: 1 }, { slot: 2, reg_key: "global:0x0bd6", reg_elem: 1, val_key: "k:h2_ap", on_value: 0, off_value: 1 }],
        },
      ],
    },
  },
  rows: [
    row("global:0x0bd6", "Recall Custom hold: Aperture registered", {
      kind: "slots", editable: true, options: [[0, "Registered", true, ""], [1, "Not registered", true, ""]],
      slots: [
        { index: 0, label: "Custom hold 1", value: 0, value_label: "Registered", original: 0, original_label: "Registered", changed: false },
        { index: 1, label: "Custom hold 2", value: 1, value_label: "Not registered", original: 1, original_label: "Not registered", changed: false },
      ],
    }),
    mkReg("k:h1_iso_reg", "ISO: registered", 0),
    row("k:h1_iso", "ISO", { kind: "choice", editable: true, value: 0, label: "AUTO", options: [[0, "AUTO"], [5, "ISO 100"]] }),
    row("k:h1_ap", "Aperture", { kind: "choice", editable: true, value: 0, label: "F2.8", options: [[0, "F2.8"], [1, "F4"]] }),
    mkReg("k:h2_iso_reg", "ISO: registered", 1),
    row("k:h2_iso", "ISO", { kind: "choice", editable: true, value: 5, label: "ISO 100", options: [[0, "AUTO"], [5, "ISO 100"]] }),
    row("k:h2_ap", "Aperture", { kind: "choice", editable: true, value: 1, label: "F4", options: [[0, "F2.8"], [1, "F4"]] }),
    row("global:0x0c05", "Recall Custom hold: ISO AUTO Minimum", {
      kind: "slots", editable: true, options: [[4, "ISO 100", true, ""], [7, "ISO 200", true, ""]],
      slots: [
        { index: 0, label: "Custom hold 1", value: 7, value_label: "ISO 200", original: 4, original_label: "ISO 100", changed: true },
        { index: 1, label: "Custom hold 2", value: 4, value_label: "ISO 100", original: 4, original_label: "ISO 100", changed: false },
      ],
    }),
  ],
  layout: [
    { head: "Reg. Custom Shoot Set", depth: 0, path: ["Reg. Custom Shoot Set"], at: [32] },
    { key: "global:0x0bd6", depth: 1 },
    { head: "Recall Custom hold 1", depth: 1, path: ["Reg. Custom Shoot Set", "Recall Custom hold 1"] },
    { key: "k:h1_iso_reg", depth: 2 }, { key: "k:h1_iso", depth: 2 }, { key: "k:h1_ap", depth: 2 },
    { key: "global:0x0c05", depth: 2 },
    { head: "Recall Custom hold 2", depth: 1, path: ["Reg. Custom Shoot Set", "Recall Custom hold 2"] },
    { key: "k:h2_iso_reg", depth: 2 }, { key: "k:h2_iso", depth: 2 }, { key: "k:h2_ap", depth: 2 },
  ],
};
drawIt();
const initialSubRows = currentDom.querySelectorAll("tr.hold-sub-row").length;
const extraCount = currentDom.querySelectorAll(".hold-extra").length;
const apChecks = currentDom.querySelectorAll("input[type=checkbox]").filter((i) => (i.getAttribute("aria-label") || "").includes("Aperture registered")).map((i) => !!i.checked);
const isoBtn = currentDom.querySelectorAll("button.hold-parent-btn").find((b) => b.textContent.includes("ISO"));
isoBtn.click();
const collapsedSubRows = currentDom.querySelectorAll("tr.hold-sub-row").length;
const collapsedLabel = currentDom.querySelectorAll("button.hold-parent-btn").find((b) => b.textContent.includes("ISO")).textContent;
console.log(JSON.stringify({ initialSubRows, extraCount, apChecks, collapsedSubRows, collapsedLabel }));
""")
    assert got["extraCount"] == 0
    assert got["apChecks"] == [True, False]
    assert got["initialSubRows"] == 1
    assert got["collapsedSubRows"] == 0
    assert "⏵" in got["collapsedLabel"]


@needs_node
def test_web_main_col_span_pages_patch_and_2d_arrow_navigation(tmp_path):
    """Web Main page groups tiles by page (Main1/Main2), applies col_span classes, patches across pages, and navigates
    2D rows honoring col_span and page breaks."""
    got = run(tmp_path, r"""
window.innerWidth = 1440;
view.mode = "edit";
view.page = "main";
const mkTile = (caption, text, span = 1, page = undefined) => ({
  caption, text, changed: false, col_span: span, ...(page ? { page } : {}),
});
const movieMain = {
  sets: ["S&Q", "Time-lapse"],
  set: 0,
  editable: true,
  tiles: [
    mkTile("Rec Frame Rate", "60p", 2, "Main1"),
    mkTile("Shutter Speed", "on the camera", 2, "Main1"),
    mkTile("File Format", "XAVC S 4K", 1, "Main1"),
    mkTile("Record Setting", "150M", 1, "Main1"),
    mkTile("Audio Rec Level", "26", 2, "Main1"),
    mkTile("Log Shooting Setting", "Off", 1, "Main2"),
    mkTile("APS-C S35 Shooting", "Off", 1, "Main2"),
    mkTile("Format", "on the camera", 2, "Main2"),
  ],
  rows: [],
};
$("content").replaceChildren(...drawMain(movieMain));
const heads = [...$("content").querySelectorAll(".tiles-page-head")].map((h) => h.textContent);
const grids = $("content").querySelectorAll(".tiles").length;
const spans = [...$("content").querySelectorAll(".tiles > .tile")].map((t) => [
  t.dataset.caption,
  t.dataset.span,
  t.dataset.page,
  t.classList.contains("span-2"),
]);
const switcher = [...$("content").querySelectorAll(".head button.sel")].map((b) => b.textContent);

// patchMain updates tile text across multi-page .tiles containers, and rejects layout changes
const updated = JSON.parse(JSON.stringify(movieMain));
updated.tiles[7].text = "card ready";
const patchedSameLayout = patchMain(movieMain, updated);
const patchedText = $("content").querySelectorAll(".tiles > .tile")[7].querySelector(".val").textContent;
const spanChanged = JSON.parse(JSON.stringify(updated));
spanChanged.tiles[7].col_span = 1;
const patchedDiffSpan = patchMain(updated, spanChanged);

// 2D keyboard navigation across col_span and Main1 -> Main2 boundary
$("app").hidden = false;
$("app").classList.remove("nofile");
if (!$("central").contains($("content"))) $("central").append($("content"));
setWebPaneFocus("central");
focusTile("Audio Rec Level");
const central = $("central");
const sendKey = (key) => {
  const cur = $("content").querySelector(".tile.focus");
  const ev = { key, target: cur, preventDefault() {} };
  webPaneArrowKey(ev);
  return $("content").querySelector(".tile.focus")?.dataset.caption || null;
};
const downToMain2 = sendKey("ArrowDown"); // Audio Rec Level [2..4] -> Format [2..4] on Main2
const upToMain1 = sendKey("ArrowUp");     // Format [2..4] -> Audio Rec Level [2..4] on Main1
const leftToRec = sendKey("ArrowLeft");   // Audio Rec Level -> Record Setting
const leftToFmt = sendKey("ArrowLeft");   // Record Setting -> File Format (col 0)
const upToRate = sendKey("ArrowUp");      // File Format [0..1] -> Rec Frame Rate [0..2]

console.log(JSON.stringify({
  heads, grids, spans, switcher,
  patchedSameLayout, patchedText, patchedDiffSpan,
  downToMain2, upToMain1, leftToRec, leftToFmt, upToRate,
}));
""")
    assert got["heads"] == ["Main1", "Main2"]
    assert got["grids"] == 2
    assert got["switcher"] == ["S&Q", "Time-lapse"]
    assert got["spans"][0] == ["Rec Frame Rate", "2", "Main1", True]
    assert got["spans"][2] == ["File Format", "1", "Main1", False]
    assert got["spans"][7] == ["Format", "2", "Main2", True]
    assert got["patchedSameLayout"] is True
    assert got["patchedText"] == "card ready"
    assert got["patchedDiffSpan"] is False
    assert got["downToMain2"] == "Format"
    assert got["upToMain1"] == "Audio Rec Level"
    assert got["leftToRec"] == "Record Setting"
    assert got["leftToFmt"] == "File Format"
    assert got["upToRate"] == "Rec Frame Rate"


@needs_node
def test_connect_buttons_show_immediate_feedback_and_active_press_css(tmp_path):
    """Web Connect buttons have tactile :active CSS, stop propagation to .conn-row, and render Connecting…/Scanning… at 0 ms."""
    css = PAGE.read_text(encoding="utf-8")
    assert "button:active:not(:disabled)" in css and "transform: translateY(1px)" in css
    assert "prefers-reduced-motion: reduce" in css

    got = run(tmp_path, r"""
(async () => {
  let pendingResolve = null;
  act = (what, body) => new Promise((resolve) => {
    sent.push([what, body]);
    pendingResolve = resolve;
  });
  let readClicks = 0;
  $("b-read").addEventListener("click", () => { readClicks += 1; });

  xp.camera = {
    link: "network", ip: "192.0.2.10", busy: false, msg: "", detail: "", text: "",
    known: [{ index: 0, name: "Studio a1 II", model: "ILCE-1M2", serial: "123", mac: "02:00:00:00:00:01", ip: "192.0.2.10", link: "Network 192.0.2.10", last_seen: "now" }],
    found: [{ index: 0, model: "ILCE-7M5", link: "USB", serial: "999", mac: "", name: "", can_name: true, serial_why: "", mac_why: "", link_hover: "" }],
    found_line: "", learned: "", steps: [], checks: [], steps_open: false,
    have_helper: true, helper: "(found) camset_probe", probe_custom: false, credentials_note: "", login_saved: true,
    login_allowed: true, login_disabled_why: null,
    sdk: { probe_outdated: false, checking_tools: false, building: null },
    button: { text: "Network", up: null, tip: "" },
  };
  xp.windows.connect = true;
  xp.keys.connect = null;
  drawConnect();

  const getRowBtns = () => [...$("connect").querySelectorAll(".conn-row button")];
  const getScanBtn = () => [...$("connect").querySelectorAll(".conn-head-acts button")][0];

  // 1. Clicking Scan immediately transitions synchronously to "🔍 Scanning…" + spinner + disabled before act resolves.
  getScanBtn().click();
  const scanLabelInFlight = getScanBtn().textContent;
  const scanDisabledInFlight = !!getScanBtn().disabled;
  const scanHasSpinner = !!$("connect").querySelector(".conn-head-acts .spinner");
  pendingResolve({ message: "done" });
  await tick();
  const scanLabelAfter = getScanBtn().textContent;

  // 2. Clicking Connect on known row calls stopPropagation, immediately transitions to "Connecting…" + disabled,
  //    and closes #connect + triggers #b-read once camera_use_known resolves.
  let stopped = false;
  getRowBtns()[0].dispatchEvent({ type: "click", stopPropagation() { stopped = true; } });
  const connectingCamInFlight = xp.connectingCam;
  const rowLabelsInFlight = getRowBtns().map((b) => [b.textContent, !!b.disabled]);
  pendingResolve({ message: "done" });
  await tick();
  const closedAfterConnect = !xp.windows.connect && !!$("connect").hidden && xp.connectingCam === null;

  console.log(JSON.stringify({
    sent,
    scanLabelInFlight,
    scanDisabledInFlight,
    scanHasSpinner,
    scanLabelAfter,
    stopped,
    connectingCamInFlight,
    rowLabelsInFlight,
    closedAfterConnect,
    readClicks,
  }));
})();
""")
    assert got["scanLabelInFlight"] == "🔍 Scanning…"
    assert got["scanDisabledInFlight"] is True and got["scanHasSpinner"] is True
    assert got["scanLabelAfter"] == "🔍 Scan"
    assert got["stopped"] is True
    assert got["connectingCamInFlight"] == "known:0"
    assert got["rowLabelsInFlight"] == [["Connecting…", True], ["Connect", True]]
    assert got["closedAfterConnect"] is True
    assert got["readClicks"] == 1
    assert [s[0] for s in got["sent"]] == ["camera_search", "camera_use_known"]
    assert got["sent"][1][1] == {"index": 0}


@needs_node
def test_also_rows_expanded_keyboard_nav_and_patch_keep_active_branch(tmp_path):
    """When a setting (`also_rows`, such as Subject Recognition > Tracking Shift Range) appears under multiple expanded
    branches (`Auto > Animal`, `Animal/Bird > Animal: Detailed Setting`, and `Animal`), keyboard stepping, returning from
    `#detail` via ArrowLeft/Escape, and `patchRows` keep `.kbd-focus` on the active branch and continue down to `Bird`."""
    got = run(tmp_path, r"""
$("app").hidden = false;
$("app").classList.remove("nofile");
$("app").classList.add("has-groups", "has-detail");
$("detail").hidden = false;
if (!$("central").contains($("content"))) $("central").append($("content"));
view.mode = "edit";
view.page = "tab";
view.tab = "Focus";
view.group = "Subject Recognition";

const tsr = row("k:tsr", "Tracking Shift Range", { kind: "choice", value: 1, label: "3", options: [[0, "1", true, null], [1, "3", true, null], [2, "5", true, null]] });
const g = {
  name: "Subject Recognition",
  color: "#e67e22",
  clean_mode: true,
  rows: [tsr],
  layout: [
    { head: "Auto", depth: 0, path: ["Recognition Target", "Auto"], at: [27, 0] },
    { head: "Animal", depth: 1, path: ["Recognition Target", "Auto", "Animal"], at: [27, 0, 1] },
    { key: "k:tsr", depth: 2 },
    { head: "Animal/Bird", depth: 0, path: ["Recognition Target", "Animal/Bird"], at: [27, 2] },
    { head: "Animal: Detailed Setting", depth: 1, path: ["Recognition Target", "Animal/Bird", "Animal: Detailed Setting"], at: [27, 2, 0] },
    { key: "k:tsr", depth: 2 },
    { head: "Animal", depth: 0, path: ["Recognition Target", "Animal"], at: [27, 3] },
    { key: "k:tsr", depth: 1 },
    { head: "Bird", depth: 0, path: ["Recognition Target", "Bird"], at: [27, 4] },
    { key: "k:tsr", depth: 1 },
  ],
};
xp.rowFolds.clear();
const grid = el("div", { class: "grid" }, ...groupRows(g, "tab:Focus"));
foldRows(grid);
$("content").replaceChildren(grid);

const stops = () => webCentralStops();
const animalHead = stops().find((n) => n.classList.contains("rowhead") && n.textContent === "Animal" && n.dataset.depth === "0");
focusWebRow(animalHead);

const sendArrow = (key, targetNode = null) => {
  const t = targetNode || document.activeElement;
  webPaneArrowKey({ key, target: t, preventDefault() {} });
  return $("central").querySelector(".row.kbd-focus");
};

// 1. ArrowDown from `Animal` heading lands on the 3rd `k:tsr` copy (under `Animal`), not the 1st or 2nd.
const onAnimalTsr = sendArrow("ArrowDown", animalHead);
const allTsr = () => [...$("content").querySelectorAll('.grid > .row[data-key="k:tsr"]')];
const branchIdxAfterDown = allTsr().indexOf(onAnimalTsr);

// 2. ArrowRight enters `#detail`, and ArrowLeft returns to the 3rd `k:tsr` copy (not the 1st).
webPaneArrowKey({ key: "ArrowRight", target: onAnimalTsr, preventDefault() {} });
const paneInDetail = webPaneFocus;
const backFromArrowLeft = sendArrow("ArrowLeft", $("detail"));
const branchIdxAfterLeft = allTsr().indexOf(backFromArrowLeft);

// 3. Escape inside `#detail` also returns to the 3rd `k:tsr` copy.
webPaneArrowKey({ key: "ArrowRight", target: backFromArrowLeft, preventDefault() {} });
$("detail").dispatchEvent({ type: "keydown", key: "Escape", preventDefault() {} });
const branchIdxAfterEscape = allTsr().indexOf($("central").querySelector(".row.kbd-focus"));

// 4. `patchRows` redrawing all `k:tsr` copies keeps `.kbd-focus` on the 3rd copy (and only one copy has `.kbd-focus`).
patchRows([{ ...tsr, value: 2, label: "5", changed: true }]);
const focusedCopiesAfterPatch = allTsr().map((n, i) => n.classList.contains("kbd-focus") ? i : -1).filter((i) => i >= 0);

// 5. Next ArrowDown steps cleanly onto `Bird` heading instead of wrapping up to `Auto > Animal` or `Animal/Bird`.
const afterPatchRow = $("central").querySelector(".row.kbd-focus");
const nextAfterAnimalTsr = sendArrow("ArrowDown", afterPatchRow);

console.log(JSON.stringify({
  totalTsrCopies: allTsr().length,
  branchIdxAfterDown,
  paneInDetail,
  branchIdxAfterLeft,
  branchIdxAfterEscape,
  focusedCopiesAfterPatch,
  nextHeadText: nextAfterAnimalTsr && nextAfterAnimalTsr.querySelector(".name")?.textContent,
  nextHeadDepth: nextAfterAnimalTsr && nextAfterAnimalTsr.dataset.depth,
}));
""")
    assert got["totalTsrCopies"] == 4
    assert got["branchIdxAfterDown"] == 2
    assert got["paneInDetail"] == "detail"
    assert got["branchIdxAfterLeft"] == 2
    assert got["branchIdxAfterEscape"] == 2
    assert got["focusedCopiesAfterPatch"] == [2]
    assert got["nextHeadText"] == "Bird" and got["nextHeadDepth"] == "0"


@needs_node
def test_web_main_shoot_mode_renders_mr_recall_pills_and_switches_target(tmp_path):
    """Web Main Shoot Mode row renders as a clean 1-line dial-locked row with Setup › (no mr-recall sub-row), while the
    Shoot Mode tile popover switches view.target across Live / MR1–MR3, opens Memories, and survives patchMain updates."""
    got = run(tmp_path, r"""
let redrawn = 0, memOpened = 0, setupOpened = null;
maybeDraw = () => { redrawn += 1; };
memOpen = () => { memOpened += 1; };
openSetting = (sl) => { setupOpened = sl; };
view.target = 0;
const slots = [
  { section: 1, mr: "MR1", name: "Still Memory 1", badge: "M", registered: true, summary: "1/250 · F5.6 · ISO AUTO" },
  { section: 2, mr: "MR2", name: "Still Memory 2", badge: "A", registered: false, summary: "" },
  { section: 3, mr: "MR3", name: "Still Memory 3", badge: "P", registered: false, summary: "" },
];
const makeMain = (target, badge) => ({
  set: 0,
  sets: [],
  set_ids: [],
  tiles: [{
    caption: "Shoot Mode",
    text: badge,
    changed: false,
    col_span: 1,
    why: "Manual Exposure (M)\n\nCamera Memory Recall (Stills MR1–MR3):",
    dial_popover: {
      full_mode: "Manual Exposure (M)",
      reason: "Controlled by the physical Mode Dial on top of the camera.",
      setup_link: { tab: "Setup", group: "Dial Customize", key: "global:0x13ad", name: "Shooting Mode Dial" },
      target,
      has_memories: true,
      bank: "Stills",
      range_label: "MR1–MR3",
      slots,
    },
  }],
  rows: [row("global:0x10b6", "Shoot Mode", {
    caption: "Shoot Mode",
    kind: "fixed",
    editable: false,
    label: badge,
    dial_lock: target === 0 ? {
      badge,
      hover: "Manual Exposure (M)",
      setup_link: { tab: "Setup", group: "Dial Customize", key: "global:0x13ad", name: "Shooting Mode Dial" },
    } : null,
    mr_recall: {
      bank: "Stills",
      dedicated: true,
      target,
      has_memories: true,
      full_mode: "Manual Exposure (M)",
      slots,
    },
  })],
});
const m0 = makeMain(0, "M");
$("content").replaceChildren(...drawMain(m0));
const hasMrSubRow = !!$("content").querySelector("[data-mr-recall]");
const smRow = $("content").querySelector(".row");
const ctlText = smRow.querySelector(".ctl").textContent;
const moreBtns = [...smRow.querySelectorAll(".more button")].map((b) => b.textContent);
smRow.querySelector(".more button").click();

// Clicking the Shoot Mode tile opens its dial popover; clicking MR1 M switches view.target to 1
const tileNode = $("content").querySelector(".tile");
openMainTilePicker(tileNode, m0.tiles[0]);
const popBtns = [...document.querySelectorAll(".tile-picker button")].map((b) => b.textContent);
document.querySelectorAll(".tile-picker button")[2].click();
const targetAfterMr1 = view.target;

// patchMain updates Shoot Mode tile + row in place when target/state updates
const m1 = makeMain(1, "MR1 M");
const patched = patchMain(m0, m1);
const tileValAfterPatch = $("content").querySelector(".tile .val").textContent;

// Re-open tile popover and click Open Memories ›
openMainTilePicker($("content").querySelector(".tile"), m1.tiles[0]);
const memBtn = [...document.querySelectorAll(".tile-picker button")].find((b) => b.textContent === "Open Memories ›");
memBtn.click();

console.log(JSON.stringify({
  hasMrSubRow,
  ctlText,
  moreBtns,
  setupKey: setupOpened && setupOpened.key,
  popBtns,
  targetAfterMr1,
  redrawn,
  patched,
  tileValAfterPatch,
  memOpened,
}));
""")
    assert got["hasMrSubRow"] is False
    assert "M" in got["ctlText"] and "(on camera's Mode Dial)" in got["ctlText"]
    assert got["moreBtns"] == ["Setup ›"]
    assert got["setupKey"] == "global:0x13ad"
    assert got["popBtns"] == [
        "Open Shooting Mode Dial in Setup ›",
        "Live (current)",
        "MR1 M",
        "MR2 A (empty)",
        "MR3 P (empty)",
        "Open Memories ›",
    ]
    assert got["targetAfterMr1"] == 1 and got["redrawn"] == 1
    assert got["patched"] is True and got["tileValAfterPatch"] == "MR1 M"
    assert got["memOpened"] == 1


@needs_node
def test_web_main_compact_badges_and_adaptive_tile_font_classes(tmp_path):
    """Web Main drawTile renders concise badges (e.g. Cont. Hi+), keeps full option labels in the tile <select> and hover
    title, and applies .val.compact / .val.xcompact when multi-part tile text exceeds 13 * col_span characters."""
    got = run(tmp_path, r"""
const tDrive = drawTile({
  caption: "Drive Mode",
  text: "Cont. Hi+",
  changed: false,
  col_span: 1,
  why: "Continuous Shooting: Hi+ (30 images/s E-Shutter)",
  edit: {
    key: "global:0x1486",
    kind: "choice",
    editable: true,
    value: 1,
    options: [
      [0, "Single Shooting", true],
      [1, "Continuous Shooting Hi+", true],
      [4, "Continuous Shooting Lo", true],
    ],
  },
});
const tMid = drawTile({ caption: "Image Quality", text: "14-char-string1", changed: false, col_span: 1 });
const tLong = drawTile({ caption: "Image Quality", text: "20-character-string!!", changed: false, col_span: 1 });
const tSpan2 = drawTile({ caption: "Image Quality Settings", text: "RAW & JPEG · Lossless L", changed: false, col_span: 2 });
tDrive.click();
const driveOpts = [...document.querySelectorAll(".tile-picker button")].map((o) => o.textContent);
if (typeof closeMainTilePicker === "function") closeMainTilePicker(null);
console.log(JSON.stringify({
  driveVal: tDrive.querySelector(".val").textContent,
  driveCls: tDrive.querySelector(".val").className,
  driveTitle: tDrive.getAttribute("title"),
  driveOpts,
  midCls: tMid.querySelector(".val").className,
  longCls: tLong.querySelector(".val").className,
  span2Cls: tSpan2.querySelector(".val").className,
}));
""")
    assert got["driveVal"] == "Cont. Hi+"
    assert got["driveCls"] == "val"
    assert "Cont. Hi+\n\nContinuous Shooting: Hi+" in got["driveTitle"]
    assert got["driveOpts"] == ["Single Shooting", "Continuous Shooting Hi+", "Continuous Shooting Lo"]
    assert got["midCls"] == "val compact"
    assert got["longCls"] == "val xcompact"
    assert got["span2Cls"] == "val"


@needs_node
def test_web_compact_rail_vector_icons_tab_colors_and_group_breadcrumb(tmp_path):
    """Compact Web rail renders clean-room SVG vector icons (including mode-aware Still vs Movie camera icon), color-tile
    CSS variables (--tile-c / --tile-ac) without polluting button textContent, tab-colored subgroup badges (--tab-c),
    and the Tab › Subgroup header breadcrumb."""
    got = run(tmp_path, r"""
state = {
  ...state,
  menus: [{ name: "Still" }, { name: "Movie" }],
  movie_menus: ["Movie", "S&Q"],
  tab_icons: {
    Shooting: "camera",
    "Exposure/Color": "exposure",
    Focus: "focus",
    Playback: "playback",
    Network: "network",
    Setup: "setup",
  },
  menu: "Still",
  all_settings: { count: 120, edited: 0 },
  main_sets: ["Stills"],
  my_menu: { name: "My Menu", label: "My Menu", color: "#827f81", edited: 0 },
  tab_info: [
    { name: "Shooting", color: "#ca0c35", count: 40, edited: 0 },
    { name: "Exposure/Color", color: "#d6229e", count: 30, edited: 0 },
    { name: "Focus", color: "#a01cef", count: 25, edited: 1 },
    { name: "Playback", color: "#0878f9", count: 10, edited: 0 },
    { name: "Network", color: "#17a535", count: 8, edited: 0 },
    { name: "Setup", color: "#ba9608", count: 15, edited: 0 },
  ],
  memories: "Memories (1–3)",
  edits: 2,
};
view.mode = "edit"; view.page = "tab"; view.tab = "Focus"; view.menu = "Still";
pageDrawSide();
const iconsStill = [...$("side").querySelectorAll(".mi button")].map((b) => [
  b.getAttribute("data-ctl"),
  b.getAttribute("data-icon"),
  b.style.getPropertyValue("--tile-c"),
  b.style.getPropertyValue("--tile-ac"),
  !!b.querySelector("svg.rail-svg"),
  b.textContent,
]);
view.menu = "Movie";
$("side").dataset.key = "";
pageDrawSide();
const shootIconMovie = $("side").querySelector('.mi button[data-ctl="tab:Shooting"]')?.getAttribute("data-icon");

drawGroupsColumn("Focus", "#a01cef", [{ name: "AF/MF", rows: [], beside: false }, { name: "Focus Area", rows: [], beside: false }]);
const grpTabC = $("groups").style.getPropertyValue("--tab-c");
const headNodes = drawActiveGroupContent({ name: "Focus Area", rows: [], layout: [] }, "Focus", "#a01cef", { places: true, flat: false });
const head = headNodes[0];
const crumbBtn = head.querySelector(".head-tab-crumb .crumb-tab-btn");
const h1Text = head.querySelector("h1")?.textContent;
console.log(JSON.stringify({
  iconsStill,
  shootIconMovie,
  grpTabC,
  crumbText: crumbBtn && crumbBtn.textContent,
  h1Text,
}));
""")
    by_ctl = {ctl: (ico, tc, tac, has_svg, txt) for ctl, ico, tc, tac, has_svg, txt in got["iconsStill"]}
    assert "page:all" not in by_ctl
    assert by_ctl["page:main"][0] == "home"
    assert by_ctl["page:mymenu"][0] == "star"
    assert by_ctl["tab:Shooting"][:2] == ("camera-still", "#ca0c35")
    assert by_ctl["tab:Exposure/Color"][:2] == ("exposure", "#d6229e")
    assert by_ctl["tab:Focus"][:2] == ("focus", "#a01cef")
    # Pure stroke SVG leaves button textContent untouched (no "AF" prefix leak)
    assert by_ctl["tab:Focus"][4] == "Focus  (25)1"
    assert by_ctl["tab:Playback"][:2] == ("playback", "#0878f9")
    assert by_ctl["tab:Network"][:2] == ("network", "#17a535")
    assert by_ctl["tab:Setup"][0] == "setup" and by_ctl["tab:Setup"][1] == "#ba9608"
    assert by_ctl["tab:Setup"][2] != "#ba9608", "bright Setup gold active fill is darkened slightly for white-icon contrast"
    assert by_ctl["page:memories"][0] == "memories"
    assert by_ctl["page:edits"][0] == "edits"
    assert got["shootIconMovie"] == "camera-movie"
    assert got["grpTabC"] == "#a01cef"
    assert got["crumbText"] == "Focus" and got["h1Text"] == "Focus Area"


@needs_node
def test_every_custom_panel_wrapper_is_registered_for_live_web_redraw_and_sq_compare_syncs_menu(tmp_path) -> None:
    """CI guard: every `*-wrap`/`*-panel`/`*-matrix` custom widget emitted by `panels.js` must appear in
    `CUSTOM_WIDGET_SEL` in `frame.js` so `patchGroups`/`setSetting` redraws in place, and memory-only
    Compare selections (`S&Q 1..3`) sync `view.menu` to their camera menu."""
    import re

    panels_src = (ROOT / "editor/web/js/panels.js").read_text(encoding="utf-8")
    frame_src = (ROOT / "editor/web/js/frame.js").read_text(encoding="utf-8")

    m = re.search(r'const\s+CUSTOM_WIDGET_SEL\s*=\s*"([^"]+)"', frame_src)
    assert m, "CUSTOM_WIDGET_SEL missing in editor/web/js/frame.js"
    registered = {tok.strip().lstrip(".") for tok in m.group(1).split(",") if tok.strip()}

    emitted = set(re.findall(r'class:\s*"([a-z0-9_-]+-(?:wrap|panel|matrix))"', panels_src))
    assert len(emitted) >= 15, f"expected >= 15 custom wrapper classes in panels.js, found {sorted(emitted)}"
    missing = sorted(emitted - registered)
    assert not missing, (
        f"Custom widget wrapper class(es) in panels.js missing from CUSTOM_WIDGET_SEL in frame.js: {missing}"
    )

    got = run(tmp_path, """
state = {
  ...state,
  file: { name: "CAMSET01.DAT", editable: true },
  menus: [
    { name: "Still", modes: ["Stills"] },
    { name: "Movie", modes: ["Movie"] },
    { name: "S&Q", modes: ["S&Q", "Time-lapse"] },
  ],
  memory_modes: [
    ["Stills", [1, 2, 3]],
    ["Movie", [4, 5, 6]],
    ["S&Q", [7, 8, 9]],
    ["Time-lapse", [10, 11, 12]],
  ],
};
view.mode = "compare";
view.menu = "Still";
drawSide = () => {};
maybeDraw = () => {};
cmpApplyCols([["a", 7], ["a", 8], ["a", 9]]);
const afterSqOnly = view.menu;
cmpApplyCols([["a", 1], ["a", 7]]);
const afterMixed = view.menu;
cmpApplyCols([["a", 10], ["a", 11]]);
const afterTlOnly = view.menu;
console.log(JSON.stringify({ afterSqOnly, afterMixed, afterTlOnly }));
""")
    assert got["afterSqOnly"] == "S&Q"
    assert got["afterMixed"] == "S&Q", "mixed memory banks leave view.menu unchanged"
    assert got["afterTlOnly"] == "S&Q", "Time-lapse memory slots map to the S&Q / Time-lapse camera menu"


@needs_node
def test_web_highlight_modes_and_cross_tab_group_wrap(tmp_path) -> None:
    """Web Editor supports Orange / Theme / Custom highlight modes and cross-tab 1..N subgroup wraparound."""
    got = run(tmp_path, """
document.documentElement.dataset.theme = "dark";
const rs = document.documentElement.style;
setPageHighlightMode("orange");
const orangeCleared = !rs.getPropertyValue("--focus");
setPageHighlightMode("theme");
const themeFocus = rs.getPropertyValue("--focus");
setPageHighlightColor("#2ea043");
const customFocus = rs.getPropertyValue("--focus");
const customMode = pageHighlightMode();
setPageHighlightMode("orange");

// Set up two camera tabs inside #side and two subgroups inside #groups to test webStepGroups wraparound.
const side = $("side");
side.children = [];
const clicked = [];
for (const tabName of ["Shooting", "Exposure/Color"]) {
  const mi = el("div", { class: "mi" });
  const b = el("button", { "data-ctl": "tab:" + tabName });
  b.addEventListener("click", () => clicked.push(tabName));
  mi.appendChild(b);
  side.appendChild(mi);
}
const grp = $("groups");
grp.hidden = false;
grp.children = [];
for (const [gn, on] of [["Image Quality/Rec", false], ["Drive Mode", true]]) {
  const gi = el("div", { class: "gi" });
  const b = el("button", { "data-group": gn, class: on ? "on" : "" });
  gi.appendChild(b);
  grp.appendChild(gi);
}
view.page = "tab";
view.tab = "Shooting";
state.tab_info = [{ name: "Shooting" }, { name: "Exposure/Color" }];
const wrappedFwd = webStepGroups(1);
const edgeFwd = xp.pendingGroupEdge;
const clickedFwd = [...clicked];

// Wrap backward from first group of Exposure/Color.
clicked.length = 0;
xp.pendingGroupEdge = null;
grp.children[0].children[0].classList.add("on");
grp.children[1].children[0].classList.remove("on");
view.tab = "Exposure/Color";
const wrappedBack = webStepGroups(-1);
const edgeBack = xp.pendingGroupEdge;
const clickedBack = [...clicked];

// Middle-pane (#central) cross-group and cross-tab wraparound.
window.innerWidth = 1280;
$("app").classList.add("has-groups");
view.mode = "edit";
view.page = "tab";
view.sub = null;
view.q = "";
webTabState = {
  tab: "Shooting",
  color: "#fff",
  groups: [
    { name: "Image Quality/Rec", rows: [{ key: "r1", name: "First Row" }] },
    { name: "Drive Mode", rows: [{ key: "r2", name: "Second Row" }] },
  ],
  j: {},
};
// Intra-tab step from Group 1 down -> Group 2 first stop (and back up -> Group 1 last stop).
view.tab = "Shooting";
view.group = "Image Quality/Rec";
grp.children[0].children[0].classList.add("on");
grp.children[1].children[0].classList.remove("on");
const midOrigPick = pickWebGroup;
const midPicked = [];
pickWebGroup = (gName, keep) => {
  midPicked.push([gName, keep]);
  view.group = gName;
  for (const gi of grp.children) {
    const b = gi.children[0];
    b.classList.toggle("on", b.getAttribute("data-group") === gName);
  }
};
const midStepDown = webStepCentralGroupOrWrap(1);
const midGroupAfterDown = view.group;
const midStepUp = webStepCentralGroupOrWrap(-1);
const midGroupAfterUp = view.group;
pickWebGroup = midOrigPick;

// Cross-tab wrap forward from last group of Shooting -> first group of Exposure/Color.
clicked.length = 0;
xp.pendingGroupEdge = null;
xp.pendingCentralEdge = null;
grp.children[0].children[0].classList.remove("on");
grp.children[1].children[0].classList.add("on");
view.tab = "Shooting";
const midWrapFwd = webStepCentralGroupOrWrap(1);
const midEdgeFwd = [xp.pendingGroupEdge, xp.pendingCentralEdge];
const midClickedFwd = [...clicked];
const midPaneFwd = webPaneFocus;

// Cross-tab wrap backward from first group of Exposure/Color -> last group of Shooting.
clicked.length = 0;
xp.pendingGroupEdge = null;
xp.pendingCentralEdge = null;
grp.children[0].children[0].classList.add("on");
grp.children[1].children[0].classList.remove("on");
view.tab = "Exposure/Color";
const midWrapBack = webStepCentralGroupOrWrap(-1);
const midEdgeBack = [xp.pendingGroupEdge, xp.pendingCentralEdge];
const midClickedBack = [...clicked];
const midPaneBack = webPaneFocus;

// All settings top/bottom ArrowUp/ArrowDown wraparound and folder-up FTP icon SVG.
view.page = "all";
const s0 = el("summary", {}, "Tab 1");
const s1 = el("summary", {}, "Tab 2");
const allWrapFwd = webWrapAllSettingsEdge([s0, s1], 1);
const allWrapFwdFocused = document.activeElement === s0;
const allWrapBack = webWrapAllSettingsEdge([s0, s1], -1);
const allWrapBackFocused = document.activeElement === s1;
const ftpIconNode = webRailIconNode("ftp");
const ftpSvg = ftpIconNode.querySelector("svg");
const ftpTags = ftpSvg ? [...ftpSvg.children].map((c) => c.tagName.toLowerCase()) : [];
const allWrap = { allWrapFwd, allWrapFwdFocused, allWrapBack, allWrapBackFocused, ftpTags };
console.log(JSON.stringify({
  orangeCleared,
  themeFocus,
  customFocus,
  customMode,
  wrappedFwd,
  edgeFwd,
  clickedFwd,
  wrappedBack,
  edgeBack,
  clickedBack,
  midStepDown,
  midGroupAfterDown,
  midStepUp,
  midGroupAfterUp,
  midPicked,
  midWrapFwd,
  midEdgeFwd,
  midClickedFwd,
  midPaneFwd,
  midWrapBack,
  midEdgeBack,
  midClickedBack,
  midPaneBack,
  allWrap,
}));
""")
    assert got["orangeCleared"] is True
    assert got["themeFocus"].startswith("#")
    assert got["customMode"] == "custom"
    assert got["customFocus"].startswith("#") and got["customFocus"] != got["themeFocus"]
    assert got["wrappedFwd"] is True and got["edgeFwd"] == "first" and got["clickedFwd"] == ["Exposure/Color"]
    assert got["wrappedBack"] is True and got["edgeBack"] == "last" and got["clickedBack"] == ["Shooting"]
    assert got["midStepDown"] is True and got["midGroupAfterDown"] == "Drive Mode"
    assert got["midStepUp"] is True and got["midGroupAfterUp"] == "Image Quality/Rec"
    assert got["midPicked"] == [["Drive Mode", False], ["Image Quality/Rec", False]]
    assert got["midWrapFwd"] is True and got["midEdgeFwd"] == ["first", "first"] and got["midClickedFwd"] == ["Exposure/Color"] and got["midPaneFwd"] == "central"
    assert got["midWrapBack"] is True and got["midEdgeBack"] == ["last", "last"] and got["midClickedBack"] == ["Shooting"] and got["midPaneBack"] == "central"
    assert got["allWrap"]["allWrapFwd"] is True and got["allWrap"]["allWrapFwdFocused"] is True
    assert got["allWrap"]["allWrapBack"] is True and got["allWrap"]["allWrapBackFocused"] is True
    assert got["allWrap"]["ftpTags"] == ["path", "polygon", "rect"]


@needs_node
def test_rec_media_and_image_quality_bidirectional_links(tmp_path) -> None:
    """Web Editor renders `Rec. Media Settings` (`table.rm-tbl`) and `Image Quality Settings` (`table.iq-tbl`)
    with cross-links inside the submenu tables (no middle-pane heading link) and 50% (380..640px) auto detail width."""
    got = run(tmp_path, """
const iqLink = { tab: "Shooting", open_tab: "Shooting", group: "Image Quality/Rec", open_group: "Image Quality/Rec", open_menu: "Still", key: "k:ff0", md_head: "Image Quality Settings", name: "Image Quality Settings" };
const rmLink = { tab: "Shooting", open_tab: "Shooting", group: "Media", open_group: "Media", open_menu: "Still", key: "k:rm", md_head: "Rec. Media Settings", name: "Rec. Media Settings" };
const rmObj = row("k:rm", "Recording Media", {
  kind: "choice", editable: true, value: 0, label: "Slot 1",
  options: [[0, "Slot 1", true, null], [2, "Sort Recording", true, null]],
  image_quality_link: iqLink,
  rec_media_link: rmLink,
});
const sharedIqUi = {
  image_quality: {
    heading: "Image Quality Settings",
    rec_media_heading: "Rec. Media Settings",
    rec_media_still_key: "k:rm",
    sort_value: 2,
    slot1_value: 0,
    rows: [
      { label: "File Format", standard_key: "k:ff0", slot1_key: "k:ff1", slot2_key: "k:ff2", gate: "always", raw_values: [0], jh_values: [0] },
      { label: "RAW File Type", standard_key: "k:rt0", slot1_key: "k:rt1", slot2_key: "k:rt2", gate: "raw" },
    ],
  },
};
const mediaGrp = {
  name: "Media", color: "#58a", clean_mode: true,
  ui: sharedIqUi,
  image_quality_link: iqLink,
  rows: [rmObj],
  layout: [
    { head: "Rec. Media Settings", depth: 0, path: ["Rec. Media Settings"], at: [0] },
    { key: "k:rm", depth: 1 },
  ],
};
const iqGrp = {
  name: "Image Quality/Rec", color: "#58a", clean_mode: true,
  ui: sharedIqUi,
  rec_media_link: rmLink,
  recording_media: rmObj,
  rows: [
    row("k:ff0", "File Format (one slot)", { kind: "choice", editable: true, value: 0, label: "RAW & JPEG", options: [[0, "RAW & JPEG", true, null]], rec_media_link: rmLink }),
    row("k:ff1", "File Format (Slot 1)", { kind: "choice", editable: true, value: 0, label: "RAW", options: [[0, "RAW", true, null]] }),
    row("k:ff2", "File Format (Slot 2)", { kind: "choice", editable: true, value: 0, label: "JPEG", options: [[0, "JPEG", true, null]] }),
    row("k:rt0", "RAW File Type (one slot)", { kind: "choice", editable: true, value: 0, label: "Lossless Comp (L)", options: [[0, "Lossless Comp (L)", true, null]] }),
    row("k:rt1", "RAW File Type (Slot 1)", { kind: "choice", editable: true, value: 0, label: "Uncompressed", options: [[0, "Uncompressed", true, null]] }),
    row("k:rt2", "RAW File Type (Slot 2)", { kind: "choice", editable: true, value: 0, label: "Compressed", options: [[0, "Compressed", true, null]] }),
  ],
  layout: [
    { head: "Image Quality Settings", depth: 0, path: ["Image Quality Settings"], at: [0] },
    { key: "k:ff0", depth: 1 }, { key: "k:ff1", depth: 1 }, { key: "k:ff2", depth: 1 },
    { key: "k:rt0", depth: 1 }, { key: "k:rt1", depth: 1 }, { key: "k:rt2", depth: 1 },
  ],
};

// Render Media submenu table and Image Quality table
const mediaNodes = drawGroups([mediaGrp], "Shooting", true);
$("content").replaceChildren(...mediaNodes);
const rmTbl = $("content").querySelector("table.rm-tbl");
const rmCrossInRowHead = Boolean($("content").querySelector(".rowhead .rm-cross-link"));
const rmCrossBtn = rmTbl && rmTbl.querySelector(".rm-cross-link");
const rmCrossText = rmCrossBtn ? rmCrossBtn.textContent : null;

$("content").replaceChildren(...drawGroups([iqGrp], "Shooting", true));
const iqTbl = $("content").querySelector("table.iq-tbl");
const iqCrossInBar = Boolean($("content").querySelector(".iq-bar .iq-cross-link"));
const iqCrossBtn = iqTbl && iqTbl.querySelector(".iq-cross-link");
const iqCrossText = iqCrossBtn ? iqCrossBtn.textContent : null;

// Verify webSyncAutoDetailWidth uses 50% clamped to 380..640px
$("app").classList.add("has-detail");
$("app").classList.remove("has-groups");
store.remove("detail_w");
window.innerWidth = 1280;
webSyncAutoDetailWidth();
const autoDetail1280 = $("app").style.getPropertyValue("--detail-w");

// Exercise openCrossMenuLink in Tab view + Back history
drawSide = () => {};
maybeDraw = () => {};
refresh = () => {};
clearSearch = () => { view.q = ""; };
menuPlace = (t) => ({ page: "tab", tab: t });
state.tab_info = [{ name: "Shooting", color: "#58a" }];
drawContent = async () => {
  if (view.page === "all") {
    $("content").replaceChildren(...drawAll({ groups: [{ ...mediaGrp, menu_tab: "Shooting" }, { ...iqGrp, menu_tab: "Shooting" }] }));
  } else {
    $("content").replaceChildren(...drawGroups([view.group === "Media" ? mediaGrp : iqGrp], "Shooting", true));
  }
};
(async () => {
  view.page = "tab";
  view.tab = "Shooting";
  view.group = "Media";
  view.menu = "Movie";
  view.selKey = "k:rm";
  view.selMdKey = null;
  await openCrossMenuLink(iqLink);
  const afterTabIq = { page: view.page, tab: view.tab, group: view.group, menu: view.menu };
  await openCrossMenuLink(rmLink);
  const afterTabRm = { page: view.page, tab: view.tab, group: view.group, menu: view.menu };
  const wentBack = webNavStep(-1);
  const afterBack = { page: view.page, tab: view.tab, group: view.group, menu: view.menu };

  view.page = "all";
  view.tab = "Shooting";
  view.group = "Media";
  view.menu = "Still";
  await openCrossMenuLink(iqLink);
  const afterAllIq = { page: view.page, group: view.group };
  console.log(JSON.stringify({ rmCrossInRowHead, rmCrossText, iqCrossInBar, iqCrossText, autoDetail1280, afterTabIq, afterTabRm, wentBack, afterBack, afterAllIq }));
})();
""")
    assert got["rmCrossInRowHead"] is False
    assert got["rmCrossText"] == "Image Quality Settings ›"
    assert got["iqCrossInBar"] is False
    assert got["iqCrossText"] == "Rec. Media Settings ›"
    w_px = int(got["autoDetail1280"].replace("px", ""))
    assert 380 <= w_px <= 640 and w_px >= 500, f"expected 50% auto width in 380..640px at 1280px, got {got['autoDetail1280']}"
    assert got["afterTabIq"] == {"page": "tab", "tab": "Shooting", "group": "Image Quality/Rec", "menu": "Still"}
    assert got["afterTabRm"] == {"page": "tab", "tab": "Shooting", "group": "Media", "menu": "Still"}
    assert got["wentBack"] is True
    assert got["afterBack"] == {"page": "tab", "tab": "Shooting", "group": "Image Quality/Rec", "menu": "Still"}
    assert got["afterAllIq"]["page"] == "all"


@needs_node
def test_popup_focus_neutral_muted_and_guide_coverage(tmp_path) -> None:
    """Web Editor dims background panes with #app.popup-open when a top-bar menu opens via ArrowDown,
    keeps .help-tab out of Tab order, renders .ai-guide on custom panels and no_record rows, and ships
    responsive 3/6-column .fn-grid container queries and neutral --sel-muted-bg."""
    html = (ROOT / "editor" / "web" / "index.html").read_text(encoding="utf-8")
    assert "@container (min-width: 580px) { .fn-grid { grid-template-columns: repeat(6, minmax(0, 1fr)); } }" in html
    assert "--sel-muted-bg: var(--if-light, #e2e4e8) var(--if-dark, #323438);" in html
    assert "#app.popup-open :is(#side, #groups, #central, #detail).pane-focused { border-top-color: transparent; }" in html
    got = run(tmp_path, """
(() => {
  // 1. .help-tab has tabindex="-1"
  const tabs = makeDetailGuideTabs();
  const tabAttrs = [...tabs.querySelectorAll(".help-tab")].map((b) => b.getAttribute("tabindex"));

  // 2. .ai-guide renders on custom panels and no_record rows
  setAiHelpMode("detailed");
  drawCustomPanelDetailPane({
    tab: "Shooting",
    group: "Shooting Mode",
    label: "Reg. Custom Shoot Set",
    guide: { affects: "Custom Hold", brief: "Brief hold guide.", detailed: "Detailed hold guide." },
    nodes: [el("button", { type: "button" }, "Edit")],
  });
  const customGuideText = $("detail").querySelector(".ai-guide")?.textContent || "";

  drawNoRecordDetailPane("Format", {
    affects: "Memory Cards",
    brief: "Brief format guide.",
    detailed: "Detailed format guide.",
  });
  const norecGuideText = $("detail").querySelector(".ai-guide")?.textContent || "";

  // 3. Top-bar ArrowDown opens .cmp-menu, focuses first enabled non-.off item, adds #app.popup-open;
  //    Escape closes menu, removes #app.popup-open, and restores focus to trigger.
  $("login").hidden = true;
  $("app").hidden = false;
  $("app").classList.remove("nofile");
  const trigger = el("button", { id: "t-file", "aria-haspopup": "menu", "aria-expanded": "false" }, "File");
  trigger.addEventListener("click", () => {
    cmpShowMenu(10, 30, [
      ["Disabled item", "disabled", () => {}, { off: "Unavailable" }],
      ["First enabled", "first", () => {}],
      ["Second enabled", "second", () => {}],
    ], false, trigger);
  });
  $("top").append(trigger);
  trigger.focus();
  let popupOpenWhenShown = false;
  let focusedLabel = null;
  let menuClosed = false;
  let popupOpenAfterEsc = true;
  let restoredToTrigger = false;
  webPaneArrowKey({ type: "keydown", key: "ArrowDown", target: trigger, preventDefault() {}, stopPropagation() {} });
  const menu = document.querySelector(".cmp-menu");
  if (menu) {
    popupOpenWhenShown = $("app").classList.contains("popup-open");
    focusedLabel = document.activeElement?.textContent || null;
    menu.dispatchEvent({ type: "keydown", key: "Escape", target: document.activeElement, preventDefault() {}, stopPropagation() {} });
    menuClosed = !document.querySelector(".cmp-menu");
    popupOpenAfterEsc = $("app").classList.contains("popup-open");
    restoredToTrigger = document.activeElement === trigger;
  }
  console.log(JSON.stringify({
    tabAttrs,
    hasCustomGuide: customGuideText.includes("Brief hold guide.") && customGuideText.includes("Detailed hold guide."),
    hasNorecGuide: norecGuideText.includes("Brief format guide.") && norecGuideText.includes("Detailed format guide."),
    menuOpened: Boolean(menu),
    popupOpenWhenShown,
    focusedLabel,
    menuClosed,
    popupOpenAfterEsc,
    restoredToTrigger,
  }));
})();
""")
    assert got["tabAttrs"] == ["-1", "-1", "-1"], got
    assert got["hasCustomGuide"] is True, got
    assert got["hasNorecGuide"] is True, got
    assert got["menuOpened"] is True, got
    assert got["popupOpenWhenShown"] is True, got
    assert got["focusedLabel"] == "First enabled", got
    assert got["menuClosed"] is True, got
    assert got["popupOpenAfterEsc"] is False, got
    assert got["restoredToTrigger"] is True, got


@needs_node
def test_web_right_pane_keeps_normal_item_above_selectable_options(tmp_path) -> None:
    """Web right pane renders inline picker below .d-custom-panel (never a modal .func-picker), updates live on pick,
    closes on Escape restoring focus, and drawDetailPane places .ai-guide and .d-cur above ul.dopts."""
    got = run(tmp_path, """
(async () => {
  const r = row("global:0x2001", "Custom Button 1", {
    kind: "choice",
    value: 1,
    label: "AF On",
    options: [[1, "AF On", true, ""], [2, "AEL Hold", true, ""], [3, "ISO", true, ""]],
    help: "Assigns a custom function to Custom Button 1.",
    ai_brief: "Pick your most-used control.",
  });
  knownRowsByKey.set(r.key, r);
  const ctrl = el("button", { class: "ck-list-row", type: "button", "data-key": r.key, onclick: () => openRowChoiceOrPicker(ctrl._row || r, ctrl) }, "Custom Button 1");
  ctrl._row = r;
  drawCustomPanelDetailPane({ tab: "Setup", group: "Operation Customize", label: "Custom Key/Dial Set.", nodes: [ctrl] });
  ctrl.click();
  await tick();
  const pane = $("detail");
  const panelEl = pane.querySelector(".d-custom-panel");
  const inlinePicker = pane.querySelector(".d-inline-picker");
  const hasModal = Boolean(document.querySelector(".func-picker"));
  const pickerAfterPanel = Boolean(inlinePicker && panelEl && inlinePicker.parentNode === panelEl.parentNode && panelEl.parentNode.children.indexOf(inlinePicker) > panelEl.parentNode.children.indexOf(panelEl));
  const hasClasses = pane.classList.contains("has-inline-picker") && ctrl.classList.contains("picking");
  const opt2 = inlinePicker.querySelector('button.fp-opt[data-val="2"]');
  opt2.click();
  await tick();
  const sentSet = sent.some(([w, b]) => w === "set" && b.key === r.key && b.value === 2);
  inlinePicker.dispatchEvent({ type: "keydown", key: "Escape", target: inlinePicker.querySelector(".fp-search-in"), preventDefault() {}, stopPropagation() {} });
  const closedAfterEsc = !pane.querySelector(".d-inline-picker") && !pane.classList.contains("has-inline-picker") && document.activeElement === ctrl;

  drawDetailPane(r);
  const pinnedHead = pane.querySelector(".d-pinned-head");
  const scrollBody = pane.querySelector(".d-scroll-body");
  const hasGuideInHead = Boolean(pinnedHead && pinnedHead.querySelector(".cam-help, .ai-guide"));
  const hasOptsInBody = Boolean(scrollBody && scrollBody.querySelector("ul.dopts"));
  const headBeforeBody = pane.children.indexOf(pinnedHead) < pane.children.indexOf(scrollBody);
  console.log(JSON.stringify({
    hasInlinePicker: Boolean(inlinePicker),
    hasModal,
    pickerAfterPanel,
    hasClasses,
    sentSet,
    closedAfterEsc,
    orderOk: hasGuideInHead && hasOptsInBody && headBeforeBody,
  }));
})();
""")
    assert got["hasInlinePicker"] is True and got["hasModal"] is False, got
    assert got["pickerAfterPanel"] is True and got["hasClasses"] is True, got
    assert got["sentSet"] is True and got["closedAfterEsc"] is True, got
    assert got["orderOk"] is True, got


@needs_node
def test_web_decluttered_headers_size_to_fit_and_main_shoot_mode_popover(tmp_path) -> None:
    """Web omits Edit All settings (keeps Compare All settings), moves Layout & Show hidden to View menu,
    auto-fits --detail-w from widest_mid_row on #detail-split dblclick, and opens Shoot Mode dial_popover."""
    html = (ROOT / "editor" / "web" / "index.html").read_text(encoding="utf-8")
    assert 'id="show-hidden"' not in html and 'id="cmp-hidden"' not in html
    assert "auto-fit widest menu pane" in html
    got = run(tmp_path, """
(() => {
  drawSide = pageDrawSide;
  state = {
    rev: 1,
    file: { editable: true },
    prefs: { flat_list: false },
    targets: [[0, "Live"], [1, "MR1"]],
    tabs: ["Shooting", "Setup"],
    tab_info: [{ name: "Shooting", color: "#c0392b", count: 2, edited: 0 }],
    all_settings: { count: 2, edited: 0 },
    places: true,
    widest_mid_row: { depth: 2, title: "Very Long Camera Setting Title For Sizing", val: "Option Value" },
    routes: {},
    row_hovers: {},
    menus: [],
  };
  view.mode = "edit";
  view.page = "tab";
  view.tab = "Shooting";
  drawSide();
  const editHasAll = Boolean($("side").querySelector('button[data-ctl="page:all"]'));
  const vm = viewMenuItems();
  const vmLabels = vm.filter((x) => Array.isArray(x)).map((x) => x[0]);

  $("app").classList.add("has-detail");
  window.innerWidth = 1400;
  wireDetailSplit();
  store.set("detail_w", "500");
  $("detail-split").dispatchEvent({ type: "dblclick" });
  const clearedDetailW = store.get("detail_w") == null;
  const autoDetailVar = $("app").style.getPropertyValue("--detail-w");

  // Shoot Mode dial_popover opens on click and shows Setup override link.
  const tileData = {
    caption: "Shoot Mode",
    text: "P",
    changed: false,
    col_span: 1,
    dial_popover: {
      full_mode: "Program Auto (P)",
      reason: "Controlled by the physical Mode Dial.",
      setup_link: { tab: "Setup", group: "Accessibility", key: "global:0x13ad", name: "Shooting Mode Dial" },
      target: 0,
      has_memories: true,
      bank: "Stills",
      slots: [{ section: 1, mr: "MR1", name: "Memory 1", badge: "A", registered: true }],
    },
  };
  const tileEl = drawTile(tileData);
  document.body.append(tileEl);
  tileEl.click();
  const pop = document.querySelector(".tile-picker");
  const popBtns = pop ? [...pop.querySelectorAll("button")].map((b) => b.textContent) : [];
  if (pop) pop.remove();

  // Detail pane replaces "Only one value is known" with dial_control guidance.
  drawDetailPane(row("global:0x10b6", "Shoot Mode", {
    kind: "fixed",
    dial_control: { locked: true, now: "Set with Dial", setup_link: { tab: "Setup", group: "Accessibility", key: "global:0x13ad", name: "Shooting Mode Dial" } },
  }));
  const detText = $("detail").textContent;
  console.log(JSON.stringify({
    editHasAll,
    hasLayoutInView: vmLabels.includes("Layout: As on the camera") && vmLabels.includes("Layout: Flat list"),
    hasHiddenInView: vmLabels.includes("Show hidden settings"),
    clearedDetailW,
    autoDetailVar,
    popBtns,
    detHasDial: detText.includes("physical Mode Dial") && detText.includes("Open Shooting Mode Dial in Setup ›"),
    detHasOnlyOne: detText.includes("Only one value is known"),
  }));
})();
""")
    assert got["editHasAll"] is False, got
    assert got["hasLayoutInView"] is True and got["hasHiddenInView"] is True, got
    assert got["clearedDetailW"] is True and got["autoDetailVar"].endswith("px"), got
    assert "Open Shooting Mode Dial in Setup ›" in got["popBtns"], got
    assert got["detHasDial"] is True and got["detHasOnlyOne"] is False, got















