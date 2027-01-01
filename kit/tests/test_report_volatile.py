"""A proof line written before a record was declared volatile reads as a diff made now does (proof_report.settled)."""
import json
import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
import proof_report  # noqa: E402
from camkit import ROOT, camset  # noqa: E402

A1 = "ILCE-1M2_fw4.00"


def line(*keys):
    return {"path": ["X"], "changes": [{"key": k, "before": 0, "after": 1} for k in keys]}


@pytest.fixture
def noisy(monkeypatch):
    """A made-up body, TEST-CAM firmware 9.99, whose record 0x1011 is volatile."""
    monkeypatch.setattr(camset, "volatile", lambda cam, *_: {(0, 0x1011)} if cam == "TEST-CAM_fw9.99" else set())
    return "TEST-CAM_fw9.99"


def test_only_the_bodys_own_volatile_records_are_left_out(noisy):
    r = line("global:0x02fd", "global:0x1011", "global:0x1011[0]", "global:0x1011@4", "set1:0x1011")
    got = proof_report.settled(r, noisy)
    assert [c["key"] for c in got["changes"]] == ["global:0x02fd", "set1:0x1011"] and len(r["changes"]) == 5
    assert proof_report.settled(r, "TEST-CAM_fw1.00") is r
    assert proof_report.settled(r, "a folder of no camera") is r


def test_a_line_without_one_is_the_same_line(noisy):
    for r in (line("global:0x02fd"), line(), {"path": ["X"]}):
        assert proof_report.settled(r, noisy) is r


def test_the_report_and_the_replay_read_an_old_line_as_todays_diff(tmp_path):
    """A stored change of a record that is volatile now is no conflict in the report's lines and no difference in the
    replay; a stored change of any other record the files do not show still differs."""
    import replay_proofs
    sample = ROOT / "editor" / "definitions" / f"{A1}.DAT"
    cs = camset.read(sample)
    rid = next(iter(sorted(camset.volatile(A1))))[1]
    raw = cs.get(0, 0x0489).raw
    run = tmp_path / A1 / "kit2_pass2"
    (run / "dat").mkdir(parents=True)
    (run / "dat" / "00001_base.DAT").write_bytes(sample.read_bytes())
    (run / "dat" / "00002_one.DAT").write_bytes(camset.with_values(cs, {(0, 0x0489): bytes([(raw[0] + 1) % 4]) + raw[1:]}))
    real = [{"key": c.key, "before": c.before, "after": c.after}
            for c in camset.diff(cs, camset.read(run / "dat" / "00002_one.DAT"))]
    assert [c["key"] for c in real] == ["global:0x0489"]
    noise = {"key": f"global:0x{rid:04x}", "before": 5, "after": 11}
    other = {"key": "global:0x0350", "before": 5, "after": 11}
    rows = [{"path": ["Row"], "label": label, "base": "00001_base.DAT", "dat": "00002_one.DAT", "changes": changes}
            for label, changes in (("old", [noise, *real]), ("wrong", [other, *real]))]
    (run / "proofs.jsonl").write_text("".join(json.dumps(r) + "\n" for r in rows), encoding="utf-8")
    assert [len(r["changes"]) for r in proof_report._read_proofs(run, {})] == [1, 2]
    differing, _, missing, unfiled, checked = replay_proofs.replay(run)
    assert [(p["label"], only_stored) for p, only_stored, _, _ in differing] == [("wrong", ["global:0x0350"])]
    assert (missing, unfiled, checked) == ([], 0, 2)


def test_a_picker_groups_record_is_never_a_volatile_one(tmp_path, monkeypatch, noisy):
    """writer.proofs.picker_groups takes a slot's record from a line's first change: a volatile one in front of it, in
    lines kept from before the declaration, once tied every slot to the volatile record."""
    import prove_run as P
    from writer.proofs import picker_groups
    run = tmp_path / noisy / "kit2_pass2"
    run.mkdir(parents=True)
    jobs, rows = [], []
    for i, record in enumerate(("global:0x2001", "global:0x2002")):
        job = {"path": ["Keys"], "screen": "table", "opens": "picker", "kind": "table", "option": f"Key {i}",
               "cell": [0, i], "labels": ["Focus", "Metering"]}
        jobs.append(job)
        rows.append({**job, "changes": line("global:0x1011", record)["changes"]})
    (run / "proofs.jsonl").write_text("".join(json.dumps(r) + "\n" for r in rows), encoding="utf-8")
    monkeypatch.setattr(P, "table_jobs", lambda _=None: jobs)
    monkeypatch.setattr(P, "sample_pickers", lambda j: j)
    assert picker_groups(run) == {"global:0x2001": {"global:0x2002"}}
