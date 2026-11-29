import json

import pytest

from app.routers import agent
from app.services import engine


@pytest.fixture
def fake_engine(monkeypatch):
    state = {"dirty": False, "calls": []}

    def dispatch(name, args, notify=True):
        state["calls"].append(name)
        if name == "doc.summary":
            return {"ok": True, "result": {"dirty": state["dirty"]}}
        return {"ok": True, "result": {"name": "other"}}

    monkeypatch.setattr(engine, "available", lambda: True)
    monkeypatch.setattr(engine, "dispatch", dispatch)
    return state


@pytest.fixture
def rig(tmp_path):
    path = tmp_path / "other.frig"
    path.write_bytes(b"x")
    return path


def link(data_dir, on=True):
    (data_dir / "agent_link.json").write_text(json.dumps({"link": on}))


def test_linked_caller_cannot_open_a_project_over_unsaved_work(anon_client, data_dir, fake_engine, rig):
    link(data_dir)
    fake_engine["dirty"] = True
    reply = anon_client.post("/api/agent", json={"command": "load_rig", "path": str(rig)})
    assert reply.status_code == 409
    assert reply.json()["detail"] == agent.UNSAVED
    assert "file.open" not in fake_engine["calls"]


def test_linked_caller_opens_a_project_when_nothing_is_unsaved(anon_client, data_dir, fake_engine, rig):
    link(data_dir)
    reply = anon_client.post("/api/agent", json={"command": "load_rig", "path": str(rig)})
    assert reply.status_code == 200
    assert fake_engine["calls"][-1] == "file.open"


def test_linked_caller_still_imports_a_model_over_unsaved_work(anon_client, data_dir, fake_engine, tmp_path):
    link(data_dir)
    fake_engine["dirty"] = True
    model = tmp_path / "hero.glb"
    model.write_bytes(b"x")
    reply = anon_client.post("/api/agent", json={"command": "load_rig", "path": str(model)})
    assert reply.status_code == 200
    assert fake_engine["calls"][-1] == "file.import"


def test_the_window_opens_a_project_after_its_own_prompt(client, fake_engine, rig):
    fake_engine["dirty"] = True
    reply = client.post("/api/agent", json={"command": "load_rig", "path": str(rig)})
    assert reply.status_code == 200
    assert fake_engine["calls"] == ["file.open"]


def test_without_link_or_window_key_the_route_refuses(anon_client, data_dir, fake_engine, rig):
    link(data_dir, on=False)
    reply = anon_client.post("/api/agent", json={"command": "load_rig", "path": str(rig)})
    assert reply.status_code == 403
    assert fake_engine["calls"] == []
