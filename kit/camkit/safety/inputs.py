"""Button, hold, and SDK property allow-lists and input/property guards."""
import functools
import re
import unicodedata

from ..match import LOOKALIKES

# Look-alikes of Latin letters beyond camkit.match's table, for the guards only (an extra one only adds a refusal):
# Ukrainian and Serbian letters, Greek capitals and the Greek small letters drawn as Latin ones, the lower case of
# the Cyrillic letters drawn as small capitals
_GUARD_LOOKALIKES = {**LOOKALIKES, **str.maketrans("ІіЈјЅѕԁԛԝΑΒΕΖΗΙΚΜΝΟΡΤΥΧαοιρνκмтвн",
                                                   "IiJjSsdqwABEZHIKMNOPTYXaoipvkmtbh")}
_DASHES = re.compile(r"[\u2010-\u2015\u2212\ufe58\ufe63]")
_WS = re.compile(r"\s+")


@functools.lru_cache(maxsize=4096)
def _fold(t: str) -> str:
    u = unicodedata.normalize("NFKC", t)
    u = "".join(c for c in u if unicodedata.category(c) != "Cf")
    u = _DASHES.sub("-", u).translate(_GUARD_LOOKALIKES)
    return _WS.sub(" ", u)


def fold(text) -> str:
    """A reading as the guards compare it: compatibility forms as their plain letters (full-width "ＦＯＲＭＡＴ",
    a no-break space), format characters (zero-width spaces, joiners) left out, every dash a hyphen ("Wi‑Fi", "Pre–AF"),
    Cyrillic and Greek look-alikes as the Latin letters they are drawn as, and each run of spacing one space."""
    return _fold(str(text or ""))



# Moving around menus and dialogs: always allowed.
MENU_INPUTS = {
    "up", "down", "left", "right", "enter", "menu",
    "ms_up", "ms_down", "ms_left", "ms_right", "ms_enter",
    "ms_right_up", "ms_right_down", "ms_left_up", "ms_left_down",
    "wheel", "front", "rear_l", "rear_r",
}
# Allowed only when the caller names them (Playback for the playback crawl, Fn for the Fn menu crawl).
# C4 is the trash button: on a menu or option screen whose footer draws the help button it opens the
# In-Camera Guide (the SDK's Delete key does nothing there); callers check screen.help_glyph first
# (drive.py help_refused). Since also Focus Area's SET with a Custom box lit, which opens the box's size
# editor (drive.py c4set_refused), a Creative Look panel's Reset (c4reset_refused), and
# the size editor's Reset, from kit/provers/boxsize_run.py alone (C4_BOX_EDITOR).
GUARDED_INPUTS = {"fn", "playback", "delete", "display", "back", "c4", "mode"}
# C4's guard is the screen (decision 7). In Playback, or wherever a picture is displayed, C4 is the trash
# button and deletes it; on the shooting screen it does whatever the body assigns to it, a change the kit must not
# make. So C4 goes out only on the menu, option, panel and editor screens below, whose footer draws what C4 does there:
# the help button (C4_HELP_SCREENS), Focus Area's SET (a dialog) or a Creative Look panel's Reset ("look"); drive.py
# checks the footer itself. Link.press refuses C4 on any other screen, and while the camera says it is in Playback.
C4_HELP_SCREENS = frozenset({"menu", "submenu", "dialog", "list", "sidelist", "checklist", "picker", "fields"})
# A Custom box's size editor, whose footer draws Reset on the trash button: camkit.screen reads it as no known kind, so
# no reading gives this kind; camkit.live.LiveCamera hands it to the link for one C4 alone, once it has judged the screen
# that box's own editor under kit/provers/boxsize_run.py's Reset consent (camkit.live.BoxReset): the a1 II's owner's
# word ("yes kit can hit reset for custom box editor")
C4_BOX_EDITOR = "boxeditor"
C4_SCREENS = C4_HELP_SCREENS | {"look", C4_BOX_EDITOR}
# Never sent: Movie records, AF-On drives the lens, C1-C3/C5-C7/AEL do whatever they are
# assigned to, Home/Thumbnail leave the menu system in ways the walker does not model.
NEVER_INPUTS = {"movie", "af_on", "ael", "home", "thumbnail", "c1", "c2", "c3", "c5", "c6", "c7"}
# The shooting screen is the guard for every key but MENU (decision 21). There a key does what the body
# makes of it, never what it does in a menu: in the shipped definition the control wheel's Center, Left, Right and Down
# buttons and the multi-selector's centre are Custom Keys, whose lists hold Movie Shooting, Wireless Test Flash, FEL
# Lock, AF On, FTP Transfer, Send and Interval Shooting; the multi-selector's four directions move the focus frame; a
# dial changes the live exposure, which no settings file holds. A Right meant for a menu once landed there and opened
# ISO (kit/proving/nav.py to_row). Which keys a body lets its owner assign differs by body, so the guard does
# not rest on it: on a screen read as the shooting screen only these go out, and any other key only when the caller
# names it for that press (shooting_refused's `named`: Link.press's and Link.dial's on_shooting), where pressing it
# there is the point (the focus frame's moves, the Fn hold that registers an area); with no screen given, only these,
# named or not. C4's own guard (c4_refused) stands beside it: naming C4 never sends it there. What this does not cover:
# a shooting screen the reader takes for another kind (a DISP mode that draws no battery reads "unknown", and the kit
# presses on unknown screens on purpose: the memory slots read as one); camkit.live asks the camera's own picture only
# when the frame is black (HDMI blanked). A screen read as the shooting screen while the camera says it is in Playback
# is its playback view, never the shooting screen (camkit.session.playback_kind): there no key but these, named or not,
# and the Playback button once, only to leave it (shooting_refused, camkit.link.Link.press_playback).
SHOOTING_FREE = frozenset({"menu"})
# A press holds its button this long at most: a Down accepted and an Up refused would leave it held
MAX_HOLD_MS = 2000
MIN_HOLD_MS = 20

# Camera properties never set through the SDK (the link's set and setstr, camlink's and the camera helper's own), by
# the SDK's property name (CrDeviceProperty.h, "CrDeviceProperty_" left off), each a regular expression searched in
# the name as written, written so that Python and C++ (ECMAScript) read it alike. Decisions 2-9's Rule lines
# (AGENTS.md's list) name what they cover, the playbook's section 1, rules 1-4, how an owner allows more; a name the
# SDK's table does not hold is never set either.
# The case counts: the SDK's names are CamelCase and every pattern starts with its capital, so a pattern
# matches where a word of the name starts. Matched with case ignored, 23 of the a1 II's 475 names were refused by
# accident inside other words: FocusBracket* ("usB"), ContinuousShooting* and FlickerLessShooting* ("sSh"),
# LensInformationEnableStatus ("format"), CameraOperatingMode ("rating"), CameraSetting_ReadOperationEnableStatus
# ("eraSe"), the *Preset names ("reset"), TimeShiftPreShootingTimeSetting ("ftP"); the 194 true refusals all stay
# (kit/tests/test_guards.py). The C++ programs match the same way: kit/common/never_touch.h compiles each pattern
# ECMAScript with no icase ("Case matters", its comment says), as build_docs.py writes it from this list.
NEVER_PROPERTIES = {
    # Active hardware motion: focus/zoom/iris/ND drive motors and pan/tilt head (docs/decisions/0002)
    "sound, light or motion: motion": [
        r"Focus_?Operation", r"FocusDriv", r"FocusPositionSetting", r"FollowFocus",
        r"PushAuto", r"Zoom", r"Iris_?Drive", r"IrisClose", r"NDFilterPosition", r"Pan_?Tilt", r"PanLimit",
        r"PanPosition", r"TiltLimit", r"TiltPosition", r"PTZF"],
    # Active flash/modelling triggers (docs/decisions/0002)
    "sound, light or motion: light": [
        r"TestFlash", r"Modell?ing"],
    # Sound output and the screen reader (docs/decisions/0002, 0003)
    "sound, light or motion: sound": [
        r"Volume", r"AudioSignal", r"Beep", r"Speaker", r"Headphone", r"Sound", r"ScreenReader"],
    # credentials and the network, USB and remote session settings: by hand only (decisions 8 and 9)
    "credentials or connection": [
        r"Password", r"SSH", r"User_?Name", r"Authen", r"Fingerprint", r"Network", r"Wired", r"Wireless", r"Wi_?Fi",
        r"Bluetooth", r"WakeOnLAN", r"IPSetup", r"IP_?Address", r"MAC_?Address", r"SSID", r"FTP", r"Stream",
        r"Pairing", r"Tether", r"USB", r"Remote", r"Remocon", r"Monitoring", r"SdkControlMode", r"DebugMode"],
    # region, language, date and power, and what a person types about themselves: by hand only (decision 8)
    "by hand only": [
        r"DateTime", r"TimeZone", r"Language", r"Power", r"Copyright", r"Photographer", r"Artist", r"Owner",
        r"Camera_?Name", r"Device_?Name", r"Serial", r"IPTC", r"ImageID"],
    # actions, and whatever records, plays or works on the cards (decisions 4 and 5)
    "action": [
        r"Format", r"Delete", r"Erase", r"Reset", r"Initiali[sz]", r"Cleaning", r"PixelMapping", r"Firmware",
        r"UpdateBody", r"CreateNewFolder", r"FileNumber", r"Copy", r"_Save", r"_Load", r"Upload", r"Download",
        r"Import", r"Embed", r"Capture", r"Snapshot", r"SceneFile", r"Media", r"Slot", r"Playback", r"MoviePlay",
        r"MovieRec", r"RecorderStart", r"RecorderControl", r"RecordingState", r"TimeShiftShooting", r"Interval_?Rec",
        r"SelfTimer", r"ContentsTransfer", r"PostView", r"Touch", r"Protect", r"Rating"],
    # buttons, dials and levers go only through press and dial, which the input lists above guard
    "a button, dial or lever": [
        r"Button", r"Dial", r"Lever", r"^S1$", r"^S2$", r"^AEL$", r"^FEL$", r"^AWBL?$"],
}
# What the link may set: the live exposure, which no settings file holds (kit/tools/sdk_set.py puts it back after a
# run). Values are the SDK's (ShutterSpeed: numerator << 16 | denominator; FNumber: F x 100).
SET_PROPERTIES = frozenset({"ShutterSpeed", "FNumber", "ExposureBiasCompensation", "FlashCompensation",
                            "IsoSensitivity"})
_PROPERTY_RES = [(why, re.compile("|".join(pats))) for why, pats in NEVER_PROPERTIES.items()]     # case counts


class Refused(Exception):
    pass


class RowRefused(Refused):
    """A refusal about the lit row itself, raised before anything goes out (camkit.live.LiveCamera: the row the bar
    lights is one the run may not open, or one no reader could read): the crawl skips that row and goes on
    (camkit.crawl.visit_row). Any other refusal (a lock still on, the link's own guard, a STOP) is no such refusal, and
    stops the lap."""


class ScreenChanged(Refused):
    """An Enter (or a trash button) refused because the screen looked at again just before it is not the state its
    caller read (camkit.live.LiveCamera.look_before): the caller chose that press, and judged its words, on a screen the
    camera has left, so it is never sent on the one now on show. Nothing went out, and the camera's frame and reading
    are the fresh ones: a caller that reads the screen again and chooses afresh may try once more (camkit.live.press,
    drive.py's press loop); any other fails that row closed, as for every refusal."""


def check_input(name: str, allow: frozenset | set = frozenset()):
    """Returns when the input may be sent, raises Refused when not. `allow` names guarded inputs; one name given as a
    string is that name, never the names it contains ("playback" does not allow "back")."""
    allow = {allow} if isinstance(allow, str) else allow
    if name in MENU_INPUTS:
        return
    if name in GUARDED_INPUTS and name in allow:
        return
    if name in NEVER_INPUTS:
        raise Refused(f"input {name!r} is never sent")
    if name in GUARDED_INPUTS:
        raise Refused(f"input {name!r} needs an explicit allowance")
    raise Refused(f"unknown input {name!r}")


# quotation marks a caller or a reader can put round a key's name
QUOTES = "'\"`\u2018\u2019\u201c\u201d"
KEY_NAME = re.compile(r"[a-z0-9_]+")


def canonical_input(name) -> str:
    """A button's or dial's name as the guards read it and camlink would: the spaces and quotation marks round it left
    out (camlink's parser drops them), look-alike letters as the Latin ones they are drawn as (fold), the case folded.
    " Enter", '"right"' and a Cyrillic "rіght" are all read as enter and right (kit/drive.py canonical_key reads its
    --press keys so)."""
    return fold(str(name)).strip().strip(QUOTES).strip().casefold()


def name_refused(name) -> str:
    """Why a button's or dial's name may not go to the link, or "": it must be written as the guards read it
    (canonical_input) and be lower-case letters, digits and "_" only. A padded, quoted, upper-case or look-alike
    spelling is refused rather than mended: a check made on the name as given (LiveCamera's never-open check on Right
    and Enter) would otherwise judge one key while camlink presses another."""
    canon = canonical_input(name)
    if isinstance(name, str) and name == canon and KEY_NAME.fullmatch(name):
        return ""
    return (f"the key {name!r} is not written as the guards read it ({canon!r}): keys are named in lower-case letters, "
            f"digits and _ only")


def c4_refused(kind) -> str:
    """Why C4 may not be pressed on a screen the reader read as `kind`, or "" when it may (C4_SCREENS)."""
    if kind in C4_SCREENS:
        return ""
    if kind is None:
        return "C4 is pressed only on a screen just read, and none was given"
    if kind == "shooting":
        return ("the screen is the shooting screen, where C4 does whatever the body assigns to it: a change the kit "
                "must not make")
    return (f"the screen reads as {kind!r}, not a menu, option or panel screen: in Playback, or wherever a picture is "
            "displayed, C4 deletes it")


def shooting_refused(key, kind, named=frozenset(), *, live_shooting: bool = False) -> str:
    """Why `key` (a button pressed, or a dial turned) may not go out on a screen the reader read as `kind`, or "" when
    it may (decision 21): MENU always; on the shooting screen any other key only when the caller names it (`named`, the
    keys named for this press; one name given as a string is that name, as check_input's allow); with no screen given
    at all (kind None), no key but MENU, since nothing says it is not the shooting screen. On the camera's playback view
    (kind "playback": a screen read as the shooting screen while the camera says it is in Playback,
    camkit.session.playback_kind) no key but MENU, named or not, and the Playback button, which the link sends only to
    leave it (camkit.link.Link.playback_refused). When `live_shooting` is True outside a menu walk and `kind` is
    "unknown", refuse non-MENU keys unless named in `named`. Without `live_shooting`, other kinds including "unknown"
    are not judged here (SHOOTING_FREE's comment says what that leaves)."""
    named = {named} if isinstance(named, str) else named
    if key in SHOOTING_FREE:
        return ""
    if kind is None:
        return "a key is pressed only on a screen just read, and none was given: unseen, only MENU goes out"
    if kind == "playback" and key != "playback":
        return (f"the screen is the camera's playback view (it says it is in Playback), where {key!r} changes the "
                "picture shown or acts on it: only MENU goes out there, named or not, and the Playback button to leave it")
    if kind == "shooting" and key not in named:
        return (f"the screen is the shooting screen, where {key!r} does what the body makes of it (a Custom Key, the "
                "focus frame, or the live exposure on a dial): only MENU goes out there, unless the caller names the key")
    if live_shooting and kind == "unknown" and key not in named:
        return (f"the screen reads as 'unknown' while the camera is in shooting/standby mode: only MENU goes out there "
                f"unless the caller names {key!r}")
    return ""


def check_hold(hold_ms) -> int:
    """A press's hold time in ms, between MIN_HOLD_MS and MAX_HOLD_MS; Refused otherwise."""
    ms = int(hold_ms)
    if not MIN_HOLD_MS <= ms <= MAX_HOLD_MS:
        raise Refused(f"a press holds its button {MIN_HOLD_MS}-{MAX_HOLD_MS} ms, not {ms}")
    return ms


def never_property(name: str) -> str | None:
    """Why a camera property is never set through the SDK, or None. A code ("0x1234") has no name to judge it by, so
    it is never set either."""
    bare = (name or "").strip().removeprefix("CrDeviceProperty_")
    if not re.fullmatch(r"[A-Za-z][A-Za-z0-9_]*", bare):
        return "no property name: a code or an empty name is never set"
    for why, rx in _PROPERTY_RES:
        m = rx.search(bare)
        if m:
            return f"{why}: {m.group(0)}"
    return None


def check_property(name: str, allowed=SET_PROPERTIES):
    """A property the link may set: never one never_property names, and only one `allowed` names (the live exposure,
    SET_PROPERTIES)."""
    why = never_property(name)
    if why:
        raise Refused(f"property {name!r} is never set: {why}")
    if name.removeprefix("CrDeviceProperty_") not in allowed:
        raise Refused(f"property {name!r} is not one the kit sets (only {', '.join(sorted(allowed)) or 'none'})")


