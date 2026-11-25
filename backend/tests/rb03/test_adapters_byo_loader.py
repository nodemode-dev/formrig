import io
import json

import pytest

from rb03_helpers import ADAPTERS, load


@pytest.fixture
def loader():
    return load("rb03_byo_loader", "byo/loader.py")


def good(folder="tool"):
    return {"id": folder, "task": "skeleton", "categories": ["any"], "command": ["tool", "{mesh}"], "output": "glb"}


def test_a_complete_manifest_passes_validation(loader):
    assert loader.validate(good(), "tool") == []


@pytest.mark.parametrize(
    "change, folder, fragment",
    [
        ({"id": "Bad-Id"}, "tool", "id must match"),
        ({"id": "byo"}, "byo", "id must match"),
        ({"id": "jobs"}, "jobs", "id must match"),
        ({"id": "a" * 33}, "a" * 33, "id must match"),
        ({"id": "other"}, "tool", "must equal its folder name tool"),
        ({"task": "pose"}, "tool", "task must be"),
        ({"categories": ["bird"]}, "tool", "categories must list"),
        ({"categories": "any"}, "tool", "categories must list"),
        ({"command": []}, "tool", "command must be"),
        ({"command": ["tool", 3]}, "tool", "command must be"),
        ({"output": "fbx"}, "tool", "output must be"),
        ({"licence_notes": [{"severity": "fatal", "text": "x"}]}, "tool", "each licence note"),
        ({"licence_notes": [{"severity": "info"}]}, "tool", "each licence note"),
        ({"licence_notes": 5}, "tool", "each licence note"),
        ({"licence_notes": {"severity": "info", "text": "x"}}, "tool", "each licence note"),
        ({"source_builds": ["ok", "bad name"]}, "tool", "source_builds"),
        ({"source_builds": "pkg"}, "tool", "source_builds"),
        ({"code": {"repo": "https://example.invalid/x"}}, "tool", "must not ask FormRig to download"),
        ({"weights": [{"file": "w"}]}, "tool", "must not ask FormRig to download"),
        ({"requirements": ["torch"]}, "tool", "must not ask FormRig to download"),
    ],
)
def test_validation_names_each_broken_field(loader, change, folder, fragment):
    errors = loader.validate({**good(folder), **change}, folder)
    assert len(errors) == 1
    assert fragment in errors[0]


def test_validation_refuses_a_manifest_that_is_not_an_object(loader):
    assert loader.validate(["id"], "tool") == ["manifest.json must hold an object"]


def test_a_recipe_may_omit_its_command_and_ask_for_downloads(loader):
    manifest = {**good(), "weights": [{"file": "w"}], "code": {"repo": "r"}}
    del manifest["command"]
    assert loader.validate(manifest, "tool", recipe=True) == []
    assert len(loader.validate(manifest, "tool")) == 2


def test_byo_root_sits_under_the_data_folder_from_the_environment(loader, monkeypatch, tmp_path):
    monkeypatch.setenv("FORMRIG_DATA_DIR", str(tmp_path))
    assert loader.byo_root() == tmp_path / "models" / "byo"
    assert loader.byo_root(tmp_path / "x") == tmp_path / "x" / "models" / "byo"


def test_init_creates_an_adapter_folder_from_the_template(loader, tmp_path):
    target = loader.init("my_tool", ["run", "{mesh}"], "skin", "json", "My Tool", tmp_path)
    assert target == tmp_path / "models" / "byo" / "my_tool"
    manifest = json.loads((target / "manifest.json").read_text())
    assert manifest["id"] == "my_tool" and manifest["name"] == "My Tool"
    assert manifest["task"] == "skin" and manifest["output"] == "json"
    assert manifest["command"] == ["run", "{mesh}"]
    assert (target / "adapter.py").read_bytes() == (ADAPTERS / "byo" / "adapter.template.py").read_bytes()
    assert loader.validate(manifest, "my_tool") == []


def test_init_keeps_the_template_command_and_uses_the_id_as_name_by_default(loader, tmp_path):
    template = json.loads((ADAPTERS / "byo" / "manifest.template.json").read_text())
    target = loader.init("plain", [], "skeleton", "glb", None, tmp_path)
    manifest = json.loads((target / "manifest.json").read_text())
    assert manifest["name"] == "plain"
    assert manifest["command"] == template["command"]


@pytest.mark.parametrize(
    "adapter_id, task, output",
    [("Bad", "skin", "glb"), ("byo", "skin", "glb"), ("ok", "pose", "glb"), ("ok", "skin", "fbx"), ("../up", "skin", "glb")],
)
def test_init_refuses_bad_ids_tasks_and_outputs(loader, tmp_path, adapter_id, task, output):
    with pytest.raises(ValueError):
        loader.init(adapter_id, [], task, output, None, tmp_path)
    assert not (tmp_path / "models").exists()


def test_init_refuses_an_existing_folder(loader, tmp_path):
    loader.init("dup", [], "skin", "glb", None, tmp_path)
    with pytest.raises(ValueError, match="already exists"):
        loader.init("dup", [], "skin", "glb", None, tmp_path)


def test_check_needs_both_files(loader, tmp_path):
    (tmp_path / "manifest.json").write_text(json.dumps(good(tmp_path.name)))
    result = loader.check(tmp_path)
    assert result["ok"] is False
    assert result["problems"] == ["manifest.json and adapter.py must both exist"]


def test_check_reports_a_manifest_that_is_not_json(loader, tmp_path):
    (tmp_path / "manifest.json").write_text("{nope")
    (tmp_path / "adapter.py").write_text("")
    result = loader.check(tmp_path)
    assert result["ok"] is False and result["problems"][0].startswith("manifest.json cannot be read")


def test_check_skips_the_round_trip_when_the_manifest_is_invalid(loader, monkeypatch, tmp_path):
    folder = tmp_path / "tool"
    folder.mkdir()
    (folder / "manifest.json").write_text(json.dumps({**good(), "task": "x"}))
    (folder / "adapter.py").write_text("")
    monkeypatch.setattr(loader, "round_trip", lambda f: pytest.fail("round trip ran"))
    result = loader.check(folder)
    assert result["ok"] is False and result["probe"] is None


def test_check_merges_round_trip_problems_and_returns_the_probe(loader, monkeypatch, tmp_path):
    folder = tmp_path / "tool"
    folder.mkdir()
    (folder / "manifest.json").write_text(json.dumps(good()))
    (folder / "adapter.py").write_text("")
    monkeypatch.setattr(loader, "round_trip", lambda f: {"describe": {}, "probe": {"available": False, "reasons": []}, "problems": ["slow"]})
    result = loader.check(folder)
    assert result == {"folder": str(folder.resolve()), "ok": False, "problems": ["slow"], "probe": {"available": False, "reasons": []}}


class FakeAdapter:
    def __init__(self, answers):
        self.stdin = io.StringIO()
        self.stdout = io.StringIO("".join(a + "\n" for a in answers))
        self.killed = False

    def wait(self, timeout=None):
        return 0

    def kill(self):
        self.killed = True


def round_trip_with(loader, monkeypatch, tmp_path, answers):
    made = []

    def popen(args, **kwargs):
        made.append((args, kwargs))
        return FakeAdapter(answers)

    monkeypatch.setattr(loader.subprocess, "Popen", popen)
    result = loader.round_trip(tmp_path)
    return result, made


def test_round_trip_asks_describe_then_probe_and_keeps_both_answers(loader, monkeypatch, tmp_path):
    result, made = round_trip_with(loader, monkeypatch, tmp_path, ['{"id": "t"}', '{"available": true, "reasons": []}'])
    assert result == {"describe": {"id": "t"}, "probe": {"available": True, "reasons": []}, "problems": []}
    assert made[0][0][-1] == str(tmp_path / "adapter.py")
    assert made[0][1]["cwd"] == str(tmp_path)


@pytest.mark.parametrize(
    "answers, fragment",
    [
        ([], "closed its output before answering describe"),
        (["not json"], "describe answer is not JSON"),
        (['{"error": "boom"}'], "describe answer is an error"),
        (['{"id": "t"}', "[1]"], "probe answer is an error"),
        (['{"id": "t"}', '{"available": "yes", "reasons": []}'], "boolean available and a list reasons"),
        (['{"id": "t"}', '{"available": true, "reasons": "none"}'], "boolean available and a list reasons"),
    ],
)
def test_round_trip_reports_a_misbehaving_adapter(loader, monkeypatch, tmp_path, answers, fragment):
    result, _ = round_trip_with(loader, monkeypatch, tmp_path, answers)
    assert len(result["problems"]) == 1 and fragment in result["problems"][0]


def test_listing_checks_each_adapter_folder_in_order_and_skips_hidden_ones(loader, monkeypatch, tmp_path):
    root = loader.byo_root(tmp_path)
    assert loader.listing(tmp_path) == []
    for name in ("zeta", "alpha", ".hidden", "_common"):
        (root / name).mkdir(parents=True)
    (root / "loose.txt").write_text("x")
    monkeypatch.setattr(loader, "check", lambda folder: {"folder": folder.name})
    assert loader.listing(tmp_path) == [{"folder": "alpha"}, {"folder": "zeta"}]


def test_recipes_lists_each_shipped_recipe_with_its_conflicts(loader):
    found = loader.recipes()
    ids = [r["id"] for r in found]
    on_disk = sorted(p.name for p in (ADAPTERS / "byo" / "recipes").iterdir() if (p / "manifest.json").is_file())
    assert ids == on_disk and len(ids) >= 1
    for r in found:
        manifest = json.loads((ADAPTERS / "byo" / "recipes" / r["id"] / "manifest.json").read_text())
        assert r["conflicts"] == [n["text"] for n in manifest.get("licence_notes", []) if n["severity"] == "conflict"]
        assert loader.validate(manifest, r["id"], recipe=True) == []


def first_recipe(loader, with_conflicts):
    return next(r for r in loader.recipes() if bool(r["conflicts"]) == with_conflicts)


def test_install_recipe_refuses_unknown_ids_and_missing_consent(loader, tmp_path):
    with pytest.raises(ValueError, match="no recipe named"):
        loader.install_recipe("nothing_here", True, True, base=tmp_path)
    recipe = first_recipe(loader, True)["id"]
    with pytest.raises(PermissionError, match="accept-license"):
        loader.install_recipe(recipe, False, True, base=tmp_path)
    with pytest.raises(PermissionError, match="accept-conflicts"):
        loader.install_recipe(recipe, True, False, base=tmp_path)
    assert not (tmp_path / "models").exists()


def test_install_recipe_copies_the_adapter_and_the_shared_module_and_records_consent(loader, tmp_path):
    recipe = first_recipe(loader, True)
    target = loader.install_recipe(recipe["id"], True, True, base=tmp_path)
    source = ADAPTERS / "byo" / "recipes" / recipe["id"]
    assert (target / "adapter.py").read_bytes() == (source / "adapter.py").read_bytes()
    assert (target.parent / "_common" / "rigio.py").read_bytes() == (ADAPTERS / "_common" / "rigio.py").read_bytes()
    mark = json.loads((target / "recipe.json").read_text())
    assert mark["id"] == recipe["id"] and mark["accepted_license"] is True
    assert mark["accepted_conflicts"] == recipe["conflicts"]
    result = loader.check(target)
    assert result["ok"] is True and result["probe"] is None


def test_install_recipe_refuses_to_overwrite_without_force_and_keeps_other_files(loader, tmp_path):
    recipe = first_recipe(loader, True)["id"]
    target = loader.install_recipe(recipe, True, True, base=tmp_path)
    (target / "weights").mkdir()
    (target / "adapter.py").write_text("changed")
    with pytest.raises(ValueError, match="--force"):
        loader.install_recipe(recipe, True, True, base=tmp_path)
    loader.install_recipe(recipe, True, True, force=True, base=tmp_path)
    assert (target / "weights").is_dir()
    assert (target / "adapter.py").read_text() != "changed"


def test_the_command_line_inits_and_reports_errors_with_exit_codes(loader, tmp_path, capsys):
    assert loader.main(["--data-dir", str(tmp_path), "init", "cli_tool", "--task", "skin", "--command", "tool", "--in", "{mesh}"]) == 0
    manifest = json.loads((tmp_path / "models" / "byo" / "cli_tool" / "manifest.json").read_text())
    assert manifest["command"] == ["tool", "--in", "{mesh}"] and manifest["task"] == "skin"
    assert loader.main(["--data-dir", str(tmp_path), "init", "cli_tool"]) == 2
    assert "already exists" in capsys.readouterr().err


def test_the_command_line_install_needs_consent_and_a_known_recipe(loader, tmp_path, capsys):
    recipe = first_recipe(loader, True)["id"]
    assert loader.main(["--data-dir", str(tmp_path), "install", recipe]) == 3
    assert "not installed" in capsys.readouterr().err
    assert loader.main(["--data-dir", str(tmp_path), "install", "nothing_here", "--accept-license"]) == 2
    assert loader.main(["--data-dir", str(tmp_path), "install", recipe, "--accept-license", "--accept-conflicts"]) == 0
    assert (tmp_path / "models" / "byo" / recipe / "recipe.json").is_file()


def test_the_command_line_list_and_check_exit_with_the_overall_result(loader, monkeypatch, tmp_path, capsys):
    assert loader.main(["--data-dir", str(tmp_path), "list"]) == 0
    assert json.loads(capsys.readouterr().out) == []
    folder = loader.byo_root(tmp_path) / "broken"
    folder.mkdir(parents=True)
    assert loader.main(["--data-dir", str(tmp_path), "list"]) == 1
    capsys.readouterr()
    assert loader.main(["--data-dir", str(tmp_path), "check", "broken"]) == 1
    assert json.loads(capsys.readouterr().out)["ok"] is False
