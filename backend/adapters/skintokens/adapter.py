import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "_common"))

import numpy as np

import rigio
from rigio import AdapterError

MIN_VRAM = 14.0
CUDA_ONLY = "TokenRig is built on flash-attn and demo.py moves every batch to cuda, so it needs an NVIDIA GPU with CUDA 12 or newer"
TOKENRIG = "experiments/articulation_xl_quantization_256_token_4/grpo_1400.ckpt"
SKIN_VAE = "experiments/skin_vae_2_10_32768/last.ckpt"
QWEN = "models/Qwen3-0.6B/config.json"
MAX_FIT_ERROR = 0.05
OPTIONS = {
    "type": "object",
    "properties": {
        "top_k": {"type": "integer", "default": 5, "minimum": 1, "title": "Top-k"},
        "top_p": {"type": "number", "default": 0.95, "minimum": 0.05, "maximum": 1, "title": "Top-p"},
        "temperature": {"type": "number", "default": 1.0, "minimum": 0.1, "maximum": 2, "title": "Temperature"},
        "repetition_penalty": {"type": "number", "default": 2.0, "minimum": 1, "maximum": 4, "title": "Repetition penalty"},
        "num_beams": {"type": "integer", "default": 10, "minimum": 1, "maximum": 16, "title": "Beams"},
        "use_postprocess": {"type": "boolean", "default": False, "title": "Voxel clean-up of the skin weights"},
    },
}


def describe() -> dict:
    return rigio.describe_from_manifest(HERE, OPTIONS, "Skeleton and skin weights in one pass.")


def probe() -> dict:
    p = rigio.model_paths()
    result = rigio.probe_device(MIN_VRAM, CUDA_ONLY)
    gone = rigio.missing_files(p["code"], ["demo.py", "bpy_server.py"]) + rigio.missing_files(p["weights"], ["tokenrig_grpo_1400.ckpt", "skin_vae_last.ckpt", "qwen3_06b_config.json"])
    if gone:
        result["available"] = False
        result["reasons"].append("installed files are missing: " + ", ".join(gone))
    absent = rigio.missing_modules(["bpy", "flash_attn", "gradio", "diffusers", "lightning"])
    if absent:
        result["available"] = False
        result["reasons"].append("python packages missing in the model environment: " + ", ".join(absent))
    if not result["available"]:
        result["device"] = None
    return result


def run(job: rigio.Job, request: dict) -> dict:
    p = rigio.model_paths()
    code = p["code"]
    options = request.get("options") if isinstance(request.get("options"), dict) else {}
    job.progress(0.02, "reading the mesh")
    mesh = rigio.read_mesh_glb(Path(request["mesh_glb"]))
    reference = np.asarray(mesh["positions"], dtype=np.float64)
    job.progress(0.05, "preparing the model folder")
    rigio.place(p["weights"] / "tokenrig_grpo_1400.ckpt", code / TOKENRIG)
    rigio.place(p["weights"] / "skin_vae_last.ckpt", code / SKIN_VAE)
    rigio.place(p["weights"] / "qwen3_06b_config.json", code / QWEN)
    result_glb = job.out_dir / "tokenrig.glb"
    command = [
        sys.executable, "demo.py",
        "--input", str(request["mesh_glb"]),
        "--output", str(result_glb),
        "--top_k", str(int(options.get("top_k", 5))),
        "--top_p", str(float(options.get("top_p", 0.95))),
        "--temperature", str(float(options.get("temperature", 1.0))),
        "--repetition_penalty", str(float(options.get("repetition_penalty", 2.0))),
        "--num_beams", str(int(options.get("num_beams", 10))),
    ]
    if options.get("use_postprocess"):
        command.append("--use_postprocess")
    job.progress(0.1, "generating the skeleton and skin tokens")
    try:
        job.run(command, code, "SkinTokens")
    finally:
        rigio.stop_stray(code, "bpy_server.py")
    if not result_glb.is_file():
        raise AdapterError("SkinTokens finished but wrote no rigged GLB")
    job.progress(0.9, "reading the rig")
    rig = rigio.read_rig_glb(result_glb)
    frame = rigio.fit_frame(rig["vertices"], reference)
    if frame.error > MAX_FIT_ERROR:
        raise AdapterError(f"the SkinTokens result could not be aligned with the input mesh (mean surface gap {frame.error:.3f} of the model size)")
    joints = rigio.joint_list(rig["names"], rig["parents"], frame.apply(rig["joint_positions"]))
    aligned = frame.apply(rig["vertices"])
    vertex_map, gap = rigio.nearest(reference, aligned)
    rows = rigio.pick_rows(rig["skin_index"], rig["skin_weight"], [j["name"] for j in joints], vertex_map, len(reference))
    if not rows:
        raise AdapterError("the SkinTokens result holds no usable skin weights")
    weights = rigio.write_weights(job.out_dir, mesh["ranges"], rows)
    job.progress(1.0, "done")
    notes = [
        f"{len(joints)} joints, alignment gap {frame.error:.4f} of the model size.",
        f"Weights transferred from the model's copy of the mesh ({len(aligned)} vertices) to your {len(reference)} vertices by nearest surface point, largest gap {float(gap.max()):.4g} in your mesh units.",
    ]
    return rigio.finish(job, joints, weights, notes)


if __name__ == "__main__":
    rigio.serve(describe, probe, run)
