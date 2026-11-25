from pathlib import Path

from app.core import config
from app.core.window_guard import REFUSAL


def test_health_names_the_app_and_the_isolated_data_folder(anon_client, data_dir):
    answer = anon_client.get("/api/health")
    assert answer.status_code == 200
    body = answer.json()
    assert body["ok"] is True
    assert body["app"] == "formrig"
    assert body["version"] == config.VERSION
    assert Path(body["data"]) == data_dir
    assert Path(body["data"]) != Path.home() / "Formrig"


def test_a_window_route_answers_the_window_and_refuses_a_caller_without_its_key(client, anon_client):
    assert client.get("/api/recent").status_code == 200
    refused = anon_client.get("/api/recent")
    assert refused.status_code == 403
    assert refused.json()["detail"] == REFUSAL


def test_a_wrong_window_key_is_refused(anon_client, window_headers):
    wrong = {name: "x" * len(value) for name, value in window_headers.items()}
    assert anon_client.get("/api/recent", headers=wrong).status_code == 403


def test_a_request_for_another_host_or_from_another_site_is_refused(client):
    assert client.get("/api/health", headers={"host": "example.test"}).status_code == 403
    assert client.get("/api/health", headers={"origin": "http://example.test"}).status_code == 403
