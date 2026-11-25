import sys
import types

from rb04_helpers import load


def test_init_starts_the_watcher_exactly_once(monkeypatch):
    calls = []
    stub = types.ModuleType("formrig_gof")
    stub.start = lambda: calls.append("start")
    monkeypatch.setitem(sys.modules, "formrig_gof", stub)
    load("rb04_init_unreal", "integrations/unreal/Content/Python/init_unreal.py")
    assert calls == ["start"]


def test_init_does_not_stop_the_watcher(monkeypatch):
    calls = []
    stub = types.ModuleType("formrig_gof")
    stub.start = lambda: calls.append("start")
    stub.stop = lambda: calls.append("stop")
    monkeypatch.setitem(sys.modules, "formrig_gof", stub)
    load("rb04_init_unreal2", "integrations/unreal/Content/Python/init_unreal.py")
    assert "stop" not in calls
