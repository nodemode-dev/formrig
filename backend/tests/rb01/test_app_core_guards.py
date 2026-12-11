import asyncio
import logging

import pytest

from app.core import config, isolation, local_guard, quiet_log, window_guard


async def _inner(scope, receive, send):
    if scope["type"] == "websocket":
        await send({"type": "websocket.accept"})
        return
    await send({"type": "http.response.start", "status": 200, "headers": [(b"x-inner", b"1")]})
    await send({"type": "http.response.body", "body": b"ok"})


def _run(app, headers: dict, kind: str = "http") -> list[dict]:
    sent: list[dict] = []

    async def receive():
        return {"type": "http.request", "body": b""}

    async def send(message):
        sent.append(message)

    scope = {"type": kind, "headers": [(k.encode("latin-1"), v.encode("latin-1")) for k, v in headers.items()]}
    asyncio.run(app(scope, receive, send))
    return sent


def _guard():
    return local_guard.LocalGuard(_inner, ["http://localhost:5370", "http://127.0.0.1:5370", "tauri://localhost"])


def _status(messages):
    return next(m["status"] for m in messages if m["type"] == "http.response.start")


@pytest.mark.parametrize("host", ["127.0.0.1:8370", "localhost", "LOCALHOST:8370", "[::1]:8370", "::1"])
def test_local_guard_lets_loopback_hosts_without_origin_through(host):
    assert _status(_run(_guard(), {"host": host})) == 200


@pytest.mark.parametrize("host", ["example.com", "localhost.example.com:8370", "10.0.0.2:8370", "", "127.0.0.2"])
def test_local_guard_refuses_hosts_that_are_not_loopback(host):
    messages = _run(_guard(), {"host": host})
    assert _status(messages) == 403
    assert b"own window" in messages[-1]["body"]


def test_local_guard_refuses_cross_site_fetch_without_origin():
    assert _status(_run(_guard(), {"host": "127.0.0.1:8370", "sec-fetch-site": "Cross-Site"})) == 403
    assert _status(_run(_guard(), {"host": "127.0.0.1:8370", "sec-fetch-site": "same-origin"})) == 200


@pytest.mark.parametrize("origin", ["http://localhost:5370", "HTTP://LOCALHOST:5370", "tauri://localhost", "http://127.0.0.1:5370/"])
def test_local_guard_accepts_listed_origins(origin):
    assert _status(_run(_guard(), {"host": "127.0.0.1:8370", "origin": origin})) == 200


@pytest.mark.parametrize("origin", ["http://evil.example", "null", "http://localhost:5371", "https://127.0.0.1:8370", "http://127.0.0.1:notaport"])
def test_local_guard_refuses_unlisted_or_malformed_origins(origin):
    assert _status(_run(_guard(), {"host": "127.0.0.1:8370", "origin": origin})) == 403


def test_local_guard_accepts_an_origin_equal_to_its_own_host():
    assert _status(_run(_guard(), {"host": "127.0.0.1:9123", "origin": "http://127.0.0.1:9123"})) == 200
    assert _status(_run(_guard(), {"host": "127.0.0.1:9123", "origin": "http://127.0.0.1:9124"})) == 403


def test_local_guard_matches_default_ports_to_explicit_ones():
    guard = local_guard.LocalGuard(_inner, ["http://localhost:80"])
    assert _status(_run(guard, {"host": "127.0.0.1:8370", "origin": "http://localhost"})) == 200


def test_local_guard_closes_refused_websockets_with_4403():
    messages = _run(_guard(), {"host": "evil.example"}, kind="websocket")
    assert messages == [{"type": "websocket.close", "code": 4403}]
    assert _run(_guard(), {"host": "127.0.0.1:8370"}, kind="websocket") == [{"type": "websocket.accept"}]


def test_local_guard_passes_lifespan_scopes_untouched():
    seen = []

    async def app(scope, receive, send):
        seen.append(scope["type"])

    asyncio.run(local_guard.LocalGuard(app, [])({"type": "lifespan"}, None, None))
    assert seen == ["lifespan"]


def test_isolation_adds_cross_origin_headers_to_http_responses():
    messages = _run(isolation.CrossOriginIsolation(_inner), {})
    headers = dict(messages[0]["headers"])
    assert headers[b"x-inner"] == b"1"
    assert headers[b"cross-origin-opener-policy"] == b"same-origin"
    assert headers[b"cross-origin-embedder-policy"] == b"require-corp"
    assert headers[b"cross-origin-resource-policy"] == b"same-origin"
    assert messages[1]["body"] == b"ok"


def test_isolation_leaves_websockets_alone():
    assert _run(isolation.CrossOriginIsolation(_inner), {}, kind="websocket") == [{"type": "websocket.accept"}]


@pytest.mark.parametrize(
    ("value", "expected"),
    [
        ("http://LocalHost:5370", "http://localhost:5370"),
        ("http://127.0.0.1:80", "http://127.0.0.1"),
        ("https://example.com:443", "https://example.com"),
        ("https://example.com:80", "https://example.com:80"),
        ("tauri://localhost", "tauri://localhost"),
        ("http://[::1]:8370", "http://[::1]:8370"),
        ("  http://localhost:5370  ", "http://localhost:5370"),
    ],
)
def test_window_exact_normalises_origins(value, expected):
    assert window_guard.exact(value) == expected


@pytest.mark.parametrize("value", ["", "null", "localhost:5370", "http://localhost:5370/", "http://user@localhost", "http://localhost:123456", "1http://x"])
def test_window_exact_rejects_anything_but_a_bare_origin(value):
    assert window_guard.exact(value) is None


def test_window_allowed_hosts_are_loopback_hosts_of_window_origins():
    hosts = window_guard.allowed_hosts()
    port = config.engine_port()
    assert f"127.0.0.1:{port}" in hosts
    assert f"localhost:{port}" in hosts
    assert all(h.split(":")[0] in ("127.0.0.1", "localhost") for h in hosts)


def test_window_allowed_hosts_follow_the_engine_port(monkeypatch):
    monkeypatch.setenv("FORMRIG_PORT", "9911")
    assert "127.0.0.1:9911" in window_guard.allowed_hosts()


def _headers(**extra):
    base = {"host": f"127.0.0.1:{config.engine_port()}"}
    base.update(extra)
    return base


def test_from_window_accepts_the_right_token():
    assert window_guard.from_window(_headers(**{window_guard.WINDOW_HEADER: config.window_token()}))


def test_from_window_refuses_wrong_or_missing_token_even_from_a_window_origin():
    token = config.window_token()
    assert not window_guard.from_window(_headers(**{window_guard.WINDOW_HEADER: token[:-1] + ("0" if token[-1] != "0" else "1")}))
    assert not window_guard.from_window(_headers(origin=f"http://127.0.0.1:{config.engine_port()}"))


def test_from_window_refuses_a_foreign_host_even_with_the_token():
    assert not window_guard.from_window({"host": "evil.example", window_guard.WINDOW_HEADER: config.window_token()})


def test_from_window_refuses_everything_when_the_token_is_too_short(monkeypatch):
    monkeypatch.setattr(config, "_TOKEN", "short")
    assert config.window_token() is None
    assert config.window_token_rejected()
    assert not window_guard.from_window(_headers(**{window_guard.WINDOW_HEADER: "short"}))
    assert not window_guard.from_window(_headers(origin=f"http://127.0.0.1:{config.engine_port()}"))


def test_from_window_without_token_falls_back_to_exact_origin(monkeypatch):
    monkeypatch.setattr(config, "_TOKEN", "")
    assert not config.window_token_rejected()
    port = config.engine_port()
    assert window_guard.from_window(_headers(origin=f"http://127.0.0.1:{port}"))
    assert window_guard.from_window(_headers(origin="tauri://localhost"))
    assert not window_guard.from_window(_headers(origin="http://evil.example"))
    assert not window_guard.from_window(_headers(origin="garbage"))


def test_from_window_without_token_allows_same_origin_reads_only_when_asked(monkeypatch):
    monkeypatch.setattr(config, "_TOKEN", "")
    headers = _headers(**{"sec-fetch-site": "same-origin"})
    assert window_guard.from_window(headers, same_origin_read=True)
    assert not window_guard.from_window(headers)
    assert not window_guard.from_window(_headers(**{"sec-fetch-site": "cross-site"}), same_origin_read=True)


def test_require_window_raises_403_with_the_refusal():
    from fastapi import HTTPException

    class Req:
        headers = {"host": "evil.example"}

    with pytest.raises(HTTPException) as caught:
        window_guard.require_window(Req())
    assert caught.value.status_code == 403
    assert caught.value.detail == window_guard.REFUSAL
    with pytest.raises(HTTPException):
        window_guard.require_window_read(Req())


def _record(status):
    return logging.LogRecord("uvicorn.access", logging.INFO, __file__, 1, '%s - "%s %s HTTP/%s" %d', ("127.0.0.1", "GET", "/", "1.1", status), None)


def test_quiet_log_keeps_failures_and_drops_successes():
    f = quiet_log._FailuresOnly()
    assert not f.filter(_record(200))
    assert not f.filter(_record(399))
    assert f.filter(_record(400))
    assert f.filter(_record(503))
    assert f.filter(logging.LogRecord("x", logging.INFO, __file__, 1, "plain", None, None))


def test_quiet_log_installs_its_filter_once(monkeypatch):
    access = logging.getLogger("uvicorn.access")
    monkeypatch.setattr(access, "filters", [])
    quiet_log.install()
    quiet_log.install()
    assert sum(isinstance(f, quiet_log._FailuresOnly) for f in access.filters) == 1


def test_quiet_log_stays_out_when_the_access_log_is_asked_for(monkeypatch):
    access = logging.getLogger("uvicorn.access")
    monkeypatch.setattr(access, "filters", [])
    monkeypatch.setenv("FORMRIG_ACCESS_LOG", "1")
    quiet_log.install()
    assert access.filters == []
