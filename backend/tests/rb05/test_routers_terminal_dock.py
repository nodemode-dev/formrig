import json
import re
from pathlib import Path

import pytest
from starlette.websockets import WebSocketDisconnect

from app.routers import terminal as router
from app.services import agent_lookup, agent_programs, claude_code, terminal

ADAPTER = Path(__file__).resolve().parents[3] / "frontend" / "src" / "dock-adapter.ts"
PAGE = {"origin": "http://127.0.0.1:8370"}


class FakeProc:
    def __init__(self, session):
        self.session = session
        self.writes = []
        self.sizes = []
        self.ended = False

    def write(self, data):
        self.writes.append(data)
        terminal._send(self.session, f"echo:{data}")

    def setwinsize(self, rows, cols):
        self.sizes.append((rows, cols))
        terminal._send(self.session, f"size:{cols}x{rows}")

    def terminate(self, force=False):
        self.ended = True


@pytest.fixture(autouse=True)
def fake_pty(monkeypatch, data_dir):
    spawned = []

    def spawn(session):
        session.proc = FakeProc(session)
        session.alive = True
        spawned.append(session)

    monkeypatch.setattr(terminal, "PtyProcess", object())
    monkeypatch.setattr(terminal, "_spawn", spawn)
    monkeypatch.setattr(claude_code, "child_env", lambda path=None, extra=None: {"FAKE": "1"})
    monkeypatch.setattr(agent_lookup, "start_argv", lambda argv, env=None, platform=None: list(argv))
    runs = lambda kind, fresh=False: agent_lookup.Found(program=kind, title=kind, path=f"/opt/{kind}", how="path", state="runs", version="1.2.3")
    monkeypatch.setattr(claude_code, "located", runs)
    monkeypatch.setattr(claude_code, "usable", lambda kind: runs(kind))
    monkeypatch.setattr(agent_programs, "claude_signed_in", lambda path: True)
    agent_programs._cache.update({"at": 0.0, "value": None})
    router.TICKETS.clear()
    yield spawned
    for sid in list(terminal.SESSIONS):
        terminal.close(sid)
    router.TICKETS.clear()
    agent_programs._cache.update({"at": 0.0, "value": None})


def adapter_source() -> str:
    return ADAPTER.read_text(encoding="utf-8")


def adapter_list(name: str) -> list[str]:
    found = re.search(rf"const {name}[^=]*= \[([^\]]*)\]", adapter_source())
    assert found is not None
    return re.findall(r"'([a-z]+)'", found.group(1))


def as_adapter_record(body: dict) -> dict:
    assert isinstance(body["id"], str) and body["id"]
    assert isinstance(body["title"], str)
    return {"id": body["id"], "kind": body.get("kind"), "alive": body.get("alive") is not False}


def test_the_adapter_builds_every_path_the_engine_routes():
    source = adapter_source()
    for path in ("'/api/dock'", "'/api/window/ticket'", "'/api/terminal'", "'/api/agent/status'", "'/api/agent/claude/open'",
                 "`/api/agent/${kind}/open`", "`/api/terminal/${encodeURIComponent(id)}/restart`",
                 "`/api/terminal/${encodeURIComponent(id)}`", "`/api/terminal/${encodeURIComponent(id)}/stream`"):
        assert path in source
    routed = {route.path for route in router.router.routes}
    assert routed >= {"/api/dock", "/api/window/ticket", "/api/terminal", "/api/agent/status", "/api/agent/claude/open",
                      "/api/agent/{kind}/open", "/api/terminal/{sid}/restart", "/api/terminal/{sid}", "/api/terminal/{sid}/stream"}


def test_the_engine_offers_exactly_the_tabs_the_adapter_can_show(client):
    said = client.get("/api/dock").json()
    assert said["contract"] == router.CONTRACT
    assert said["pty"] is True
    assert said["tabs"] == adapter_list("OFFERED")


def test_every_agent_kind_the_adapter_opens_by_its_own_route_is_a_known_program():
    kinds = [k for k in adapter_list("OFFERED") if k not in ("shell", "claude")]
    assert kinds and all(k in agent_programs.PROGRAMS for k in kinds)


def test_dock_without_a_pty_offers_no_tabs(client, monkeypatch):
    monkeypatch.setattr(terminal, "PtyProcess", None)
    said = client.get("/api/dock").json()
    assert said["pty"] is False and said["tabs"] == []
    response = client.post("/api/terminal", json={"cols": 80, "rows": 24}, headers=PAGE)
    assert response.status_code == 503
    assert isinstance(response.json()["detail"], str)


def test_a_shell_opens_with_the_body_the_adapter_sends_and_is_listed(client):
    opened = client.post("/api/terminal", json={"cols": 120, "rows": 40}, headers=PAGE)
    assert opened.status_code == 200
    record = as_adapter_record(opened.json())
    assert record["kind"] == "shell" and record["alive"] is True
    session = terminal.get(record["id"])
    assert (session.cols, session.rows) == (120, 40)
    listed = client.get("/api/terminal").json()["terminals"]
    assert [t["id"] for t in listed] == [record["id"]]


def test_out_of_range_sizes_are_clamped_not_refused(client):
    opened = client.post("/api/terminal", json={"cols": 99999, "rows": -5}, headers=PAGE)
    assert opened.status_code == 200
    session = terminal.get(opened.json()["id"])
    assert (session.cols, session.rows) == (500, 4)


def test_claude_opens_with_prompt_and_resume_as_the_adapter_sends_them(client):
    body = {"cols": 90, "rows": 30, "prompt": "build the skeleton (character)", "resume": "abc-123"}
    opened = client.post("/api/agent/claude/open", json=body, headers=PAGE)
    assert opened.status_code == 200
    record = as_adapter_record(opened.json())
    assert record["kind"] == "claude"
    argv = terminal.get(record["id"]).argv
    assert "--resume" in argv and argv[argv.index("--resume") + 1] == "abc-123"
    assert argv[-1] == "build the skeleton (character)"


def test_a_prompt_goes_to_the_running_claude_tab(client):
    first = client.post("/api/agent/claude/open", json={"cols": 90, "rows": 30}, headers=PAGE).json()
    again = client.post("/api/agent/claude/open", json={"cols": 90, "rows": 30, "prompt": "hello"}, headers=PAGE).json()
    assert again["id"] == first["id"]
    assert terminal.get(first["id"]).proc.writes == ["\x1b[200~hello\x1b[201~\r"]


@pytest.mark.parametrize("kind", ["codex", "cursor", "antigravity"])
def test_each_further_agent_opens_with_the_size_body_and_reports_its_kind(client, kind):
    opened = client.post(f"/api/agent/{kind}/open", json={"cols": 100, "rows": 30}, headers=PAGE)
    assert opened.status_code == 200
    record = as_adapter_record(opened.json())
    assert record["kind"] == kind


def test_an_agent_that_is_not_installed_answers_409_for_not_installed(client, monkeypatch):
    missing = lambda kind: agent_lookup.Found(program=kind, title="Codex", state="missing", looked=["/nowhere"])
    monkeypatch.setattr(claude_code, "usable", missing)
    response = client.post("/api/agent/codex/open", json={"cols": 100, "rows": 30}, headers=PAGE)
    assert response.status_code == 409
    assert "Codex" in response.json()["detail"]


def test_an_unknown_agent_kind_is_404(client):
    response = client.post("/api/agent/nothing/open", json={"cols": 100, "rows": 30}, headers=PAGE)
    assert response.status_code == 404


def test_restart_with_an_empty_body_keeps_the_id(client, fake_pty):
    sid = client.post("/api/terminal", json={"cols": 80, "rows": 24}, headers=PAGE).json()["id"]
    old = terminal.get(sid).proc
    restarted = client.post(f"/api/terminal/{sid}/restart", json={}, headers=PAGE)
    assert restarted.status_code == 200
    assert restarted.json()["id"] == sid
    assert old.ended is True and terminal.get(sid).proc is not old


def test_close_is_safe_to_repeat_and_for_a_gone_id(client):
    sid = client.post("/api/terminal", json={"cols": 80, "rows": 24}, headers=PAGE).json()["id"]
    assert client.delete(f"/api/terminal/{sid}", headers=PAGE).json() == {"ok": True}
    assert client.delete(f"/api/terminal/{sid}", headers=PAGE).json() == {"ok": True}
    assert client.get("/api/terminal").json()["terminals"] == []


def test_agent_status_carries_the_fields_the_adapter_reads(client):
    said = client.get("/api/agent/status").json()
    for kind in ("claude", "codex", "cursor", "antigravity"):
        entry = said[kind]
        assert entry["installed"] is True
        assert entry["version"] == "1.2.3"
        assert isinstance(entry["install"], str) and "\n" not in entry["install"]
        assert isinstance(entry["said"], str)
    assert said["claude"]["signedIn"] is True
    assert said["antigravity"]["signedIn"] is None


def stream(browser, sid: str, ticket: str, origin: dict = PAGE):
    return browser.websocket_connect(f"ws://127.0.0.1:8370/api/terminal/{sid}/stream?ticket={ticket}", headers=origin)


def test_the_stream_replays_takes_input_and_resize_frames_and_reports_exit(client, anon_client):
    sid = client.post("/api/terminal", json={"cols": 80, "rows": 24}, headers=PAGE).json()["id"]
    session = terminal.get(sid)
    session.keep("before")
    ticket = client.post("/api/window/ticket", headers=PAGE).json()["ticket"]
    with stream(anon_client, sid, ticket) as ws:
        assert ws.receive_text() == "before"
        ws.send_text(json.dumps({"type": "input", "data": "ls\r"}))
        assert ws.receive_text() == "echo:ls\r"
        ws.send_text(json.dumps({"type": "resize", "cols": 132, "rows": 43}))
        assert ws.receive_text() == "size:132x43"
        ws.send_text("not json")
        ws.send_text(json.dumps({"type": "input", "data": "x"}))
        assert ws.receive_text() == "echo:x"
        session.alive = False
        terminal._send(session, None)
        assert json.loads(ws.receive_bytes().decode()) == {"type": "exit"}
    assert session.proc.writes == ["ls\r", "x"]


def test_an_ended_program_reports_exit_at_once_on_attach(client, anon_client):
    sid = client.post("/api/terminal", json={"cols": 80, "rows": 24}, headers=PAGE).json()["id"]
    terminal.get(sid).alive = False
    ticket = client.post("/api/window/ticket", headers=PAGE).json()["ticket"]
    with stream(anon_client, sid, ticket) as ws:
        assert ws.receive_text() == ""
        assert json.loads(ws.receive_bytes().decode()) == {"type": "exit"}


def test_the_dev_page_origin_and_the_desktop_origin_may_stream(client, anon_client):
    sid = client.post("/api/terminal", json={"cols": 80, "rows": 24}, headers=PAGE).json()["id"]
    terminal.get(sid).keep("x")
    for origin in ("http://localhost:5370", "tauri://localhost"):
        ticket = client.post("/api/window/ticket", headers=PAGE).json()["ticket"]
        with stream(anon_client, sid, ticket, {"origin": origin}) as ws:
            assert ws.receive_text() == "x"


def refused_code(anon_client, sid: str, ticket: str, origin: dict = PAGE) -> int:
    with pytest.raises(WebSocketDisconnect) as refused:
        with stream(anon_client, sid, ticket, origin) as ws:
            ws.receive_text()
    return refused.value.code


def test_a_ticket_is_spent_once(client, anon_client):
    sid = client.post("/api/terminal", json={"cols": 80, "rows": 24}, headers=PAGE).json()["id"]
    terminal.get(sid).keep("x")
    ticket = client.post("/api/window/ticket", headers=PAGE).json()["ticket"]
    with stream(anon_client, sid, ticket) as ws:
        assert ws.receive_text() == "x"
    assert refused_code(anon_client, sid, ticket) == 4403


def test_an_expired_ticket_is_refused(client, anon_client):
    sid = client.post("/api/terminal", json={"cols": 80, "rows": 24}, headers=PAGE).json()["id"]
    ticket = client.post("/api/window/ticket", headers=PAGE).json()["ticket"]
    router.TICKETS[ticket] -= router.TICKET_LIFE + 1
    assert refused_code(anon_client, sid, ticket) == 4403


@pytest.mark.parametrize("ticket", ["", "made-up"])
def test_a_stream_without_a_real_ticket_is_refused(client, anon_client, ticket):
    sid = client.post("/api/terminal", json={"cols": 80, "rows": 24}, headers=PAGE).json()["id"]
    assert refused_code(anon_client, sid, ticket) == 4403


def test_a_stream_from_a_foreign_origin_is_refused_even_with_a_ticket(client, anon_client):
    sid = client.post("/api/terminal", json={"cols": 80, "rows": 24}, headers=PAGE).json()["id"]
    ticket = client.post("/api/window/ticket", headers=PAGE).json()["ticket"]
    assert refused_code(anon_client, sid, ticket, {"origin": "http://evil.example"}) == 4403
    assert ticket in router.TICKETS


def test_a_stream_for_a_gone_terminal_closes_with_4404(client, anon_client):
    ticket = client.post("/api/window/ticket", headers=PAGE).json()["ticket"]
    assert refused_code(anon_client, "nope", ticket) == 4404


@pytest.mark.parametrize("method,path,body", [
    ("GET", "/api/dock", None),
    ("POST", "/api/window/ticket", None),
    ("GET", "/api/terminal", None),
    ("POST", "/api/terminal", {"cols": 80, "rows": 24}),
    ("POST", "/api/agent/claude/open", {"cols": 80, "rows": 24}),
    ("POST", "/api/agent/codex/open", {"cols": 80, "rows": 24}),
    ("POST", "/api/agent/antigravity/open", {"cols": 80, "rows": 24}),
    ("POST", "/api/terminal/abc/restart", {}),
    ("DELETE", "/api/terminal/abc", None),
    ("GET", "/api/agent/status", None),
])
def test_every_dock_request_is_refused_without_the_window_header(anon_client, method, path, body):
    kwargs = {"json": body} if body is not None else {}
    response = anon_client.request(method, path, headers=PAGE, **kwargs)
    assert response.status_code == 403
    assert isinstance(response.json()["detail"], str)
    assert terminal.SESSIONS == {}


def test_a_wrong_window_key_is_refused(anon_client):
    response = anon_client.post("/api/window/ticket", headers={**PAGE, "x-frg-window": "x" * 48})
    assert response.status_code == 403
