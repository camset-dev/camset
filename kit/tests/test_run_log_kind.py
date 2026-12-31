"""Run.log's first parameter is the event's `kind`: a caller that also passes kind= raises TypeError in place of logging
(the late-step and retry notes of nav.step_option and copy_send_run's notes of an unexpected screen once did)."""
import ast
import inspect
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from camkit.runs import Run  # noqa: E402

KIT = Path(__file__).resolve().parents[1]


def clashes(source: str) -> list:
    """The lines of `x.log("event", ..., kind=...)` calls."""
    return [n.lineno for n in ast.walk(ast.parse(source))
            if isinstance(n, ast.Call) and isinstance(n.func, ast.Attribute) and n.func.attr == "log" and n.args
            and any(k.arg == "kind" for k in n.keywords)]


def test_no_log_call_in_the_kit_names_its_kind_twice():
    assert list(inspect.signature(Run.log).parameters)[:2] == ["self", "kind"]
    assert clashes('run.log("a", kind=1)\nrun.log("a", screen_kind=1)\nrun.log(kind="a")') == [1]
    files = [p for p in KIT.rglob("*.py") if "tests" not in p.relative_to(KIT).parts]
    assert len(files) > 100
    bad = {p.relative_to(KIT).as_posix(): lines for p in files if (lines := clashes(p.read_text(encoding="utf-8")))}
    assert not bad, bad
