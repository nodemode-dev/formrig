import math
import struct

import pytest
from rb01_helpers import glb_bytes, rigged_gltf, write_glb

from app.models import glbread


def _close(a, b):
    return all(math.isclose(x, y, abs_tol=1e-9) for x, y in zip(a, b, strict=True))


def test_load_splits_the_json_and_binary_chunks(tmp_path):
    gltf, blob = rigged_gltf()
    data, binary = glbread.load(write_glb(tmp_path / "a.glb", gltf, blob))
    assert data["nodes"][0]["name"] == "root"
    assert binary[: len(blob)] == blob


@pytest.mark.parametrize("data", [b"", b"glTF", b"GLTF" + b"\x00" * 20, b"x" * 40])
def test_load_refuses_files_that_are_not_binary_gltf(tmp_path, data):
    (tmp_path / "a.glb").write_bytes(data)
    with pytest.raises(glbread.GlbError, match="not a binary"):
        glbread.load(tmp_path / "a.glb")


def test_load_refuses_a_file_without_a_json_chunk(tmp_path):
    blob = b"\x00" * 8
    data = b"glTF" + struct.pack("<II", 2, 28) + struct.pack("<II", 8, 0x004E4942) + blob
    (tmp_path / "a.glb").write_bytes(data)
    with pytest.raises(glbread.GlbError, match="no JSON"):
        glbread.load(tmp_path / "a.glb")


def test_load_keeps_only_the_first_binary_chunk(tmp_path):
    first = glb_bytes({"asset": {}}, b"ABCD")
    extra = struct.pack("<II", 4, 0x004E4942) + b"WXYZ"
    (tmp_path / "a.glb").write_bytes(first + extra)
    assert glbread.load(tmp_path / "a.glb")[1] == b"ABCD"


def test_local_matrix_defaults_to_identity():
    assert glbread.local_matrix({}) == glbread.IDENTITY


def test_local_matrix_uses_an_explicit_matrix():
    m = list(range(16))
    assert glbread.local_matrix({"matrix": m}) == [float(x) for x in m]


def test_local_matrix_composes_rotation_scale_and_translation():
    half = math.sqrt(0.5)
    m = glbread.local_matrix({"rotation": [0, 0, half, half], "scale": [2, 3, 4], "translation": [5, 6, 7]})
    x_axis, y_axis, z_axis, t = m[0:3], m[4:7], m[8:11], m[12:15]
    assert _close(x_axis, [0, 2, 0])
    assert _close(y_axis, [-3, 0, 0])
    assert _close(z_axis, [0, 0, 4])
    assert t == [5, 6, 7]


def test_multiply_by_identity_changes_nothing():
    m = glbread.local_matrix({"translation": [1, 2, 3], "rotation": [0.5, 0.5, 0.5, 0.5]})
    assert _close(glbread.multiply(glbread.IDENTITY, m), m)
    assert _close(glbread.multiply(m, glbread.IDENTITY), m)


def test_multiply_composes_translations():
    a = glbread.local_matrix({"translation": [1, 0, 0]})
    b = glbread.local_matrix({"translation": [0, 2, 0]})
    assert glbread.multiply(a, b)[12:15] == [1, 2, 0]


def test_world_matrices_chain_parent_transforms():
    gltf = {"nodes": [{"children": [1], "rotation": [0, 0, math.sqrt(0.5), math.sqrt(0.5)]}, {"translation": [1, 0, 0]}]}
    world = glbread.world_matrices(gltf)
    assert _close(world[1][12:15], [0, 1, 0])


def test_world_matrices_refuse_a_looping_hierarchy():
    with pytest.raises(glbread.GlbError, match="loops"):
        glbread.world_matrices({"nodes": [{"children": [1]}, {"children": [0]}]})


def test_parents_of_maps_children_to_parents():
    assert glbread.parents_of({"nodes": [{"children": [1, 2]}, {"children": [3]}, {}, {}]}) == {1: 0, 2: 0, 3: 1}
    assert glbread.parents_of({}) == {}


def _accessor_gltf(acc, view=None):
    return {"accessors": [acc], "bufferViews": [view or {"buffer": 0}]}


def test_read_accessor_reads_floats_with_offsets_and_stride():
    blob = b"\xff" * 4 + struct.pack("<6f", 1, 2, 9, 3, 4, 9)
    gltf = _accessor_gltf({"bufferView": 0, "byteOffset": 4, "componentType": 5126, "count": 2, "type": "VEC2"}, {"buffer": 0, "byteStride": 12})
    assert glbread.read_accessor(gltf, blob, 0) == [(1.0, 2.0), (3.0, 4.0)]


def test_read_accessor_scales_normalised_integers():
    gltf = _accessor_gltf({"bufferView": 0, "componentType": 5121, "count": 1, "type": "VEC4", "normalized": True})
    row = glbread.read_accessor(gltf, bytes([255, 0, 51, 128]), 0)[0]
    assert _close(row, [1.0, 0.0, 0.2, 128 / 255])
    gltf = _accessor_gltf({"bufferView": 0, "componentType": 5120, "count": 1, "type": "VEC2", "normalized": True})
    assert glbread.read_accessor(gltf, struct.pack("<2b", -128, 127), 0)[0] == (-1.0, 1.0)


def test_read_accessor_leaves_integers_raw_unless_normalised():
    gltf = _accessor_gltf({"bufferView": 0, "componentType": 5123, "count": 2, "type": "SCALAR"})
    assert glbread.read_accessor(gltf, struct.pack("<2H", 7, 65535), 0) == [(7,), (65535,)]


def test_read_accessor_without_a_view_gives_zeros():
    assert glbread.read_accessor({"accessors": [{"componentType": 5126, "count": 2, "type": "VEC3"}]}, b"", 0) == [(0, 0, 0), (0, 0, 0)]


def test_read_accessor_refuses_sparse_accessors():
    with pytest.raises(glbread.GlbError, match="sparse"):
        glbread.read_accessor({"accessors": [{"sparse": {}, "componentType": 5126, "count": 1, "type": "SCALAR"}]}, b"", 0)


def test_read_rig_names_joints_resolves_parents_and_positions(tmp_path):
    gltf, blob = rigged_gltf()
    rig = glbread.read_rig(write_glb(tmp_path / "a.glb", gltf, blob))
    assert [(j["name"], j["parent"]) for j in rig["joints"]] == [("root", None), ("bone", "root"), ("bone_2", "bone")]
    assert _close(rig["joints"][0]["position"], [0, 1, 0])
    assert _close(rig["joints"][1]["position"], [1, 2, 0])
    assert _close(rig["joints"][2]["position"], [1, 2, 2])


def test_read_rig_reads_nonzero_weights_by_joint_name(tmp_path):
    gltf, blob = rigged_gltf()
    rig = glbread.read_rig(write_glb(tmp_path / "a.glb", gltf, blob))
    assert rig["weights"] == {"mesh": 0, "vertices": 2, "rows": [[0, "root", 0.75], [0, "bone", 0.25], [1, "bone_2", 1.0]]}


def test_read_rig_names_unnamed_joints_by_position(tmp_path):
    gltf, blob = rigged_gltf()
    del gltf["nodes"][0]["name"]
    del gltf["nodes"][2]["name"]
    rig = glbread.read_rig(write_glb(tmp_path / "a.glb", gltf, blob))
    assert [j["name"] for j in rig["joints"]] == ["joint_0", "joint_1", "bone"]


def test_read_rig_without_weight_attributes_has_no_weights(tmp_path):
    gltf, blob = rigged_gltf()
    gltf["meshes"][0]["primitives"][0]["attributes"] = {"POSITION": 2}
    assert glbread.read_rig(write_glb(tmp_path / "a.glb", gltf, blob))["weights"] is None


@pytest.mark.parametrize("skins", [None, [], [{"joints": []}]])
def test_read_rig_refuses_files_without_a_skin(tmp_path, skins):
    gltf, blob = rigged_gltf()
    gltf["skins"] = skins
    with pytest.raises(glbread.GlbError, match="no skin"):
        glbread.read_rig(write_glb(tmp_path / "a.glb", gltf, blob))


def test_bounds_ignore_transforms_of_skinned_meshes(tmp_path):
    gltf, blob = rigged_gltf()
    gltf["nodes"][4]["translation"] = [100, 100, 100]
    assert glbread.bounds(write_glb(tmp_path / "a.glb", gltf, blob)) == ([0, 0, 0], [1, 1, 1])


def test_bounds_apply_world_transforms_of_static_meshes(tmp_path):
    gltf, blob = rigged_gltf()
    gltf["nodes"][4] = {"mesh": 0, "translation": [10, 0, 0], "scale": [2, 2, 2]}
    lo, hi = glbread.bounds(write_glb(tmp_path / "a.glb", gltf, blob))
    assert _close(lo, [10, 0, 0])
    assert _close(hi, [12, 2, 2])


def test_bounds_are_none_without_mesh_extents(tmp_path):
    gltf, blob = rigged_gltf()
    del gltf["accessors"][2]["min"]
    assert glbread.bounds(write_glb(tmp_path / "a.glb", gltf, blob)) is None
    assert glbread.bounds(write_glb(tmp_path / "b.glb", {"nodes": [{}]})) is None
