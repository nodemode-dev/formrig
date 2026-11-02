import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "_common"))

import rigio
from rigio import AdapterError

MIN_VRAM = 4.6
CUDA_ONLY = "this model's attention layers are hard-coded to flash-attn 2 and demo.py calls .cuda(), so it needs an NVIDIA GPU"
CKPT = "skeleton_ckpt/checkpoint_trainonv2_hier.pth"
OPTIONS = {
    "type": "object",
    "properties": {
        "seed": {"type": "integer", "default": 0, "title": "Seed"},
        "points": {"type": "integer", "default": 8192, "minimum": 2048, "maximum": 16384, "title": "Input points"},
        "marching_cubes": {"type": "boolean", "default": True, "title": "Rebuild the surface first (slower, more robust)"},
    },
}


def paths() -> dict:
    return rigio.model_paths()


def describe() -> dict:
    return rigio.describe_from_manifest(HERE, OPTIONS, "Skeleton only. Weights are not predicted; the host binds them.")


def probe() -> dict:
    p = paths()
    result = rigio.probe_device(MIN_VRAM, CUDA_ONLY)
    gone = rigio.missing_files(p["code"], ["demo.py"]) + rigio.missing_files(p["weights"], ["magicarticulate_hier.pth", "michelangelo_shapevae_256.ckpt", "michelangelo_code_c88949f2.tar.gz", "opt350m_config.json"])
    if gone:
        result["available"] = False
        result["reasons"].append("installed files are missing: " + ", ".join(gone))
    absent = rigio.missing_modules(["flash_attn", "mesh2sdf", "accelerate"])
    if absent:
        result["available"] = False
        result["reasons"].append("python packages missing in the model environment: " + ", ".join(absent))
    if not result["available"]:
        result["device"] = None
    return result


def layout(p: dict, llm_dir: Path) -> None:
    code, weights = p["code"], p["weights"]
    michelangelo = code / "third_partys" / "Michelangelo"
    rigio.extract_tarball(weights / "michelangelo_code_c88949f2.tar.gz", michelangelo)
    rigio.place(weights / "michelangelo_shapevae_256.ckpt", michelangelo / "checkpoints" / "aligned_shape_latents" / "shapevae-256.ckpt")
    rigio.place(weights / "magicarticulate_hier.pth", code / CKPT)
    llm_dir.mkdir(parents=True, exist_ok=True)
    rigio.place(weights / "opt350m_config.json", llm_dir / "config.json")


def run(job: rigio.Job, request: dict) -> dict:
    p = paths()
    options = request.get("options") if isinstance(request.get("options"), dict) else {}
    seed = int(options.get("seed", 0))
    points = int(options.get("points", 8192))
    marching = bool(options.get("marching_cubes", True))
    job.progress(0.02, "reading the mesh")
    mesh = rigio.read_mesh_glb(Path(request["mesh_glb"]))
    work = job.out_dir / "work"
    work.mkdir(parents=True, exist_ok=True)
    obj = work / "mesh.obj"
    rigio.write_obj(obj, mesh["positions"], mesh["faces"])
    job.progress(0.08, "preparing the model folder")
    layout(p, work / "llm")
    command = [
        sys.executable, "demo.py",
        "--input_path", str(obj),
        "--output_dir", str(work / "out"),
        "--save_name", "run",
        "--pretrained_weights", CKPT,
        "--input_pc_num", str(points),
        "--hier_order",
        "--llm", str(work / "llm"),
        "--seed", str(seed),
    ]
    if marching:
        command.append("--apply_marching_cubes")
    job.progress(0.12, "predicting the skeleton")
    job.run(command, p["code"], "MagicArticulate")
    job.progress(0.92, "reading the skeleton")
    produced = work / "out" / "run" / "mesh_pred.txt"
    if not produced.is_file():
        raise AdapterError("MagicArticulate finished but wrote no mesh_pred.txt")
    joints = rigio.rig_txt_joints(rigio.parse_rig_txt(produced))
    job.progress(1.0, "done")
    notes = [
        f"{len(joints)} joints in the frame of the input mesh; names are joint0, joint1 and so on in model order.",
        "Skeleton only. The host runs its default voxel bind.",
    ]
    return rigio.finish(job, joints, None, notes)


if __name__ == "__main__":
    rigio.serve(describe, probe, run)
