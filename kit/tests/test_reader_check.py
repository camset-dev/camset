"""The readers' start check (camkit.vlm.check_readers, start_check, verdict) and kit/tools/reader_check.py, with no
network: the readers' server is a stub of urllib.request.urlopen that answers each reader's address as the test says,
and Claude a stub of its client. The run-level guarantees (a run whose readers do not answer presses nothing, the
restores need none) are in kit/tests/test_scripts.py beside the other start checks."""
import base64
import io
import json
import os
import threading
import urllib.error
import urllib.request

import pytest

import camkit
from camkit import vlm
from camkit.runs import Run
from camkit.start import kit_command


def server(said: dict, sent: list):
    """urlopen for readers at http://127.0.0.1:<port>/v1: each port's reply from said, by the reader's port: a dict (the
    chat answer's content, as JSON), a str (the content as is), a (dict, model) pair (the server names the model that
    answered), an exception to raise, or a function giving one (a fresh HTTP error each time: its body is read once)."""
    def urlopen(req, timeout=None):
        sent.append(req)
        port = int(req.full_url.split(":")[2].split("/")[0])
        reply = said[port]
        reply = reply() if callable(reply) else reply
        if isinstance(reply, BaseException):
            raise reply
        reply, model = reply if isinstance(reply, tuple) else (reply, None)
        content = reply if isinstance(reply, str) else json.dumps(reply)
        body = {"choices": [{"message": {"content": content}}], **({"model": model} if model else {})}
        return io.BytesIO(json.dumps(body).encode())
    return urlopen


def http_error(port: int, code: int, reason: str, message: str) -> urllib.error.HTTPError:
    body = json.dumps({"error": {"message": message, "type": "server_error", "code": code}}).encode()
    return urllib.error.HTTPError(f"http://127.0.0.1:{port}/v1/chat/completions", code, reason, {}, io.BytesIO(body))


def local(name: str, port: int, model: str = "m") -> dict:
    return {"name": name, "url": f"http://127.0.0.1:{port}/v1", "model": model}


def hosted(name: str, port: int) -> dict:
    return {**local(name, port, "hosted-model"), "api_key_env": "CAMSET_TEST_READER_KEY"}


LEAKY = ("bad key sk-abcdef123456 for http://127.0.0.1:8007/v1 from 203.0.113.7 and nas.local, models in "
         "/Users/you/models, key sk-test, reply to someone@example.org")
ANSWERS = {8001: {"text": "MENU 42", "buttons": []},
           8002: lambda: http_error(8002, 507, "Insufficient Storage",
                                    "Insufficient Storage: the model needs more memory than is free"),
           8003: urllib.error.URLError(TimeoutError("timed out")),
           8004: {"text": "MENU 4Z", "buttons": []},
           8005: "MENU 42",
           8006: {"text": "Menu42"},
           8007: lambda: http_error(8007, 401, "Unauthorized", LEAKY),
           8008: ({"text": "MENU 42"}, "/Users/you/weights/Served-VL-8B"),
           8009: {"text": "MENU 420"},
           8010: {"text": "SUBMENU 42"}}


@pytest.fixture
def world(tmp_path, monkeypatch):
    """A private/config.json of the test's own (write(readers, roles)), the readers' stub server (sent: every request),
    the answers' cache in a folder of the test's own, and the paid reader's key set."""
    sent = []
    monkeypatch.setattr(camkit, "CONFIG", tmp_path / "config.json")
    monkeypatch.setattr(urllib.request, "urlopen", server(ANSWERS, sent))
    monkeypatch.setattr(vlm, "CACHE", tmp_path / "cache")
    monkeypatch.setenv("CAMSET_TEST_READER_KEY", "sk-test")
    vlm.forget()

    def write(readers, roles=None):
        camkit.CONFIG.write_text(json.dumps({"readers": readers, **({"roles": roles} if roles else {})}),
                                 encoding="utf-8")
        sent.clear()
    yield write, sent
    vlm.forget()


def ports(sent) -> list:
    return sorted(int(r.full_url.split(":")[2].split("/")[0]) for r in sent)


def test_each_reader_is_asked_a_real_question_and_its_answer_read(world, tmp_path):
    """A reader that answers; one that answers HTTP 507 with a JSON error body; one that times out; one that reads the
    wrong text; one that answers with no JSON object. Each is asked through a run's own request (its endpoint, its
    model, a picture and a run's question), nothing is taken from or kept in the answers' cache, and each failure says
    what happened in words: the HTTP status with the server's own short message, the timeout, what it read."""
    write, sent = world
    write([local("good", 8001, "Qwen-VL"), local("full", 8002), local("slow", 8003), local("wrong", 8004),
           local("prose", 8005)])
    image = vlm.check_picture()
    key = vlm.cache_key(image, vlm.PROMPTS[vlm.CHECK_PROMPT], "Qwen-VL")
    (tmp_path / "cache").mkdir()
    (tmp_path / "cache" / f"{key}.json").write_text('{"text": "MENU 42"}', encoding="utf-8")   # never used
    checks = {c.name: c for c in vlm.start_check()}
    assert checks["good"].ok and checks["good"].said == "MENU 42" and checks["good"].roles == ("second",)
    assert checks["full"].error == ("HTTP 507 Insufficient Storage: Insufficient Storage: the model needs more memory "
                                    "than is free") and checks["full"].roles == ("third",)
    assert checks["slow"].error == "no answer within 25 s (timed out)"
    assert checks["wrong"].error == "it read 'MENU 4Z' where the picture says 'MENU 42'"
    assert checks["prose"].error == "its answer was no JSON object: 'MENU 42'"
    assert not any(checks[n].ok for n in ("full", "slow", "wrong", "prose"))
    assert all(c.asked and c.seconds is not None and c.kind == "openai-compatible" for c in checks.values())
    asked = [r for r in sent if ":8001/" in r.full_url]
    assert len(asked) == 1 and asked[0].full_url == "http://127.0.0.1:8001/v1/chat/completions"
    body = json.loads(asked[0].data)
    assert body["model"] == "Qwen-VL" and body["temperature"] == 0
    picture, question = body["messages"][0]["content"]
    assert question == {"type": "text", "text": vlm.PROMPTS["notice"]}
    png = base64.b64decode(picture["image_url"]["url"].split(",", 1)[1])
    assert png == image and png[:8] == b"\x89PNG\r\n\x1a\n"
    from PIL import Image
    assert Image.open(io.BytesIO(png)).size == (640, 480)
    assert [p.name for p in (tmp_path / "cache").iterdir()] == [f"{key}.json"]        # nothing kept


def test_the_answer_must_read_the_picture_and_nothing_more(world):
    """The answer's "text" read for the picture's words alone, case, spacing and signs aside; with no "text", all its
    texts joined: "MENU 420" and "SUBMENU 42" are not "MENU 42"."""
    assert vlm.reads_check_text({"text": "Menu42"}) and vlm.reads_check_text({"text": " MENU-42. "})
    assert vlm.reads_check_text({"lines": ["MENU", "42"]}) and vlm.reads_check_text({"message": "menu 42"})
    for wrong in ({"text": "MENU 420"}, {"text": "SUBMENU 42"}, {"text": "MENU 4"}, {}, {"lines": ["MENU 42", "OK"]},
                  {"text": "MENU 42 OK"}):
        assert not vlm.reads_check_text(wrong), wrong
    write, _ = world
    write([local("long", 8009), local("sub", 8010)])
    checks = {c.name: c for c in vlm.start_check()}
    assert checks["long"].error == "it read 'MENU 420' where the picture says 'MENU 42'"
    assert checks["sub"].error == "it read 'SUBMENU 42' where the picture says 'MENU 42'" and not checks["sub"].ok


def test_a_healthy_config_starts_as_it_did_and_says_so_in_a_line(world, capsys):
    write, sent = world
    write([local("vllm", 8001), local("omlx", 8006)])
    checks = vlm.check_readers()
    assert [c.ok for c in checks] == [True, True] and ports(sent) == [8001, 8006]
    said = capsys.readouterr().out
    assert said.startswith("readers: 'vllm' (second reader) answered in ") and "'omlx' (third reader) answered" in said
    assert vlm.standing_in("second") is None and vlm.standing_in("third") is None      # each plays its own role
    assert vlm.playing("second")["name"] == "vllm" and "http" not in said
    assert vlm.check_readers() == checks and len(sent) == 2                              # once per process


def test_no_reader_answering_stops_the_run_naming_each_and_what_to_do(world):
    write, sent = world
    write([local("vllm", 8003), local("omlx", 8002)])
    with pytest.raises(camkit.ConfigMissing) as stop:
        vlm.check_readers()
    said = str(stop.value)
    assert said.startswith("The start check: no reader answered, so this run stops before it opens the camera link, "
                           "and nothing is pressed")
    assert "  'vllm' (second reader): did not answer right: no answer within 25 s (timed out)\n" in said
    assert ("  'omlx' (third reader): did not answer right: HTTP 507 Insufficient Storage: Insufficient Storage: the "
            "model needs more memory than is free\n") in said
    assert kit_command("kit/tools/reader_check.py") in said and "127.0.0.1" not in said
    assert vlm._CHECKED is None                                  # asked again next time, nothing remembered


def test_a_reader_that_does_not_answer_is_skipped_and_one_that_answers_stands_in(world, capsys):
    write, sent = world
    write([local("remote", 8002), local("omlx", 8001)])
    vlm.check_readers()
    said = capsys.readouterr().out
    assert vlm.standing_in("second")["name"] == "omlx" and vlm.playing("second")["name"] == "omlx"
    assert "'remote' (second reader) did not answer right: HTTP 507 Insufficient Storage" in said
    assert "reader 'remote' does not answer: 'omlx' stands in as the second reader for this run" in said
    assert "remote" in vlm._SKIPPED
    assert vlm.stand_in("third", {"name": "omlx"}) is None                # never brought back in during the run


def test_a_paid_second_reader_is_always_asked_and_a_local_one_stands_in_when_it_fails(world, monkeypatch, capsys):
    """A paid reader in the second role (Claude, say) and a local reader in the third: the paid second reader is
    asked at the start even when the local one answers (a run asks it on every proof), and one whose key is not set
    is found there: the local reader stands in for it, said, rather than the run going on with OCR alone."""
    write, sent = world
    write([local("omlx", 8001), hosted("openai", 8006)], roles={"second": "openai", "third": "omlx"})
    checks = {c.name: c for c in vlm.check_readers()}
    assert ports(sent) == [8001, 8006] and checks["openai"].ok and checks["openai"].roles == ("second",)
    assert vlm.standing_in("second") is None
    vlm.forget()
    capsys.readouterr()
    monkeypatch.delenv("CAMSET_TEST_READER_KEY")
    write([local("omlx", 8001), hosted("openai", 8006)], roles={"second": "openai", "third": "omlx"})
    checks = {c.name: c for c in vlm.check_readers()}
    said = capsys.readouterr().out
    assert checks["openai"].error == "RuntimeError: reader openai: the environment variable CAMSET_TEST_READER_KEY is not set"
    assert vlm.playing("second")["name"] == "omlx" and ports(sent) == [8001]
    assert "reader 'openai' does not answer: 'omlx' stands in as the second reader for this run" in said
    vlm.forget()
    write([local("omlx", 8002), hosted("openai", 8006)], roles={"second": "openai", "third": "omlx"})
    with pytest.raises(camkit.ConfigMissing, match="no reader answered, so this run stops"):
        vlm.check_readers()


def test_a_paid_reader_never_stands_in_and_a_third_one_is_asked_only_when_no_local_one_answered(world, capsys):
    """A paid reader plays only the roles the config gives it. As the third reader (listed second) it is not asked while
    a local reader answers; with none answering it is asked (said first), but its answer cannot take the second
    role: the run stops, saying it is paid and how to give it the role. One that plays no role is never asked."""
    write, sent = world
    write([local("omlx", 8001), hosted("openai", 8006)])
    checks = {c.name: c for c in vlm.check_readers()}
    assert ports(sent) == [8001] and not checks["openai"].asked and checks["openai"].roles == ("third",)
    assert checks["openai"].not_asked.startswith("paid, and a local reader answered") and checks["openai"].paid
    vlm.forget()
    capsys.readouterr()
    write([local("omlx", 8002), hosted("openai", 8006)])
    with pytest.raises(camkit.ConfigMissing) as stop:
        vlm.check_readers()
    said = str(stop.value)
    assert "no local reader answered: asking the paid third reader 'openai' (each question costs money)" in capsys.readouterr().out
    assert ports(sent) == [8002, 8006] and vlm.standing_in("second") is None
    assert ("the second reader, 'omlx', did not answer, and no local reader answered to stand in for it ('openai' "
            "answered); 'openai' is a paid reader listed but not given the second role, and a paid reader never stands "
            "in for another: to pay for it as the second reader, give it the role in private/config.json, \"roles\": "
            "{\"second\": \"openai\"}") in said
    vlm.forget()
    write([local("vllm", 8003), local("omlx", 8002), hosted("openai", 8006)])
    with pytest.raises(camkit.ConfigMissing) as stop:
        vlm.check_readers()
    assert ports(sent) == [8002, 8003] and "'openai' (paid): not asked: a run never asks it" in str(stop.value)
    assert "no reader answered; 'openai' is a paid reader listed but not given the second role" in str(stop.value)
    assert not vlm.may_stand_in(hosted("openai", 8006)) and not vlm.may_stand_in({"name": "c", "kind": "anthropic"})
    assert vlm.may_stand_in(local("omlx", 8001))


def test_config_cache_invalidates_on_same_size_same_mtime_overwrite(world):
    """Overwriting config.json in place with identical byte length and identical mtime_ns (as happens within a single
    Windows filesystem timestamp tick) still reloads the new bytes rather than returning a stale cached dict."""
    write, _ = world
    write([local("omlx", 8001)])
    assert camkit.config()["readers"][0]["url"].endswith(":8001/v1")
    st = camkit.CONFIG.stat()
    write([local("omlx", 8002)])
    os.utime(camkit.CONFIG, ns=(st.st_atime_ns, st.st_mtime_ns))
    assert camkit.CONFIG.stat().st_mtime_ns == st.st_mtime_ns
    assert camkit.config()["readers"][0]["url"].endswith(":8002/v1")


def test_a_paid_reader_is_never_brought_in_during_the_run(world, monkeypatch):
    """stand_in, after the second reader fails to connect during the run: a local reader that answers, never a paid one
    the config gave no role."""
    write, _ = world
    write([local("remote", 8003), hosted("openai", 8006), local("omlx", 8001)])
    pinged = []
    monkeypatch.setattr(vlm.Reader, "ping", lambda self: pinged.append(self.name))
    assert vlm.stand_in("second", {"name": "remote"})["name"] == "omlx" and pinged == ["omlx"]


def test_claude_is_asked_only_where_a_run_would_ask_it(world, monkeypatch, capsys):
    """Claude ("kind": "anthropic") plays a role or is never asked by a run (it stands in for no other reader); as the
    second reader it is asked with the local ones; as the third only when no local reader answered."""
    from camkit import claude_reader
    write, sent = world
    asked = []

    class Claude:
        def __init__(self, name, timeout=None, **_):
            self.name = name

        def answer(self, image, prompt, waits=None):
            asked.append(self.name)
            self.served = "claude-opus-5-5"
            return {"text": "MENU 42"}
    monkeypatch.setattr(claude_reader, "ClaudeReader", Claude)
    claude = {"name": "claude", "kind": "anthropic", "model": "claude-opus-5-5"}
    write([local("vllm", 8001), local("omlx", 8006), claude])
    checks = {c.name: c for c in vlm.check_readers()}
    assert asked == [] and checks["claude"].not_asked.startswith("a run never asks it")
    vlm.forget()
    write([local("vllm", 8002), claude])                       # Claude the third reader, the second gone
    with pytest.raises(camkit.ConfigMissing, match="the second reader, 'vllm', did not answer, and no local reader "
                                                   "answered to stand in for it \\('claude' answered\\)"):
        vlm.check_readers()
    assert asked == ["claude"] and "asking the paid third reader 'claude'" in capsys.readouterr().out
    vlm.forget()
    write([local("vllm", 8001), claude], roles={"second": "claude", "third": "vllm"})
    checks = vlm.check_readers()
    assert {c.name: c.ok for c in checks} == {"vllm": True, "claude": True} and asked == ["claude", "claude"]
    assert all(not c.served for c in checks)                   # the server named the configured model


def test_a_third_reader_that_did_not_answer_is_not_asked_during_the_run(world, monkeypatch, capsys):
    """A role whose reader failed the start check, with no local reader to stand in for it, goes unanswered for the
    run: each question to it is no answer at once (NoReader, which every caller takes as no answer), asking nothing,
    where it cost every tie-break the full timeout."""
    from camkit import claude_reader

    class Claude:
        def __init__(self, name, timeout=None, **_):
            pass

        def answer(self, image, prompt, waits=None):
            return {"text": "MENU 42"}
    monkeypatch.setattr(claude_reader, "ClaudeReader", Claude)
    write, sent = world
    write([{"name": "claude", "kind": "anthropic", "model": "claude-opus-5-5"}, local("omlx", 8002)],
          roles={"second": "claude", "third": "omlx"})
    vlm.check_readers()
    said = capsys.readouterr().out
    assert ("reader 'omlx' does not answer and no local reader may stand in: the third reader's questions go "
            "unanswered for this run") in said
    sent.clear()
    with pytest.raises(vlm.NoReader, match="'omlx' did not answer the run's start check"):
        vlm.ask_role("third", b"a frame", "prompt", 25)
    assert sent == [] and "failed during the run" not in capsys.readouterr().err


def test_a_role_naming_no_reader_or_an_entry_with_no_name_stops_the_run_at_its_start(world):
    write, _ = world
    write([local("omlx", 8001)], roles={"second": "claude"})
    with pytest.raises(camkit.ConfigMissing, match="gives the second role to 'claude', which no entry"):
        vlm.check_readers()
    for readers, why in (([local("omlx", 8001), {"url": "http://127.0.0.1:8006/v1", "model": "m"}],
                          "entry 2 of \"readers\" has no \"name\""),
                         ([local("omlx", 8001), local("omlx", 8006)], "two entries of \"readers\" have the name 'omlx'"),
                         ([local("omlx", 8001), "omlx"], "entry 2 of \"readers\" is not an object")):
        write(readers)
        with pytest.raises(camkit.ConfigMissing) as stop:
            vlm.check_readers()
        assert str(stop.value).startswith(f"private/config.json: {why}: each reader is an object") and "127.0" not in str(stop.value)


def test_a_reader_failing_during_the_run_is_said_once_and_logged(world, tmp_path, capsys):
    """A reader that passed the start check and fails later: each question still fails to its caller as before (the
    run goes on with OCR alone or a stand-in), and the failure is said once per reader in the run, on standard error and
    in the run's events.jsonl, not once per question, with no address or key in either."""
    write, _ = world
    write([{**local("omlx", 8007), "api_key_env": "CAMSET_TEST_READER_KEY"}])
    run = Run("kit2_test", root=tmp_path / "runs")
    vlm.log_to(run)
    for _ in range(vlm.DOWN_AFTER):
        with pytest.raises(urllib.error.HTTPError):
            vlm.ask_role("second", b"a frame", "prompt", 5)
    with pytest.raises(vlm.ReaderDown):              # then the latch (2026-11-18): not asked, nothing logged as asked
        vlm.ask_role("second", b"a frame", "prompt", 5)
    err = capsys.readouterr().err
    assert err.count("reader 'omlx' failed during the run (HTTP 401 Unauthorized: bad key <key> for <address>") == 1
    events = [json.loads(line) for line in (run.dir / "events.jsonl").read_text(encoding="utf-8").splitlines()]
    failing = [e for e in events if e["kind"] == "reader_failing"]
    assert [(e["kind"], e["reader"]) for e in failing] == [("reader_failing", "omlx")]
    # each question is logged with its time (vlm.asked), never its failure's words
    assert [(e["kind"], e["reader"], e["answered"]) for e in events if e["kind"] == "reader_asked"] == \
        [("reader_asked", "omlx", False)] * vlm.DOWN_AFTER
    for text in (err, failing[0]["why"], json.dumps(events)):
        for leak in ("sk-abcdef", "127.0.0.1", "8007", "203.0.113.7", "nas.local", "/Users/you", "sk-test", "someone@"):
            assert leak not in text, (leak, text)


# ---------------------------------------------------------------------------------------------- several third readers

def voters_world(write, monkeypatch, glm_port=8012, *more):
    """The owner's form of 2026-11-19: a Qwen second reader, and two third readers of other families, asked in turn."""
    monkeypatch.setitem(ANSWERS, 8012, {"text": "MENU 42"})
    write([local("vllm", 8001, "ggml-org/Qwen3.8-27B-Q4_K_M"), local("gemma", 8006, "ggml-org/gemma-4-26B-A4B-it-Q4_0"),
           local("glm", glm_port, "ggml-org/GLM-4.6V-Flash-Q4_K_M"), *more],
          roles={"second": "vllm", "third": ["gemma", "glm"]})


def test_the_third_role_may_name_several_readers_each_asked_and_shown_in_its_turn(world, monkeypatch, capsys):
    """"roles": {"third": [...]}: each reader named plays the third role, in the order given (voters, each under its
    own key: "third", "third.2"); each is asked at the start; the tool shows each in its turn. Three families, three
    votes: no word about one family."""
    import reader_check
    write, sent = world
    voters_world(write, monkeypatch)
    assert [r["name"] for r in vlm.voters()] == ["gemma", "glm"] and vlm.voter_keys() == ["third", "third.2"]
    assert vlm.role("third")["name"] == "gemma" and vlm.role("third.2")["name"] == "glm"
    assert vlm.role_players() == {"vllm": ("second",), "gemma": ("third",), "glm": ("third",)}
    with pytest.raises(vlm.NoReader, match="gives the third role 2 readers: the 3rd third reader is none of them"):
        vlm.role("third.3")
    assert [vlm.said(k) for k in ("second", "third", "third.2", "third.3", "third.11")] == [
        "second", "third", "2nd third", "3rd third", "11th third"]
    checks = vlm.check_readers()
    said = capsys.readouterr().out
    assert [c.ok for c in checks] == [True, True, True] and ports(sent) == [8001, 8006, 8012]
    assert "'gemma' (third reader) answered" in said and "'glm' (third reader) answered" in said
    assert "one model" not in said and vlm.standing_in("third") is None and vlm.standing_in("third.2") is None
    vlm.forget()
    assert reader_check.main([]) == 0
    out = capsys.readouterr().out.splitlines()
    assert next(x for x in out if x.split()[:1] == ["gemma"]).split()[3:5] == ["third", "answered"]
    assert next(x for x in out if x.split()[:1] == ["glm"]).split()[3:6] == ["2nd", "third", "answered"]
    assert out[-1] == "3 of 3 readers asked answered: a camera run would start."


def test_one_of_several_third_readers_that_does_not_answer_is_skipped_and_the_others_vote(world, monkeypatch, capsys):
    """Where the third role names several readers, one that does not answer the start check is skipped for the run and
    said so, no stand-in taking its place (one would be a reader already voting, or one the config gave no vote), and
    is asked nothing during the run; the others keep their turn. With every one of them silent, that is said too. A
    third role of one reader, a list of one included, keeps its stand-in rule."""
    import reader_check
    write, sent = world
    voters_world(write, monkeypatch, 8002, local("omlx", 8005, "spare"))
    monkeypatch.setitem(ANSWERS, 8005, {"text": "MENU 42"})
    vlm.check_readers()
    said = capsys.readouterr().out
    assert ("reader 'glm' does not answer: it is skipped as the 2nd third reader for this run, and 'gemma' votes as "
            "the third reader where OCR and the second reader differ") in said
    assert vlm.standing_in("third.2") is None and "glm" in vlm._SKIPPED and "stands in" not in said
    sent.clear()
    with pytest.raises(vlm.NoReader, match="'glm' did not answer the run's start check.*the 2nd third reader's"):
        vlm.ask_role("third.2", b"a frame", "prompt", 25)
    assert sent == [] and vlm.playing("third")["name"] == "gemma"
    vlm.forget()
    assert reader_check.main([]) == 0
    assert capsys.readouterr().out.splitlines()[-1] == ("3 of 4 readers asked answered: a camera run would start; "
                                                        "'glm' would be skipped as the 2nd third reader.")
    vlm.forget()
    write([local("vllm", 8001, "q"), local("gemma", 8002, "g"), local("glm", 8003, "z")],
          roles={"second": "vllm", "third": ["gemma", "glm"]})
    vlm.check_readers()
    said = capsys.readouterr().out
    assert said.count("no third reader is left to vote where OCR and the second reader differ") == 2
    vlm.forget()
    write([local("vllm", 8001, "q"), local("glm", 8002, "z"), local("omlx", 8006, "spare")],
          roles={"second": "vllm", "third": ["glm"]})
    vlm.check_readers()                                    # as ever: the first local reader that answered
    assert "reader 'glm' does not answer: 'vllm' stands in as the third reader for this run" in capsys.readouterr().out


def test_one_of_several_third_readers_failing_during_the_run_takes_no_stand_in(world, monkeypatch, capsys):
    """A third reader of several that will not connect during the run: its question fails to its caller as any reader's
    does, and no reader is brought in for it; a lone third reader's failure takes a stand-in as it always did."""
    write, _ = world
    brought = []
    monkeypatch.setattr(vlm, "stand_in", lambda name, failed: brought.append(name))
    voters_world(write, monkeypatch, 8003)
    with pytest.raises(urllib.error.URLError):
        vlm.ask_role("third.2", b"a frame", "prompt", 5)
    assert brought == []
    err = capsys.readouterr().err                          # words that promise it no stand-in
    assert "reader 'glm' failed during the run" in err and "the other third readers vote without it" in err
    assert "stand-in" not in err
    vlm.forget()
    write([local("vllm", 8001), local("glm", 8003)], roles={"second": "vllm", "third": "glm"})
    with pytest.raises(urllib.error.URLError):
        vlm.ask_role("third", b"a frame", "prompt", 5)
    assert brought == ["third"]


def test_one_family_is_said_only_where_no_third_reader_is_of_another_model(world, monkeypatch, capsys):
    """The start check's sentence about one model in two builds: said where every third reader left to vote is of the
    second's family, never where any one is another model; a third reader that is skipped, or is the second reader
    itself, is left out. reader_check says it too."""
    import reader_check
    write, _ = world
    qwen = [local("vllm", 8001, "RedHatAI/Qwen3.8-27B-INT4"), local("omlx", 8006, "Qwen3.8-27B-4bit")]
    write([*qwen, local("gemma", 8005, "gemma-4-26b-a4b-it")], roles={"third": ["omlx", "gemma"]})
    assert vlm.one_family() == "" and vlm.one_family(skipped={"vllm"}) == ""
    assert vlm.one_family(skipped={"gemma"}).startswith(
        "the second reader 'vllm' and the third reader 'omlx' are one model, qwen3.8-27b, in two builds: their answers "
        "are one vote, not two")
    write([*qwen, local("mlx", 8005, "mlx-community/Qwen3.8-27B-8bit")], roles={"third": ["omlx", "mlx"]})
    assert vlm.one_family().startswith("the second reader 'vllm' and the third readers 'omlx', 'mlx' are one model, "
                                       "qwen3.8-27b, in builds of their own: their answers are one vote")
    write(qwen, roles={"third": ["vllm"]})                 # the second reader itself: no third reader to speak of
    assert vlm.one_family() == ""
    write([*qwen, {**local("gemma", 8005, "gemma-4-26b-a4b-it"), "url": "https://api.example.com/v1"}],
          roles={"third": ["omlx", "gemma"]})
    assert vlm.one_family() == ""
    monkeypatch.setattr(vlm, "LOCAL_ONLY", True)           # a --network run: the hosted third reader is never asked
    assert "the third reader 'omlx' are one model" in vlm.one_family()
    monkeypatch.setattr(vlm, "LOCAL_ONLY", False)
    write(qwen)                                            # today's form, no "roles": the third reader is not asked
    assert vlm.one_family().startswith("the second reader 'vllm' and the third reader 'omlx' are one model")
    assert "the third is not asked, for it could add no independent vote" in vlm.one_family()
    assert reader_check.main([]) == 0
    assert "readers: the second reader 'vllm' and the third reader 'omlx' are one model" in capsys.readouterr().out


def test_the_third_roles_list_is_read_and_refused_plainly(world):
    """The third role takes one name or a list of names; an empty list, a name given twice, a list that is not names,
    a list for the second role, or a name no reader has, stop a run at its start with one plain sentence. Today's
    forms read as ever: one name, or none (the second reader listed)."""
    write, _ = world
    two = [local("vllm", 8001), local("omlx", 8006)]
    for roles, why in (({"third": []}, "\"roles\" gives the third role an empty list"),
                       ({"third": ["omlx", "omlx"]}, "\"roles\" names 'omlx' twice in the third role's list"),
                       ({"third": ["omlx", 3]}, "\"roles\" is not an object giving each role a reader's name"),
                       ({"second": ["vllm"]}, "\"roles\" is not an object giving each role a reader's name")):
        write(two, roles=roles)
        with pytest.raises(camkit.ConfigMissing) as stop:
            vlm.check_readers()
        assert str(stop.value).startswith(f"private/config.json: {why}"), str(stop.value)
        assert "\"third\": [\"gemma\", \"glm\"]" in str(stop.value)
    write(two, roles={"third": ["omlx", "nobody"]})
    with pytest.raises(camkit.ConfigMissing, match="gives the third role to 'nobody', which no entry"):
        vlm.check_readers()
    for roles in (None, {"third": "omlx"}, {"third": ["omlx"]}, {"second": "omlx", "third": "vllm"}):
        write(two, roles=roles)
        assert len(vlm.voters()) == 1 and not vlm.several_voters()
    write(two, roles={"second": "omlx", "third": "vllm"})
    assert vlm.voters()[0]["name"] == "vllm" and vlm.role("third")["name"] == "vllm"


# ---------------------------------------------------------------------------------------------- what is printed

def test_no_address_key_or_folder_is_printed(world):
    """A url with no scheme is refused by the reader's entry, naming no address, and nothing is sent; a server's own
    message is scrubbed of every configured address, the key the reader's variable holds, and anything that looks like
    an address, a key, an e-mail address or a home folder; a model id that is a path shows its last part."""
    write, sent = world
    write([{"name": "bare", "url": "127.0.0.1:8001/v1", "model": "m"}, {"name": "none", "model": "m"},
           {**local("leaky", 8007, "/Users/you/models/Qwen-VL"), "api_key_env": "CAMSET_TEST_READER_KEY"}])
    checks = {c.name: c for c in vlm.start_check(ask_paid="all")}
    assert checks["bare"].error == "its \"url\" in private/config.json does not start with http:// or https://"
    assert checks["none"].error == "its entry in private/config.json has no \"url\""
    assert ports(sent) == [8007] and checks["leaky"].model == "Qwen-VL"
    error = checks["leaky"].error
    assert error == ("HTTP 401 Unauthorized: bad key <key> for <address> from <address> and <address>, models in "
                     "<home>/models, key <key>, reply to <e-mail>"), error
    assert vlm.scrub("fe80::1%en0 and 2001:db8::7 at 12:30:45, AA:BB:CC:DD:EE:FF", listed=[]) == (
        "<address> and <address> at 12:30:45, <address>")
    assert vlm.scrub("Bearer abc.def and a token " + "x" * 40, listed=[]) == "<key> and a token <key>"
    assert vlm.scrub(r"C:\Users\you\models", listed=[]) == r"<home>\models"
    assert vlm.shown_model("RedHatAI/Qwen3.8-27B-INT4") == "Qwen3.8-27B-INT4" and vlm.shown_model("m") == "m"


def test_a_long_model_id_is_no_key_and_two_long_ids_are_told_apart(world, capsys):
    """A model id is words joined by hyphens or underscores, never a key, however long: it is printed as it is, in the
    table and in a server's message. A key is an unbroken run; the configured ids and the server's are never taken for
    one, and the server's model is compared with the configured one raw, before anything is printed."""
    import reader_check
    long_id = "Qwen3-VL-30B-A3B-Instruct-AWQ-4bit"
    other = "Qwen3-VL-30B-A3B-Instruct-AWQ-8bit"
    unbroken = "A" * 20 + "7" * 20                                   # a configured id that is one unbroken run
    assert vlm.scrub(f"The model `{long_id}` does not exist.", listed=[]) == f"The model `{long_id}` does not exist."
    assert vlm.scrub("key " + "Ab3" * 12, listed=[]) == "key <key>" and vlm.shown_model(long_id) == long_id
    assert vlm.scrub(f"model {unbroken} gone", listed=[local("x", 8001, unbroken)]) == f"model {unbroken} gone"
    assert vlm.scrub(f"model {unbroken} gone", listed=[]) == "model <key> gone"
    assert vlm.scrub(f"answered by {unbroken}", listed=[], keep=(unbroken,)) == f"answered by {unbroken}"
    write, _ = world
    ANSWERS[8011] = ({"text": "MENU 42"}, other)
    try:
        write([local("vllm", 8011, long_id)])
        assert reader_check.main([]) == 0
    finally:
        del ANSWERS[8011]
    row = next(x for x in capsys.readouterr().out.splitlines() if x.split()[:1] == ["vllm"])
    assert f"{long_id} (server: {other})" in row and "<key>" not in row


def test_a_configured_host_is_scrubbed_only_as_an_address(world):
    """A configured host is replaced only as a whole token, and one with no dot only where it is written as an
    address (after // or @, or before a port): the word "gpu" in a sentence stays."""
    readers = [{"name": "box", "url": "http://gpu:8000/v1", "model": "m"},
               {"name": "lan", "url": "http://srv.example.net:9000/v1", "model": "m"}]
    assert vlm.scrub("the gpu is busy, gpus are hot, gpu-2 too", listed=readers) == "the gpu is busy, gpus are hot, gpu-2 too"
    assert vlm.scrub("connect to gpu:8000 failed", listed=readers) == "connect to <address> failed"
    assert vlm.scrub("see http://gpu/x and user@gpu", listed=readers) == "see <address> and user@<address>"
    assert vlm.scrub("srv.example.net refused; mysrv.example.network ok", listed=readers) == (
        "<address> refused; mysrv.example.network ok")


def test_a_config_that_cannot_be_read_is_said_plainly(world, capsys):
    """private/config.json that is no JSON, or whose "roles" is no object, or that is no object at all: one plain
    sentence naming what is wrong, no traceback, no path and nothing the file holds; the tool exits UNREADABLE and a
    run's start stops with the same sentence, before anything is asked."""
    import reader_check
    write, sent = world
    for text, said in (('{"readers": [{"name": "omlx", "url": "http://127.0.0.1:8001/v1", "model": "m"},]}',
                        "private/config.json is not valid JSON at line 1, column "),
                       (json.dumps({"readers": [local("omlx", 8001)], "roles": ["omlx"]}),
                        "private/config.json: \"roles\" is not an object giving each role a reader's name"),
                       (json.dumps({"readers": [local("omlx", 8001)], "roles": {"second": 3}}),
                        "private/config.json: \"roles\" is not an object giving each role a reader's name"),
                       (json.dumps([local("omlx", 8001)]),
                        "private/config.json is not in the shape the kit reads (AttributeError)")):
        camkit.CONFIG.write_text(text, encoding="utf-8")
        assert reader_check.main([]) == reader_check.UNREADABLE, text
        out = capsys.readouterr().out
        assert said in out and "Traceback" not in out and "127.0.0.1" not in out and str(camkit.CONFIG) not in out, out
        with pytest.raises(camkit.ConfigMissing) as stop:
            vlm.check_readers()
        assert str(stop.value).startswith(said) and str(camkit.CONFIG.parent) not in str(stop.value)
        assert "copy" not in out and "copy" not in str(stop.value)      # never: the file holds the person's settings
    assert sent == []


def test_a_fault_in_the_kit_is_never_blamed_on_the_config(world, monkeypatch, capsys):
    """A fault that is not in private/config.json (a bug in the verdict, Pillow missing, a KeyError in role(), the OCR
    engine finder failing) is said as itself: by the tool as "reader_check failed: <type>: <message>", scrubbed, with a
    status of its own; at a run's start raised as itself, never as an unreadable config (still before the link:
    kit/tests/test_scripts.py)."""
    import reader_check
    from camkit import ocr
    write, sent = world
    write([local("omlx", 8001)])

    def bug(*a, **k):
        raise TypeError("boom at http://127.0.0.1:9/v1")

    def no_pillow():
        raise ImportError("No module named 'PIL'")

    def finder_broke():
        raise RuntimeError("the OCR helper crashed")
    with monkeypatch.context() as m:
        m.setattr(vlm, "verdict", bug)
        assert reader_check.main([]) == reader_check.FAILED
        out = capsys.readouterr().out
        assert out.splitlines()[-1] == "reader_check failed: TypeError: boom at <address>" and "config.json" not in out
        with pytest.raises(TypeError, match="boom"):
            vlm.check_readers()
    with monkeypatch.context() as m:
        m.setattr(vlm, "check_picture", no_pillow)
        assert reader_check.main([]) == reader_check.FAILED
        assert capsys.readouterr().out.splitlines()[-1] == "reader_check failed: ImportError: No module named 'PIL'"
        with pytest.raises(ImportError):
            vlm.check_readers()
    with monkeypatch.context() as m:
        m.setattr(vlm, "role", lambda name: {}["second"])
        with pytest.raises(KeyError):
            vlm.check_readers()
    with monkeypatch.context() as m:
        m.setattr(ocr, "second", finder_broke)
        with pytest.raises(RuntimeError, match="the OCR helper crashed"):
            vlm.check_readers()
    assert sent == [] or ports(sent) == [8001] * len(sent)       # only the stub was ever asked


def test_the_server_named_model_is_shown_where_it_differs(world, capsys):
    import reader_check
    write, _ = world
    write([local("vllm", 8008, "Served-VL-8B"), local("omlx", 8008, "my-alias")])
    assert reader_check.main([]) == 0
    out = capsys.readouterr().out
    row = next(x for x in out.splitlines() if x.split()[:1] == ["omlx"])
    assert "my-alias (server: Served-VL-8B)" in row and "/Users" not in out
    row = next(x for x in out.splitlines() if x.split()[:1] == ["vllm"])
    assert "(server:" not in row


def test_ask_checks_keeps_no_late_answer(world, monkeypatch):
    """A reader that answers after the deadline changes nothing in the Checks already returned."""
    write, _ = world
    write([local("late", 8001)])
    release, written = threading.Event(), threading.Event()
    real = vlm.ask_check

    def slow(cfg, image, timeout, roles=()):
        release.wait(5)
        try:
            return real(cfg, image, timeout, roles)
        finally:
            written.set()
    monkeypatch.setattr(vlm, "ask_check", slow)
    monkeypatch.setattr(vlm, "CHECK_WAITS", (None,))
    monkeypatch.setattr(vlm, "CHECK_SLACK", 0.0)
    got = vlm.ask_checks([local("late", 8001)], b"png", timeout=0.2)
    assert got[0].error == "no answer within 0.2 s (timed out)" and not got[0].ok
    release.set()
    assert written.wait(5)
    assert got[0].error == "no answer within 0.2 s (timed out)" and not got[0].ok


# ---------------------------------------------------------------------------------------------- kit/tools/reader_check.py

def test_the_tool_prints_each_reader_and_exits_by_whether_a_run_would_start(world, capsys):
    import reader_check
    write, sent = world
    write([local("vllm", 8003, "big-model"), local("omlx", 8001, "small-model"), hosted("openai", 8006)])
    assert reader_check.main([]) == 0
    out = capsys.readouterr().out
    lines = out.splitlines()
    assert lines[0].startswith("reader check: each reader is asked to read 'MENU 42' off a small picture")
    row = next(x for x in lines if x.split()[:1] == ["omlx"])
    assert row.split()[1:5] == ["openai-compatible", "small-model", "third", "answered"] and "'MENU 42'" in row
    row = next(x for x in lines if x.split()[:1] == ["vllm"])
    assert "NO ANSWER after" in row and row.endswith("no answer within 25 s (timed out)")
    row = next(x for x in lines if x.split()[:1] == ["openai"])
    assert "openai-compatible, paid" in row and "not asked: a run never asks it" in row
    assert lines[-1] == "1 of 2 readers asked answered: a camera run would start; 'omlx' would stand in as the second reader."
    assert "127.0.0.1" not in out and "sk-test" not in out and ports(sent) == [8001, 8003]
    sent.clear()
    assert reader_check.main(["--all"]) == 0 and ports(sent) == [8001, 8003, 8006]
    capsys.readouterr()
    write([local("vllm", 8003), hosted("openai", 8006)])
    assert reader_check.main(["--local"]) == 1 and ports(sent) == [8003]
    out = capsys.readouterr().out
    assert "not asked: paid: not asked with --local" in out and "a camera run would stop before its link" in out


def test_the_tool_with_only_paid_readers_and_local_asks_none_and_says_so(world, capsys):
    import reader_check
    write, sent = world
    write([hosted("openai", 8006), {"name": "claude", "kind": "anthropic", "model": "claude-opus-5-5"}])
    assert reader_check.main(["--local"]) == reader_check.ONLY_PAID and sent == []
    assert ("only paid readers are listed ('openai', 'claude'): none is asked with --local. kit/tools/reader_check.py "
            "--all asks them, each question costing money.") in capsys.readouterr().out
    write([local("omlx", 8002), hosted("openai", 8006)], roles={"second": "openai", "third": "omlx"})
    assert reader_check.main(["--local"]) == 1
    assert ("no local reader answered, and the second reader, 'openai', is paid and not asked with --local: a camera "
            "run would start only if it answers") in capsys.readouterr().out


def test_the_tool_with_nothing_to_ask_or_a_malformed_entry_says_what_to_do(world, capsys):
    import reader_check
    write, sent = world
    write([])
    assert reader_check.main([]) == reader_check.NOTHING_TO_ASK
    assert "lists no reader: copy the ones you choose" in capsys.readouterr().out
    write([{"url": "http://127.0.0.1:8001/v1", "model": "m"}])
    assert reader_check.main([]) == reader_check.UNREADABLE
    out = capsys.readouterr().out
    assert "private/config.json: entry 1 of \"readers\" has no \"name\"" in out and "Traceback" not in out
    camkit.CONFIG.unlink()
    assert reader_check.main([]) == reader_check.NOTHING_TO_ASK
    assert "No private/config.json" in capsys.readouterr().out and sent == []


def test_ask_checks_serializes_same_url_runs_distinct_concurrently_and_honours_load_timeout(monkeypatch, tmp_path):
    """Readers sharing an endpoint URL run sequentially during ask_checks, distinct URLs still run concurrently, and
    optional load_timeout expands default CHECK_TIMEOUT without overriding explicit short timeouts."""
    import time

    monkeypatch.setattr(camkit, "CONFIG", tmp_path / "config.json")
    vlm.forget()
    active, max_same, timeouts = {}, 0, []
    lock = threading.Lock()
    both_started = threading.Barrier(2, timeout=2.0)

    class Probe:
        def __init__(self, name="", url="", timeout=None, **_):
            self.name, self.url, self.timeout, self.served = name, url, timeout, None

        def answer(self, image, prompt, waits=None):
            nonlocal max_same
            timeouts.append((self.name, self.timeout))
            with lock:
                cur = active[self.url] = active.get(self.url, 0) + 1
                max_same = max(max_same, cur)
            if self.url.endswith(":8001/v1") or self.url.endswith(":8005/v1"):
                both_started.wait() if self.name in ("a1", "other") else time.sleep(0.02)
            with lock:
                active[self.url] -= 1
            return {"text": "MENU 42"}

    monkeypatch.setattr(vlm, "Reader", Probe)
    cfgs = [{**local("a1", 8001), "load_timeout": 180}, local("a2", 8001), local("other", 8005)]
    got = vlm.ask_checks(cfgs, b"png")
    assert all(c.ok for c in got) and max_same == 1
    assert ("a1", 180.0) in timeouts and ("a2", vlm.CHECK_TIMEOUT) in timeouts
    timeouts.clear()
    both_started.reset()
    vlm.ask_checks([cfgs[0]], b"png", timeout=0.2)
    assert timeouts == [("a1", 0.2)]


def test_same_url_readers_never_stand_in_for_each_other(world, monkeypatch):
    """verdict() and stand_in() skip candidates that share an endpoint URL with the failed reader."""
    write, _ = world
    same = [local("vllm", 8001, "qwen"), local("glm", 8001, "glm")]
    write(same, roles={"second": "vllm", "third": "glm"})
    checks = [vlm.Check("vllm", "openai-compatible", "qwen", False, ("second",), asked=True, error="timed out"),
              vlm.Check("glm", "openai-compatible", "glm", False, ("third",), asked=True, ok=True, said="MENU 42")]
    stand_ins, why = vlm.verdict(checks)
    assert stand_ins == {} and "did not answer" in why

    pinged = []
    monkeypatch.setattr(vlm.Reader, "ping", lambda self: pinged.append(self.name))
    assert vlm.stand_in("second", same[0]) is None and pinged == []


def test_make_reader_shares_slots_and_reader_served_is_thread_local(tmp_path, monkeypatch):
    """make_reader shares _SLOTS per (url, model, parallel) until forget(), Reader.served is thread-local, cache hits
    clear served, and ask_role does not reset _DOWN on unusable answers."""
    import numpy as np
    from PIL import Image

    monkeypatch.setattr(vlm, "CACHE", tmp_path / "cache")
    monkeypatch.setattr(camkit, "CONFIG", tmp_path / "config.json")
    vlm.forget()
    cfg = {**local("vllm", 8001, "m"), "parallel": 2}
    r1, r2 = vlm.make_reader(cfg), vlm.make_reader(cfg)
    assert r1.slots is r2.slots
    r3 = vlm.make_reader({**local("vllm2", 8001, "other"), "parallel": 2})
    assert r3.slots is not r1.slots

    buf = io.BytesIO()
    Image.fromarray(np.full((8, 8, 3), 80, np.uint8)).save(buf, format="PNG")
    png = buf.getvalue()
    vlm.keep(vlm.cache_key(png, "p", "m"), {"ok": True})
    r1.served = "stale-model"
    assert r1.ask(png, "p") == {"ok": True} and r1.served is None

    def worker():
        r1.served = "worker-model"

    th = threading.Thread(target=worker)
    th.start()
    th.join()
    assert r1.served is None

    vlm.forget()
    assert vlm.make_reader(cfg).slots is not r1.slots

    camkit.CONFIG.write_text(json.dumps({"readers": [cfg]}), encoding="utf-8")
    replies = iter([{"_error": "refused"}, {"_unparsed": "oops"}])
    monkeypatch.setattr(vlm, "Reader", lambda **kw: type("FakeUnusable", (), {
        "name": kw["name"], "model": kw["model"], "served": None,
        "ask": lambda self, img, pr: next(replies),
    })())
    assert vlm.ask_role("second", png, "p", 5) == {"_error": "refused"}
    assert not vlm.reader_down("second")
    assert vlm.ask_role("second", png, "p", 5) == {"_unparsed": "oops"}
    assert vlm.reader_down("second")
    with pytest.raises(vlm.ReaderDown):
        vlm.ask_role("second", png, "p", 5)
    vlm.forget()


def test_claude_reader_load_timeout_kwarg_and_ask_named_reader_caches_answered_model(tmp_path, monkeypatch):
    """ClaudeReader accepts extra config kwargs like load_timeout, and ask_named_reader caches under answered_model."""
    from camkit.claude_reader import ClaudeReader

    c = ClaudeReader("c", load_timeout=60)
    assert c.name == "c"

    sent = []
    monkeypatch.setattr(urllib.request, "urlopen", server({8001: ({"text": "MENU"}, "actual-served-v2")}, sent))
    img = base64.b64decode("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=")
    cache = tmp_path / "cache"
    cfg = local("r", 8001, "requested-v1")
    ans = vlm.ask_named_reader(cfg, img, "What is lit?", cache)
    assert ans == {"text": "MENU"}
    assert vlm.cached(vlm.cache_key(img, "What is lit?", "actual-served-v2"), cache) == {"text": "MENU"}
    assert vlm.cached(vlm.cache_key(img, "What is lit?", "requested-v1"), cache) is None
