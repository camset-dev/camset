"""camkit: the Python side of the camset kit (see docs/KIT_PLAN.md)."""
import copy
import json
import os
import sys
import time
from pathlib import Path

# when this process imported camkit, which every kit program imports before any other package: the run's "link_open"
# line carries it (camkit.link), so the time from a run's start to its open link can be measured
STARTED = time.time()

KIT = Path(__file__).resolve().parent.parent
ROOT = KIT.parent
RUNS = ROOT / "runs"          # the camera folders' parent: a camera's runs are in camkit.paths.run_root()

from . import start  # noqa: E402  (standard library only, and readable by an old Python, so it can say it is too old)

# A Python too old for the kit, or one without the kit's packages (the system's python3 rather than .venv's), stops the
# program with what to run instead, not a traceback: camkit/start.py.
start.watch(ROOT)

# Windows: Python 3.11-3.14 reads and writes text as cp1252 unless UTF-8 mode is on, and the kit's labels and data
# hold ★, →, Cyrillic look-alikes and Sony's names. kit/setup.py says how to turn it on (PYTHONUTF8=1).
if os.name == "nt" and not sys.flags.utf8_mode:
    raise SystemExit("The kit needs Python's UTF-8 mode on Windows, and it is not on in this window. Once per PC:\n"
                     "  1. In this window, run: setx PYTHONUTF8 1   (it answers that the value was saved)\n"
                     "  2. Open a new terminal and keep this window open for now: the setting reaches only windows "
                     "opened after it. To check the new window, run echo %PYTHONUTF8% in Command Prompt, or "
                     "echo $env:PYTHONUTF8 in PowerShell: it prints 1.\n"
                     f"  3. In the new window, {start.go_to(ROOT, windows=True)} and run the same command again.\n"
                     "Once it runs there, you can close this window.")


def built(folder: Path, name: str) -> Path:
    """A helper the kit builds: newest matching binary under folder/ (folder/name, or name.exe / Release/name.exe on Windows)."""
    tries = [f"{name}.exe", f"Release/{name}.exe"] if os.name == "nt" else [name]
    existing = [folder / t for t in tries if (folder / t).is_file()]
    if existing:
        return max(existing, key=lambda p: p.stat().st_mtime_ns)
    return folder / tries[0]


# CAMSET_LINK_BIN names another camlink and CAMSET_CONFIG another config file: the tests point them at a stub that
# fails the test and at a file that is not there (kit/tests/conftest.py), so no test, nor a program a test starts,
# reaches a camera or reads the owner's config
LINK_BIN = Path(os.environ.get("CAMSET_LINK_BIN") or built(KIT / "link" / "build", "camlink"))
CONFIG = Path(os.environ.get("CAMSET_CONFIG") or ROOT / "private" / "config.json")


_CONFIG_CACHE: tuple[Path, int, int, dict] | None = None


class ConfigMissing(SystemExit):
    """No private/config.json: the kit does not guess the camera's address, the eyes or the readers."""


def config(required: bool = True) -> dict:
    """The kit's settings: the camera's address, the eyes, the capture dongle, the readers. Yours are in
    private/config.json (your own folder, never published: docs/decisions/0018). Without it, a setting that
    has no default (the camera's address, the HDMI crop, the readers) stops the run with a message saying
    so: the example file's addresses are someone else's network, so the kit never falls back to them.
    required=False gives {} instead, for settings that have a default. Never holds credentials.
    With more than one camera, "cameras" lists them and "camera" names the one the kit works on: that one's own keys
    are laid over the rest (camkit.paths)."""
    global _CONFIG_CACHE
    if CONFIG.exists():
        st = CONFIG.stat()
        cached = _CONFIG_CACHE
        if cached is not None and cached[0] == CONFIG and cached[1] == st.st_mtime_ns and cached[2] == st.st_size:
            raw = copy.deepcopy(cached[3])
        else:
            raw = json.loads(CONFIG.read_text(encoding="utf-8"))
            _CONFIG_CACHE = (CONFIG, st.st_mtime_ns, st.st_size, copy.deepcopy(raw))
        return paths.overlay(raw)
    _CONFIG_CACHE = None
    if required:
        raise ConfigMissing("No private/config.json: copy kit/config.example.json to "
                            "private/config.json and set your camera's address, the eyes and the readers in it "
                            "(docs/QUICKSTART.md). The kit does not use the example's addresses: they are someone "
                            "else's network.")
    return {}


from . import paths  # noqa: E402  (after RUNS and CONFIG, which it reads)

paths.take_command_line()          # --camera <model>_fw<fw>, on any kit command: camkit.paths
