import json
import os
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "_common"))

import numpy as np

import rigio
from rigio import AdapterError

MIN_VRAM = 8.0
CUDA_ONLY = "torch_cluster and pytorch3d are installed as CUDA 12.1 builds and the model code is only validated on NVIDIA GPUs"
MAX_FIT_ERROR = 0.05
MODELS = {
    "mia_bw.pth": "output/best/new/bw.pth",
    "mia_bw_normal.pth": "output/best/new/bw_normal.pth",
    "mia_joints.pth": "output/best/new/joints.pth",
    "mia_joints_coarse.pth": "output/best/new/joints_coarse.pth",
    "mia_pose.pth": "output/best/new/pose.pth",
}
TEMPLATE = "bones.fbx"
OPTIONS = {
    "type": "object",
    "properties": {
        "fingers": {"type": "boolean", "default": True, "title": "Include fingers"},
    },
}


def describe() -> dict:
    return rigio.describe_from_manifest(HERE, OPTIONS, "T-pose humanoids only. Output bones use Mixamo names.")


def probe() -> dict:
    p = rigio.model_paths()
    result = rigio.probe_device(MIN_VRAM, CUDA_ONLY, allow_cpu=True)
    gone = rigio.missing_files(p["code"], ["app.py", "model.py"]) + rigio.missing_files(p["weights"], list(MODELS))
    if gone:
        result["available"] = False
        result["reasons"].append("installed files are missing: " + ", ".join(gone))
    if not (p["weights"] / TEMPLATE).is_file():
        result["available"] = False
        result["reasons"].append("the template skeleton bones.fbx is missing: accept the terms of the Hugging Face dataset jasongzy/Mixamo with your own account and save its bones.fbx into " + str(p["weights"]))
    absent = rigio.missing_modules(["bpy", "torch_cluster", "pytorch3d", "gradio", "spaces", "mcubes"])
    if absent:
        result["available"] = False
        result["reasons"].append("python packages missing in the model environment: " + ", ".join(absent))
    if not result["available"]:
        result["device"] = None
    return result


def worker(obj_path: str, out_npz: str, fingers: bool) -> None:
    import torch

    code = rigio.model_paths()["code"]
    sys.path.insert(0, str(code))
    os.chdir(code)
    import app

    app.init_models()
    app.init_blocks()
    db = app.DB()
    app.prepare_input(obj_path, False, 0.0, db, True)
    app.preprocess(db)
    app.infer(False, db)
    app.vis(True, "LeftArm", not fingers, db)
    inverse = db.global_transform.inverse()

    def back(points):
        t = torch.from_numpy(np.asarray(points, dtype=np.float32))[None]
        return inverse.transform_points(t).squeeze(0).cpu().numpy()

    names = list(app.BONES_IDX_DICT.keys())
    parents = [int(i) for i in app.KINEMATIC_TREE.parent_indices]
    np.savez(out_npz, names=np.array(names), parents=np.array(parents), heads=back(db.joints[:, :3]), verts=back(db.verts), bw=np.asarray(db.bw, dtype=np.float32))


def run(job: rigio.Job, request: dict) -> dict:
    p = rigio.model_paths()
    code = p["code"]
    options = request.get("options") if isinstance(request.get("options"), dict) else {}
    fingers = bool(options.get("fingers", True))
    job.progress(0.02, "reading the mesh")
    mesh = rigio.read_mesh_glb(Path(request["mesh_glb"]))
    reference = np.asarray(mesh["positions"], dtype=np.float64)
    work = job.out_dir / "work"
    work.mkdir(parents=True, exist_ok=True)
    obj = work / "mesh.obj"
    rigio.write_obj(obj, mesh["positions"], mesh["faces"])
    job.progress(0.06, "preparing the model folder")
    for stored, target in MODELS.items():
        rigio.place(p["weights"] / stored, code / target)
    if not (p["weights"] / TEMPLATE).is_file():
        raise AdapterError("the template skeleton bones.fbx is missing from the model's weights folder (gated Hugging Face dataset jasongzy/Mixamo)")
    rigio.place(p["weights"] / TEMPLATE, code / "data" / "Mixamo" / "bones.fbx")
    produced = work / "mia.npz"
    job.progress(0.1, "fitting the skeleton and weights")
    job.run([sys.executable, str(Path(__file__).resolve()), "--worker", str(obj), str(produced), "1" if fingers else "0"], code, "Make-It-Animatable")
    if not produced.is_file():
        raise AdapterError("Make-It-Animatable finished but wrote no result")
    job.progress(0.9, "reading the result")
    data = np.load(produced, allow_pickle=False)
    names = [str(n) for n in data["names"]]
    parents = [None if int(i) < 0 else int(i) for i in data["parents"]]
    heads = np.asarray(data["heads"], dtype=np.float64)
    verts = np.asarray(data["verts"], dtype=np.float64)
    bw = np.asarray(data["bw"], dtype=np.float64)
    frame = rigio.fit_frame(verts, reference)
    if frame.error > MAX_FIT_ERROR:
        raise AdapterError(f"the result could not be aligned with the input mesh (mean surface gap {frame.error:.3f} of the model size)")
    joints = rigio.joint_list(names, parents, frame.apply(heads))
    index, weight = rigio.dense_to_sparse(bw)
    vertex_map, gap = rigio.nearest(reference, frame.apply(verts))
    rows = rigio.pick_rows(index, weight, [j["name"] for j in joints], vertex_map, len(reference))
    if not rows:
        raise AdapterError("the result holds no usable skin weights")
    weights = rigio.write_weights(job.out_dir, mesh["ranges"], rows)
    job.progress(1.0, "done")
    notes = [
        f"{len(joints)} Mixamo-style joints, alignment gap {frame.error:.4f} of the model size.",
        f"Weights transferred from the model's copy of the mesh ({len(verts)} vertices) to your {len(reference)} vertices by nearest surface point, largest gap {float(gap.max()):.4g} in your mesh units.",
    ]
    return rigio.finish(job, joints, weights, notes)


if __name__ == "__main__":
    if len(sys.argv) >= 5 and sys.argv[1] == "--worker":
        worker(sys.argv[2], sys.argv[3], sys.argv[4] == "1")
    else:
        rigio.serve(describe, probe, run)
