import json
import os
import queue
import sys
import threading
import time
import urllib.error
import urllib.parse
import urllib.request
import uuid

ID = "anything_world"
NAME = "Anything World"
DEFAULT_BASE = "https://api.anything.world"
OPTIONS = {
    "model_type": {"type": "string", "default": "", "note": "what the model is, for example cat; empty lets the vendor classify it"},
    "model_name": {"type": "string", "default": "formrig-model"},
    "symmetry": {"type": "boolean", "default": True},
    "auto_rotate": {"type": "boolean", "default": False},
    "timeout_s": {"type": "number", "default": 900},
}

out_lock = threading.Lock()
cancel = threading.Event()


class Failure(Exception):
    pass


def emit(obj: dict) -> None:
    with out_lock:
        sys.stdout.write(json.dumps(obj) + "\n")
        sys.stdout.flush()


def log(text: str) -> None:
    sys.stderr.write(scrub(text) + "\n")
    sys.stderr.flush()


given = {"key": ""}


def key() -> str:
    return given["key"]


def scrub(text: str) -> str:
    secret = key()
    if not secret:
        return text
    return text.replace(secret, "[key]").replace(urllib.parse.quote(secret), "[key]")


def local_only() -> bool:
    return os.environ.get("FORMRIG_LOCAL_ONLY", "1") != "0"


def base() -> str:
    return (os.environ.get("FORMRIG_CLOUD_BASE_ANYTHING_WORLD", "").strip() or DEFAULT_BASE).rstrip("/")


def interval() -> float:
    try:
        return max(0.05, float(os.environ.get("FORMRIG_CLOUD_POLL", "5")))
    except ValueError:
        return 5.0


def reasons() -> list[str]:
    found = []
    if local_only():
        found.append("Local only is on: turn it off in Preferences to use Anything World.")
    if not key():
        found.append("No Anything World API key is saved.")
    return found


def http(method: str, url: str, headers: dict | None = None, body: bytes | None = None, timeout: float = 120) -> tuple[int, bytes]:
    request = urllib.request.Request(url, data=body, method=method, headers=headers or {})
    try:
        with urllib.request.urlopen(request, timeout=timeout) as response:
            return response.status, response.read()
    except urllib.error.HTTPError as e:
        return e.code, e.read()
    except (urllib.error.URLError, OSError) as e:
        raise Failure(f"could not reach Anything World: {type(e).__name__}") from e


def form(fields: dict[str, str], file_path: str) -> tuple[bytes, str]:
    boundary = uuid.uuid4().hex
    parts = []
    for name, value in fields.items():
        parts.append(f'--{boundary}\r\nContent-Disposition: form-data; name="{name}"\r\n\r\n{value}\r\n'.encode())
    with open(file_path, "rb") as f:
        content = f.read()
    filename = os.path.basename(file_path)
    parts.append(f'--{boundary}\r\nContent-Disposition: form-data; name="files"; filename="{filename}"\r\nContent-Type: model/gltf-binary\r\n\r\n'.encode() + content + b"\r\n")
    parts.append(f"--{boundary}--\r\n".encode())
    return b"".join(parts), f"multipart/form-data; boundary={boundary}"


def vendor_error(status: int, parsed) -> str:
    code = parsed.get("code") if isinstance(parsed, dict) else None
    text = parsed.get("error") if isinstance(parsed, dict) else None
    known = {413: "the uploaded file is too large", 429: "no credits are left on the account", 404: "not found"}
    return f"Anything World refused the request (HTTP {status}" + (f", {code}" if code else "") + f"): {known.get(status, text or 'unexpected answer')}"


def parse(raw: bytes):
    try:
        return json.loads(raw.decode("utf-8", "replace"))
    except ValueError:
        return None


def wait_model(model_id: str, limit: float) -> dict:
    started = time.time()
    query = urllib.parse.urlencode({"key": key(), "id": model_id})
    while True:
        if cancel.is_set():
            raise Failure("cancelled")
        status, raw = http("GET", f"{base()}/user-processed-model?{query}", {"Accept": "application/json"})
        parsed = parse(raw)
        code = str(parsed.get("code", "")).lower() if isinstance(parsed, dict) else ""
        if status == 403 and code == "still processing":
            elapsed = time.time() - started
            emit({"progress": min(0.9, 0.1 + 0.8 * elapsed / max(limit, 1.0)), "stage": "rigging on Anything World"})
        elif status == 200 and isinstance(parsed, dict):
            return parsed
        else:
            raise Failure(vendor_error(status, parsed))
        if time.time() - started > limit:
            raise Failure("Anything World did not finish in time")
        cancel.wait(interval())


def rig_glb(entry: dict) -> str | None:
    model = entry.get("model")
    rig = model.get("rig") if isinstance(model, dict) else None
    if not isinstance(rig, dict):
        return None
    for name, value in rig.items():
        if name.lower() == "glb" and isinstance(value, str) and value:
            return value
    return None


def download(url: str, target: str) -> None:
    if not (url.startswith("https://") or os.environ.get("FORMRIG_CLOUD_BASE_ANYTHING_WORLD")):
        raise Failure("Anything World returned a result address that is not https")
    status, raw = http("GET", url, {"Accept": "*/*"}, timeout=300)
    if status != 200 or raw[:4] != b"glTF":
        raise Failure(f"the rigged file could not be downloaded (HTTP {status})")
    with open(target, "wb") as f:
        f.write(raw)


def run(request: dict) -> None:
    cancel.clear()
    try:
        if local_only():
            raise Failure("Local only is on, so formrig will not contact Anything World. Turn Local only off in Preferences to allow it.")
        if not key():
            raise Failure("No Anything World API key is saved. Add one in Preferences.")
        mesh = str(request.get("mesh_glb", ""))
        out_dir = str(request.get("out_dir", ""))
        options = request.get("options") or {}
        if not os.path.isfile(mesh) or not out_dir:
            raise Failure("mesh_glb and out_dir are required")
        os.makedirs(out_dir, exist_ok=True)
        model_type = str(options.get("model_type", "")).strip()
        fields = {
            "key": key(),
            "model_name": str(options.get("model_name", "formrig-model")),
            "symmetry": "true" if options.get("symmetry", True) else "false",
            "auto_rotate": "true" if options.get("auto_rotate", False) else "false",
            "can_use_for_internal_improvements": "false",
        }
        if model_type:
            fields["model_type"] = model_type
        else:
            fields["auto_classify"] = "true"
        emit({"progress": 0.02, "stage": "sending the mesh to Anything World"})
        body, ctype = form(fields, mesh)
        status, raw = http("POST", f"{base()}/rig", {"Content-Type": ctype, "Accept": "application/json"}, body, timeout=600)
        created = parse(raw)
        model_id = created.get("model_id") if isinstance(created, dict) else None
        if status != 200 or not isinstance(model_id, str) or not model_id:
            raise Failure(vendor_error(status, created))
        entry = wait_model(model_id, float(options.get("timeout_s", 900)))
        url = rig_glb(entry)
        if url is None:
            raise Failure("Anything World finished without a GLB rig (model.rig.GLB); formrig imports GLB only")
        emit({"progress": 0.92, "stage": "downloading the rigged file"})
        target = os.path.join(out_dir, "anything_world_rigged.glb")
        download(url, target)
        emit({"progress": 1.0, "stage": "done"})
        emit({"result": {"skeleton": target, "weights": None, "notes": "Anything World /rig, " + (f"model_type {model_type}" if model_type else "auto_classify")}})
    except Failure as e:
        emit({"error": scrub(str(e)), "cancelled": str(e) == "cancelled"})
    except Exception as e:
        log(f"unexpected {type(e).__name__}: {e}")
        emit({"error": f"unexpected failure: {type(e).__name__}"})


def describe() -> dict:
    return {"id": ID, "name": NAME, "kind": "cloud", "task": "skeleton+skin", "categories": ["humanoid", "quadruped", "any"], "options": OPTIONS}


def probe() -> dict:
    found = reasons()
    return {"available": not found, "device": None, "reasons": found, "vram_gb": None}


def main() -> None:
    inbox: queue.Queue = queue.Queue()

    def reader() -> None:
        for line in sys.stdin:
            line = line.strip()
            if not line:
                continue
            try:
                message = json.loads(line)
            except ValueError:
                emit({"error": "bad json"})
                continue
            if isinstance(message, dict) and message.get("op") == "cancel":
                cancel.set()
            elif isinstance(message, dict) and message.get("op") == "key":
                given["key"] = str(message.get("key") or "").strip()
            else:
                inbox.put(message)
        inbox.put(None)

    threading.Thread(target=reader, daemon=True).start()
    worker: threading.Thread | None = None
    while True:
        message = inbox.get()
        if message is None:
            break
        op = message.get("op") if isinstance(message, dict) else None
        if op == "describe":
            emit(describe())
        elif op == "probe":
            emit(probe())
        elif op == "run":
            worker = threading.Thread(target=run, args=(message,))
            worker.start()
        else:
            emit({"error": "unknown op"})
    if worker is not None:
        worker.join()


if __name__ == "__main__":
    main()
