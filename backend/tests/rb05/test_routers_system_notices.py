import sys

from app.core import config
from app.routers import system


def test_notices_route_serves_the_repository_file(anon_client):
    response = anon_client.get("/api/notices")
    assert response.status_code == 200
    assert response.headers["content-type"].startswith("text/plain")
    assert response.text == (config.REPO / config.NOTICES_NAME).read_text(encoding="utf-8")


def test_notices_route_answers_404_when_the_build_has_none(anon_client, monkeypatch, tmp_path):
    monkeypatch.setattr(config, "notices_path", lambda: tmp_path / "absent.txt")
    response = anon_client.get("/api/notices")
    assert response.status_code == 404
    assert "not in this build" in response.json()["detail"]


def test_notices_route_refuses_an_oversized_file(anon_client, monkeypatch, tmp_path):
    big = tmp_path / "big.txt"
    big.write_text("x" * 64, encoding="utf-8")
    monkeypatch.setattr(config, "notices_path", lambda: big)
    monkeypatch.setattr(system, "NOTICES_CAP", 32)
    assert anon_client.get("/api/notices").status_code == 500


def test_a_frozen_engine_reads_the_notices_from_its_bundle(monkeypatch, tmp_path):
    monkeypatch.setattr(sys, "frozen", True, raising=False)
    monkeypatch.setattr(sys, "_MEIPASS", str(tmp_path), raising=False)
    assert config.notices_path() == tmp_path / "THIRD-PARTY-NOTICES.txt"
    monkeypatch.setattr(sys, "frozen", False)
    assert config.notices_path() == config.REPO / "THIRD-PARTY-NOTICES.txt"
