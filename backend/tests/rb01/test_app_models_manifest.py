import json

import pytest

from app.models import manifest as mf


def _raw(**over):
    raw = {"id": "demo", "kind": "local", "task": "skeleton", "categories": ["humanoid"]}
    raw.update(over)
    return raw


def test_clean_fills_defaults_for_a_minimal_manifest():
    out = mf.clean(_raw(), "demo", False)
    assert out["id"] == "demo" and out["name"] == "demo"
    assert out["kind"] == "local" and out["task"] == "skeleton"
    assert out["weights"] == [] and out["requirements"] == [] and out["source_builds"] == []
    assert out["device"] == {"cuda_min_vram_gb": 0.0, "mps": False, "cpu": False}
    assert out["code"] == {"repo": None, "commit": None, "licence_spdx": "", "licence_url": ""}
    assert out["python"] is None and out["options"] is None
    assert not mf.needs_consent(out)


@pytest.mark.parametrize("adapter_id", ["Demo", "1demo", "byo", "jobs", "", "de-mo"])
def test_clean_refuses_bad_or_reserved_ids(adapter_id):
    with pytest.raises(ValueError, match="id must match"):
        mf.clean(_raw(id=adapter_id), adapter_id, False)


def test_clean_refuses_an_id_longer_than_32_characters():
    with pytest.raises(ValueError):
        mf.clean(_raw(id="a" * 33), "a" * 33, False)


def test_clean_refuses_an_id_that_differs_from_its_folder():
    with pytest.raises(ValueError, match="does not match its folder other"):
        mf.clean(_raw(), "other", False)


def test_clean_refuses_non_objects():
    with pytest.raises(ValueError, match="object"):
        mf.clean(["demo"], "demo", False)


@pytest.mark.parametrize(("field", "value", "message"), [("kind", "remote", "kind"), ("task", "pose", "task"), ("categories", ["robot"], "categories"), ("categories", [], "categories")])
def test_clean_refuses_unknown_kinds_tasks_and_categories(field, value, message):
    with pytest.raises(ValueError, match=message):
        mf.clean(_raw(**{field: value}), "demo", False)


def test_clean_forces_byo_kind_for_byo_folders():
    assert mf.clean(_raw(kind="cloud"), "demo", True)["kind"] == "byo"
    with pytest.raises(ValueError, match="kind"):
        mf.clean(_raw(kind=""), "demo", False)


def test_clean_keeps_only_known_categories():
    assert mf.clean(_raw(categories=["robot", "any", "quadruped"]), "demo", False)["categories"] == ["any", "quadruped"]


def test_clean_trims_and_limits_text():
    out = mf.clean(_raw(name="  " + "n" * 200 + "  ", description="d" * 1000), "demo", False)
    assert out["name"] == "n" * 80
    assert out["description"] == "d" * 600


def test_clean_normalises_weights_entries():
    out = mf.clean(
        _raw(weights=[{"url": "https://host/files/model.ckpt?token=1", "size_mb": "12.5", "sha256": 5}, {"name": "no url"}, "string", {"url": "https://host/w", "name": "named"}]),
        "demo",
        False,
    )
    assert out["weights"][0] == {"url": "https://host/files/model.ckpt?token=1", "sha256": None, "size_mb": 12.5, "licence_spdx": "", "licence_url": "", "name": "model.ckpt"}
    assert out["weights"][1]["name"] == "named"
    assert len(out["weights"]) == 2
    assert mf.needs_consent(out)


def test_clean_keeps_licence_notes_with_a_known_severity_and_text():
    notes = [
        {"severity": "warn", "finding": "non commercial", "cite": "https://x"},
        {"severity": "fatal", "text": "dropped"},
        {"severity": "info"},
        {"severity": "conflict", "text": "clash"},
        "loose",
    ]
    out = mf.clean(_raw(licence_notes=notes), "demo", False)
    assert out["licence_notes"] == [{"severity": "warn", "text": "non commercial", "source": "https://x"}, {"severity": "conflict", "text": "clash", "source": ""}]


def test_clean_reads_device_needs_and_filters_lists():
    out = mf.clean(_raw(device={"cuda_min_vram_gb": "8", "mps": 1}, requirements=["torch==2.1", "  ", 3], cites=["a", 1], options={"k": 1}), "demo", False)
    assert out["device"] == {"cuda_min_vram_gb": 8.0, "mps": True, "cpu": False}
    assert out["requirements"] == ["torch==2.1"]
    assert out["cites"] == ["a"]
    assert out["options"] == {"k": 1}
    assert mf.needs_consent(out)


@pytest.mark.parametrize(
    "over",
    [
        {"categories": 3},
        {"categories": {"humanoid": 1}},
        {"weights": 3},
        {"weights": "w.bin"},
        {"licence_notes": 3},
        {"requirements": 3},
        {"cites": 3},
        {"weights": [{"url": "https://host/w", "size_mb": [1]}]},
        {"device": {"cuda_min_vram_gb": [8]}},
    ],
)
def test_clean_refuses_fields_of_the_wrong_shape_with_a_value_error(over):
    with pytest.raises(ValueError):
        mf.clean(_raw(**over), "demo", False)


def test_clean_treats_empty_or_missing_lists_as_empty():
    out = mf.clean(_raw(weights=None, licence_notes={}, requirements="", cites=0), "demo", False)
    assert out["weights"] == [] and out["licence_notes"] == [] and out["requirements"] == [] and out["cites"] == []


def test_discover_skips_a_manifest_with_a_wrong_shaped_field_and_keeps_the_rest(roots):
    builtin, byo = roots
    _adapter(builtin, "alpha", _raw(id="alpha"))
    _adapter(builtin, "beta", _raw(id="beta", categories=7))
    _adapter(byo, "gamma", _raw(id="gamma", licence_notes=1))
    _adapter(byo, "delta", _raw(id="delta", weights=[{"url": "https://host/w", "size_mb": {"a": 1}}]))
    found, skipped = mf.discover()
    assert sorted(found) == ["alpha"]
    assert sorted(s["id"] for s in skipped) == ["beta", "delta", "gamma"]


def test_source_builds_need_pinned_requirements():
    reqs = ["Torch_Scatter==2.1.2", "numpy>=1.0", "-e git+https://x#egg=pinned==1", "plain==1.0"]
    assert mf.source_builds_of(["torch-scatter", "plain", "plain"], reqs) == ["torch-scatter", "plain"]
    assert mf.source_builds_of(None, reqs) == []
    with pytest.raises(ValueError, match="numpy"):
        mf.source_builds_of(["numpy"], reqs)
    with pytest.raises(ValueError, match="pinned"):
        mf.source_builds_of(["pinned"], reqs)


@pytest.mark.parametrize("raw", ["torch", ["-bad"], [1], ["p"] * (mf.MAX_SOURCE_BUILDS + 1)])
def test_source_builds_refuse_malformed_lists(raw):
    with pytest.raises(ValueError, match="at most"):
        mf.source_builds_of(raw, ["p==1"])


def test_normal_folds_separators_and_case():
    assert mf.normal("Torch__Scatter.ext-x") == "torch-scatter-ext-x"


def test_model_dir_refuses_traversal(data_dir):
    assert mf.model_dir("demo") == data_dir / "models" / "demo"
    for bad in ("../x", "demo/..", "Demo", ""):
        with pytest.raises(ValueError):
            mf.model_dir(bad)


def _adapter(root, folder, manifest=None, script=True):
    path = root / folder
    path.mkdir(parents=True)
    if manifest is not None:
        (path / "manifest.json").write_text(json.dumps(manifest) if not isinstance(manifest, str) else manifest)
    if script:
        (path / "adapter.py").write_text("")
    return path


@pytest.fixture
def roots(tmp_path, data_dir, monkeypatch):
    builtin = tmp_path / "builtin"
    builtin.mkdir()
    monkeypatch.setattr(mf, "builtin_root", lambda: builtin)
    byo = data_dir / "models" / "byo"
    byo.mkdir(parents=True)
    return builtin, byo


def test_discover_finds_builtin_and_byo_adapters_and_skips_the_broken(roots):
    builtin, byo = roots
    _adapter(builtin, "alpha", _raw(id="alpha"))
    _adapter(builtin, "_hidden", _raw(id="hidden"))
    _adapter(builtin, ".dot", _raw(id="dot"))
    _adapter(builtin, "byo", _raw(id="byo"))
    _adapter(builtin, "noscript", _raw(id="noscript"), script=False)
    _adapter(builtin, "badjson", "{not json")
    _adapter(builtin, "nomanifest")
    _adapter(byo, "mine", _raw(id="mine", kind="cloud"))
    _adapter(byo, "alpha", _raw(id="alpha"))
    found, skipped = mf.discover()
    assert sorted(found) == ["alpha", "mine"]
    assert found["alpha"].builtin and found["alpha"].kind == "local"
    assert not found["mine"].builtin and found["mine"].kind == "byo"
    assert found["mine"].script == byo / "mine" / "adapter.py"
    reasons = {s["id"]: s["error"] for s in skipped}
    assert set(reasons) == {"noscript", "badjson", "alpha"}
    assert "adapter.py is missing" in reasons["noscript"]
    assert "already taken" in reasons["alpha"]


def test_get_returns_known_adapters_and_refuses_bad_ids(roots):
    builtin, _ = roots
    _adapter(builtin, "alpha", _raw(id="alpha"))
    assert mf.get("alpha").id == "alpha"
    assert mf.get("beta") is None
    assert mf.get("../alpha") is None


def test_recipes_are_read_as_byo_and_bad_ones_are_skipped(roots):
    builtin, _ = roots
    recipes = builtin / "byo" / "recipes"
    _adapter(recipes, "good", _raw(id="good", kind="local"))
    _adapter(recipes, "wrong", _raw(id="other"))
    _adapter(recipes, "noscript", _raw(id="noscript"), script=False)
    found = mf.recipes()
    assert [a.id for a in found] == ["good"]
    assert found[0].kind == "byo" and not found[0].builtin


def test_discover_with_no_folders_finds_nothing(tmp_path, data_dir, monkeypatch):
    monkeypatch.setattr(mf, "builtin_root", lambda: tmp_path / "absent")
    assert mf.discover() == ({}, [])
    assert mf.recipes() == []
