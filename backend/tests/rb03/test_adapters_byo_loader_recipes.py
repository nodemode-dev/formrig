import json

import pytest

from rb03_helpers import load


@pytest.fixture
def loader(tmp_path, monkeypatch):
    module = load("rb03_byo_loader_recipes", "byo/loader.py")
    monkeypatch.setattr(module, "RECIPES", tmp_path)
    return module


def recipe(root, name, manifest):
    folder = root / name
    folder.mkdir()
    (folder / "adapter.py").write_text("", encoding="utf-8")
    (folder / "manifest.json").write_text(manifest if isinstance(manifest, str) else json.dumps(manifest), encoding="utf-8")


def test_a_recipe_whose_manifest_is_not_an_object_is_left_out(loader, tmp_path):
    recipe(tmp_path, "list", [1, 2])
    recipe(tmp_path, "number", 5)
    recipe(tmp_path, "good", {"name": "Good", "task": "skeleton"})
    assert [r["id"] for r in loader.recipes()] == ["good"]


def test_licence_notes_that_are_not_a_list_count_as_no_notes(loader, tmp_path):
    recipe(tmp_path, "odd", {"name": "Odd", "licence_notes": 5})
    found = loader.recipes()
    assert found[0]["notes"] == []
    assert found[0]["conflicts"] == []


def test_a_note_that_is_not_an_object_or_has_no_text_is_dropped(loader, tmp_path):
    notes = ["loose", {"severity": "conflict"}, {"severity": "conflict", "text": "non-commercial weights"}, {"severity": "info", "text": "fine"}]
    recipe(tmp_path, "mixed", {"name": "Mixed", "licence_notes": notes})
    found = loader.recipes()[0]
    assert found["conflicts"] == ["non-commercial weights"]
    assert [n["text"] for n in found["notes"]] == ["non-commercial weights", "fine"]


def test_a_manifest_that_is_not_json_is_left_out(loader, tmp_path):
    recipe(tmp_path, "broken", "{not json")
    assert loader.recipes() == []
