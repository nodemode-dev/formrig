import json
import math

import pytest

from rb03_helpers import capture, feed, glb_bytes, lines, load, mesh_gltf, write_mesh

TALL = [(-0.2, 0.0, -0.1), (0.2, 0.0, 0.1), (0.0, 1.8, 0.0), (0.1, 0.9, 0.05)]
WIDE = [(-0.9, 0.0, -0.1), (0.9, 0.0, 0.1), (0.0, 1.8, 0.0)]


def boot(monkeypatch, messages=()):
    out = capture(monkeypatch)
    feed(monkeypatch, list(messages))
    module = load("rb03_stub_adapter", "stub/adapter.py")
    return module, out


@pytest.fixture
def stub(monkeypatch):
    module, out = boot(monkeypatch)
    module.cancel.clear()
    out.truncate(0)
    out.seek(0)
    return module


def test_the_stub_answers_describe_probe_and_unknown_ops_until_input_ends(monkeypatch):
    _, out = boot(monkeypatch, [{"op": "describe"}, "not json", {"op": "probe"}, {"op": "jump"}])
    answers = lines(out)
    assert answers[0]["id"] == "stub" and answers[0]["task"] == "skeleton+skin"
    assert set(answers[0]["options"]["properties"]) == {"pose", "weights", "delay"}
    assert answers[1] == {"available": True, "device": "cpu", "reasons": [], "vram_gb": None}
    assert answers[2] == {"error": "unknown op jump"}
    assert len(answers) == 3


def test_load_refuses_a_file_that_is_not_binary_gltf(stub, tmp_path):
    path = tmp_path / "m.glb"
    path.write_bytes(b"solid ascii stl")
    with pytest.raises(ValueError, match="not a binary glTF"):
        stub.load(str(path))
    path.write_bytes(b"glTF" + b"\0" * 8)
    with pytest.raises(ValueError, match="no JSON chunk"):
        stub.load(str(path))


def test_bounds_apply_the_node_transform_but_ignore_it_for_skinned_nodes(stub):
    gltf, _ = mesh_gltf(TALL, {"translation": [10, 0, 0], "scale": [2, 2, 2]})
    lo, hi = stub.bounds(gltf)
    assert lo == pytest.approx([9.6, 0.0, -0.2], abs=1e-6)
    assert hi == pytest.approx([10.4, 3.6, 0.2], abs=1e-6)
    gltf, _ = mesh_gltf(TALL, {"translation": [10, 0, 0], "skin": 0})
    lo, hi = stub.bounds(gltf)
    assert lo == pytest.approx([-0.2, 0.0, -0.1], abs=1e-6)


def test_bounds_follow_the_parent_chain_and_a_quarter_turn(stub):
    gltf, _ = mesh_gltf(TALL)
    s = math.sqrt(0.5)
    gltf["nodes"] = [{"children": [1], "translation": [0, 5, 0]}, {"mesh": 0, "rotation": [0, 0, s, s]}]
    lo, hi = stub.bounds(gltf)
    assert lo == pytest.approx([-1.8, 4.8, -0.1], abs=1e-6)
    assert hi == pytest.approx([0.0, 5.2, 0.1], abs=1e-6)


def test_bounds_refuse_a_mesh_without_position_limits(stub):
    gltf, _ = mesh_gltf(TALL)
    del gltf["accessors"][0]["min"]
    with pytest.raises(ValueError, match="no positions"):
        stub.bounds(gltf)


def test_a_looping_node_hierarchy_is_refused(stub):
    with pytest.raises(ValueError, match="node loop"):
        stub.worlds({"nodes": [{"children": [1]}, {"children": [0]}]})


def check_tree(joints):
    names = [j["name"] for j in joints]
    assert len(names) == len(set(names)) == 22
    roots = [j for j in joints if j["parent"] is None]
    assert [r["name"] for r in roots] == ["hips"]
    assert all(j["parent"] in names for j in joints if j["parent"])


def test_the_skeleton_is_a_single_rooted_mirrored_humanoid(stub):
    joints = stub.skeleton([-0.2, 0.0, -0.1], [0.2, 1.8, 0.1], "auto")
    check_tree(joints)
    by = {j["name"]: j["position"] for j in joints}
    for part in ("Shoulder", "UpperArm", "LowerArm", "Hand", "UpperLeg", "Foot"):
        left, right = by["left" + part], by["right" + part]
        assert left[0] == pytest.approx(-right[0], abs=1e-6)
        assert left[1] == pytest.approx(right[1], abs=1e-6)
    assert by["head"][1] > by["neck"][1] > by["hips"][1] > by["leftFoot"][1]
    assert by["hips"][1] == pytest.approx(0.53 * 1.8, abs=1e-6)


def test_auto_pose_picks_a_t_pose_for_wide_meshes_and_an_a_pose_for_narrow_ones(stub):
    wide = {j["name"]: j["position"] for j in stub.skeleton([-0.9, 0, 0], [0.9, 1.8, 0], "auto")}
    narrow = {j["name"]: j["position"] for j in stub.skeleton([-0.2, 0, 0], [0.2, 1.8, 0], "auto")}
    forced = {j["name"]: j["position"] for j in stub.skeleton([-0.2, 0, 0], [0.2, 1.8, 0], "t")}
    assert wide["leftHand"][1] == pytest.approx(wide["leftUpperArm"][1])
    assert forced["leftHand"][1] == pytest.approx(forced["leftUpperArm"][1])
    assert narrow["leftHand"][1] < narrow["leftUpperArm"][1] - 0.3
    a_pose = {j["name"]: j["position"] for j in stub.skeleton([-0.9, 0, 0], [0.9, 1.8, 0], "a")}
    assert a_pose["leftHand"][1] < a_pose["leftUpperArm"][1]


def test_a_flat_mesh_gives_a_skeleton_without_dividing_by_zero(stub):
    joints = stub.skeleton([-1, 2, 0], [1, 2, 0], "auto")
    check_tree(joints)
    assert all(j["position"][1] == 2 for j in joints)


def test_near_measures_the_distance_to_a_clamped_segment(stub):
    assert stub.near([0, 1, 0], [0, 0, 0], [2, 0, 0]) == pytest.approx(1.0)
    assert stub.near([-3, 4, 0], [0, 0, 0], [2, 0, 0]) == pytest.approx(5.0)
    assert stub.near([5, 0, 0], [0, 0, 0], [2, 0, 0]) == pytest.approx(3.0)
    assert stub.near([1, 1, 0], [1, 0, 0], [1, 0, 0]) == pytest.approx(1.0)


def test_segments_link_each_child_and_extend_the_leaves(stub):
    joints = [
        {"name": "a", "parent": None, "position": [0, 0, 0]},
        {"name": "b", "parent": "a", "position": [0, 2, 0]},
    ]
    assert stub.segments(joints) == [([0, 0, 0], [0, 2, 0], "a"), ([0, 2, 0], [0, 3.0, 0], "b")]


def test_nearest_weights_give_at_most_two_bones_per_vertex_summing_to_one(stub):
    joints = stub.skeleton([-0.2, 0, -0.1], [0.2, 1.8, 0.1], "a")
    by = {j["name"]: j["position"] for j in joints}
    points = [by["head"], by["leftFoot"], [0.0, 1.0, 0.0]]
    rows = stub.weights_for(points, joints, lambda f, s: None)
    for v in range(len(points)):
        mine = [r for r in rows if r[0] == v]
        assert 1 <= len(mine) <= 2
        assert sum(r[2] for r in mine) == pytest.approx(1.0, abs=1e-5)
    head = max((r for r in rows if r[0] == 0), key=lambda r: r[2])
    assert head[1] in ("head", "neck")


def test_first_positions_read_the_vertices_with_the_node_transform(stub):
    gltf, blob = mesh_gltf(TALL, {"translation": [1, 0, 0]})
    points = stub.first_positions(gltf, blob)
    assert [round(p[0], 5) for p in points] == [0.8, 1.2, 1.0, 1.1]
    assert stub.first_positions({"nodes": []}, b"") == []


def test_a_run_emits_progress_and_a_skeleton_without_weights(stub, monkeypatch, tmp_path):
    out = capture(monkeypatch)
    mesh = write_mesh(tmp_path / "m.glb", TALL)
    stub.run({"mesh_glb": str(mesh), "out_dir": str(tmp_path / "o"), "options": {"delay": 0}})
    messages = lines(out)
    progress = [m["progress"] for m in messages if "progress" in m]
    assert progress == sorted(progress) and progress[0] == 0.0 and progress[-1] < 1
    result = messages[-1]["result"]
    assert result["weights"] is None and len(result["joints"]) == 22
    assert "1.800" in result["notes"][0]


def test_a_run_with_nearest_weights_writes_a_weights_file(stub, monkeypatch, tmp_path):
    out = capture(monkeypatch)
    mesh = write_mesh(tmp_path / "m.glb", TALL)
    stub.run({"mesh_glb": str(mesh), "out_dir": str(tmp_path / "o"), "options": {"delay": 0, "weights": "nearest"}})
    result = lines(out)[-1]["result"]
    assert result["weights"] == {"format": "json_rows", "path": str(tmp_path / "o" / "weights.json")}
    data = json.loads((tmp_path / "o" / "weights.json").read_text())
    assert data["mesh"] == 0 and data["vertices"] == len(TALL)
    names = {j["name"] for j in result["joints"]}
    assert {r[1] for r in data["rows"]} <= names
    assert {r[0] for r in data["rows"]} == set(range(len(TALL)))


def test_a_cancelled_run_stops_with_the_stop_signal(stub, monkeypatch, tmp_path):
    capture(monkeypatch)
    mesh = write_mesh(tmp_path / "m.glb", TALL)
    stub.cancel.set()
    with pytest.raises(stub.Stop):
        stub.run({"mesh_glb": str(mesh), "out_dir": str(tmp_path / "o"), "options": {"delay": 0}})


def test_a_run_on_a_broken_file_raises_before_any_result(stub, monkeypatch, tmp_path):
    out = capture(monkeypatch)
    bad = tmp_path / "bad.glb"
    bad.write_bytes(glb_bytes({"nodes": []}))
    with pytest.raises(ValueError, match="no positions"):
        stub.run({"mesh_glb": str(bad), "out_dir": str(tmp_path / "o"), "options": {"delay": 0}})
    assert not any("result" in m for m in lines(out))
