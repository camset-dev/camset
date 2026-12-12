"""mode_switch --set on a row whose Right opens a side-strip dialog (Picture Profile on the a1 II: a column of icons at
the left, the entry's name in orange under the title; calib_grey_looks 2026-11-21, kit2_calib_mv 00060_right.png),
not a list: Down until the title names the option by the labels the mode's map gives the row (dialog_labels; the
provers' own dialog reading, proving.options.option_index), the entry judged on the frame Enter would go on
(proving.greyed.choice_refused: drawn grey or not told is no choice, MENU alone), then OK. Made-up cameras, and the
camera's own frames where they are here; nothing talks to a camera."""
import sys
from pathlib import Path
from types import SimpleNamespace

import pytest

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "kit"))
sys.path.insert(1, str(ROOT / "kit" / "provers"))
from camkit import paths, screen  # noqa: E402
from camkit.frames import load  # noqa: E402

A1 = paths.a1ii_root()
PP = ["Off", "PP1", "PP2", "PP3", "PP4", "PP5", "PP6", "PP10", "PP11", "User1: (No Import)", "User2: (No Import)",
      "User3: (No Import)", "User4: (No Import)"]             # kit2_crawl_movie's map, Picture Profile in Movie


class DialogCam:
    """A made-up camera on a menu row whose Right opens a dialog of `options` on `start`; Down moves round it, OK
    chooses and leaves for the menu page (or, with stuck=True, leaves the dialog open); MENU closes it unchosen."""

    def __init__(self, options, start=0, stuck=False):
        self.options, self.at, self.stuck, self.kind = options, start, stuck, "menu"
        self.presses, self.logged, self.chosen, self.n = [], [], None, 0
        self.run = SimpleNamespace(log=lambda kind, **f: self.logged.append((kind, f)))

    @property
    def frame(self):
        return SimpleNamespace(path=Path(f"{self.n:05d}_x.png"), image=None)

    def read(self):
        return SimpleNamespace(kind=self.kind)

    def refresh(self, tag):
        return self.read()

    def press(self, key, **kw):
        self.presses.append(key)
        self.n += 1
        if key == "right":
            self.kind = "dialog"
        elif key == "down":
            self.at = (self.at + 1) % len(self.options)
        elif key == "enter" and not self.stuck:
            self.chosen, self.kind = self.options[self.at], "menu"
        elif key == "menu":
            self.kind = "menu"


@pytest.fixture
def ms(monkeypatch):
    import mode_switch
    from proving import greyed
    monkeypatch.setattr(mode_switch, "find", lambda cam, cycle, model, label: None)
    monkeypatch.setattr(mode_switch, "row_drawn", lambda cam: (False, 240.0))
    monkeypatch.setattr(mode_switch, "dialog_labels", lambda path, mode="Stills": PP)
    monkeypatch.setattr(mode_switch, "dialog_at", lambda cam, labels: cam.at)
    monkeypatch.setattr(mode_switch, "dialog_title", lambda cam: f"title of {cam.options[cam.at]}")
    monkeypatch.setattr(greyed, "choice_refused", lambda cam, name, label: "")
    return mode_switch


def test_a_dialog_row_is_set_by_its_title_and_ok(ms):
    """--set "Picture Profile=PP11" on the PP dialog opened on Off: Right, Down until the title names PP11 (the map's
    ninth label), OK; the choice said as a list's is."""
    said = []
    cam = DialogCam(PP, start=0)
    ms.set_row(cam, None, None, ["Picture Profile"], "PP11", said.append, mode="Movie")
    assert cam.chosen == "PP11" and cam.presses == ["right"] + ["down"] * 8 + ["enter"]
    assert said == ["Picture Profile: choosing 'PP11'"]


def test_a_dialog_already_on_the_option_takes_ok_at_once(ms):
    cam = DialogCam(PP, start=8)
    ms.set_row(cam, None, None, ["Picture Profile"], "PP11", lambda m: None, mode="Movie")
    assert cam.chosen == "PP11" and cam.presses == ["right", "enter"]


def test_an_entry_drawn_grey_in_the_dialog_is_not_chosen_and_menu_closes_it(ms, monkeypatch):
    """The entry under the cursor judged on the frame Enter would go on (greyed.choice_refused): its refusal is the
    run's failure, MENU the only press after the Downs, no Enter."""
    from prove_run import Failed
    from proving import greyed
    monkeypatch.setattr(greyed, "choice_refused", lambda cam, name, label: (
        f"{name}: {label!r} is drawn grey (its lit icon, it reads 102, x.png), and a greyed entry is never entered to "
        "choose it: nothing was pressed on it"))
    cam = DialogCam(PP, start=0)
    with pytest.raises(Failed, match="'PP11' is drawn grey") as e:
        ms.set_row(cam, None, None, ["Picture Profile"], "PP11", lambda m: None, mode="Movie")
    assert "enter" not in cam.presses and cam.presses[-1] == "menu" and cam.chosen is None
    assert "MENU closed the dialog" in str(e.value)


def test_an_option_the_map_does_not_list_is_refused_before_any_down(ms, monkeypatch):
    """No label for the option (or no map of the mode holding the row as a dialog): nothing walked, MENU, the failure
    names what was missing."""
    from prove_run import Failed
    cam = DialogCam(PP, start=0)
    with pytest.raises(Failed, match="PP9.*not among the labels"):
        ms.set_row(cam, None, None, ["Picture Profile"], "PP9", lambda m: None, mode="Movie")
    assert cam.presses == ["right", "menu"]
    monkeypatch.setattr(ms, "dialog_labels", lambda path, mode="Stills": None)
    cam = DialogCam(PP, start=0)
    with pytest.raises(Failed, match="no map of the Movie menu holds 'Picture Profile' as a dialog"):
        ms.set_row(cam, None, None, ["Picture Profile"], "PP11", lambda m: None, mode="Movie")
    assert cam.presses == ["right", "menu"]


def test_a_title_that_never_names_the_option_stops_after_one_round_its_reading_in_the_events(ms, monkeypatch):
    """The title read as no one label all round (the dialog wraps): one round and two more Downs at most, then MENU;
    what the title read (which can be the owner's entry) goes to the run's events.jsonl only."""
    from prove_run import Failed
    monkeypatch.setattr(ms, "dialog_at", lambda cam, labels: None)
    cam = DialogCam(PP, start=3)
    with pytest.raises(Failed, match="did not come round in its dialog") as e:
        ms.set_row(cam, None, None, ["Picture Profile"], "PP11", lambda m: None, mode="Movie")
    assert cam.presses.count("down") == len(PP) + 2 and cam.presses[-1] == "menu" and "enter" not in cam.presses
    last = PP[(3 + len(PP) + 2) % len(PP)]              # the entry on show when the round gave up
    assert last not in str(e.value) and "PP3" not in str(e.value)
    assert cam.logged and cam.logged[0][0] == "set_row_missed" and cam.logged[0][1]["title"] == f"title of {last}"


def test_an_ok_the_dialog_leaves_unanswered_stops_the_step(ms):
    from prove_run import Failed
    cam = DialogCam(PP, start=8, stuck=True)
    with pytest.raises(Failed, match="OK on 'PP11' went unanswered, its dialog still open"):
        ms.set_row(cam, None, None, ["Picture Profile"], "PP11", lambda m: None, mode="Movie")
    assert cam.presses == ["right", "enter"]


def test_a_screen_neither_list_nor_dialog_still_stops_as_before(ms):
    from prove_run import Failed

    class Other(DialogCam):
        def press(self, key, **kw):
            super().press(key, **kw)
            if key == "right":
                self.kind = "unknown"
    cam = Other(PP)
    with pytest.raises(Failed, match="opened unknown, not a list or a dialog"):
        ms.set_row(cam, None, None, ["Picture Profile"], "PP11", lambda m: None, mode="Movie")
    assert cam.presses == ["right"]


def test_dialog_labels_are_the_maps_labels_for_a_dialog_row_only(monkeypatch):
    """dialog_labels: the labels of the mode's map where it holds the row as a dialog (unblock_run.labels_of), None for a
    list row or no map; list_labels keeps answering None for a dialog row (a list's walk never takes them)."""
    import mode_switch
    import unblock_run
    import framepos_run
    monkeypatch.setattr(framepos_run, "mode_map", lambda mode, path=None: "map.json")
    kinds = {("Picture Profile",): (PP, "dialog"), ("File Format",): (["XAVC S HD"], "list")}
    monkeypatch.setattr(unblock_run, "labels_of", lambda path, mp: kinds[tuple(path)])
    assert mode_switch.dialog_labels(["Picture Profile"], "Movie") == PP
    assert mode_switch.dialog_labels(["File Format"], "Movie") is None
    assert mode_switch.list_labels(["Picture Profile"], "Movie") is None
    monkeypatch.setattr(framepos_run, "mode_map", lambda mode, path=None: None)
    assert mode_switch.dialog_labels(["Picture Profile"], "Movie") is None


@pytest.mark.parametrize("row, option", [("Shoot Mode", "Program Auto"), ("White Balance", "Auto"),
                                         ("Focus Area", "Wide")])
def test_a_dialog_row_outside_dialog_rows_is_refused_and_menu_closes_it(ms, row, option):
    """The dialog path chooses only in the rows DIALOG_ROWS names (Picture Profile, Drive Mode, ISO, Metering Mode; widened by name, each a reviewed
    change). Shoot Mode is not one: Down crosses the families and the title names only the mode, so OK could switch to
    another family's mode behind the kept switch's record. Any other dialog: Right, then MENU alone, nothing chosen."""
    from prove_run import Failed
    assert sorted(ms.DIALOG_ROWS) == ["Drive Mode", "ISO", "Metering Mode", "Picture Profile"]
    cam = DialogCam(PP, start=0)
    with pytest.raises(Failed, match=f"{row!r} opened a dialog.*only in the dialog rows DIALOG_ROWS names") as e:
        ms.set_row(cam, None, None, [row], option, lambda m: None, mode="Movie")
    assert cam.presses == ["right", "menu"] and cam.chosen is None
    assert "nothing was chosen, MENU closed the dialog" in str(e.value)


# rows decision 2 and decision 8 leave to the owner's hand, a family each: --set never chooses in them, whatever screen
# their Right opens (a list, a dialog or any other), refused before the link opens and before any press
BY_HAND = [
    ("flash trigger", ["Test Flash"]), ("flash trigger", ["Modelling"]),
    ("sound", ["Audio Signal(Shooting)"]), ("sound", ["Audio Signal Volume"]), ("sound", ["Playback/Monitor. Vol."]),
    ("sound", ["Beep"]),
    ("hardware", ["Cleaning Mode"]), ("hardware", ["Sensor Cleaning"]),
    ("hardware", ["Pixel Mapping"]), ("hardware", ["Preset Focus/Zoom"]),
    ("screen reader", ["Screen Reader", "Volume"]),
    ("usb", ["USB Connection Mode"]), ("usb", ["USB Cnct Mode (PORT1)"]),
    ("language", ["Language"]),
    ("area and date", ["Area/Date/Time Setting", "Date/Time Setup"]), ("area and date", ["Time Zone"]),
    ("network", ["Wired LAN Connect"]), ("network", ["Wi-Fi Connect"]), ("network", ["Bluetooth Rmt Ctrl"]),
    ("network", ["Airplane Mode"]), ("network", ["Access Authen. Settings"]), ("network", ["IP Address Setting"]),
    ("network", ["FTP Function"]), ("network", ["FTP Power Save"]), ("network", ["Security(IPsec)"]),
    ("network", ["PC Remote Function"]), ("network", ["Location Info. Link Set"]),
    ("network", ["Remote Shoot Function", "PC Remote Function"]),
]

SET_UNLOCKED = [
    ["Flash Mode"], ["Wireless Flash"], ["Red Eye Reduction"], ["Flash Comp."],
    ["AF Illuminator"], ["Video Light Mode"], ["Tally Lamp"], ["Pre-AF"], ["Eye-Start AF"],
    ["SteadyShot"], ["Silent Mode Settings", "Target Function Settings", "Shutter When Pwr OFF"],
    ["Auto Power OFF Temp."], ["Area Setting"], ["Daylight Savings"], ["Bluetooth Function"],
]


def test_set_allows_unlocked_menu_rows_and_white_balance_daylight():
    import mode_switch
    for path in SET_UNLOCKED:
        assert mode_switch.hand_refused(path) == "", path
    assert mode_switch.hand_refused(["White Balance"]) == ""
    assert mode_switch.set_plan(["White Balance=Daylight"], "Stills", {}, set()) == [(["White Balance"], "Daylight", None)]


@pytest.mark.parametrize("family, path", BY_HAND, ids=[" > ".join(p) for _, p in BY_HAND])
def test_set_refuses_every_by_hand_row_before_any_press(ms, family, path):
    """set_row refuses a by-hand row before it reaches it (no press at all), whatever kind of screen it would open:
    safety.never_open's rows and the ones no safety list names (SET_BY_HAND: the flash, the area and date rows, the
    network and USB rows by their words)."""
    from prove_run import Failed
    cam = DialogCam(PP, start=0)
    with pytest.raises(Failed, match="by hand|never opens") as e:
        ms.set_row(cam, None, None, path, "On", lambda m: None, mode="Stills")
    assert cam.presses == [] and cam.chosen is None
    assert " > ".join(path) in str(e.value)


@pytest.mark.parametrize("family, path", BY_HAND, ids=[" > ".join(p) for _, p in BY_HAND])
def test_set_plan_refuses_every_by_hand_row_before_the_link_opens(family, path):
    import mode_switch
    with pytest.raises(SystemExit, match="nothing was sent to the camera") as e:
        mode_switch.set_plan([f"{' > '.join(path)}=On"], "Stills", {}, set())
    assert "by hand" in str(e.value) or "never opens" in str(e.value)


# every row a chain has set with --set (the chains of 2026-11-17 to 2026-11-21, and the runs' set_row events): none is
# a by-hand row, and each stays open to --set
CHAIN_ROWS = ["HDMI Info. Display", "File Format", "S&Q Settings > Frame Rate Settings > Rec Frame Rate",
              "Log Shooting Setting > Log Shooting", "Picture Profile", "HDMI Output Settings > Time Code Output",
              "Exposure Ctrl Type", "Movie Settings > Rec Frame Rate", "Touch Operation",
              "S&Q Settings > Frame Rate Settings > Frame Rate", "JPEG/HEIF Switch", "Exposure step",
              "Switch V/H AF Area", "AF Area Registration", "Aspect Ratio"]


@pytest.mark.parametrize("row", CHAIN_ROWS)
def test_the_rows_the_chains_set_are_no_by_hand_rows(row):
    import mode_switch
    assert mode_switch.hand_refused(row.split(" > ")) == ""


@pytest.mark.parametrize("run, name, grey", [
    ("kit2_calib_mv", "00060_right.png", False),          # Picture Profile's dialog in Movie, opened on Off
    ("kit2_calib_flash", "00019_down.png", True),         # Flash Mode in Stills M: Flash Off, greyed by the mode
    ("kit2_calib_flash", "00020_down.png", True),         # Autoflash, greyed by the mode
    ("kit2_calib_flash", "00018_down.png", False),        # Rear Sync., taken
])
def test_the_cameras_own_dialogs_read_as_dialogs_and_their_lit_icon_as_the_camera_draws_it(run, name, grey):
    """calib_grey_looks' frames (2026-11-21): the PP dialog reads as a dialog, its lit icon white; Flash Mode's dialog
    in Stills M with Flash Off and Autoflash lit reads them grey (102, 116) and Rear Sync. white (218), the grey the
    camera draws on demand that choice_refused judges a dialog's entry by."""
    from proving import greyed
    f = A1 / run / "shots" / name
    if not f.exists():
        pytest.skip(f"{f.name} is not here")
    frame = load(f)
    cam = SimpleNamespace(frame=frame, read=lambda: screen.read(frame))
    assert cam.read().kind == "dialog"
    got, level, how = greyed.choice_drawing(cam)
    assert got is grey and level is not None and how == "its lit icon"


SAMPLE = ROOT / "editor" / "definitions" / "ILCE-1M2_fw4.00.DAT"


def _pal_bytes() -> bytes:
    from camkit import camset
    raw = bytearray(SAMPLE.read_bytes())
    cs = camset.parse(bytes(raw))
    raw[cs.block.video_system[0].n] = 1
    return cs.block.sealed(bytes(raw))


class _FakeClock:
    def __init__(self):
        self.t = 100.0
        self.slept = []

    def monotonic(self):
        return self.t

    def sleep(self, s):
        self.slept.append(s)
        self.t += s


def _setup_video_switch(monkeypatch, tmp_path, downloads_seq, *, drop_on_enter=False, notice_text=None, lit_seq=None):
    import mode_switch
    from camkit.link import LinkError
    from camkit.runs import Run

    run = Run("kit2_video_sys", root=tmp_path)
    state = {
        "links": [],
        "finds": [],
        "open_menus": 0,
        "restarted": [],
        "to_shootings": [],
        "may_open": None,
        "closed_screen": 0,
    }
    clock = _FakeClock()

    class FakeLink:
        def __init__(self, r, pending_restore=False, **kw):
            self.run = r
            self.pending_restore = pending_restore
            self.opened = False
            self.closed = False
            self.downloads = []
            state["links"].append(self)

        def open(self):
            self.opened = True
            return self

        def close(self):
            self.closed = True

        def download(self, tag):
            self.downloads.append(tag)
            p = run.dat / f"{len(state['links'])}_{len(self.downloads)}_{tag}.DAT"
            p.write_bytes(downloads_seq.pop(0))
            return p

    class FakeCam:
        def __init__(self, link, eyes, r, may_open=frozenset()):
            state["may_open"] = set(may_open)
            self.link = link
            self.run = r
            self.kind = "menu"
            self.presses = []
            self.confirm_once = False
            self.confirms_seen = []
            self._n = 0
            self._lit = list(lit_seq or ["Cancel", "Enter"])
            self.cur_lit = ""
            self.cur_text = ""

        @property
        def frame(self):
            return SimpleNamespace(path=Path(f"{self._n:05d}_vs.png"), image=None)

        def read(self):
            return SimpleNamespace(kind=self.kind)

        def press(self, key, **kw):
            self.presses.append(key)
            self._n += 1
            if key == "enter":
                self.confirms_seen.append(self.confirm_once)
                self.confirm_once = False
                if drop_on_enter:
                    raise LinkError("connection lost during reboot")
                self.kind = "unknown"
            elif key == "right":
                self.kind = notice_text[0] if isinstance(notice_text, tuple) else "notice"
                self.cur_text = (notice_text[1] if isinstance(notice_text, tuple) else notice_text) or (
                    "Change to NTSC?\nReboots after change is made.\nEnter\nCancel"
                )
                self.cur_lit = self._lit[0]
            elif key == "up":
                self.cur_lit = self._lit[-1]
            elif key == "menu":
                self.kind = "menu"

    fake_eyes = SimpleNamespace(name="osd", attached=[], close_count=0)
    fake_eyes.attach = lambda lnk: fake_eyes.attached.append(lnk)
    fake_eyes.close = lambda: setattr(fake_eyes, "close_count", fake_eyes.close_count + 1)
    live_cams = []

    def make_cam(link, eyes, r, may_open=frozenset()):
        c = FakeCam(link, eyes, r, may_open=may_open)
        live_cams.append(c)
        return c

    monkeypatch.setattr(mode_switch, "to_shooting", lambda lnk, ey, why: state["to_shootings"].append(why))
    monkeypatch.setattr(mode_switch, "load_scan", lambda p: ([], {}))
    monkeypatch.setattr(mode_switch, "in_mode", lambda s, m: s)
    monkeypatch.setattr(mode_switch, "check_readers", lambda: None)
    monkeypatch.setattr(mode_switch, "LiveCamera", make_cam)
    monkeypatch.setattr(mode_switch, "open_menu", lambda cam: state.__setitem__("open_menus", state["open_menus"] + 1))
    monkeypatch.setattr(mode_switch, "find", lambda cam, c, m, lbl: state["finds"].append(lbl))
    monkeypatch.setattr(mode_switch, "text", lambda cam: cam.cur_text)
    monkeypatch.setattr(mode_switch, "lit_text", lambda img, p: live_cams[-1].cur_lit)
    monkeypatch.setattr(mode_switch, "close_screen", lambda cam, lnk: state.__setitem__("closed_screen", state["closed_screen"] + 1))
    monkeypatch.setattr(mode_switch.session, "wait_lock", lambda *a, **k: "ok")
    monkeypatch.setattr(mode_switch.session, "restarted", lambda *a, **k: state["restarted"].append(a[2]) or "20 s")
    return mode_switch, run, FakeLink, fake_eyes, clock, state, live_cams


def test_switch_video_system_already_on_target_does_not_open_menu(monkeypatch, tmp_path):
    ms, run, FakeLink, fake_eyes, clock, state, cams = _setup_video_switch(monkeypatch, tmp_path, [SAMPLE.read_bytes()])
    said = []
    got = ms.switch_video_system(run, "NTSC", say=said.append, link_class=FakeLink,
                                 eyes_factory=lambda r: fake_eyes, clock=clock)
    assert got == "NTSC"
    assert state["open_menus"] == 0 and state["finds"] == [] and state["restarted"] == [] and not cams
    assert fake_eyes.close_count == 1 and state["links"][0].closed is True
    assert any("already on NTSC" in m for m in said)


def test_switch_video_system_pal_to_ntsc_happy_path(monkeypatch, tmp_path):
    ms, run, FakeLink, fake_eyes, clock, state, cams = _setup_video_switch(
        monkeypatch, tmp_path, [_pal_bytes(), SAMPLE.read_bytes()], drop_on_enter=True,
    )
    said = []
    got = ms.switch_video_system(run, "NTSC", pending_restore=True, say=said.append,
                                 link_class=FakeLink, eyes_factory=lambda r: fake_eyes, clock=clock)
    assert got == "NTSC"
    assert state["may_open"] == set(ms.MAY_OPEN)
    assert state["finds"] == ["NTSC/PAL Selector"]
    assert "Mode Dial Control Set" not in state["finds"]
    assert len(cams) == 1
    assert cams[0].presses == ["right", "up", "enter"]
    assert cams[0].confirms_seen == ["NTSC/PAL Selector -> NTSC"]
    assert len(state["links"]) == 2
    assert all(lnk.pending_restore is True and lnk.closed is True for lnk in state["links"])
    assert state["restarted"] == [20.0]
    assert fake_eyes.close_count == 1


@pytest.mark.parametrize("kind,txt", [
    ("notice", "Change to PAL?\nReboots after change is made.\nEnter\nCancel"),
    ("notice", "Change to NTSC?\nConfirm change.\nEnter\nCancel"),
    ("submenu", "Change to NTSC?\nReboots after change is made.\nEnter\nCancel"),
])
def test_switch_video_system_refuses_unexpected_confirmation_screen(monkeypatch, tmp_path, kind, txt):
    from prove_run import Failed
    ms, run, FakeLink, fake_eyes, clock, state, cams = _setup_video_switch(
        monkeypatch, tmp_path, [_pal_bytes()], notice_text=(kind, txt),
    )
    with pytest.raises(Failed, match="unexpected screen"):
        ms.switch_video_system(run, "NTSC", link_class=FakeLink, eyes_factory=lambda r: fake_eyes, clock=clock)
    assert "enter" not in cams[0].presses and cams[0].presses == ["right", "menu"]
    assert state["closed_screen"] == 1 and fake_eyes.close_count == 1


def test_switch_video_system_refuses_when_enter_not_highlighted(monkeypatch, tmp_path):
    from prove_run import Failed
    ms, run, FakeLink, fake_eyes, clock, state, cams = _setup_video_switch(
        monkeypatch, tmp_path, [_pal_bytes()], lit_seq=["Cancel", "Cancel"],
    )
    with pytest.raises(Failed, match="could not highlight Enter"):
        ms.switch_video_system(run, "NTSC", link_class=FakeLink, eyes_factory=lambda r: fake_eyes, clock=clock)
    assert "enter" not in cams[0].presses and cams[0].presses == ["right", "up", "menu"]
    assert state["closed_screen"] == 1 and fake_eyes.close_count == 1


def test_nearest_open_before_picks_preceding_unclosed_row():
    import mode_switch
    cycle = [
        {"kind": "menu", "page": "p_open", "row": 0},
        {"kind": "menu", "page": "p_closed", "row": 0},
        {"kind": "menu", "page": "p_closed", "row": 1},
    ]
    model = {
        "p_open": {"breadcrumb": "Network > Network Option", "rows": [{"label": "Airplane Mode"}]},
        "p_closed": {"breadcrumb": "Setup > Area/Date", "rows": [{"label": "Language"}, {"label": "NTSC/PAL Selector"}]},
    }
    assert mode_switch._nearest_open_before(cycle, model, "NTSC/PAL Selector") == "Airplane Mode"
    assert mode_switch._nearest_open_before(cycle, model, "Airplane Mode") is None


def test_switch_video_system_closes_screen_when_find_fails(monkeypatch, tmp_path):
    from prove_run import Failed
    ms, run, FakeLink, fake_eyes, clock, state, cams = _setup_video_switch(
        monkeypatch, tmp_path, [_pal_bytes()],
    )
    monkeypatch.setattr(ms, "find", lambda *a, **k: (_ for _ in ()).throw(Failed("scan miss")))
    with pytest.raises(Failed, match="scan miss"):
        ms.switch_video_system(run, "NTSC", link_class=FakeLink, eyes_factory=lambda r: fake_eyes, clock=clock)
    assert state["closed_screen"] == 1 and state["links"][0].closed is True and fake_eyes.close_count == 1


class SideListCam:
    """A made-up camera navigating into a Picture Profile sub-panel whose Right opens a `sidelist`."""

    def __init__(self, options, start=0):
        self.options, self.at, self.kind = options, start, "menu"
        self.presses, self.logged, self.chosen, self.n = [], [], None, 0
        self.run = SimpleNamespace(log=lambda kind, **f: self.logged.append((kind, f)))

    @property
    def frame(self):
        return SimpleNamespace(path=Path(f"{self.n:05d}_x.png"), image=None)

    def read(self):
        return SimpleNamespace(kind=self.kind, bar=(200, 240) if self.kind == "sidelist" else None)

    def refresh(self, tag=""):
        return self.read()

    def press(self, key, **kw):
        self.presses.append(key)
        self.n += 1
        if key == "right":
            self.kind = "sidelist"
        elif key == "down":
            self.at = (self.at + 1) % len(self.options)
        elif key == "enter":
            self.chosen, self.kind = self.options[self.at], "submenu"
        elif key == "menu":
            self.kind = "submenu"


def _setup_sidelist(monkeypatch, cam, *, option_drawn_fn):
    import mode_switch
    from proving import greyed, sidelists

    monkeypatch.setattr(mode_switch, "find", lambda c, cycle, model, label: None)
    monkeypatch.setattr(mode_switch, "enter_any", lambda c, path, start, at=None: None)
    monkeypatch.setattr(mode_switch, "row_drawn", lambda c: (False, 240.0))
    monkeypatch.setattr(mode_switch, "option_drawn", option_drawn_fn)
    monkeypatch.setattr(mode_switch, "help_refused", lambda kind, image: "")
    monkeypatch.setattr(mode_switch, "list_labels", lambda path, mode="Stills": None)
    monkeypatch.setattr(sidelists, "side_text", lambda c: cam.options[cam.at])
    monkeypatch.setattr(greyed, "by_help", lambda c, name, label, back: greyed.Reason({"row": "Picture Profile"}, "help", "00009_c4.png", label))
    monkeypatch.setattr(mode_switch.ocr, "read", lambda paths_list: {cam.frame.path: []})
    monkeypatch.setattr(mode_switch.ocr, "text_in", lambda lines, box: "Picture Profile")
    return mode_switch


def test_set_row_chooses_option_on_sidelist(monkeypatch):
    from proving import greyed
    opts = ["Still", "S-Cinetone", "Cine1", "Movie"]
    cam = SideListCam(opts, start=0)
    ms = _setup_sidelist(
        monkeypatch,
        cam,
        option_drawn_fn=lambda c: (False, greyed.Drawing(False, 240.0, None, {})),
    )
    said = []
    ms.set_row(cam, None, None, ["Picture Profile", "PP10", "Gamma"], "Movie", said.append, mode="S&Q")
    assert cam.chosen == "Movie"
    assert cam.presses == ["right", "down", "down", "down", "enter"]
    assert said == ["Picture Profile > PP10 > Gamma: choosing 'Movie'"]


def test_set_row_sidelist_fails_when_option_missing(monkeypatch):
    from prove_run import Failed
    from proving import greyed
    opts = ["Still", "S-Cinetone", "Cine1"]
    cam = SideListCam(opts, start=0)
    ms = _setup_sidelist(
        monkeypatch,
        cam,
        option_drawn_fn=lambda c: (False, greyed.Drawing(False, 240.0, None, {})),
    )
    with pytest.raises(Failed, match="'Movie' did not come round in its list"):
        ms.set_row(cam, None, None, ["Picture Profile", "PP10", "Gamma"], "Movie", lambda m: None, mode="S&Q")
    assert cam.chosen is None
    assert "enter" not in cam.presses
    assert [f["bar"] for k, f in cam.logged if k == "set_row_missed"] == ["Cine1"]


def test_set_row_sidelist_refuses_greyed_option(monkeypatch):
    from prove_run import Failed
    from proving import greyed
    opts = ["Still", "Movie"]
    cam = SideListCam(opts, start=0)
    ms = _setup_sidelist(
        monkeypatch,
        cam,
        option_drawn_fn=lambda c: (
            c.options[c.at] == "Movie",
            greyed.Drawing(c.options[c.at] == "Movie", 120.0 if c.options[c.at] == "Movie" else 240.0, None, {}),
        ),
    )
    with pytest.raises(Failed, match="'Movie' is drawn grey in its list"):
        ms.set_row(cam, None, None, ["Picture Profile", "PP10", "Gamma"], "Movie", lambda m: None, mode="S&Q")
    assert cam.chosen is None
    assert "enter" not in cam.presses
    assert cam.presses[-1] == "menu"


class SubmenuRadioCam:
    """Fake camera opening a submenu of radio rows (Recognition Target)."""

    def __init__(self, options, start=0):
        self.options, self.at, self.kind = options, start, "menu"
        self.presses, self.logged, self.chosen, self.n = [], [], None, 0
        self.run = SimpleNamespace(log=lambda kind, **f: self.logged.append((kind, f)))

    @property
    def frame(self):
        return SimpleNamespace(path=Path(f"{self.n:05d}_x.png"), image=None)

    def read(self):
        return SimpleNamespace(kind=self.kind)

    def refresh(self, tag=""):
        return self.read()

    def press(self, key, **kw):
        self.presses.append(key)
        self.n += 1
        if key == "right":
            self.kind = "submenu"
        elif key == "down":
            self.at = (self.at + 1) % len(self.options)
        elif key == "enter":
            self.chosen, self.kind = self.options[self.at], "menu"
        elif key == "menu":
            self.kind = "menu"


def test_set_row_chooses_option_on_submenu_radio_row(monkeypatch):
    import mode_switch
    opts = ["Auto", "Human", "Animal/Bird", "Animal"]
    cam = SubmenuRadioCam(opts, start=0)
    monkeypatch.setattr(mode_switch, "find", lambda c, cycle, model, label: None)
    monkeypatch.setattr(mode_switch, "row_drawn", lambda c: (False, 223.0))
    monkeypatch.setattr(mode_switch, "bar_text", lambda c: c.options[c.at])
    said = []
    mode_switch.set_row(cam, None, None, ["Recognition Target"], "Human", said.append, mode="Stills")
    assert cam.chosen == "Human"
    assert cam.presses == ["right", "down", "enter"]
    assert said == ["Recognition Target: choosing 'Human'"]


def test_set_row_rejects_unlisted_submenu_row(monkeypatch):
    import mode_switch
    from prove_run import Failed
    cam = SubmenuRadioCam(["Foo", "Bar"], start=0)
    monkeypatch.setattr(mode_switch, "find", lambda c, cycle, model, label: None)
    monkeypatch.setattr(mode_switch, "row_drawn", lambda c: (False, 223.0))
    with pytest.raises(Failed, match="opened submenu, not a list or a dialog, or a sidelist"):
        mode_switch.set_row(cam, None, None, ["Other Submenu"], "Bar", lambda m: None, mode="Stills")
    assert cam.chosen is None
    assert cam.presses == ["right"]


def test_set_row_submenu_radio_refuses_greyed_option(monkeypatch):
    import mode_switch
    from prove_run import Failed
    opts = ["Auto", "Human"]
    cam = SubmenuRadioCam(opts, start=0)
    monkeypatch.setattr(mode_switch, "find", lambda c, cycle, model, label: None)
    monkeypatch.setattr(mode_switch, "row_drawn", lambda c: (c.kind == "submenu", 110.0 if c.kind == "submenu" else 223.0))
    monkeypatch.setattr(mode_switch, "bar_text", lambda c: c.options[c.at])
    with pytest.raises(Failed, match="Recognition Target > Human: the row is drawn grey"):
        mode_switch.set_row(cam, None, None, ["Recognition Target"], "Human", lambda m: None, mode="Stills")
    assert cam.chosen is None
    assert "enter" not in cam.presses


def test_hand_refused_allows_explicit_safe_motion_row_and_keeps_hard_guards():
    import mode_switch

    assert "never opens or its owner changes by hand" in mode_switch.hand_refused(["Audio signals"])
    assert mode_switch.hand_refused(["Audio signals"], allowed=("Audio signals",)) == ""
    assert mode_switch.hand_refused(["Audio signals"], allow_audio=True) == ""
    assert mode_switch.hand_refused(["SteadyShot Adjust."]) == ""
    for hard in (
        ["Wi-Fi Connect"],
        ["USB Connection Mode"],
        ["Format"],
        ["Initialize"],
        ["Access Authen. Settings"],
        ["Sensor Cleaning"],
    ):
        assert mode_switch.hand_refused(hard, allowed=(hard[0],)) != ""
    assert mode_switch.hand_refused(["Screen Reader"], allow_audio=True) != ""


def test_set_table_cell_and_set_row_dispatch(tmp_path, monkeypatch):
    import json
    import mode_switch
    from proving import base, screens, tables
    from prove_run import Failed

    tables_file = tmp_path / "tables.json"
    tables_file.write_text(
        json.dumps({
            "Image Quality Settings": {
                "path": ["Image Quality Settings"],
                "screen": "table",
                "commit": "ok",
                "columns": [464],
                "cells": [
                    {
                        "pos": [464, 120],
                        "row_label": "o File Format",
                        "col_label": "SLOT 1",
                        "opens": "list",
                        "options": [{"label": "o JPEG"}, {"label": "RAW"}, {"label": "RAW & JPEG"}],
                    }
                ],
            }
        }),
        encoding="utf-8",
    )
    monkeypatch.setattr(base, "TABLES", tables_file)

    class TableCam:
        def __init__(self, options, grey_idx=None):
            self.kind = "menu"
            self.options = options
            self.at = 0
            self.grey_idx = grey_idx
            self.presses = []
            self.frame = SimpleNamespace(path=tmp_path / "frame.png")

        def read(self):
            return SimpleNamespace(kind=self.kind, marker=[464, 120] if self.kind == "table" else None)

        def press(self, key, **kw):
            self.presses.append(key)
            if self.kind == "menu" and key == "right":
                self.kind = "table"
            elif self.kind == "table" and key == "enter":
                self.kind = "list"
            elif self.kind == "list":
                if key == "down":
                    self.at = (self.at + 1) % len(self.options)
                elif key in ("enter", "menu"):
                    self.kind = "table"
            elif self.kind == "table" and key == "menu":
                self.kind = "menu"

    monkeypatch.setattr(mode_switch, "find", lambda c, cycle, model, label: None)
    monkeypatch.setattr(mode_switch, "row_drawn", lambda c: (False, 223.0))
    monkeypatch.setattr(tables, "to_cell", lambda c, pos, columns=None: None)
    monkeypatch.setattr(tables, "to_ok", lambda c: None)
    monkeypatch.setattr(tables, "table_button", lambda c: "OK")
    monkeypatch.setattr(mode_switch, "text", lambda c: "Shooti • File Format • RAW • RAW & JPEG o JPEG ? MENU")
    monkeypatch.setattr(screens, "bar_text", lambda c: c.options[c.at])
    monkeypatch.setattr(tables, "bar_text", lambda c: c.options[c.at])

    seen_labels_passed = []

    def fake_grey(c, path, opt, labels, read_bar=None):
        seen_labels_passed.append(labels)
        if c.grey_idx is not None and c.at == c.grey_idx:
            c.press("menu")
            return f"{opt!r} is drawn grey"
        return ""

    monkeypatch.setattr(mode_switch, "grey_refused", fake_grey)

    # Normal choice under walked JPEG labels cleans "o File Format" -> File Format and commits OK
    cam_ok = TableCam(["o JPEG", "RAW", "RAW & JPEG"])
    said = []
    mode_switch.set_row(cam_ok, None, None, ["Image Quality Settings", "File Format"], "RAW", said.append)
    assert cam_ok.presses == ["right", "enter", "down", "enter", "enter"]
    assert said == ["Image Quality Settings > File Format: choosing 'RAW'"]
    assert seen_labels_passed[-1] == ["JPEG", "RAW", "RAW & JPEG"]

    # HEIF fallback: "RAW & HEIF" not in JPEG walked options -> passes labels=None
    cam_heif = TableCam(["o HEIF", "RAW", "RAW & HEIF"])
    mode_switch.set_row(cam_heif, None, None, ["Image Quality Settings", "File Format"], "RAW & HEIF", lambda m: None)
    assert seen_labels_passed[-1] is None

    # Greyed option backs out without pressing Enter on the option or OK
    cam_grey = TableCam(["o JPEG", "RAW"], grey_idx=1)
    with pytest.raises(Failed, match="drawn grey"):
        mode_switch.set_row(cam_grey, None, None, ["Image Quality Settings", "File Format"], "RAW", lambda m: None)
    assert cam_grey.presses == ["right", "enter", "down", "menu", "menu"]
    assert cam_grey.kind == "menu"
