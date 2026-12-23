import json
import os
import shutil
import signal
import subprocess
import sys
import threading
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
LOCK = threading.Lock()


def emit(message: dict) -> None:
    with LOCK:
        sys.stdout.write(json.dumps(message, separators=(",", ":"), allow_nan=False) + "\n")
        sys.stdout.flush()


def manifest() -> dict:
    return json.loads((HERE / "manifest.json").read_text(encoding="utf-8"))


def describe() -> dict:
    m = manifest()
    out = {k: m.get(k) for k in ("id", "name", "kind", "task", "categories", "licence_notes", "cites")}
    out["options"] = m.get("options") or {"type": "object", "properties": {}}
    out["version"] = "1"
    return out


def probe() -> dict:
    m = manifest()
    command = m.get("command") or []
    reasons = []
    if not command:
        reasons.append("manifest.json has no command")
    elif shutil.which(command[0]) is None and not Path(command[0]).is_file():
        reasons.append(f"the command {command[0]} was not found")
    device = None
    vram = None
    if m.get("requires_cuda"):
        exe = shutil.which("nvidia-smi")
        if exe is None:
            reasons.append("this tool needs an NVIDIA GPU and nvidia-smi found none")
        else:
            device = "cuda"
    else:
        device = "cpu"
    available = device is not None and not reasons
    return {"available": available, "device": device if available else None, "reasons": reasons, "vram_gb": vram}


def fill(arg: str, values: dict) -> str:
    for key, value in values.items():
        arg = arg.replace("{" + key + "}", value)
    return arg


class Cancel(Exception):
    pass


def run(request: dict, cancel: threading.Event) -> dict:
    m = manifest()
    out_dir = Path(request["out_dir"])
    out_dir.mkdir(parents=True, exist_ok=True)
    options = request.get("options") if isinstance(request.get("options"), dict) else {}
    values = {"mesh": str(request["mesh_glb"]), "out_dir": str(out_dir), "options_json": json.dumps(options)}
    command = [fill(str(a), values) for a in m["command"]]
    emit({"progress": 0.02, "stage": "starting the tool"})
    process = subprocess.Popen(
        command,
        cwd=m.get("cwd") or str(HERE),
        stdin=subprocess.DEVNULL,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
        errors="replace",
        start_new_session=(os.name != "nt"),
    )

    def stop() -> None:
        if process.poll() is not None:
            return
        try:
            if os.name == "nt":
                process.terminate()
            else:
                os.killpg(process.pid, signal.SIGTERM)
        except OSError:
            pass

    def watch() -> None:
        while process.poll() is None:
            if cancel.is_set():
                stop()
                return
            time.sleep(0.3)

    threading.Thread(target=watch, daemon=True).start()
    tail = []
    assert process.stdout is not None
    for line in process.stdout:
        line = line.rstrip()
        tail = (tail + [line])[-20:]
        sys.stderr.write(line + "\n")
        sys.stderr.flush()
        if line.startswith("PROGRESS "):
            parts = line.split(" ", 2)
            try:
                emit({"progress": max(0.0, min(0.95, float(parts[1]))), "stage": parts[2] if len(parts) > 2 else ""})
            except ValueError:
                pass
    code = process.wait()
    if cancel.is_set():
        raise Cancel()
    if code != 0:
        raise RuntimeError(f"the tool exited with code {code}: " + " | ".join(tail[-3:]))
    if m.get("output") == "json":
        produced = out_dir / "result.json"
        if not produced.is_file():
            raise RuntimeError("the tool wrote no result.json in the output folder")
        data = json.loads(produced.read_text(encoding="utf-8"))
        if not isinstance(data.get("joints"), list):
            raise RuntimeError("result.json holds no joints list")
        return data
    produced = out_dir / "rig.glb"
    if not produced.is_file():
        raise RuntimeError("the tool wrote no rig.glb in the output folder")
    return {"skeleton": str(produced), "notes": ["Rigged GLB written by your own tool."]}


def main() -> None:
    state = {"thread": None, "cancel": threading.Event()}

    def work(request: dict) -> None:
        try:
            emit({"result": run(request, state["cancel"])})
        except Cancel:
            emit({"cancelled": True})
        except Exception as e:
            emit({"error": f"{e.__class__.__name__}: {e}"[:600]})

    for raw in sys.stdin:
        raw = raw.strip()
        if not raw:
            continue
        try:
            request = json.loads(raw)
        except ValueError:
            emit({"error": "request is not JSON"})
            continue
        op = request.get("op") if isinstance(request, dict) else None
        try:
            if op == "describe":
                emit(describe())
            elif op == "probe":
                emit(probe())
            elif op == "run":
                if state["thread"] is not None and state["thread"].is_alive():
                    emit({"error": "a run is already active"})
                    continue
                state["cancel"].clear()
                state["thread"] = threading.Thread(target=work, args=(request,), daemon=True)
                state["thread"].start()
            elif op == "cancel":
                state["cancel"].set()
            else:
                emit({"error": f"unknown op {op}"})
        except Exception as e:
            emit({"error": f"{e.__class__.__name__}: {e}"[:400]})
    state["cancel"].set()
    if state["thread"] is not None:
        state["thread"].join(10)


if __name__ == "__main__":
    main()
