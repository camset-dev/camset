"""Shared prerequisite menu settings (--set ROW=OPTION) for provers."""
import contextlib
import sys
import time
from pathlib import Path

from camkit import camset, definitions, match, safety, slow_states
from runner import close_screen, read_json

PROVERS_DIR = str(Path(__file__).resolve().parents[1] / "provers")


def _active_definition_or_none() -> dict:
    try:
        active_path = definitions.active()
        if active_path and Path(active_path).is_file():
            return definitions.with_evidence(read_json(active_path), active_path)
    except Exception:
        pass
    return {}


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


def parse_sets(
    items,
    allowed=(),
    *,
    connection: str | None = None,
    usb: bool = False,
    allow_audio: bool = False,
) -> list[tuple[list[str], str]]:
    """Parse and safety-validate repeatable --set items before opening any camera link.

    Refuses:
      - malformed items lacking '=' or a non-empty path/option,
      - link-conflicting rows (`safety.link_refused`),
      - any identity/region/connection row (`safety.identity_row`) not lifted by transport,
      - any physical/by-hand row (`mode_switch.SET_BY_HAND`) not lifted by transport/audio,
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
            link_why = safety.link_refused(part, usb=usb, connection=connection)
            if link_why:
                sys.exit(f"--set {item!r}: {link_why}")
            if not safety.transport_lifted(part, usb=usb, connection=connection):
                why = safety.identity_row(part)
                if why:
                    sys.exit(f"--set {item!r}: {why}")
                if not (
                    allow_audio
                    and safety.audio_row(part)
                    and not safety.never_lifted(part)
                    and not safety.network_words(part)
                ):
                    said = next((words for words, rx in mode_switch.SET_BY_HAND if rx.search(part)), None)
                    if said:
                        sys.exit(f"--set {item!r}: by hand only ({said})")
        why = safety.path_refused(path, allowed=allowed, connection=connection, usb=usb, allow_audio=allow_audio)
        if why:
            sys.exit(f"--set {item!r}: never-open ({why}); --allow with its label is the owner's word for it")
        parsed.append((path, option))
    return parsed


def format_context(sets, given: str | None = None) -> str | None:
    """Format --set pairs plus any caller-supplied --context string."""
    state = ", ".join(f"{' > '.join(path)} = {option}" for path, option in sets or ())
    return ", ".join(x for x in (state, (given or "").strip()) if x) or None


def apply_blocker_option(
    cam,
    link,
    hdmi,
    cycle,
    model,
    path: list[str],
    option: str,
    *,
    mode: str = "Stills",
    allowed=(),
    panels=frozenset(),
    allow_held: bool = True,
    close_fn=None,
    connection: str | None = None,
    usb: bool = False,
    allow_audio: bool = False,
) -> dict | None:
    """Apply one prerequisite or sweep blocker option (list/dialog, panel, table cell, or proved two-box)."""
    do_close = close_fn or close_screen
    with _provers_on_path():
        import boxes_run
        from afreg_run import set_setup_row
        from mode_switch import (
            box_proof_keys,
            box_proofs,
            definition,
            hand_refused,
            open_menu,
            set_refused,
            two_box,
        )
        from prove_run import Failed, to_shooting
        from proving.screens import option_key

        run = getattr(cam, "run", None)
        doc = definition(run) if run is not None else _active_definition_or_none()
        why_slow = slow_states.sets_state(doc, list(path), option)
        if why_slow:
            raise Failed(why_slow)

        proved = box_proofs(run) if run is not None else set()
        proof_keys = box_proof_keys(run) if run is not None else {}
        shown = (lambda: {
            r["label"]
            for p in (model or {}).values()
            for r in (p.get("rows") or ())
            if isinstance(r, dict) and r.get("label")
        }) if isinstance(model, dict) else None
        box = two_box(list(path), mode, doc, proved, shown, proof_keys=proof_keys)
        if box is not None:
            why_hand = hand_refused(
                list(path),
                allowed=allowed,
                connection=connection,
                usb=usb,
                allow_audio=allow_audio,
            )
            if why_hand:
                raise Failed(why_hand)
            if box["box"] not in box["names"]:
                raise Failed(
                    f"{' > '.join(path)}: {box['box']!r} is not one of its two boxes ({' and '.join(box['names'])})"
                )
            why_set = set_refused(doc, [f"{' > '.join(path)}={option}"])
            if why_set:
                raise Failed(why_set)
            cam_read = getattr(cam, "read", None)
            cur_kind = getattr(cam_read(), "kind", None) if callable(cam_read) else None
            if cur_kind not in ("shooting", None):
                to_shooting(link, hdmi, f"before two-box {' > '.join(path)}")
            got = boxes_run.set_value(
                cam,
                link,
                cycle,
                model,
                box["row"],
                box["names"],
                box["box"],
                option,
                allow_held=allow_held,
            )
            do_close(cam, link)
            return got

        open_menu(cam)
        set_setup_row(
            cam,
            cycle,
            model,
            path,
            option,
            mode=mode,
            **({"allowed": allowed} if allowed else {}),
            **({"connection": connection} if connection is not None else {}),
            **({"usb": True} if usb else {}),
            **({"allow_audio": True} if allow_audio else {}),
        )
        if " > ".join(path[:-1]) in panels:
            import scale_run
            if option_key(path[0]) in option_key(scale_run.text(cam, scale_run.TITLE)) and \
                    match.key(scale_run.text(cam, scale_run.PANEL_SETUP)) != match.key(option):
                frame = cam.frame.path.name
                do_close(cam, link)
                raise Failed(f"{' > '.join(path)}: after OK the panel's setup row does not read {option} ({frame})")
        do_close(cam, link)
        cam_read = getattr(cam, "read", None)
        cur_kind = getattr(cam_read(), "kind", None) if callable(cam_read) else None
        if cur_kind == "playback":
            from proving.nav import leave_playback
            if leave_playback(link, hdmi) and hasattr(cam, "refresh"):
                cam.refresh("after-playback")
        return None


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
    allowed=(),
    connection: str | None = None,
    usb: bool = False,
    allow_audio: bool = False,
) -> Path:
    """Apply prerequisite menu rows in order from the shooting screen and download the base file.

    Returns `start` unchanged when `sets` is empty. Caller's session still restores `start` on exit.
    """
    if not sets:
        return start
    with _provers_on_path():
        from framepos_run import setting_code
        from prove_run import Failed, held_value, to_shooting
        from proving.base import wait_lock

        for path, option in sets:
            apply_blocker_option(
                cam,
                link,
                hdmi,
                cycle,
                model,
                path,
                option,
                mode=mode,
                allowed=allowed,
                panels=panels,
                allow_held=True,
                connection=connection,
                usb=usb,
                allow_audio=allow_audio,
            )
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
