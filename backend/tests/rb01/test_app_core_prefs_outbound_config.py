import json
import urllib.request

import pytest

from app.core import config, outbound, prefs


def test_prefs_default_to_local_only(data_dir):
    assert prefs.load() == {"local_only": True}
    assert outbound.local_only()


def test_prefs_update_round_trips_through_the_data_folder(data_dir):
    assert prefs.update({"local_only": False}) == {"local_only": False}
    assert json.loads((data_dir / "preferences.json").read_text()) == {"local_only": False}
    assert prefs.load()["local_only"] is False
    assert not (data_dir / "preferences.json.tmp").exists()


@pytest.mark.parametrize("value", [0, 1, "false", [], {}])
def test_prefs_refuse_values_of_the_wrong_type(data_dir, value):
    with pytest.raises(ValueError, match="local_only"):
        prefs.update({"local_only": value})
    assert not (data_dir / "preferences.json").exists()


def test_prefs_refuse_unknown_keys_and_name_them(data_dir):
    with pytest.raises(ValueError, match="unknown preference beta, zeta"):
        prefs.update({"zeta": 1, "beta": True})


@pytest.mark.parametrize("text", ["not json", "[1, 2]", "null", ""])
def test_prefs_fall_back_to_defaults_for_unreadable_files(data_dir, text):
    (data_dir / "preferences.json").write_text(text)
    assert prefs.load() == {"local_only": True}


def test_prefs_load_returns_an_independent_copy(data_dir):
    first = prefs.load()
    first["local_only"] = False
    assert prefs.load()["local_only"] is True
    assert prefs.DEFAULTS == {"local_only": True}


def test_outbound_require_refuses_while_local_only_is_on(data_dir):
    with pytest.raises(outbound.LocalOnlyError) as caught:
        outbound.require("fetch a model")
    assert caught.value.purpose == "fetch a model"
    assert "fetch a model" in str(caught.value)


def test_outbound_urlopen_never_reaches_the_network_while_local_only(data_dir, monkeypatch):
    calls = []
    monkeypatch.setattr(urllib.request, "urlopen", lambda *a, **k: calls.append((a, k)))
    with pytest.raises(outbound.LocalOnlyError):
        outbound.urlopen(urllib.request.Request("http://example.invalid/"), "read a list")
    assert calls == []


def test_outbound_urlopen_passes_the_request_and_timeout_when_allowed(data_dir, monkeypatch):
    prefs.update({"local_only": False})
    calls = []
    monkeypatch.setattr(urllib.request, "urlopen", lambda request, timeout: calls.append((request, timeout)) or "response")
    request = urllib.request.Request("http://example.invalid/")
    assert outbound.urlopen(request, "read a list", 7) == "response"
    assert calls == [(request, 7)]
    outbound.require("anything")


def test_outbound_state_reports_both_modes(data_dir):
    on = outbound.state()
    prefs.update({"local_only": False})
    off = outbound.state()
    assert on["local_only"] is True and off["local_only"] is False
    assert on["reason"] != off["reason"]


def test_outbound_treats_a_cleared_preference_as_local_only(data_dir):
    prefs.update({"local_only": None})
    assert outbound.local_only()


@pytest.mark.parametrize(("raw", "expected"), [("", 8270), ("9000", 9000), (" 9001 ", 9001), ("0", 8270), ("-5", 8270), ("abc", 8270)])
def test_config_engine_port_reads_only_positive_numbers(monkeypatch, raw, expected):
    monkeypatch.setenv("FORMRIG_PORT", raw)
    assert config.engine_port() == expected
    assert config.engine_url() == f"http://127.0.0.1:{expected}"


def test_config_cors_origins_split_and_trim_the_variable(monkeypatch):
    monkeypatch.setenv("FORMRIG_CORS_ORIGINS", " http://a:1 , ,http://b:2,")
    assert config.cors_origins() == ["http://a:1", "http://b:2"]


def test_config_cors_origins_default_to_the_frontend_port(monkeypatch):
    monkeypatch.delenv("FORMRIG_CORS_ORIGINS", raising=False)
    port = config.FRONTEND_PORT
    assert config.cors_origins() == [f"http://localhost:{port}", f"http://127.0.0.1:{port}"]


def test_config_window_origins_cover_preview_engine_and_desktop(monkeypatch):
    monkeypatch.setenv("FORMRIG_PORT", "9300")
    origins = config.window_origins()
    assert f"http://localhost:{config.FRONTEND_PORT + 2}" in origins
    assert "http://127.0.0.1:9300" in origins
    assert "tauri://localhost" in origins


def test_config_data_dir_creates_the_configured_folder(tmp_path, monkeypatch):
    target = tmp_path / "a" / "b"
    monkeypatch.setenv("FORMRIG_DATA_DIR", f"  {target}  ")
    assert config.data_dir() == target
    assert target.is_dir()
    assert config.data_dir_source() == "env"


def test_config_dist_dir_needs_an_index_file(tmp_path, monkeypatch):
    monkeypatch.setenv("FORMRIG_DIST", str(tmp_path))
    assert config.dist_dir() is None
    (tmp_path / "index.html").write_text("<html></html>")
    assert config.dist_dir() == tmp_path


@pytest.mark.parametrize(("raw", "expected"), [("1", True), ("0", False), ("true", False), ("", False)])
def test_config_is_desktop_only_for_exactly_one(monkeypatch, raw, expected):
    monkeypatch.setenv("FORMRIG_DESKTOP", raw)
    assert config.is_desktop() is expected


def test_config_window_token_needs_the_minimum_length(monkeypatch):
    monkeypatch.setattr(config, "_TOKEN", "x" * config.TOKEN_MIN)
    assert config.window_token() == "x" * config.TOKEN_MIN
    assert not config.window_token_rejected()
    monkeypatch.setattr(config, "_TOKEN", "x" * (config.TOKEN_MIN - 1))
    assert config.window_token() is None
    assert config.window_token_rejected()
