import json
import sys

import pytest

from app import mcp_stdio
from app.core import config


def clips_of(reply):
    return json.loads(reply["result"]["contents"][0]["text"])


@pytest.fixture
def no_override(monkeypatch):
    monkeypatch.delenv("FORMRIG_CLIPS", raising=False)


def bundle(root):
    folder = root / "clips"
    folder.mkdir(parents=True)
    (folder / "walk.bvh").write_text("x")
    (folder / "index.json").write_text(json.dumps([{"file": "walk.bvh", "name": "Walk", "licence": "CC0", "credit": "me"}]))
    return folder


def test_clip_resource_reads_the_clips_bundled_into_a_frozen_engine(tmp_path, monkeypatch, no_override):
    folder = bundle(tmp_path / "meipass")
    monkeypatch.setattr(sys, "_MEIPASS", str(tmp_path / "meipass"), raising=False)
    monkeypatch.setattr(config, "REPO", tmp_path / "nowhere")
    out = clips_of(mcp_stdio.read_resource(1, "formrig://library/clips"))
    assert out == [{"name": "Walk", "path": str((folder / "walk.bvh").resolve()), "licence": "CC0", "credit": "me"}]


def test_clip_resource_matches_the_window_listing(tmp_path, monkeypatch):
    folder = bundle(tmp_path)
    (folder / "index.json").write_text(json.dumps([{"file": "walk.bvh"}, {"file": "../outside.bvh"}, {"file": "missing.bvh"}]))
    (tmp_path / "outside.bvh").write_text("x")
    monkeypatch.setenv("FORMRIG_CLIPS", str(folder))
    out = clips_of(mcp_stdio.read_resource(1, "formrig://library/clips"))
    assert [c["path"] for c in out] == [str((folder / "walk.bvh").resolve())]


def test_clip_resource_survives_a_damaged_index(tmp_path, monkeypatch):
    folder = bundle(tmp_path)
    (folder / "index.json").write_text('{"file": "walk.bvh"}')
    monkeypatch.setenv("FORMRIG_CLIPS", str(folder))
    assert clips_of(mcp_stdio.read_resource(1, "formrig://library/clips")) == []
