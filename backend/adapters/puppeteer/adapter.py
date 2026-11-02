import shutil
import socket
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "_common"))

import rigio
from rigio import AdapterError

MIN_VRAM = 6.0
MAX_JOINTS = 70
CUDA_ONLY = "this model uses flash-attn 2, torch_scatter and pytorch3d CUDA kernels and needs an NVIDIA GPU"
SKELETON_CKPT = "skeleton_ckpts/puppeteer_skeleton_w_diverse_pose.pth"
SKIN_CKPT = "skinning_ckpts/puppeteer_skin_w_diverse_pose_depth1.pth"
OPTIONS = {
    "type": "object",
    "properties": {
        "skin": {"type": "boolean", "default": True, "title": "Predict skinning weights"},
        "seed": {"type": "integer", "default": 0, "title": "Seed"},
        "points": {"type": "integer", "default": 8192, "minimum": 2048, "maximum": 16384, "title": "Input points"},
        "marching_cubes": {"type": "boolean", "default": True, "title": "Rebuild the surface first (slower, more robust)"},
    },
}
WEIGHT_FILES = [
    "puppeteer_skeleton.pth",
    "puppeteer_skin.pth",
    "michelangelo_shapevae_256.ckpt",
    "michelangelo_code_c88949f2.tar.gz",
    "partfield_code_9bdf4770.tar.gz",
    "partfield_model_objaverse.ckpt",
    "opt350m_config.json",
]


def describe() -> dict:
    return rigio.describe_from_manifest(HERE, OPTIONS, "Skeleton and skinning weights. Skinning needs the non-commercial PartField.")


def probe() -> dict:
    p = rigio.model_paths()
    result = rigio.probe_device(MIN_VRAM, CUDA_ONLY)
    gone = rigio.missing_files(p["code"], ["skeleton/demo.py", "skinning/main.py"]) + rigio.missing_files(p["weights"], WEIGHT_FILES)
    if gone:
        result["available"] = False
        result["reasons"].append("installed files are missing: " + ", ".join(gone))
    absent = rigio.missing_modules(["flash_attn", "torch_scatter", "pytorch3d", "mesh2sdf", "accelerate", "lightning"])
    if absent:
        result["available"] = False
        result["reasons"].append("python packages missing in the model environment: " + ", ".join(absent))
    if not result["available"]:
        result["device"] = None
    return result


def layout(p: dict, llm_dir: Path, with_skin: bool) -> None:
    code, weights = p["code"], p["weights"]
    skeleton_michelangelo = code / "skeleton" / "third_partys" / "Michelangelo"
    rigio.extract_tarball(weights / "michelangelo_code_c88949f2.tar.gz", skeleton_michelangelo)
    rigio.place(weights / "michelangelo_shapevae_256.ckpt", skeleton_michelangelo / "checkpoints" / "aligned_shape_latents" / "shapevae-256.ckpt")
    rigio.place(weights / "puppeteer_skeleton.pth", code / "skeleton" / SKELETON_CKPT)
    llm_dir.mkdir(parents=True, exist_ok=True)
    rigio.place(weights / "opt350m_config.json", llm_dir / "config.json")
    if not with_skin:
        return
    rigio.link_dir(skeleton_michelangelo, code / "skinning" / "third_partys" / "Michelangelo")
    partfield = code / "skinning" / "third_partys" / "PartField"
    rigio.extract_tarball(weights / "partfield_code_9bdf4770.tar.gz", partfield)
    rigio.place(weights / "partfield_model_objaverse.ckpt", partfield / "ckpt" / "model_objaverse.ckpt")
    rigio.place(weights / "puppeteer_skin.pth", code / "skinning" / SKIN_CKPT)


def free_port() -> int:
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


def run(job: rigio.Job, request: dict) -> dict:
    p = rigio.model_paths()
    options = request.get("options") if isinstance(request.get("options"), dict) else {}
    seed = int(options.get("seed", 0))
    points = int(options.get("points", 8192))
    marching = bool(options.get("marching_cubes", True))
    with_skin = bool(options.get("skin", True))
    job.progress(0.02, "reading the mesh")
    mesh = rigio.read_mesh_glb(Path(request["mesh_glb"]))
    work = job.out_dir / "work"
    meshes = work / "meshes"
    meshes.mkdir(parents=True, exist_ok=True)
    obj = meshes / "mesh.obj"
    rigio.write_obj(obj, mesh["positions"], mesh["faces"])
    job.progress(0.06, "preparing the model folder")
    layout(p, work / "llm", with_skin)
    skeleton_command = [
        sys.executable, "demo.py",
        "--input_path", str(obj),
        "--output_dir", str(work / "pup"),
        "--save_name", "skel",
        "--pretrained_weights", SKELETON_CKPT,
        "--input_pc_num", str(points),
        "--joint_token",
        "--seq_shuffle",
        "--llm", str(work / "llm"),
        "--seed", str(seed),
    ]
    if marching:
        skeleton_command.append("--apply_marching_cubes")
    job.progress(0.1, "predicting the skeleton")
    job.run(skeleton_command, p["code"] / "skeleton", "Puppeteer skeleton stage")
    predicted = work / "pup" / "skel" / "mesh_pred.txt"
    if not predicted.is_file():
        raise AdapterError("the Puppeteer skeleton stage wrote no mesh_pred.txt")
    rig = rigio.parse_rig_txt(predicted)
    joints = rigio.rig_txt_joints(rig)
    if not with_skin:
        job.progress(1.0, "done")
        return rigio.finish(job, joints, None, [f"{len(joints)} joints, skeleton only; the host runs its default voxel bind."])
    if len(joints) > MAX_JOINTS:
        job.progress(1.0, "done")
        note = f"The skeleton has {len(joints)} joints, above the skinning limit of {MAX_JOINTS}, so weights were not predicted and the host runs its default voxel bind."
        return rigio.finish(job, joints, None, [note])
    skeletons = work / "pup" / "skeletons"
    skeletons.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(predicted, skeletons / "mesh.txt")
    skin_command = [
        sys.executable, "-m", "torch.distributed.run",
        "--nproc_per_node=1",
        f"--master_port={free_port()}",
        "main.py",
        "--num_workers", "1",
        "--batch_size", "1",
        "--generate",
        "--save_skin_npy",
        "--pretrained_weights", SKIN_CKPT,
        "--input_skel_folder", str(skeletons),
        "--mesh_folder", str(meshes),
        "--post_filter",
        "--depth", "1",
        "--save_folder", str(work / "pup" / "skin_results"),
        "--seed", str(seed),
    ]
    job.progress(0.55, "predicting skinning weights")
    job.run(skin_command, p["code"] / "skinning", "Puppeteer skinning stage")
    job.progress(0.92, "reading the weights")
    skinned = work / "pup" / "skin_results" / "generate" / "mesh_skin.txt"
    if not skinned.is_file():
        raise AdapterError("the Puppeteer skinning stage wrote no mesh_skin.txt")
    parsed = rigio.parse_rig_txt(skinned)
    rows = rigio.rows_from_skin_lines(parsed["skin"], set(parsed["positions"].keys()))
    if not rows:
        raise AdapterError("the Puppeteer skinning stage wrote no usable weights")
    weights = rigio.write_weights(job.out_dir, mesh["ranges"], rows)
    job.progress(1.0, "done")
    notes = [
        f"{len(joints)} joints and {len(rows)} weight rows over {len(mesh['positions'])} vertices, in the frame of the input mesh.",
        "Joint names are joint0, joint1 and so on in model order.",
    ]
    return rigio.finish(job, joints, weights, notes)


if __name__ == "__main__":
    rigio.serve(describe, probe, run)
