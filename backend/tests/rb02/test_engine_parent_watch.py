import json
import os
import sys
import types

import formrig_engine
from app.core import config
from app.services import gof_return


class Exited(Exception):
    pass


def test_engine_tidies_up_before_it_exits_when_the_app_is_gone(monkeypatch):
    order = []
    monkeypatch.setattr(formrig_engine, "parent_alive", lambda pid: False)
    monkeypatch.setitem(sys.modules, "app.main", types.SimpleNamespace(shutdown=lambda: order.append("shutdown")))

    def leave(code):
        order.append(("exit", code))
        raise Exited

    monkeypatch.setattr(formrig_engine.os, "_exit", leave)
    try:
        formrig_engine.wait_for_parent(1234)
    except Exited:
        pass
    assert order == ["shutdown", ("exit", 0)]


def test_engine_still_exits_when_tidying_up_fails(monkeypatch):
    def broken():
        raise RuntimeError("busy")

    monkeypatch.setitem(sys.modules, "app.main", types.SimpleNamespace(shutdown=broken))
    formrig_engine.tidy()


def test_engine_exits_without_tidying_when_the_service_never_started(monkeypatch):
    monkeypatch.delitem(sys.modules, "app.main", raising=False)
    formrig_engine.tidy()


def test_shutdown_removes_the_engine_file(data_dir, monkeypatch):
    from app import main

    gof_return.publish_engine()
    path = data_dir / "engine.json"
    assert json.loads(path.read_text())["pid"] == os.getpid()
    main.shutdown()
    assert not path.exists()
    assert config.data_dir() == data_dir
