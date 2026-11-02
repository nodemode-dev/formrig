import platform
import shutil
import subprocess
import threading
import time

_lock = threading.Lock()
_cache: tuple[float, dict] | None = None
TTL = 30.0


def _nvidia() -> tuple[str | None, float | None]:
    exe = shutil.which("nvidia-smi")
    if exe is None:
        return None, None
    try:
        done = subprocess.run([exe, "--query-gpu=name,memory.total", "--format=csv,noheader,nounits"], capture_output=True, text=True, timeout=10)
    except (OSError, subprocess.SubprocessError):
        return None, None
    if done.returncode != 0 or not done.stdout.strip():
        return None, None
    best_name, best_gb = None, 0.0
    for line in done.stdout.strip().splitlines():
        name, _, mem = line.rpartition(",")
        try:
            gb = float(mem.strip()) / 1024.0
        except ValueError:
            continue
        if gb >= best_gb:
            best_name, best_gb = name.strip(), gb
    return best_name, round(best_gb, 1) if best_name else None


def host() -> dict:
    global _cache
    with _lock:
        if _cache is not None and time.monotonic() - _cache[0] < TTL:
            return dict(_cache[1])
    name, vram = _nvidia()
    mps = platform.system() == "Darwin" and platform.machine() == "arm64"
    info = {
        "cuda": name is not None,
        "gpu": name,
        "vram_gb": vram,
        "mps": mps,
        "cpu": True,
        "system": platform.system(),
        "machine": platform.machine(),
    }
    with _lock:
        _cache = (time.monotonic(), info)
    return dict(info)


def check(requirement: dict) -> dict:
    found = host()
    need_vram = float(requirement.get("cuda_min_vram_gb") or 0)
    allows_mps = bool(requirement.get("mps"))
    allows_cpu = bool(requirement.get("cpu"))
    reasons: list[str] = []
    codes: list[str] = []
    device = None
    if need_vram > 0 and found["cuda"] and (found["vram_gb"] or 0) >= need_vram:
        device = "cuda"
    elif allows_mps and found["mps"]:
        device = "mps"
    elif allows_cpu:
        device = "cpu"
    if device is None:
        if need_vram > 0 and not found["cuda"]:
            reasons.append(f"no CUDA GPU: this model needs an NVIDIA GPU with at least {need_vram:g} GB of memory")
            codes.append("no_cuda")
        elif need_vram > 0:
            reasons.append(f"GPU memory too small: {found['vram_gb']} GB found, {need_vram:g} GB needed")
            codes.append("low_vram")
        else:
            reasons.append("this machine has no device the model supports")
            codes.append("no_device")
        if allows_mps and not found["mps"]:
            reasons.append("no Apple GPU (MPS) either")
    return {"ok": device is not None, "device": device, "vram_gb": found["vram_gb"], "reasons": reasons, "codes": codes, "host": found}
