import json

import pytest

from rb03_helpers import ADAPTERS, capture, load_recipe

RECIPES = ["magicarticulate", "make_it_animatable", "puppeteer", "skintokens", "unirig"]


@pytest.fixture
def model_dir(monkeypatch, tmp_path):
    root = tmp_path / "model"
    monkeypatch.setenv("FRG_MODEL_DIR", str(root))
    monkeypatch.delenv("FRG_MODEL_CODE", raising=False)
    monkeypatch.delenv("FRG_MODEL_WEIGHTS", raising=False)
    return root


@pytest.mark.parametrize("name", RECIPES)
def test_each_recipe_describes_itself_from_its_manifest(name, monkeypatch):
    module, rigio = load_recipe(monkeypatch, name)
    manifest = json.loads((ADAPTERS / "byo" / "recipes" / name / "manifest.json").read_text())
    out = module.describe()
    assert out["id"] == manifest["id"] == name
    assert out["task"] == manifest["task"]
    assert out["options"] is module.OPTIONS
    assert out["version"] == str(rigio.PROTOCOL)
    assert out["note"]


def ready_device(rigio, monkeypatch, modules_missing=()):
    monkeypatch.setattr(rigio, "probe_device", lambda vram, reason, allow_cpu=False: {"available": True, "device": "cuda", "reasons": ["ok"], "vram_gb": 24.0, "asked": vram})
    monkeypatch.setattr(rigio, "missing_modules", lambda names: [n for n in names if n in modules_missing])


@pytest.mark.parametrize("name", RECIPES)
def test_a_recipe_probe_lists_missing_files_and_is_then_unavailable(name, monkeypatch, model_dir):
    module, rigio = load_recipe(monkeypatch, name)
    ready_device(rigio, monkeypatch)
    out = module.probe()
    assert out["available"] is False and out["device"] is None
    assert any(r.startswith("installed files are missing: ") for r in out["reasons"])
    assert out["asked"] == module.MIN_VRAM


@pytest.mark.parametrize("name", RECIPES)
def test_a_recipe_probe_names_missing_python_packages(name, monkeypatch, model_dir):
    module, rigio = load_recipe(monkeypatch, name)
    ready_device(rigio, monkeypatch, modules_missing=("flash_attn", "bpy", "torch_cluster"))
    monkeypatch.setattr(rigio, "missing_files", lambda base, rel: [])
    if name == "make_it_animatable":
        (model_dir / "weights").mkdir(parents=True)
        (model_dir / "weights" / module.TEMPLATE).write_text("fbx")
    out = module.probe()
    assert out["available"] is False and out["device"] is None
    assert [r for r in out["reasons"] if r.startswith("python packages missing")]


@pytest.mark.parametrize("name", RECIPES)
def test_a_recipe_probe_is_available_once_files_and_packages_are_present(name, monkeypatch, model_dir):
    module, rigio = load_recipe(monkeypatch, name)
    ready_device(rigio, monkeypatch)
    monkeypatch.setattr(rigio, "missing_files", lambda base, rel: [])
    if name == "make_it_animatable":
        (model_dir / "weights").mkdir(parents=True)
        (model_dir / "weights" / module.TEMPLATE).write_text("fbx")
    out = module.probe()
    assert out["available"] is True and out["device"] == "cuda"


def test_the_animatable_recipe_explains_the_gated_template_skeleton(monkeypatch, model_dir):
    module, rigio = load_recipe(monkeypatch, "make_it_animatable")
    ready_device(rigio, monkeypatch)
    monkeypatch.setattr(rigio, "missing_files", lambda base, rel: [])
    out = module.probe()
    assert out["available"] is False
    assert any("bones.fbx is missing" in r and str(model_dir / "weights") in r for r in out["reasons"])


def test_the_animatable_recipe_lets_the_device_probe_fall_back_to_the_cpu(monkeypatch, model_dir):
    module, rigio = load_recipe(monkeypatch, "make_it_animatable")
    seen = {}
    monkeypatch.setattr(rigio, "probe_device", lambda vram, reason, allow_cpu=False: seen.setdefault("cpu", allow_cpu) and {"available": False, "device": None, "reasons": [], "vram_gb": None})
    module.probe()
    assert seen["cpu"] is True


def stage_runtime(rigio, monkeypatch, outputs, joints_file_text=None):
    mesh = {"positions": [[0, 0, 0], [1, 0, 0], [0, 1, 0]], "faces": [(0, 1, 2)], "ranges": [(0, 3)]}
    monkeypatch.setattr(rigio, "read_mesh_glb", lambda path: mesh)
    placed = []
    monkeypatch.setattr(rigio, "place", lambda source, target: placed.append((source.name, target)))
    monkeypatch.setattr(rigio, "extract_tarball", lambda archive, target: placed.append((archive.name, target)))
    monkeypatch.setattr(rigio, "link_dir", lambda source, target: placed.append((source.name, target)))
    commands = []

    def fake_run(self, command, cwd, label, env=None, timeout=None):
        commands.append((command, cwd, label))
        for path, text in outputs.get(label, {}).items():
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(text)
        return []

    monkeypatch.setattr(rigio.Job, "run", fake_run)
    return commands, placed


SKELETON_TXT = "joints joint0 0 0 0\njoints joint1 0 1 0\njoints joint2 1 1 0\nroot joint0\nhier joint0 joint1\nhier joint1 joint2\n"


def test_magicarticulate_runs_the_model_and_reads_its_skeleton(monkeypatch, model_dir, tmp_path):
    module, rigio = load_recipe(monkeypatch, "magicarticulate")
    capture(monkeypatch)
    out = tmp_path / "job"
    produced = out / "work" / "out" / "run" / "mesh_pred.txt"
    commands, placed = stage_runtime(rigio, monkeypatch, {"MagicArticulate": {produced: SKELETON_TXT}})
    result = module.run(rigio.Job(out), {"mesh_glb": "m.glb", "options": {"seed": 7, "points": 4096, "marching_cubes": False}})
    assert [j["name"] for j in result["joints"]] == ["joint0", "joint1", "joint2"]
    assert result["joints"][2]["parent"] == "joint1"
    assert "weights" not in result and len(result["notes"]) == 2
    command, cwd, _ = commands[0]
    assert cwd == model_dir / "code"
    assert command[command.index("--seed") + 1] == "7"
    assert command[command.index("--input_pc_num") + 1] == "4096"
    assert "--apply_marching_cubes" not in command
    assert (out / "work" / "mesh.obj").read_text().startswith("v 0 0 0")
    assert ("magicarticulate_hier.pth", model_dir / "code" / module.CKPT) in placed


def test_magicarticulate_reports_a_run_that_wrote_no_skeleton(monkeypatch, model_dir, tmp_path):
    module, rigio = load_recipe(monkeypatch, "magicarticulate")
    capture(monkeypatch)
    commands, _ = stage_runtime(rigio, monkeypatch, {})
    with pytest.raises(rigio.AdapterError, match="no mesh_pred.txt"):
        module.run(rigio.Job(tmp_path / "job"), {"mesh_glb": "m.glb"})
    assert "--apply_marching_cubes" in commands[0][0]


def puppeteer_paths(out):
    pup = out / "work" / "pup"
    return pup / "skel" / "mesh_pred.txt", pup / "skin_results" / "generate" / "mesh_skin.txt"


def test_puppeteer_without_skinning_returns_only_the_skeleton(monkeypatch, model_dir, tmp_path):
    module, rigio = load_recipe(monkeypatch, "puppeteer")
    capture(monkeypatch)
    out = tmp_path / "job"
    skeleton, _ = puppeteer_paths(out)
    commands, placed = stage_runtime(rigio, monkeypatch, {"Puppeteer skeleton stage": {skeleton: SKELETON_TXT}})
    result = module.run(rigio.Job(out), {"mesh_glb": "m.glb", "options": {"skin": False}})
    assert len(result["joints"]) == 3 and "weights" not in result
    assert [c[2] for c in commands] == ["Puppeteer skeleton stage"]
    assert commands[0][1] == model_dir / "code" / "skeleton"
    assert not any(name.startswith("partfield") for name, _ in placed)


def test_puppeteer_skips_skinning_above_the_joint_limit(monkeypatch, model_dir, tmp_path):
    module, rigio = load_recipe(monkeypatch, "puppeteer")
    capture(monkeypatch)
    out = tmp_path / "job"
    skeleton, _ = puppeteer_paths(out)
    text = "".join(f"joints joint{i} 0 {i} 0\n" for i in range(module.MAX_JOINTS + 1)) + "root joint0\n"
    commands, _ = stage_runtime(rigio, monkeypatch, {"Puppeteer skeleton stage": {skeleton: text}})
    result = module.run(rigio.Job(out), {"mesh_glb": "m.glb"})
    assert len(result["joints"]) == module.MAX_JOINTS + 1 and "weights" not in result
    assert str(module.MAX_JOINTS) in result["notes"][0]
    assert len(commands) == 1


def test_puppeteer_with_skinning_writes_normalised_weights(monkeypatch, model_dir, tmp_path):
    module, rigio = load_recipe(monkeypatch, "puppeteer")
    capture(monkeypatch)
    monkeypatch.setattr(module, "free_port", lambda: 29555)
    out = tmp_path / "job"
    skeleton, skin = puppeteer_paths(out)
    skin_text = SKELETON_TXT + "skin 0 joint0 3 joint1 1\nskin 1 joint2 1\nskin 2 ghost 1\n"
    commands, placed = stage_runtime(rigio, monkeypatch, {"Puppeteer skeleton stage": {skeleton: SKELETON_TXT}, "Puppeteer skinning stage": {skin: skin_text}})
    result = module.run(rigio.Job(out), {"mesh_glb": "m.glb", "options": {"seed": 4}})
    data = json.loads((out / "weights.json").read_text())
    assert data == {"mesh": 0, "vertices": 3, "rows": [[0, "joint0", 0.75], [0, "joint1", 0.25], [1, "joint2", 1.0]]}
    assert result["weights"]["path"] == str(out / "weights.json")
    skin_command, cwd, _ = commands[1]
    assert cwd == model_dir / "code" / "skinning"
    assert "--master_port=29555" in skin_command
    assert (out / "work" / "pup" / "skeletons" / "mesh.txt").read_text() == SKELETON_TXT
    assert any(name == "partfield_model_objaverse.ckpt" for name, _ in placed)


def test_puppeteer_reports_a_skinning_stage_without_usable_weights(monkeypatch, model_dir, tmp_path):
    module, rigio = load_recipe(monkeypatch, "puppeteer")
    capture(monkeypatch)
    monkeypatch.setattr(module, "free_port", lambda: 29555)
    out = tmp_path / "job"
    skeleton, skin = puppeteer_paths(out)
    stage_runtime(rigio, monkeypatch, {"Puppeteer skeleton stage": {skeleton: SKELETON_TXT}, "Puppeteer skinning stage": {skin: SKELETON_TXT + "skin 0 ghost 1\n"}})
    with pytest.raises(rigio.AdapterError, match="no usable weights"):
        module.run(rigio.Job(out), {"mesh_glb": "m.glb"})
    assert not (out / "weights.json").exists()
