import json
from pathlib import Path


class FakeEngine:
    def __init__(self, replies=None):
        self.replies = dict(replies or {})
        self.calls = []
        self.epoch_value = 0

    def dispatch(self, name, args, notify=True):
        self.calls.append((name, args))
        reply = self.replies.get(name, {"ok": True, "result": {}})
        return reply(args) if callable(reply) else reply

    def names(self):
        return [c[0] for c in self.calls]


def install_engine(monkeypatch, replies=None, available=True):
    from app.services import engine

    fake = FakeEngine(replies)
    monkeypatch.setattr(engine, "available", lambda: available)
    monkeypatch.setattr(engine, "dispatch", fake.dispatch)
    monkeypatch.setattr(engine, "epoch", lambda: fake.epoch_value)
    return fake


def write_return(folder: Path, name: str = "Hero", file: str = "hero.fbx", **fields) -> Path:
    folder.mkdir(parents=True, exist_ok=True)
    (folder / file).write_bytes(b"model")
    manifest = folder / f"{name}.frgreturn"
    manifest.write_text(json.dumps({"frgreturn": 1, "file": file, **fields}), encoding="utf-8")
    return manifest
