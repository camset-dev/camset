"""Shared prerequisite menu settings (--set ROW=OPTION) for provers."""
import contextlib
import sys
import time
from pathlib import Path

from camkit import camset, definitions, match, safety
from runner import close_screen, read_json

PROVERS_DIR = str(Path(__file__).resolve().parents[1] / "provers")


@contextlib.contextmanager
def _provers_on_path():
    added = False
    if PROVERS_DIR not in sys.path:
        sys.path.insert(0, PROVERS_DIR)
        added = True
    try:
        yield
    finally:
        if added:
            with contextlib.suppress(ValueError):
                sys.path.remove(PROVERS_DIR)


def add_set_argument(ap) -> None:
    """Register the repeatable --set ROW=OPTION flag on an ArgumentParser."""
    ap.add_argument(
        "--set",
        action="append",
        default=[],
        metavar="ROW=OPTION",
        help="before proving, set ROW to OPTION through the menu (repeatable, in the order given; "
             "'A > B=OPTION' for a submenu or panel row); any proof context names it",
    )


def parse_sets(items, allowed=()) -> list[tuple[list[str], str]]:
    """Parse and safety-validate repeatable --set items before opening any camera link.

    Refuses:
      - malformed items lacking '=' or a non-empty path/option,
      - any identity/region/connection row (`safety.identity_row`), never liftable,
      - any physical/by-hand row (`mode_switch.SET_BY_HAND`), never set via --set,
      - any other never-open row (`safety.path_refused`) unless named in `allowed`.
    """
    if not items:
        return []
    with _provers_on_path():
        import mode_switch
    parsed: list[tuple[list[str], str]] = []
    for item in items:
        row, eq, option = item.partition("=")
        path, option = [x.strip() for x in row.split(" > ")], option.strip()
        if not eq or not option or not all(path):
            sys.exit(f"--set {item!r}: ROW=OPTION, ' > ' between submenus "
                     '("Viewfinder Bright. > Brightness Setup=Manual")')
        for part in path:
            why = safety.identity_row(part)
            if why:
                sys.exit(f"--set {item!r}: {why}")
            said = next((words for words, rx in mode_switch.SET_BY_HAND if rx.search(part)), None)
            if said:
                sys.exit(f"--set {item!r}: by hand only ({said})")
        why = safety.path_refused(path, allowed=allowed)
        if why:
            sys.exit(f"--set {item!r}: never-open ({why}); --allow with its label is the owner's word for it")
        parsed.append((path, option))
    return parsed


def format_context(sets, given: str | None = None) -> str | None:
    """Format --set pairs plus any caller-supplied --context string."""
    state = ", ".join(f"{' > '.join(path)} = {option}" for path, option in sets or ())
    return ", ".join(x for x in (state, (given or "").strip()) if x) or None


def apply_sets(
    cam,
    link,
    hdmi,
    cycle,
    model,
    start: Path,
    sets,
    panels=frozenset(),
    mode: str = "Stills",
    tag: str = "after-set",
) -> Path:
    """Apply prerequisite menu rows in order from the shooting screen and download the base file.

    Returns `start` unchanged when `sets` is empty. Caller's session still restores `start` on exit.
    """
    if not sets:
        return start
    with _provers_on_path():
        from afreg_run import set_setup_row
        from framepos_run import setting_code
        from mode_switch import open_menu
        from prove_run import Failed, held_value, to_shooting
        from proving.base import wait_lock
        from proving.screens import option_key

        for path, option in sets:
            open_menu(cam)
            set_setup_row(cam, cycle, model, path, option, mode=mode)
            if " > ".join(path[:-1]) in panels:
                import scale_run
                if option_key(path[0]) in option_key(scale_run.text(cam, scale_run.TITLE)) and \
                        match.key(scale_run.text(cam, scale_run.PANEL_SETUP)) != match.key(option):
                    frame = cam.frame.path.name
                    close_screen(cam, link)
                    raise Failed(f"{' > '.join(path)}: after OK the panel's setup row does not read {option} ({frame})")
            close_screen(cam, link)
            time.sleep(1.0)
        to_shooting(link, hdmi, "the download after the settings")
        base = link.download(tag)
        done = time.monotonic()
        after = camset.read(base)
        try:
            active_path = definitions.active()
            index = {s["key"]: s for s in definitions.with_evidence(read_json(active_path), active_path).get("settings") or []}
        except Exception:
            index = {}
        for path, option in sets:
            got = setting_code(index, path, option)
            if got is None:
                print(f"{' > '.join(path)} = {option}: not verified in the file (the definition names no record and "
                      "code for it)", flush=True)
            elif held_value(after, got[0]) != got[1]:
                raise Failed(f"{' > '.join(path)}: the file after the setting does not hold {option} ({got[0]})")
        n = len(camset.diff(camset.read(start), after))
        print(f"set through the menu: {format_context(sets)}; {n} records now differ from the start file "
              "(the restore puts them back)", flush=True)
        wait_lock(done, hdmi, clock=time)
        return base
