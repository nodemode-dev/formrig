import asyncio
import json
import os
from types import SimpleNamespace

import pytest

from app.services import engine, events, recent

CATALOGUE = {"commands": [
    {"name": "doc.summary", "id": "doc_summary", "annotations": {"readOnlyHint": True}},
    {"name": "mesh.move", "id": "mesh_move", "annotations": {}},
    {"name": "file.open", "id": "file_open", "annotations": {}},
]}


class Core:
    def __init__(self):
        self.count = 0
        self.calls = []

    def epoch(self):
        return self.count

    def dispatch(self, name, args):
        self.calls.append((name, json.loads(args)))
        if name == "fail":
            return json.dumps({"ok": False})
        if name != "noop":
            self.count += 1
        return json.dumps({"ok": True, "result": name})

    def glb(self):
        return [1, 2, 3]

    def weight_counts(self):
        return (4, 5)

    def weights(self, joint):
        return bytearray([joint])


@pytest.fixture
def native(monkeypatch, data_dir):
    core = Core()
    module = SimpleNamespace(catalogue=lambda: json.dumps(CATALOGUE), version=lambda: "9.9.9")
    monkeypatch.setattr(engine, "frg_engine", module)
    monkeypatch.setattr(engine, "_engine", core)
    monkeypatch.setattr(engine, "_epoch", 0)
    monkeypatch.setattr(engine, "_read_only", None)
    published = []
    monkeypatch.setattr(engine.events, "publish", lambda kind, **p: published.append((kind, p)))
    return SimpleNamespace(core=core, published=published)


def test_without_the_native_module_calls_say_it_is_not_built(monkeypatch):
    monkeypatch.setattr(engine, "_engine", None)
    monkeypatch.setattr(engine, "frg_engine", None)
    assert engine.available() is False
    assert engine.status() == {"native": False, "version": None, "form3d": None, "commands": []}
    with pytest.raises(engine.EngineUnavailable) as e:
        engine.dispatch("doc.summary", {})
    assert str(e.value) == engine.UNAVAILABLE
    with pytest.raises(engine.EngineUnavailable):
        engine.glb()


def test_status_lists_the_command_names(native):
    out = engine.status()
    assert out["native"] is True and out["commands"] == ["doc.summary", "mesh.move", "file.open"]


def test_a_changing_command_bumps_the_epoch_and_announces_it(native):
    assert engine.dispatch("mesh.move", {"x": 1}) == {"ok": True, "result": "mesh.move"}
    assert engine.epoch() == 1
    assert native.published == [("engine.changed", {"epoch": 1, "name": "mesh.move"})]
    assert native.core.calls == [("mesh.move", {"x": 1})]


def test_a_read_only_command_by_name_or_id_never_bumps_the_epoch(native):
    engine.dispatch("doc.summary", None)
    engine.dispatch("doc_summary", {})
    assert engine.epoch() == 0 and native.published == []
    assert native.core.calls[0] == ("doc.summary", {})


def test_no_change_and_a_failure_leave_the_epoch_alone(native):
    engine.dispatch("noop", {})
    engine.dispatch("fail", {})
    assert engine.epoch() == 0


def test_notify_false_bumps_quietly(native):
    engine.dispatch("mesh.move", {}, notify=False)
    assert engine.epoch() == 1 and native.published == []


def test_opening_a_file_notes_it_as_recent(native, data_dir, tmp_path):
    model = tmp_path / "hero.frig"
    model.write_text("x")
    engine.dispatch("file.open", {"path": str(model)})
    engine.dispatch("mesh.move", {"path": str(tmp_path / "other.glb")})
    assert [i["path"] for i in recent.listing()] == [str(model.resolve())]


def test_binary_reads_carry_the_epoch(native):
    engine.dispatch("mesh.move", {})
    assert engine.glb() == (1, bytes([1, 2, 3]))
    assert engine.weights(7) == (1, [4, 5], b"\x07")


def test_recent_moves_a_reopened_file_to_the_front_without_duplicates(data_dir, tmp_path):
    a, b = tmp_path / "a.glb", tmp_path / "b.FRIG"
    a.write_text("x")
    b.write_text("x")
    recent.note(str(a))
    recent.note(str(b))
    recent.note(str(a))
    items = recent.listing()
    assert [i["name"] for i in items] == ["a.glb", "b.FRIG"]
    assert [i["kind"] for i in items] == ["model", "project"]


def test_recent_keeps_at_most_the_limit(data_dir, tmp_path):
    for n in range(recent.LIMIT + 5):
        f = tmp_path / f"m{n}.glb"
        f.write_text("x")
        recent.note(str(f))
    items = recent.listing()
    assert len(items) == recent.LIMIT
    assert items[0]["name"] == f"m{recent.LIMIT + 4}.glb"


def test_recent_forgets_files_that_were_removed(data_dir, tmp_path):
    f = tmp_path / "gone.glb"
    f.write_text("x")
    recent.note(str(f))
    os.remove(f)
    assert recent.listing() == []
    assert json.loads((data_dir / "recent.json").read_text()) == []


@pytest.mark.parametrize("content", ["not json", "{}", '[{"path": 1, "time": 2}, {"path": "x"}, 5]'])
def test_recent_ignores_a_damaged_store(data_dir, content):
    (data_dir / "recent.json").write_text(content)
    assert recent.listing() == []


def test_recent_route_needs_the_window_key(anon_client, client, data_dir, tmp_path):
    f = tmp_path / "a.frig"
    f.write_text("x")
    recent.note(str(f))
    assert anon_client.get("/api/recent").status_code == 403
    assert client.get("/api/recent").json()["items"][0]["kind"] == "project"


def test_events_are_numbered_and_kept_for_late_readers():
    events.publish("one", a=1)
    events.publish("two", b={"x"})
    last = [json.loads(m) for m in events.recent()[-2:]]
    assert [m["type"] for m in last] == ["one", "two"]
    assert last[1]["seq"] == last[0]["seq"] + 1
    assert last[1]["b"] == "{'x'}"


def test_events_reach_subscribers_on_the_bound_loop(monkeypatch):
    async def scenario():
        monkeypatch.setattr(events, "_loop", asyncio.get_running_loop())
        q = events.subscribe()
        try:
            events.publish("ping", n=1)
            got = json.loads(q.get_nowait())
            events.unsubscribe(q)
            events.publish("ping", n=2)
            return got, q.qsize()
        finally:
            events.unsubscribe(q)

    got, left = asyncio.run(scenario())
    assert got["type"] == "ping" and got["n"] == 1 and left == 0


def test_a_full_subscriber_queue_drops_new_messages(monkeypatch):
    async def scenario():
        monkeypatch.setattr(events, "_loop", asyncio.get_running_loop())
        q = events.subscribe()
        try:
            for _ in range(2000):
                q.put_nowait("x")
            events.publish("over")
            return q.qsize()
        finally:
            events.unsubscribe(q)

    assert asyncio.run(scenario()) == 2000


def test_publishing_without_a_loop_only_keeps_the_message(monkeypatch):
    monkeypatch.setattr(events, "_loop", None)
    events.publish("quiet", k=3)
    assert json.loads(events.recent()[-1])["type"] == "quiet"


def test_system_routes_report_the_engine_and_data_folder(client, data_dir, monkeypatch):
    monkeypatch.setattr(engine, "frg_engine", None)
    monkeypatch.setattr(engine, "_engine", None)
    health = client.get("/api/health").json()
    assert health["ok"] is True and health["data"] == str(data_dir)
    assert health["engine"] == {"native": False, "version": None, "form3d": None}
    assert client.get("/api/version").json()["version"] == health["version"]
    caps = client.get("/api/capabilities").json()
    assert caps["dataDirSource"] == "env" and caps["native"] is False
