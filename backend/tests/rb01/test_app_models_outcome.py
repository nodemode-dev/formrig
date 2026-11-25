import json
import struct

import pytest
from rb01_helpers import f4, names_npy, npy_bytes, rigged_gltf, write_glb, write_npz

from app.models import outcome


def _joints():
    return [{"name": "hip", "position": [0, 1, 0]}, {"name": "knee", "parent": "hip", "position": [0, 0.5, 0.1]}]


def test_normalise_keeps_valid_joints_and_inline_weights(tmp_path):
    result = {"joints": _joints(), "weights": {"rows": [[0, "hip", 1], [1, "knee", 0.5]], "vertices": 2, "mesh": 3}, "notes": ["a", 2]}
    out = outcome.normalise(result, tmp_path)
    assert out["joints"] == [{"name": "hip", "parent": None, "position": [0.0, 1.0, 0.0]}, {"name": "knee", "parent": "hip", "position": [0.0, 0.5, 0.1]}]
    assert all(isinstance(x, float) for x in out["joints"][0]["position"])
    assert out["weights"] == {"mesh": 3, "rows": [[0, "hip", 1.0], [1, "knee", 0.5]], "vertices": 2}
    assert out["notes"] == ["a", "2"]
    assert out["warnings"] == []


def test_normalise_turns_a_single_note_into_a_list(tmp_path):
    assert outcome.normalise({"joints": _joints(), "notes": "one"}, tmp_path)["notes"] == ["one"]
    assert outcome.normalise({"joints": _joints(), "notes": ""}, tmp_path)["notes"] == []


def test_normalise_drops_bad_weight_rows_and_warns_when_none_remain(tmp_path):
    rows = [[0, "hip", 0], [0, "hip", -1], [0, "hip", float("nan")], [0, "hip", float("inf")], ["0", "hip", 1], [0, 1, 1], [0, "hip"], "row", [1.5, "hip", 1]]
    out = outcome.normalise({"joints": _joints(), "weights": {"rows": rows}}, tmp_path)
    assert out["weights"] is None
    assert len(out["warnings"]) == 1


def test_normalise_keeps_only_good_rows_from_a_mixed_list(tmp_path):
    rows = [[0, "hip", 0.4], [0, "hip", 0], (2, "knee", 1)]
    out = outcome.normalise({"joints": _joints(), "weights": {"rows": rows, "mesh": "x"}}, tmp_path)
    assert out["weights"]["rows"] == [[0, "hip", 0.4], [2, "knee", 1.0]]
    assert out["weights"]["mesh"] == 0


@pytest.mark.parametrize(
    ("joints", "message"),
    [
        ([], "no joints"),
        (None, "neither joints"),
        ("hip", "no joints"),
        ([{"name": "", "position": [0, 0, 0]}], "unique"),
        ([{"name": "a", "position": [0, 0, 0]}, {"name": "a", "position": [0, 0, 0]}], "unique"),
        ([{"name": "a", "position": [0, 0]}], "valid position"),
        ([{"name": "a", "position": [0, 0, float("nan")]}], "valid position"),
        ([{"name": "a", "position": [0, "1", 0]}], "valid position"),
        ([{"name": "a", "position": (0, 0, 0)}], "valid position"),
        ([{"name": "a", "parent": 3, "position": [0, 0, 0]}], "bad parent"),
        ([{"name": "a", "parent": "ghost", "position": [0, 0, 0]}], "unknown parent ghost"),
        (["hip"], "unique"),
        ([{"name": "a", "position": [0, 0, 0]}, 7], "unique"),
    ],
)
def test_normalise_refuses_invalid_joints(tmp_path, joints, message):
    with pytest.raises(outcome.OutcomeError, match=message):
        outcome.normalise({"joints": joints}, tmp_path)


def test_normalise_refuses_too_many_joints(tmp_path):
    many = [{"name": f"j{i}", "position": [0, 0, 0]} for i in range(outcome.MAX_JOINTS + 1)]
    with pytest.raises(outcome.OutcomeError, match="too many joints"):
        outcome.normalise({"joints": many}, tmp_path)
    assert len(outcome.normalise({"joints": many[:-1]}, tmp_path)["joints"]) == outcome.MAX_JOINTS


def test_normalise_accepts_a_parent_listed_after_its_child(tmp_path):
    joints = [{"name": "child", "parent": "root", "position": [0, 0, 0]}, {"name": "root", "position": [0, 0, 0]}]
    assert outcome.normalise({"joints": joints}, tmp_path)["joints"][0]["parent"] == "root"


@pytest.mark.parametrize("result", [None, [], "x", {}, {"notes": ["only notes"]}])
def test_normalise_refuses_results_without_joints_or_skeleton(tmp_path, result):
    with pytest.raises(outcome.OutcomeError):
        outcome.normalise(result, tmp_path)


def test_normalise_reads_weights_from_a_json_file_inside_the_output(tmp_path):
    (tmp_path / "w.json").write_text(json.dumps({"rows": [[0, "hip", 1]], "vertices": 1}))
    out = outcome.normalise({"joints": _joints(), "weights": {"path": str(tmp_path / "w.json")}}, tmp_path)
    assert out["weights"]["rows"] == [[0, "hip", 1.0]]
    out = outcome.normalise({"joints": _joints(), "weights": str(tmp_path / "w.json")}, tmp_path)
    assert out["weights"]["vertices"] == 1


def test_normalise_refuses_weight_files_outside_the_output_folder(tmp_path):
    root = tmp_path / "out"
    root.mkdir()
    (tmp_path / "w.json").write_text(json.dumps({"rows": [[0, "hip", 1]]}))
    with pytest.raises(outcome.OutcomeError, match="outside"):
        outcome.normalise({"joints": _joints(), "weights": str(tmp_path / "w.json")}, root)
    with pytest.raises(outcome.OutcomeError, match="outside"):
        outcome.normalise({"joints": _joints(), "weights": str(root / ".." / "w.json")}, root)


def test_normalise_refuses_missing_or_empty_weight_paths(tmp_path):
    with pytest.raises(outcome.OutcomeError, match="does not exist"):
        outcome.normalise({"joints": _joints(), "weights": str(tmp_path / "gone.json")}, tmp_path)
    with pytest.raises(outcome.OutcomeError, match="empty path"):
        outcome.normalise({"joints": _joints(), "weights": {"path": ""}}, tmp_path)
    with pytest.raises(outcome.OutcomeError, match="empty path"):
        outcome.normalise({"joints": _joints(), "weights": 5}, tmp_path)
    with pytest.raises(outcome.OutcomeError, match="does not exist"):
        outcome.normalise({"joints": _joints(), "weights": str(tmp_path)}, tmp_path)


def test_normalise_refuses_a_weights_file_without_rows(tmp_path):
    (tmp_path / "w.json").write_text(json.dumps({"vertices": 3}))
    with pytest.raises(outcome.OutcomeError, match="no rows"):
        outcome.normalise({"joints": _joints(), "weights": str(tmp_path / "w.json")}, tmp_path)


@pytest.mark.parametrize(("body", "message"), [("[[0, \"hip\", 1]]", "no rows"), ("\"rows\"", "no rows"), ("{not json", "not valid JSON"), (b"\xff\xfe\x00", "not valid JSON")])
def test_normalise_refuses_a_weights_file_that_is_not_a_json_object(tmp_path, body, message):
    path = tmp_path / "w.json"
    path.write_bytes(body) if isinstance(body, bytes) else path.write_text(body)
    with pytest.raises(outcome.OutcomeError, match=message):
        outcome.normalise({"joints": _joints(), "weights": str(path)}, tmp_path)


def test_normalise_reads_npz_weights_above_the_threshold(tmp_path):
    weights = npy_bytes("<f4", (3, 2), f4([1.0, 0.0, 0.00005, 0.6, 0.3, 0.7]))
    write_npz(tmp_path / "w.npz", {"weights.npy": weights, "joint_names.npy": names_npy(["hip", "knee"])})
    out = outcome.normalise({"joints": _joints(), "weights": str(tmp_path / "w.npz")}, tmp_path)
    assert out["weights"]["vertices"] == 3
    rows = [[v, n, round(w, 5)] for v, n, w in out["weights"]["rows"]]
    assert rows == [[0, "hip", 1.0], [1, "knee", 0.6], [2, "hip", 0.3], [2, "knee", 0.7]]


def test_normalise_reads_float64_npz_members_named_without_extension(tmp_path):
    weights = npy_bytes("<f8", (1, 2), struct.pack("<2d", 0.25, 0.75))
    write_npz(tmp_path / "w.NPZ", {"weights": weights, "joint_names": names_npy(["a", "bb"])})
    joints = [{"name": "a", "position": [0, 0, 0]}, {"name": "bb", "position": [0, 0, 0]}]
    out = outcome.normalise({"joints": joints, "weights": str(tmp_path / "w.NPZ")}, tmp_path)
    assert out["weights"]["rows"] == [[0, "a", 0.25], [0, "bb", 0.75]]


@pytest.mark.parametrize(
    ("members", "message"),
    [
        ({"weights.npy": npy_bytes("<f4", (1, 1), f4([1.0]))}, "joint_names"),
        ({"weights.npy": npy_bytes("<f4", (1, 3), f4([1.0, 0, 0])), "joint_names.npy": names_npy(["a", "b"])}, "matching"),
        ({"weights.npy": npy_bytes("<f4", (2,), f4([1.0, 0])), "joint_names.npy": names_npy(["a", "b"])}, "matching"),
        ({"weights.npy": npy_bytes("<i4", (1, 1), b"\x01\x00\x00\x00"), "joint_names.npy": names_npy(["a"])}, "not supported"),
        ({"weights.npy": npy_bytes("<f4", (1, 1), f4([1.0]), fortran=True), "joint_names.npy": names_npy(["a"])}, "fortran"),
        ({"weights.npy": b"PK not npy at all", "joint_names.npy": names_npy(["a"])}, "not an npy"),
    ],
)
def test_normalise_refuses_malformed_npz(tmp_path, members, message):
    write_npz(tmp_path / "w.npz", members)
    with pytest.raises(outcome.OutcomeError, match=message):
        outcome.normalise({"joints": [{"name": "a", "position": [0, 0, 0]}], "weights": str(tmp_path / "w.npz")}, tmp_path)


def test_normalise_reads_joints_and_weights_from_a_rigged_glb(tmp_path):
    gltf, blob = rigged_gltf()
    path = write_glb(tmp_path / "rig.glb", gltf, blob)
    out = outcome.normalise({"skeleton": {"path": str(path)}}, tmp_path)
    assert [j["name"] for j in out["joints"]] == ["root", "bone", "bone_2"]
    assert len(out["weights"]["rows"]) == 3


def test_normalise_prefers_explicit_weights_over_the_glb_ones(tmp_path):
    gltf, blob = rigged_gltf()
    path = write_glb(tmp_path / "rig.glb", gltf, blob)
    out = outcome.normalise({"skeleton": str(path), "weights": {"rows": [[9, "root", 1]]}}, tmp_path)
    assert out["weights"]["rows"] == [[9, "root", 1.0]]


def test_normalise_turns_unreadable_skeleton_files_into_outcome_errors(tmp_path):
    (tmp_path / "bad.glb").write_bytes(b"not a glb file at all")
    with pytest.raises(outcome.OutcomeError, match="could not be read"):
        outcome.normalise({"skeleton": str(tmp_path / "bad.glb")}, tmp_path)
    gltf, blob = rigged_gltf()
    gltf.pop("skins")
    write_glb(tmp_path / "noskin.glb", gltf, blob)
    with pytest.raises(outcome.OutcomeError, match="no skin"):
        outcome.normalise({"skeleton": str(tmp_path / "noskin.glb")}, tmp_path)


def test_normalise_refuses_a_skeleton_outside_the_output_folder(tmp_path):
    root = tmp_path / "out"
    root.mkdir()
    gltf, blob = rigged_gltf()
    path = write_glb(tmp_path / "rig.glb", gltf, blob)
    with pytest.raises(outcome.OutcomeError, match="outside"):
        outcome.normalise({"skeleton": str(path)}, root)
