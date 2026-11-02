import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "_common"))

import numpy as np

import rigio
from rigio import AdapterError

MIN_VRAM = 8.0
CUDA_ONLY = "UniRig uses flash-attn, spconv and torch_scatter CUDA kernels and its task files set accelerator gpu, so it needs an NVIDIA GPU"
SKELETON_CKPT = "experiments/skeleton/articulation-xl_quantization_256/model.ckpt"
SKIN_CKPT = "experiments/skin/articulation-xl/model.ckpt"
SKELETON_TASK = "configs/task/quick_inference_skeleton_articulationxl_ar_256.yaml"
SKIN_TASK = "configs/task/quick_inference_unirig_skin.yaml"
MAX_FIT_ERROR = 0.05
OPTIONS = {
    "type": "object",
    "properties": {
        "skin": {"type": "boolean", "default": True, "title": "Predict skinning weights"},
        "seed": {"type": "integer", "default": 12345, "title": "Seed"},
        "faces_target_count": {"type": "integer", "default": 50000, "minimum": 5000, "maximum": 200000, "title": "Face budget for the model's copy of the mesh"},
    },
}


def describe() -> dict:
    return rigio.describe_from_manifest(HERE, OPTIONS, "Skeleton, then skinning weights.")


def probe() -> dict:
    p = rigio.model_paths()
    result = rigio.probe_device(MIN_VRAM, CUDA_ONLY)
    gone = rigio.missing_files(p["code"], ["run.py", "src/data/extract.py"]) + rigio.missing_files(p["weights"], ["unirig_skeleton.ckpt", "unirig_skin.ckpt"])
    if gone:
        result["available"] = False
        result["reasons"].append("installed files are missing: " + ", ".join(gone))
    absent = rigio.missing_modules(["bpy", "flash_attn", "spconv", "torch_scatter", "torch_cluster", "lightning"])
    if absent:
        result["available"] = False
        result["reasons"].append("python packages missing in the model environment: " + ", ".join(absent))
    if not result["available"]:
        result["device"] = None
    return result


def read_fbx(path: Path) -> dict:
    import bpy

    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.fbx(filepath=str(path), ignore_leaf_bones=False, use_image_search=False)
    armatures = [o for o in bpy.data.objects if o.type == "ARMATURE"]
    meshes = [o for o in bpy.data.objects if o.type == "MESH"]
    if len(armatures) != 1:
        raise AdapterError(f"expected one armature in {path.name}, found {len(armatures)}")
    arm = armatures[0]
    matrix = np.array(arm.matrix_world, dtype=np.float64)
    bones = list(arm.data.bones)
    index = {b.name: i for i, b in enumerate(bones)}
    parents = [index.get(b.parent.name) if b.parent is not None else None for b in bones]
    heads = np.array([matrix[:3, :3] @ np.array(b.head_local, dtype=np.float64) + matrix[:3, 3] for b in bones])
    out = {"names": [b.name for b in bones], "parents": parents, "heads": heads, "vertices": None, "skin_index": None, "skin_weight": None}
    if not meshes:
        return out
    verts, idx_parts, w_parts = [], [], []
    for obj in meshes:
        data = obj.data
        n = len(data.vertices)
        co = np.empty(n * 3, dtype=np.float64)
        data.vertices.foreach_get("co", co)
        mw = np.array(obj.matrix_world, dtype=np.float64)
        verts.append(co.reshape(n, 3) @ mw[:3, :3].T + mw[:3, 3])
        group_bone = {g.index: index.get(g.name, -1) for g in obj.vertex_groups}
        sk_i = np.zeros((n, 4), dtype=np.int64)
        sk_w = np.zeros((n, 4), dtype=np.float64)
        for v in data.vertices:
            pairs = sorted(((group_bone.get(g.group, -1), g.weight) for g in v.groups), key=lambda t: -t[1])
            pairs = [t for t in pairs if t[0] >= 0][:4]
            for c, (b, w) in enumerate(pairs):
                sk_i[v.index, c] = b
                sk_w[v.index, c] = w
        idx_parts.append(sk_i)
        w_parts.append(sk_w)
    out["vertices"] = np.concatenate(verts)
    out["skin_index"] = np.concatenate(idx_parts)
    out["skin_weight"] = np.concatenate(w_parts)
    return out


def run(job: rigio.Job, request: dict) -> dict:
    p = rigio.model_paths()
    code = p["code"]
    options = request.get("options") if isinstance(request.get("options"), dict) else {}
    seed = int(options.get("seed", 12345))
    faces = int(options.get("faces_target_count", 50000))
    with_skin = bool(options.get("skin", True))
    job.progress(0.02, "reading the mesh")
    mesh = rigio.read_mesh_glb(Path(request["mesh_glb"]))
    work = job.out_dir / "work"
    (work / "in").mkdir(parents=True, exist_ok=True)
    obj = work / "in" / "mesh.obj"
    rigio.write_obj(obj, mesh["positions"], mesh["faces"])
    job.progress(0.05, "preparing the model folder")
    rigio.place(p["weights"] / "unirig_skeleton.ckpt", code / SKELETON_CKPT)
    rigio.place(p["weights"] / "unirig_skin.ckpt", code / SKIN_CKPT)
    stamp = time.strftime("%Y_%m_%d_%H_%M_%S")
    python = sys.executable
    extract_base = [python, "-m", "src.data.extract", "--config=configs/data/quick_inference.yaml", "--force_override=true", "--num_runs=1", "--id=0", f"--time={stamp}", f"--faces_target_count={faces}"]
    npz_skeleton = work / "npz_skeleton"
    skeleton_fbx = work / "skeleton.fbx"
    job.progress(0.08, "preparing the mesh for the model")
    job.run(extract_base + ["--require_suffix=obj", f"--input={obj}", f"--output_dir={npz_skeleton}"], code, "UniRig mesh extraction")
    job.progress(0.15, "predicting the skeleton")
    job.run([python, "run.py", f"--task={SKELETON_TASK}", f"--seed={seed}", f"--input={obj}", f"--output={skeleton_fbx}", f"--npz_dir={npz_skeleton}"], code, "UniRig skeleton stage")
    if not skeleton_fbx.is_file():
        raise AdapterError("the UniRig skeleton stage wrote no skeleton.fbx")
    final_fbx = skeleton_fbx
    if with_skin:
        npz_skin = work / "npz_skin"
        skin_fbx = work / "skin.fbx"
        job.progress(0.5, "preparing the skeleton for skinning")
        job.run(extract_base + ["--require_suffix=fbx,FBX", f"--input={skeleton_fbx}", f"--output_dir={npz_skin}"], code, "UniRig skeleton extraction")
        job.progress(0.55, "predicting skinning weights")
        job.run([python, "run.py", f"--task={SKIN_TASK}", f"--seed={seed}", f"--input={skeleton_fbx}", f"--output={skin_fbx}", f"--npz_dir={npz_skin}", "--data_name=raw_data.npz"], code, "UniRig skinning stage")
        if not skin_fbx.is_file():
            raise AdapterError("the UniRig skinning stage wrote no skin.fbx")
        final_fbx = skin_fbx
    job.progress(0.9, "reading the result")
    rig = read_fbx(final_fbx)
    reference = np.asarray(mesh["positions"], dtype=np.float64)
    notes = []
    if rig["vertices"] is not None:
        frame = rigio.fit_frame(rig["vertices"], reference)
        anchor = rig["vertices"]
    else:
        raise AdapterError("the UniRig result holds no mesh to align the skeleton with")
    if frame.error > MAX_FIT_ERROR:
        raise AdapterError(f"the UniRig result could not be aligned with the input mesh (mean surface gap {frame.error:.3f} of the model size)")
    joints = rigio.joint_list(rig["names"], rig["parents"], frame.apply(rig["heads"]))
    weights = None
    if with_skin:
        aligned = frame.apply(anchor)
        vertex_map, gap = rigio.nearest(reference, aligned)
        rows = rigio.pick_rows(rig["skin_index"], rig["skin_weight"], [j["name"] for j in joints], vertex_map, len(reference))
        if not rows:
            raise AdapterError("the UniRig skinning stage produced no usable weights")
        weights = rigio.write_weights(job.out_dir, mesh["ranges"], rows)
        notes.append(f"Weights transferred from the model's copy of the mesh ({len(anchor)} vertices) to your {len(reference)} vertices by nearest surface point, largest gap {float(gap.max()):.4g} in your mesh units.")
    notes.append(f"{len(joints)} joints; alignment gap {frame.error:.4f} of the model size.")
    job.progress(1.0, "done")
    return rigio.finish(job, joints, weights, notes)


if __name__ == "__main__":
    rigio.serve(describe, probe, run)
