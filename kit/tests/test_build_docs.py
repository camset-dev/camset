"""Offline tests of kit/tools/build_docs.py: a commit never rewrites a definition (editor/definitions/*.json).

Before 2026-11-05 the pre-commit hook ran build_docs.py, which ran kit/definition_update.py --write wherever
runs/kit2_pass2/report.json existed, so a contributor mapping a second camera under that run name rewrote the a1 II's
definition from their own proofs on every commit. Now only --write-definition writes a definition, and the hook never
passes it; the runs are under their camera's folder (runs/<model>_fw<fw>/, camkit.paths), and since definitions are
files per model and firmware (2026-11-06, docs/decisions/0019) --write-definition writes the active camera's own
definition, never another's; --definitions brings every definition's parts from data/ up to date, and the hook never
passes it either. The viewer is built from the active camera's runs alone.
"""
import json
import subprocess
import sys

import pytest
import yaml

from camkit import ROOT, paths

import build_docs

A1 = "ILCE-1M2_fw4.00"


def hook_entries() -> dict:
    cfg = yaml.safe_load((ROOT / ".pre-commit-config.yaml").read_text(encoding="utf-8"))
    return {h["id"]: h["entry"] for repo in cfg["repos"] for h in repo["hooks"]}


def test_the_hook_never_writes_the_definition():
    hooks = hook_entries()
    assert "build_docs.py" in hooks["build-generated"]
    for hook, entry in hooks.items():
        assert "--write-definition" not in entry, hook
        assert "--definitions" not in entry, hook
        assert "definition_update" not in entry, hook


@pytest.fixture
def clone(tmp_path, own_runs, monkeypatch):
    """A clone whose one definition is the a1 II's, with proof runs for it in runs/ILCE-1M2_fw4.00/; subprocess.run
    is recorded, not run."""
    (own_runs / A1 / "kit2_pass2").mkdir(parents=True)
    (own_runs / A1 / "kit2_pass2" / "report.json").write_text("{}", encoding="utf-8")
    (tmp_path / "editor" / "definitions").mkdir(parents=True)
    (tmp_path / "editor" / "definitions" / f"{A1}.json").write_text(json.dumps(
        {"model": "ILCE-1M2", "layouts": [{"model": "ILCE-1M2", "firmware": "4.00"}]}), encoding="utf-8")
    calls = []
    monkeypatch.setattr(build_docs, "ROOT", tmp_path)
    monkeypatch.setattr(build_docs, "reference", lambda: json.loads(
        (tmp_path / "editor" / "definitions" / f"{A1}.json").read_text(encoding="utf-8")))
    monkeypatch.setattr(build_docs, "GENERATED", {})
    monkeypatch.setattr(build_docs, "parsers", lambda: None)

    def run(args, **kw):
        calls.append(([str(a) for a in args], (kw.get("env") or {}).get(paths.ENV)))
        return subprocess.CompletedProcess(args, 0, stdout=str(own_runs / A1 / "_viewer" / "index.html") + "\n")
    monkeypatch.setattr(subprocess, "run", run)
    return calls


def test_build_docs_writes_the_definition_only_when_asked(clone, tmp_path, monkeypatch):
    """With the a1 II's runs and that camera active, the plain build leaves every definition alone;
    --write-definition runs definition_update --write, for that camera."""
    monkeypatch.setenv("CAMSET_CAMERA", A1)
    build_docs.main(["--no-viewer"])
    assert not any("definition_update.py" in " ".join(c) for c, _ in clone)
    build_docs.main(["--no-viewer", "--write-definition"])
    assert [c[1:] for c, _ in clone] == [[str(tmp_path / "kit" / "definition_update.py"), "--write"]]
    assert clone[0] == ([sys.executable, str(tmp_path / "kit" / "definition_update.py"), "--write"], A1)


def test_another_camera_writes_its_own_definition(clone, own_runs, monkeypatch, capsys):
    """A second camera active, with proof runs of its own: --write-definition runs definition_update --write for that camera,
    which writes its own definition (editor/definitions/ILCE-7M5_fw1.00.json) and never the a1 II's; the viewer is
    built from that camera's runs, not the a1 II's."""
    (own_runs / "ILCE-7M5_fw1.00" / "kit2_pass2").mkdir(parents=True)
    (own_runs / "ILCE-7M5_fw1.00" / "kit2_pass2" / "report.json").write_text("{}", encoding="utf-8")
    monkeypatch.setenv("CAMSET_CAMERA", "ILCE-7M5_fw1.00")
    build_docs.main(["--write-definition"])
    assert [env for c, env in clone if "definition_update.py" in " ".join(c)] == ["ILCE-7M5_fw1.00"]
    assert "wrote editor/definitions/ILCE-7M5_fw1.00.json" in capsys.readouterr().out
    assert [env for c, env in clone if "proof_viewer.py" in " ".join(c)] == ["ILCE-7M5_fw1.00"]


def test_definitions_brings_every_definition_up_to_date_from_data(clone, monkeypatch, capsys):
    """--definitions runs definition_update --from-data --write (no runs needed); the plain build never does."""
    monkeypatch.delenv("CAMSET_CAMERA")
    build_docs.main(["--no-viewer"])
    assert not clone
    build_docs.main(["--no-viewer", "--definitions"])
    assert [c[0][1:] for c in clone] == [[str(build_docs.ROOT / "kit" / "definition_update.py"), "--from-data", "--write"]]


def test_the_viewer_is_built_for_the_active_camera(clone, own_runs, monkeypatch, capsys):
    monkeypatch.setenv("CAMSET_CAMERA", A1)
    build_docs.main([])
    assert [env for c, env in clone if "proof_viewer.py" in " ".join(c)] == [A1]
    assert "wrote" in capsys.readouterr().out.splitlines()[-1]
    monkeypatch.setenv("CAMSET_CAMERA", "ILCE-7M5_fw1.00")              # no proof runs of its own: no viewer build
    clone.clear()
    build_docs.main([])
    assert not clone


def test_no_viewer_without_the_cameras_runs(clone, own_runs, monkeypatch, capsys):
    """As proof_viewer.py refuses a page without the camera's own runs, the build says the viewer is not built: with
    no proof runs, and when proof_viewer.py refuses (exit status 3, its reason on stderr)."""
    monkeypatch.setenv("CAMSET_CAMERA", "ILCE-7M5_fw1.00")
    build_docs.main([])
    assert capsys.readouterr().out.splitlines()[-1].startswith("proof viewer not built: no proof runs in ")
    monkeypatch.setenv("CAMSET_CAMERA", A1)
    monkeypatch.setattr(subprocess, "run", lambda args, **kw: subprocess.CompletedProcess(args, 3, stdout="", stderr="No proof viewer for X: why.\n"))
    build_docs.main([])
    assert capsys.readouterr().out.splitlines()[-1] == "proof viewer not built: No proof viewer for X: why."


def test_the_hook_path_never_looks_at_runs(clone, own_runs, monkeypatch):
    """The pre-commit hook's --no-viewer: a run folder at the top of runs/, or no camera named, stops nothing."""
    (own_runs / "kit2_pass2").mkdir()
    monkeypatch.delenv("CAMSET_CAMERA")
    build_docs.main(["--no-viewer"])
    assert not clone


def test_the_pages_render_per_definition_and_the_header_from_its_block():
    """The Status and Memory map pages render from a definition and its sample; the Memory map's header, sections and
    trailer come from the definition's container block (docs/decisions/0020), never from numbers of the kit's own."""
    from camkit import definitions
    doc = definitions.load(definitions.REFERENCE)
    md = build_docs.memory_map_md(doc)
    assert "## Header (0x00-0x3b)" in md and "| 0x39 | 1 | header checksum |" in md and "`u16 0x02CF`" in md
    assert "| 0 | 0x0003c | 1415 | live settings |" in md and "Each memory set (sections 1-12)" in md
    assert "editor/definitions/ILCE-1M2_fw4.00.json" in md
    status = build_docs.status_md(doc)
    assert status.startswith("# Status: ILCE-1M2, firmware 4.00") and "editor/definitions/ILCE-1M2_fw4.00.DAT" in status


def test_draft_status_md_and_ilce_7m5_tabs_and_model_appendix(monkeypatch):
    """Draft definitions show 0 proved and a Draft column in status_md/model_appendix; ILCE-7M5 aggregates by row_tab
    without bogus submenu tabs and omits empty volatile section."""
    from camkit import definitions
    import model_appendix

    fx3 = definitions.load_public("ILME-FX3_fw7.02")
    s_fx3 = build_docs.status_md(fx3)
    assert "> **Draft definition:** extracted from camera firmware" in s_fx3
    assert "| Tab | Settings | Proved | Draft (unverified) | No proof possible | Not proved |" in s_fx3
    assert "| **All** | **2215** | **0** | **2215** | **0** | **0** |" in s_fx3
    assert "| Live settings | 1066 | 0.0% | 0.0% | 100.0% |" in s_fx3
    assert "All 2215 named settings in this Draft definition" in s_fx3
    m_fx3 = model_appendix.measured(fx3, fx3["layouts"][0])
    assert "(Draft — extracted from firmware, 0 proved on a camera yet)" in m_fx3
    assert "proved on the camera" not in m_fx3

    m5 = definitions.load_public("ILCE-7M5_fw2.00")
    s_m5 = build_docs.status_md(m5)
    assert "| DISP (Screen Display) |" not in s_m5
    for tab in ("Shooting", "Exposure/Color", "Focus", "Playback", "Network", "Setup", "My Menu"):
        assert f"| {tab} |" in s_m5
    assert "| Other |" not in s_m5
    m_m5 = model_appendix.measured(m5, m5["layouts"][0])
    assert "Ignored as volatile" in m_m5 and "global:0x0c41" in m_m5
    monkeypatch.setattr(model_appendix.camset, "volatile", lambda *a, **kw: set())
    assert "Ignored as volatile" not in model_appendix.measured(m5, m5["layouts"][0])


# ---------------------------------------------------------------- one source per fact: the drift test

def test_every_generated_file_is_current():
    """The committed generated files (the record names, the C++ safety lists, the decisions table, the nav's model
    pages) are what their sources give now: a source edited without build_docs.py fails here, as in CI."""
    assert build_docs.stale() == []


@pytest.fixture
def docs_tree(tmp_path, monkeypatch):
    """A clone's docs with two decision records, two model pages, the decisions index and mkdocs.yml with markers."""
    d = tmp_path / "docs"
    (d / "decisions").mkdir(parents=True)
    (d / "models").mkdir()
    (d / "decisions" / "0001-first.md").write_text(
        "# 1. The first, with a | in it\n\n- **Date:** 2026-10 (first kit)\n- **Status:** accepted\n"
        "- **Area:** Engineering Process & Releases\n"
        "- **Rule:** The first rule.\n\n## Context\n", encoding="utf-8")
    (d / "decisions" / "0002-second.md").write_text(
        "# 2. The second\n\n- **Date:** 2026-11-04\n- **Status:** accepted (see [1](0001-first.md)); carried out\n"
        "  2026-11-06\n- **Area:** Engineering Process & Releases\n"
        "- **Rule:** The second rule, which runs on to a\n  second line.\n\n## Context\n", encoding="utf-8")
    (d / "decisions" / "index.md").write_text(
        f"# Decisions\n\nWritten by hand.\n\n{build_docs.DECISIONS_START}\nSTALE ROW\n{build_docs.DECISIONS_END}\n",
        encoding="utf-8")
    for name in ("ILCE-1M2_fw4.00", "ILCE-7M5_fw1.00", "notes"):
        (d / "models" / f"{name}.md").write_text("# a page\n", encoding="utf-8")
    (tmp_path / "mkdocs.yml").write_text(
        f"nav:\n  - Reference:\n      - Status: STATUS.md\n      {build_docs.NAV_START}\n      - old: x.md\n"
        f"      {build_docs.NAV_END}\n  - Decisions: decisions/index.md\n", encoding="utf-8")
    monkeypatch.setattr(build_docs, "DOCS", d)
    monkeypatch.setattr(build_docs, "ROOT", tmp_path)
    return tmp_path


def test_the_decisions_table_comes_from_the_records(docs_tree):
    text = build_docs.decisions_index()
    assert text.startswith("# Decisions\n\nWritten by hand.\n\n")                       # outside the markers: as written
    assert "| 1 | [The first, with a \\| in it](0001-first.md) | The first rule. | 2026-10 (first kit) |" in text
    assert ("| 2 | [The second](0002-second.md) | The second rule, which runs on to a second line. "
            "| 2026-11-04; carried out 2026-11-06 |") in text
    assert "STALE ROW" not in text and text.endswith(build_docs.DECISIONS_END + "\n")


def test_the_decisions_table_has_each_records_status(docs_tree):
    """The Status column: each record's Status line, its links' text without their targets, its asides in brackets
    and its "carried out" clause (the Date column's) left out, then whole clauses while they fit in STATUS_CHARS, with
    "; …" for the rest; a first clause too long alone is cut after a whole word. The Rule line after it is not part
    of it."""
    d = docs_tree / "docs" / "decisions"
    (d / "0003-third.md").write_text(
        "# 3. The third\n\n- **Date:** 2026-11-08\n- **Status:** withdrawn 2026-11-13; replaced by\n"
        "  [1](0001-first.md) and [2](0002-second.md) (the second's rule, in brief); its working notes moved to\n"
        "  [the guide](../GUIDE.md#a-part)\n- **Area:** Engineering Process & Releases\n"
        "- **Rule:** The third.\n\n## Context\n", encoding="utf-8")
    (d / "0004-fourth.md").write_text(
        "# 4. The fourth\n\n- **Date:** 2026-11-08\n- **Status:** withdrawn, and replaced by a record that says "
        "at some length why it had to go, and when\n- **Area:** Engineering Process & Releases\n"
        "- **Rule:** The fourth.\n\n## Context\n", encoding="utf-8")
    text = build_docs.decisions_index()
    assert "\n## Engineering Process & Releases\n\n| # | Decision | The rule | Date | Status |\n|---|---|---|---|---|\n| 1 |" in text
    assert "| 1 | [The first, with a \\| in it](0001-first.md) | The first rule. | 2026-10 (first kit) | accepted |\n" in text
    assert ("| 2 | [The second](0002-second.md) | The second rule, which runs on to a second line. "
            "| 2026-11-04; carried out 2026-11-06 | accepted |\n") in text
    assert ("| 3 | [The third](0003-third.md) | The third. | 2026-11-08 "
            "| withdrawn 2026-11-13; replaced by 1 and 2; … |\n") in text
    cut = "withdrawn, and replaced by a record that says at some…"
    assert len(cut) <= build_docs.STATUS_CHARS
    assert f"| 4 | [The fourth](0004-fourth.md) | The fourth. | 2026-11-08 | {cut} |\n" in text


def test_the_decisions_table_has_each_records_rule_in_a_sentence(docs_tree):
    """The rule column: each record's Rule line, on one line, its links' text without their targets and a | in it
    escaped. A record without one, or with one longer than RULE_CHARS, stops the build, saying which record and why,
    so the table never shows a gap or a paragraph."""
    d = docs_tree / "docs" / "decisions"
    (d / "0003-third.md").write_text(
        "# 3. The third\n\n- **Date:** 2026-11-08\n- **Area:** Engineering Process & Releases\n"
        "- **Rule:** As [decision 1](0001-first.md) says, a | b.\n"
        "- **Status:** accepted\n\n## Context\n", encoding="utf-8")
    assert "| 3 | [The third](0003-third.md) | As decision 1 says, a \\| b. | 2026-11-08 | accepted |\n" in (
        build_docs.decisions_index())
    (d / "0003-third.md").write_text("# 3. The third\n\n- **Date:** 2026-11-08\n- **Status:** accepted\n"
                                     "- **Area:** Engineering Process & Releases\n\n## Context\n",
                                     encoding="utf-8")
    with pytest.raises(SystemExit, match=r"0003-third\.md needs a '- \*\*Rule:\*\*' line"):
        build_docs.decisions_index()
    long = "A rule " + "that goes on " * 13 + "and on."
    assert len(long) > build_docs.RULE_CHARS
    (d / "0003-third.md").write_text(f"# 3. The third\n\n- **Date:** 2026-11-08\n- **Status:** accepted\n"
                                     f"- **Area:** Engineering Process & Releases\n"
                                     f"- **Rule:** {long}\n\n## Context\n", encoding="utf-8")
    with pytest.raises(SystemExit, match=rf"0003-third\.md: its Rule line is {len(long)} characters.*at most "
                                         rf"{build_docs.RULE_CHARS}"):
        build_docs.decisions_index()


def test_every_decision_record_says_its_rule_in_one_short_sentence():
    """The real records: each has its Rule line, within RULE_CHARS, and the table shows it; a rule that is never broken
    is the whole rule, within NEVER_BROKEN_CHARS (kit/tests/test_generated_rules.py)."""
    rows = build_docs.decision_rows()
    whole = {n for _, n, _, _ in build_docs.never_broken_rules()}
    assert len(rows) >= 22 and [r[0] for r in rows] == list(range(1, len(rows) + 1))
    for n, _title, _name, rule, _when, _said, area in rows:
        limit = build_docs.NEVER_BROKEN_CHARS if n in whole else build_docs.RULE_CHARS
        assert 0 < len(rule) <= limit and rule.endswith("."), n
        assert area in build_docs.DECISION_AREAS, (n, area)


def test_decisions_index_groups_by_area_and_rejects_unknown_area(docs_tree):
    d = docs_tree / "docs" / "decisions"
    (d / "0003-third.md").write_text(
        "# 3. The third\n\n- **Date:** 2026-12-25\n- **Status:** accepted\n"
        "- **Area:** Product, UI & Security\n- **Rule:** Product rule.\n\n## Context\n", encoding="utf-8")
    text = build_docs.decisions_index()
    assert text.index("## Product, UI & Security") < text.index("## Engineering Process & Releases")
    assert "| 3 | [The third](0003-third.md) | Product rule. | 2026-12-25 | accepted |\n" in text
    (d / "0004-fourth.md").write_text(
        "# 4. The fourth\n\n- **Date:** 2026-12-25\n- **Status:** accepted\n"
        "- **Area:** Unknown Area\n- **Rule:** Bad area.\n\n## Context\n", encoding="utf-8")
    with pytest.raises(SystemExit, match=r"0004-fourth\.md: needs a '- \*\*Area:\*\*' line"):
        build_docs.decisions_index()
    (d / "0004-fourth.md").write_text(
        "# 4. The fourth\n\n- **Date:** 2026-12-25\n- **Status:** accepted\n"
        "- **Rule:** Missing area.\n\n## Context\n", encoding="utf-8")
    with pytest.raises(SystemExit, match=r"0004-fourth\.md: needs a '- \*\*Area:\*\*' line"):
        build_docs.decisions_index()


def test_decision_records_cite_existing_repo_paths():
    import re
    missing = []
    for p in sorted((ROOT / "docs" / "decisions").glob("0*.md")):
        for idx, line in enumerate(p.read_text(encoding="utf-8").splitlines(), 1):
            if line.lstrip().startswith("Before "):
                continue
            for m in re.finditer(r"`((?:kit|editor|docs|data|schemas|\.github)/[A-Za-z0-9_./-]+)`", line):
                rel = m.group(1)
                if "*" in rel or "<" in rel or rel.endswith("/"):
                    continue
                if rel.startswith(("private/", "runs/")):
                    continue
                if not (ROOT / rel).exists():
                    missing.append(f"{p.name}:{idx}: `{rel}`")
    assert not missing, "ADR(s) cite missing repo paths:\n  " + "\n  ".join(missing)


def test_the_nav_lists_every_model_page(docs_tree):
    import yaml
    nav = yaml.safe_load(build_docs.mkdocs_nav())["nav"]
    assert nav[0]["Reference"] == [{"Status": "STATUS.md"},
                                   {"ILCE-1M2, firmware 4.00": "models/ILCE-1M2_fw4.00.md"},
                                   {"ILCE-7M5, firmware 1.00": "models/ILCE-7M5_fw1.00.md"}]
    (docs_tree / "mkdocs.yml").write_text("nav:\n  - Reference: []\n", encoding="utf-8")
    with pytest.raises(SystemExit, match="markers"):
        build_docs.mkdocs_nav()


def test_the_model_pages_are_in_their_names_order_on_every_os(monkeypatch):
    """The nav lists the model pages by their names' own characters: Windows sorts paths case-folded, which put
    ILCE-7RM4_fw before ILCE-7RM4A_fw there ("_" sorts before "a" but after "A"), so its nav differed from the
    committed one and --check called mkdocs.yml stale. The pages come here as Windows paths, so the order is the sort
    key's on every OS the suite runs on."""
    from pathlib import PureWindowsPath

    class WindowsDocs(PureWindowsPath):
        def glob(self, pattern):          # the model pages, in no particular order
            return [self / f"{n}.md" for n in ("ILCE-7RM4_fw1.00", "ILCE-1M2_fw4.00", "ILCE-7RM4A_fw1.00")]
    docs = WindowsDocs("C:/camset/docs")
    assert sorted(docs.glob("*")) != sorted(docs.glob("*"), key=lambda p: p.name)          # what Windows did
    monkeypatch.setattr(build_docs, "DOCS", docs)
    assert [(m, page) for m, _, page in build_docs.model_pages()] == [
        ("ILCE-1M2", "models/ILCE-1M2_fw4.00.md"), ("ILCE-7RM4A", "models/ILCE-7RM4A_fw1.00.md"),
        ("ILCE-7RM4", "models/ILCE-7RM4_fw1.00.md")]


# ---------------------------------------------------------------- the docs site's fonts

def test_the_docs_site_loads_no_fonts_from_google():
    """The site draws its text in the system's own fonts (the theme's font: false, 2026-11-13): without it the theme
    links every page to Google Fonts (Inter and JetBrains Mono), so Google saw each visitor. Read too as Zensical, at
    the version kit/requirements.txt pins, reads mkdocs.yml, its defaults applied (they fill the fonts in when the
    setting is missing); and nothing in mkdocs.yml adds a stylesheet or a script from another site. The theme's
    repository box in the header still asks api.github.com for the star count and the latest release, from the
    visitor's browser: GitHub, which hosts the site anyway."""
    site = yaml.safe_load((ROOT / "mkdocs.yml").read_text(encoding="utf-8"))
    assert site["theme"]["font"] is False
    from zensical import config as zensical_config
    assert zensical_config.parse_mkdocs_config(str(ROOT / "mkdocs.yml"))["theme"]["font"] is False
    for key in ("extra_css", "extra_javascript"):
        assert not any("://" in str(x) for x in site.get(key) or []), key


def test_the_definition_viewer_s_docs_links_reach_a_page():
    """Each docs page the definition viewer links (kit/tools/proof_viewer.html's link() and docs()) is a page of the
    site with its #anchor a heading there, and each redirect in mkdocs.yml leads to one or to a file of the repository:
    a released viewer still links a removed page (0.2.1's CAMERA_SUPPORT/), and the strict build checks neither."""
    import re
    site = yaml.safe_load((ROOT / "mkdocs.yml").read_text(encoding="utf-8"))
    redirects = next((p["redirects"]["redirect_maps"] for p in site["plugins"] if isinstance(p, dict) and "redirects" in p), {})
    repo = site["repo_url"] + "/blob/main/"

    def reaches(where, anchor):
        assert where.is_file(), where
        heads = {re.sub(r"[-\s]+", "-", re.sub(r"[^\w\s-]", "", h).strip().lower())
                 for h in re.findall(r"^#+ (.+)$", where.read_text(encoding="utf-8"), re.M)}
        assert not anchor or anchor in heads, f"{where}#{anchor}"

    targets = re.findall(r'\b(?:link|docs)\("([^"]*)"', (ROOT / "kit/tools/proof_viewer.html").read_text(encoding="utf-8"))
    assert targets
    for t in targets:
        m = re.fullmatch(r"([\w./-]+)/(?:#([\w-]+))?", t)
        assert m, t
        reaches(ROOT / "docs" / f"{m.group(1)}.md", m.group(2))
    assert {"CAMERA_SUPPORT.md", "UPDATING.md", "WHERE_FACTS_LIVE.md"} <= set(redirects)
    for old, new in redirects.items():
        assert not (ROOT / "docs" / old).exists(), old
        page, _, anchor = new.partition("#")
        reaches(ROOT / page.removeprefix(repo) if page.startswith(repo) else ROOT / "docs" / page, anchor)


# ---------------------------------------------------------------- the record names, one file per definition

def test_the_record_names_are_one_file_per_definition():
    """docs/formats/sony_camset_ids_<model>_fw<fw>.ksy for every definition (2026-11-08: one sony_camset_ids.ksy was
    named as if generic and held the a1 II's names), its Kaitai id a valid identifier; the hand-written container
    imports the a1 II's by its file name and reads its enum by that id, and the reader kaitai-struct-compiler wrote is
    the module and class named after it."""
    import importlib
    import re
    import camset_ksy
    from camkit import definitions
    files = build_docs.record_name_files()
    assert set(files) == {camset_ksy.ids_path(p.stem) for p in definitions.DIR.glob("*.json")}
    assert set(files) <= set(build_docs.GENERATED)
    a1 = build_docs.DOCS / "formats" / f"sony_camset_ids_{A1}.ksy"
    assert a1 in files and camset_ksy.ids_id(A1) == "sony_camset_ids_ilce_1m2_fw4_00"
    spec = yaml.safe_load(files[a1](None))
    assert spec["meta"]["id"] == "sony_camset_ids_ilce_1m2_fw4_00" and re.fullmatch(r"[a-z][a-z0-9_]*", spec["meta"]["id"])
    assert "imported by sony_camset.ksy" in spec["doc"]
    container = camset_ksy.format_spec()
    assert container["meta"]["imports"] == [a1.stem]
    assert container["types"]["record"]["seq"][0]["enum"] == f"{spec['meta']['id']}::setting"
    module = importlib.import_module(f"camkit.formats.{spec['meta']['id']}")
    assert int(module.SonyCamsetIdsIlce1m2Fw400.Setting.jpeg_heif_switch) == 0x01D8
    assert not (build_docs.DOCS / "formats" / "sony_camset_ids.ksy").exists()
    assert not (build_docs.READER / "sony_camset_ids.py").exists()


def test_a_second_camera_gets_its_own_record_names(tmp_path, monkeypatch):
    """A definition added beside the a1 II's gets its own file, named and identified by its key, which no container
    spec imports yet; the a1 II's is not touched."""
    import camset_ksy
    from camkit import definitions
    cam = "ILCE-7M5_fw1.00"
    (tmp_path / f"{cam}.json").write_text(json.dumps({
        "model": "ILCE-7M5", "layouts": [{"model": "ILCE-7M5", "firmware": "1.00", "signature": "0123456789abcdef"}],
        "settings": [{"key": "global:0x0018", "name": "Audio Level", "tab": "Shooting", "group": "Audio",
                      "values": [[0, "Off"], [1, "On"]], "proved": True}]}), encoding="utf-8")
    monkeypatch.setattr(definitions, "DIR", tmp_path)
    files = build_docs.record_name_files()
    assert list(files) == [build_docs.DOCS / "formats" / "sony_camset_ids_ILCE-7M5_fw1.00.ksy"]
    text = next(iter(files.values()))(None)
    spec = yaml.safe_load(text)
    assert spec["meta"]["id"] == "sony_camset_ids_ilce_7m5_fw1_00"
    assert "no container spec imports it yet" in spec["doc"]
    assert spec["enums"]["setting"][0x18]["id"] == "audio_level"
    assert text.startswith(f"# Generated by kit/tools/build_docs.py (kit/tools/camset_ksy.py) from editor/definitions/{cam}.json")
    assert camset_ksy.ids_id("DSC-RX1RM3_fw1.00") == "sony_camset_ids_dsc_rx1rm3_fw1_00"


def test_a_published_record_name_stays_with_its_record():
    """A name someone's parser uses never comes to mean another record (b3afe42: the new one-slot record 0x01de took
    jpeg_heif_quality from Slot 1's 0x01ea, its id being lower). The committed file is the memory: a record keeps its
    identifier while its name gives it, a new record bearing a taken name takes its id whatever its place, a renamed
    record takes its new name's identifier but never one the file gives another, and a suffix once given stays."""
    import camset_ksy

    def doc(*settings):
        return {"settings": [{"key": k, "name": n, "tab": "Shooting", "group": "G"} for k, n in settings]}

    def ids(d, kept=None):
        return {rid: i for rid, (i, _) in camset_ksy.record_names(d, kept).items()}
    before = ids(doc(("global:0x01ea", "JPEG/HEIF Quality (Slot 1)"), ("global:0x01ec", "JPEG/HEIF Quality (Slot 1, copy)")))
    assert before == {0x01EA: "jpeg_heif_quality", 0x01EC: "jpeg_heif_quality_01ec"}
    grown = doc(("global:0x01ea", "JPEG/HEIF Quality (Slot 1)"), ("global:0x01ec", "JPEG/HEIF Quality (Slot 1, copy)"),
                ("global:0x01de", "JPEG/HEIF Quality (one slot)"))
    assert ids(grown)[0x01DE] == "jpeg_heif_quality", "dealt out afresh, the lower id takes the name"
    assert ids(grown, before) == {**before, 0x01DE: "jpeg_heif_quality_01de"}, "kept: the name stays with 0x01ea"
    # a rename takes its new name's identifier, never one the file gives another (06ed34b: 0x04e2 renamed took
    # unknown_camera_state from 0x1126), and the old identifier goes with the old name
    was = {0x04E2: "camera_position_state", 0x1126: "unknown_camera_state"}
    renamed = doc(("global:0x04e2", "Unknown camera state (8 after a reset)"), ("global:0x1126", "Unknown camera state"))
    assert ids(renamed, was) == {0x04E2: "unknown_camera_state_04e2", 0x1126: "unknown_camera_state"}
    # a suffix once given stays, though the record that made it needed is gone; a kept file is a fixed point
    alone = doc(("global:0x01de", "JPEG/HEIF Quality (one slot)"))
    assert ids(alone, {0x01DE: "jpeg_heif_quality_01de"}) == {0x01DE: "jpeg_heif_quality_01de"}
    assert ids(grown, ids(grown, before)) == ids(grown, before)
    # a live setting found on a memory set's record (the a1 II's 0x023c) leads the record's line, and the record keeps
    # the set's name while the set's setting bears it
    sets = doc(("set:0x023c", "Memory slot filled"))
    kept = ids(sets)
    both = doc(("set:0x023c", "Memory slot filled"), ("global:0x023c", "Follows the video system"))
    assert kept == {0x023C: "memory_slot_filled"} and ids(both) == {0x023C: "follows_the_video_system"}
    assert ids(both, kept) == kept
    assert camset_ksy.record_names(both, kept)[0x023C][1].startswith("Follows the video system")
    # a name that is another's with an id already is told apart once more, never given twice
    odd = doc(("global:0x0001", "X"), ("global:0x0002", "X 0003"), ("global:0x0003", "X"))
    got = ids(odd, {0x0001: "x", 0x0002: "x_0003"})
    assert got == {0x0001: "x", 0x0002: "x_0003", 0x0003: "x_0003_2"} and len(set(got.values())) == 3
    # an identifier kept twice (no file published() reads holds that) stays with the first record only
    twice = doc(("global:0x0001", "X"), ("global:0x0002", "X"))
    assert ids(twice, {0x0001: "x", 0x0002: "x"}) == {0x0001: "x", 0x0002: "x_0002"}


def test_a_retired_identifier_is_never_given_to_another_record():
    """A renamed or dropped record's identifier is retired (camset_ksy.retired_after), and no other record ever takes
    it, as the review of 2026-11-19 found two would have: a new "Camera position state" took camera_position_state,
    published on 0x04e2, and "SQ Frame Rate" took sq_frame_rate, published on 0x0248. A record whose name gives one it
    bore before takes it back."""
    import camset_ksy

    def doc(*settings):
        return {"settings": [{"key": k, "name": n, "tab": "Shooting", "group": "G"} for k, n in settings]}

    kept = {0x04E2: "unknown_camera_state_04e2", 0x0248: "frame_rate"}
    retired = {"camera_position_state": 0x04E2, "sq_frame_rate": 0x0248}
    d = doc(("global:0x04e2", "Unknown camera state (8 after a reset)"), ("global:0x0248", "Frame Rate"),
            ("global:0x1500", "Camera position state"), ("global:0x1502", "SQ Frame Rate"))
    names = camset_ksy.record_names(d, kept, retired)
    assert {rid: i for rid, (i, _) in names.items()} == {0x04E2: "unknown_camera_state_04e2", 0x0248: "frame_rate",
                                                         0x1500: "camera_position_state_1500", 0x1502: "sq_frame_rate_1502"}
    assert camset_ksy.retired_after(names, kept, retired) == retired
    # renamed: its old identifier retired, its new one its own; renamed back: the old one taken back
    back = doc(("global:0x04e2", "Camera position state"), ("global:0x0248", "Frame Rate"))
    names = camset_ksy.record_names(back, kept, retired)
    assert names[0x04E2][0] == "camera_position_state"
    assert camset_ksy.retired_after(names, kept, retired) == {"unknown_camera_state_04e2": 0x04E2, "sq_frame_rate": 0x0248}
    # a record gone from the definition keeps its identifier retired
    gone = doc(("global:0x04e2", "Unknown camera state (8 after a reset)"))
    names = camset_ksy.record_names(gone, kept, retired)
    assert camset_ksy.retired_after(names, kept, retired) == {**retired, "frame_rate": 0x0248}


def test_the_record_names_file_is_the_memory_and_keeps_its_retired_identifiers(tmp_path, monkeypatch):
    """published() reads the identifiers the committed file gives, its enum's and its "-retired-ids", none without a
    file; render() writes them back, the retired ones last with hex ids, so the file it writes is the one it read
    (build_docs --check). A file it cannot read, git's conflict markers left in it, or one that gives an identifier to
    two records, stops in plain words naming the file and how to start again, never a traceback."""
    import camset_ksy
    monkeypatch.setattr(camset_ksy, "FORMATS", tmp_path)
    cam = "ILCE-7M5_fw1.00"
    assert camset_ksy.published(cam) == ({}, {})
    d = {"model": "ILCE-7M5", "layouts": [{"model": "ILCE-7M5", "firmware": "1.00", "signature": "0123456789abcdef"}],
         "settings": [{"key": "global:0x0020", "name": "Thing", "tab": "Shooting", "group": "G"},
                      {"key": "global:0x0030", "name": "Old name", "tab": "Shooting", "group": "G"}]}
    first = camset_ksy.render(d)
    assert camset_ksy.RETIRED not in first
    camset_ksy.ids_path(cam).write_text(first, encoding="utf-8")
    d["settings"][1]["name"] = "New name"
    d["settings"].insert(0, {"key": "global:0x0010", "name": "Thing (copy)", "tab": "Shooting", "group": "G"})
    d["settings"].append({"key": "global:0x0040", "name": "Old name", "tab": "Shooting", "group": "G"})
    second = camset_ksy.render(d)
    spec = yaml.safe_load(second)
    assert {rid: e["id"] for rid, e in spec["enums"]["setting"].items()} == \
        {0x10: "thing_0010", 0x20: "thing", 0x30: "new_name", 0x40: "old_name_0040"}
    assert spec[camset_ksy.RETIRED] == {"old_name": 0x30} and second.endswith("-retired-ids:\n  old_name: 0x0030\n")
    camset_ksy.ids_path(cam).write_text(second, encoding="utf-8")
    assert camset_ksy.published(cam) == ({0x10: "thing_0010", 0x20: "thing", 0x30: "new_name", 0x40: "old_name_0040"},
                                         {"old_name": 0x30})
    assert camset_ksy.render(d) == second, "a fixed point"
    head, tail = second.split("enums:", 1)
    camset_ksy.ids_path(cam).write_text(f"{head}<<<<<<< HEAD\nenums:{tail}=======\nenums: {{}}\n>>>>>>> other\n",
                                        encoding="utf-8")
    with pytest.raises(SystemExit, match=r"conflict markers.*git checkout main -- .*build_docs.py --no-viewer.*Nothing was written"):
        camset_ksy.render(d)
    camset_ksy.ids_path(cam).write_text(second.replace("  old_name: 0x0030", "  thing: 0x0030"), encoding="utf-8")
    with pytest.raises(SystemExit, match="gives thing to two records, 0x0020 and 0x0030"):
        camset_ksy.published(cam)


def test_the_published_record_names_keep_their_records():
    """Every identifier a published record names file of the a1 II gave a record (github/main, gitea/main, the tags
    v0.2.0 and v0.2.1, where this clone holds them) is that record's in the committed file's memory, in its enum or
    retired; and, whatever this clone holds, the ten its records bore before they were renamed are retired with their
    records, the three data pass 10 renamed (2026-11-20: 0x0248 "S&Q Frame Rate", 0x0312 "Fixed Speed STBY", 0x049c
    "HDMI Info. Display", as the camera draws them) are retired with theirs, the four the menu-parity renames retired
    (2026-11-24: 0x048d "Audio Signal(Shooting)", 0x117a "Sbj Recog Frm Disp.", 0x171e/0x1720 "S>S after still img crt",
    as the camera draws them) are retired with theirs, `0x0c09` ("Recall Custom hold: ISO AUTO Maximum") retired its
    previous identifier with its record, and the three moved in b3afe42 and 06ed34b
    are back with theirs. A retired identifier lives in the file's own memory alone, never as an alias in the enum or
    the reader compiled from it (camset_ksy: renamed, never reused)."""
    import camset_ksy
    kept, retired = camset_ksy.published(A1)
    owner = {**retired, **{i: rid for rid, i in kept.items()}}
    assert retired == {"sq_recording_frame_rate_setting": 0x0240, "sq_frame_rate": 0x0248,
                       "operation_in_vertical_orientatir": 0x0473, "movie_hdmi_output_raw": 0x0495,
                       "camera_position_state": 0x04E2, "movie_interval_rec_frame_rate_setting": 0x1137,
                       "movie_interval_rec_recording_setting": 0x1145, "unknown_1479": 0x1479,
                       "custom_box_in_use_height_x_1000": 0x148C, "custom_box_in_use_width_x_1000": 0x148E,
                       "frame_rate": 0x0248, "fixed_speed_sby": 0x0312, "monitoring_output_display_hdmi": 0x049C,
                       "audio_signals": 0x048D, "face_eye_frame_display": 0x117A,
                       "s_after_still_img_crt": 0x171E, "sos_after_still_img_crt": 0x1720,
                       "recall_custom_hold_registration_stamp": 0x0C09,
                       "unknown_flag": 0x1672,
                       "memory_1_aperture_block": 0x018C,
                       "unknown": 0x00CB,
                       "unknown_0392": 0x0392,
                       "unknown_camera_state_04e2": 0x04E2,
                       "unknown_camera_state": 0x1126,
                       "unknown_13d1": 0x13D1,
                       "preset_focus_zoom_focus_position": 0x1682,
                       "preset_focus_zoom_zoom_position": 0x1688,
                       "preset_focus_zoom_lens_data_c": 0x168E,
                       "preset_focus_zoom_lens_data_d": 0x172C,
                       "silent_mode_target_auto_pixel_mapping": 0x02D9,
                       "iso_auto_range_limit_min": 0x0DFA,
                       "iso_auto_range_limit_min_0dfc": 0x0DFC,
                       "iso_auto_range_limit_min_0dfe": 0x0DFE,
                       "iso_auto_max": 0x0E00,
                       "iso_auto_max_0e02": 0x0E02,
                       "iso_auto_max_0e04": 0x0E04,
                       "exposure_mode_movie_alternate_numbering": 0x13E1,
                       "enlarge_screen_setting": 0x1465,
                       "metering_spot_metering_size": 0x04D4,
                       "metering_spot_metering_size_remembered_copy_2": 0x0E0A,
                       "metering_spot_metering_size_remembered_copy": 0x0E0C,
                       "r_14ch_audio_monitoring": 0x048C,
                       "rating_set_custom_key_16bd": 0x16BD,
                       "rating_set_custom_key_16be": 0x16BE,
                       "rating_set_custom_key_16bf": 0x16BF,
                       "rating_set_custom_key_16c0": 0x16C0,
                       "rating_set_custom_key_16c1": 0x16C1}
    assert not set(retired) & set(kept.values())
    assert (kept[0x01EA], kept[0x01EE], kept[0x1126]) == ("jpeg_heif_quality", "jpeg_heif_image_size", "recalled_memory_exposure_mode")
    path = camset_ksy.ids_path(A1).relative_to(ROOT).as_posix()
    tags_out = subprocess.run(["git", "-C", str(ROOT), "tag", "-l", "v*"], capture_output=True, text=True)
    tags = [t.strip() for t in tags_out.stdout.splitlines() if t.strip()] if tags_out.returncode == 0 else []
    refs = list(dict.fromkeys(["origin/main", "github/main", "gitea/main", "v0.2.0", "v0.2.1", *sorted(tags)]))
    read = 0
    for ref in refs:
        got = subprocess.run(["git", "-C", str(ROOT), "show", f"{ref}:{path}"], capture_output=True, text=True)
        if got.returncode:
            continue
        read += 1
        for rid, e in yaml.safe_load(got.stdout)["enums"]["setting"].items():
            assert owner.get(e["id"]) == rid, f"{ref} gives {e['id']} to 0x{rid:04x}"
    if not read:
        pytest.skip("this clone holds none of the published refs (a shallow checkout)")


def test_the_retired_identifiers_change_nothing_kaitai_compiles(tmp_path):
    """kaitai-struct-compiler ignores a top-level key that begins with "-": the reader compiled from the record names
    with their "-retired-ids" is the committed one, byte for byte, and build_docs leaves the key out of what the reader
    is compiled from (reader_part), so a retired identifier never stales it."""
    import shutil
    import camset_ksy
    spec = yaml.safe_load(camset_ksy.ids_path(A1).read_text(encoding="utf-8"))
    assert camset_ksy.RETIRED in spec
    assert build_docs.reader_part(spec) == build_docs.reader_part({k: v for k, v in spec.items() if k != camset_ksy.RETIRED})
    ksc = shutil.which("kaitai-struct-compiler")
    if not ksc:
        pytest.skip("kaitai-struct-compiler is not on this computer")
    out = tmp_path / "out"
    subprocess.run([ksc, "--target", "python", "--python-package", "camkit.formats", "--outdir", str(out),
                    str(build_docs.CONTAINER)], check=True, capture_output=True)
    for p in sorted(out.glob("*.py")):
        assert p.read_bytes() == (build_docs.READER / p.name).read_bytes(), p.name


def test_check_names_record_names_no_definition_gives(tmp_path, monkeypatch):
    """A record names file whose definition is gone (renamed or removed) is not left behind unseen: --check says to
    delete it."""
    import camset_ksy
    (tmp_path / "docs" / "formats").mkdir(parents=True)
    (tmp_path / "docs" / "formats" / "sony_camset_ids_ILCE-7M5_fw1.00.ksy").write_text("meta: {}\n", encoding="utf-8")
    monkeypatch.setattr(camset_ksy, "FORMATS", tmp_path / "docs" / "formats")
    monkeypatch.setattr(build_docs, "ROOT", tmp_path)
    monkeypatch.setattr(build_docs, "GENERATED", {})
    monkeypatch.setattr(build_docs, "reader_stale", lambda: [])
    assert build_docs.stale() == ["docs/formats/sony_camset_ids_ILCE-7M5_fw1.00.ksy: no definition gives it now: delete it"]


def test_the_submission_lists_name_the_record_names():
    """A camera's pull request needs its record names (CI's --check fails without them): the bundle's lists name the
    file, and docs/DATA_CONTRACTS.md, the one the others link to, says what writes it."""
    ids = "docs/formats/sony_camset_ids_<model>_fw<fw>.ksy"
    for f in (".github/PULL_REQUEST_TEMPLATE.md", "docs/DATA_CONTRACTS.md", "AGENTS.md", "docs/REMAPPING_PLAYBOOK.md"):
        text = (ROOT / f).read_text(encoding="utf-8")
        assert ids in text, f
        assert f == "docs/DATA_CONTRACTS.md" or "what-a-mapping-delivers" in text or "What a mapping delivers" in text, f
    contracts = (ROOT / "docs" / "DATA_CONTRACTS.md").read_text(encoding="utf-8")
    assert "`kit/tools/build_docs.py --no-viewer` writes from it (the pre-commit hook runs it" in " ".join(contracts.split())


def schema_fields():
    """docs/DATA_CONTRACTS.md's schema_fields macro, as the docs site gets it (kit/tools/docs_macros.py define_env)."""
    import docs_macros
    macros = {}

    class Env:
        def macro(self, f):
            macros[f.__name__] = f
            return f
    docs_macros.define_env(Env())
    return macros["schema_fields"]


def test_a_schema_table_shows_the_schema_s_words_as_typed():
    """The data files' page prints a schema's own description above its fields, and a field's own description only in
    its parent's table: <model>, _ and \\ read as typed outside `code`, and nothing is escaped inside it."""
    import re
    fields = schema_fields()
    camera = fields("camera")
    assert camera.startswith("Camera-specific facts the editor reads")
    assert r"data/&lt;model>\_fw&lt;fw>/camera\_&lt;model>\_fw&lt;fw>.json" in camera
    assert not fields("camera", "properties/personal_records").startswith("The records that hold")
    assert fields("camera", "$defs/file_block").startswith("The container the camera writes")
    picker = fields("hand-tables", "$defs/picker_list")
    assert r"0x0445\\\\[(?:[0-9]\|1[01])\\\\]" in picker          # the JSON's "\\[" shown as typed
    for page in (camera, picker, fields("hand-tables"), fields("definition", "$defs/setting")):
        for code in re.findall(r"`([^`]*)`", page):
            assert "\\_" not in code and "&lt;" not in code, code


def test_the_hand_schemas_name_the_tables_the_code_reads():
    """The hand tables' and the hand evidence's descriptions, printed on the data files' page, list what the code
    reads: the plain pass's tables in PLAIN's order, and every table whose entries need the hand evidence file."""
    from writer import hand_evidence, hand_facts
    tables = json.loads((ROOT / "schemas" / "hand-tables.schema.json").read_text(encoding="utf-8"))["description"]
    assert ", ".join(hand_facts.PLAIN) in tables
    evidence = json.loads((ROOT / "schemas" / "hand-evidence.schema.json").read_text(encoding="utf-8"))["description"]
    assert all(t in evidence for t in hand_evidence.COMPLETES), hand_evidence.COMPLETES


# ---------------------------------------------------------------- the reader's .ksy hashes (no compiler needed)

# record names as camset_ksy writes them: each value's doc ends with its proof count, which the reader leaves out
IDS = ("# Generated by kit/tools/build_docs.py\nmeta:\n  id: sony_camset_ids_x_1_fw1_00\ndoc: The record ids X-1 uses.\n"
       "enums:\n  setting:\n    0x0018:\n      id: audio_level\n      doc: Audio Level. {proved} of 1 settings on it proved.\n")
REBUILD = ("rebuild the reader (kaitai-struct-compiler 0.11: brew install kaitai-struct-compiler on macOS, or the package "
           "for your system at kaitai.io; then kit/tools/build_docs.py --no-viewer)")


@pytest.fixture
def ksy_tree(tmp_path, monkeypatch):
    """A clone's docs/formats with the container and its record names, and a reader built from them (SOURCES.json);
    no kaitai-struct-compiler on the PATH."""
    formats, reader = tmp_path / "docs" / "formats", tmp_path / "kit" / "camkit" / "formats"
    formats.mkdir(parents=True)
    reader.mkdir(parents=True)
    (formats / "sony_camset.ksy").write_text(
        "meta:\n  id: sony_camset\n  imports:\n    - sony_camset_ids_X-1_fw1.00\nseq: []\n", encoding="utf-8")
    (formats / "sony_camset_ids_X-1_fw1.00.ksy").write_text(IDS.format(proved=1), encoding="utf-8")
    monkeypatch.setattr(build_docs, "ROOT", tmp_path)
    monkeypatch.setattr(build_docs, "CONTAINER", formats / "sony_camset.ksy")
    monkeypatch.setattr(build_docs, "READER", reader)
    monkeypatch.setattr(build_docs, "SOURCES", reader / "SOURCES.json")
    monkeypatch.setattr(build_docs.shutil, "which", lambda name: None)
    (reader / "SOURCES.json").write_text(json.dumps(build_docs.source_hashes()), encoding="utf-8")
    return formats


def test_check_sees_a_ksy_changed_since_the_reader_was_built(ksy_tree, capsys):
    """--check needs no compiler to see that a .ksy changed after the reader was compiled from it: SOURCES.json holds
    the SHA-256 of what each source gives the reader (2026-11-08: with the compiler optional, a changed .ksy whose
    reader was not rebuilt passed). A comment, \\r\\n line ends or a record's proof count (a value's doc, which the
    reader leaves out) do not stale it; a record's name does, and the hook's build without a compiler says so."""
    rebuild = REBUILD
    assert set(json.loads(build_docs.SOURCES.read_text(encoding="utf-8"))) == {
        "sony_camset.ksy", "sony_camset_ids_X-1_fw1.00.ksy"}
    assert build_docs.reader_stale() == []
    ids = ksy_tree / "sony_camset_ids_X-1_fw1.00.ksy"
    ids.write_bytes(ids.read_bytes().replace(b"\n", b"\r\n"))          # a checkout with \r\n: the same text
    assert build_docs.reader_stale() == []
    ids.write_text(IDS.format(proved=0).replace("# Generated", "# Written"), encoding="utf-8")   # a proof count, a comment
    assert build_docs.reader_stale() == []
    ids.write_text(IDS.format(proved=0).replace("audio_level", "audio_input_level"), encoding="utf-8")   # a record's name
    assert build_docs.reader_stale() == [f"docs/formats/sony_camset_ids_X-1_fw1.00.ksy changed: {rebuild}"]
    build_docs.parsers()                                               # no compiler: the reader and its hashes stay
    assert capsys.readouterr().out == ("kaitai-struct-compiler not found: the generated reader left as it is\n"
                                       f"the reader is stale: docs/formats/sony_camset_ids_X-1_fw1.00.ksy changed: {rebuild}\n")
    assert build_docs.reader_stale() == [f"docs/formats/sony_camset_ids_X-1_fw1.00.ksy changed: {rebuild}"]
    (ksy_tree / "sony_camset.ksy").write_text("meta:\n  id: sony_camset\nseq: []\n", encoding="utf-8")   # no import now
    assert build_docs.reader_stale() == [
        f"docs/formats/sony_camset.ksy changed: {rebuild}",
        f"docs/formats/sony_camset_ids_X-1_fw1.00.ksy is no longer one the reader is compiled from: {rebuild}"]
    build_docs.SOURCES.unlink()
    assert build_docs.reader_stale() == [f"kit/camkit/formats/SOURCES.json is missing or unreadable: {rebuild}"]


def test_the_compiler_rewrites_the_hashes(ksy_tree, monkeypatch, capsys):
    """With kaitai-struct-compiler present the reader is compiled from the container (its import with it) and
    SOURCES.json rewritten from the .ksy files as they are now; a compile that fails leaves SOURCES.json as it was."""
    calls = []
    monkeypatch.setattr(build_docs.shutil, "which", lambda name: "/bin/ksc")
    monkeypatch.setattr(build_docs.subprocess, "run",
                        lambda args, **kw: calls.append(args) or subprocess.CompletedProcess(args, 0, "", ""))
    ids = ksy_tree / "sony_camset_ids_X-1_fw1.00.ksy"
    ids.write_text("meta:\n  id: sony_camset_ids_x_1_fw1_00\nenums: {}\n", encoding="utf-8")
    assert build_docs.reader_stale()
    build_docs.parsers()
    assert calls == [["/bin/ksc", "--target", "python", "--python-package", "camkit.formats", "--outdir",
                      str(build_docs.READER), str(ksy_tree / "sony_camset.ksy")]]
    assert build_docs.reader_stale() == []
    assert json.loads(build_docs.SOURCES.read_text(encoding="utf-8"))["sony_camset_ids_X-1_fw1.00.ksy"] == build_docs.sha256(ids)
    assert "SOURCES.json" in capsys.readouterr().out
    was = build_docs.SOURCES.read_text(encoding="utf-8")
    ids.write_text("meta:\n  id: sony_camset_ids_x_1_fw1_00\nenums: {broken\n", encoding="utf-8")
    monkeypatch.setattr(build_docs.subprocess, "run", lambda args, **kw: subprocess.CompletedProcess(args, 2, "", "bad yaml"))
    with pytest.raises(SystemExit, match="could not compile"):
        build_docs.parsers()
    assert build_docs.SOURCES.read_text(encoding="utf-8") == was
    [why] = build_docs.reader_stale()                                   # --check says which file, with no traceback
    assert why.startswith("docs/formats/sony_camset_ids_X-1_fw1.00.ksy does not read as YAML (") and why.endswith(
        f": correct it, then {REBUILD}")


def test_the_cpp_header_matches_by_case():
    """never_touch.h's rules are matched as the SDK spells its names, as camkit.safety matches them (2026-11-08): the
    header compiled with std::regex::icase still refused 23 of the a1 II's names by accident (guards_test.cpp checks
    them)."""
    header = build_docs.never_touch_h()
    assert "icase" not in header and '"CrDeviceProperty_"), case ignored' not in header
    assert "Case matters: the SDK's names are CamelCase" in header
    assert "std::regex(r.pattern, std::regex::ECMAScript)" in header


def test_all_16_definitions_and_single_section_draft_render_status_and_memory_map(tmp_path):
    """All 16 shipped definitions render status_md and memory_map_md cleanly, Draft records map to 'named, not proved'
    rather than 'proved', and single-section files render without assuming 12 memory sets."""
    import copy
    from camkit import camset, definitions

    def_files = sorted((ROOT / "editor" / "definitions").glob("*.json"))
    assert len(def_files) >= 16
    for def_path in def_files:
        doc = definitions.load(def_path)
        s_md = build_docs.status_md(doc)
        m_md = build_docs.memory_map_md(doc)
        assert s_md.startswith("# Status:") and "## The file's bytes" in s_md, def_path.name
        assert m_md.startswith("# Memory map of ") and "## Live settings (section 0)" in m_md, def_path.name
        if (doc.get("provenance") or {}).get("evidence_tier") == "unverified":
            assert "| proved |" not in m_md, f"unverified Draft definition misclassified a record as proved: {def_path.name}"

    # Verify single-section (0 memory sets) file renders without IndexError or 'sections 1-12'
    ref_doc = copy.deepcopy(definitions.load(definitions.REFERENCE))
    ref_doc["provenance"] = {"evidence_tier": "unverified"}
    ref_doc["settings"] = [{k: v for k, v in s.items() if k != "proved"} for s in ref_doc["settings"]]
    ref_cs = camset.read(definitions.sample(ref_doc))
    last_r0 = max(ref_cs.sections[0].values(), key=lambda r: r.offset)
    sec0_end = last_r0.offset + 8 + len(last_r0.raw)
    trailer_len = len(ref_cs.data) - ref_cs.block.trailer_site(len(ref_cs.data))
    single_dat = tmp_path / "single.DAT"
    single_dat.write_bytes(ref_cs.block.sealed(ref_cs.data[:sec0_end] + bytes(trailer_len)))
    s_one = build_docs.status_md(ref_doc, sample=single_dat)
    m_one = build_docs.memory_map_md(ref_doc, sample=single_dat)
    assert "| A memory set |" not in s_one
    assert "sections 1-12" not in m_one and "## Memory set" not in m_one and "| proved |" not in m_one


def test_pmca_project_yaml_is_valid_and_unbracketed_for_pmca_parser():
    """pmca-project.yaml must be valid YAML 1.2 AND match pmca-re-reloaded's plain key: value + comma-split parser
    (which does not strip YAML square brackets and silently drops bracketed tokens)."""
    import yaml

    path = ROOT / "pmca-project.yaml"
    raw = path.read_text(encoding="utf-8")
    doc = yaml.safe_load(raw)
    assert isinstance(doc, dict) and doc["format"] == 1 and doc["name"] == "camset"

    parsed = {}
    for line in raw.splitlines():
        s = line.strip()
        if not s or s.startswith("#"):
            continue
        key, val = s.split(":", 1)
        parsed[key.strip()] = val.strip()

    platforms = [item.strip() for item in parsed["platforms"].split(",") if item.strip()]
    cameras = [item.strip() for item in parsed["cameras"].split(",") if item.strip()]
    for item in platforms + cameras:
        assert "[" not in item and "]" not in item, f"pmca-re-reloaded parser does not strip brackets: {item!r}"
    assert platforms == ["windows", "macos", "linux", "web"]
    assert len(cameras) <= 20
    expected_models = {
        json.loads(p.read_text(encoding="utf-8"))["model"]
        for p in (ROOT / "editor" / "definitions").glob("*.json")
    }
    assert set(cameras) == expected_models and len(cameras) == len(expected_models)
    assert parsed["homepage"].startswith("https://")
