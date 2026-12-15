import json
import os
import queue
import sys
import threading
import time
import urllib.error
import urllib.request
import uuid

ID = "tripo"
NAME = "Tripo"
DEFAULT_BASE = "https://openapi.tripo3d.com"
MULTIPART_LIMIT = 60 * 1024 * 1024
FILE_LIMIT = 150 * 1024 * 1024
RIG_TYPES = ("biped", "quadruped", "hexapod", "octopod", "avian", "serpentine", "aquatic", "others")
SPECS = ("tripo", "mixamo", "actorcore", "unity", "unreal", "vrm")
MODELS = ("v1.0-20240301", "v2.5-20260210", "v3.0-20260909")
OPTIONS = {
    "model": {"type": "string", "enum": list(MODELS), "default": "v3.0-20260909"},
    "rig_type": {"type": "string", "enum": ["auto", *RIG_TYPES], "default": "auto"},
    "spec": {"type": "string", "enum": list(SPECS), "default": "tripo"},
    "timeout_s": {"type": "number", "default": 600},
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
    return text.replace(secret, "[key]") if secret else text


def local_only() -> bool:
    return os.environ.get("FORMRIG_LOCAL_ONLY", "1") != "0"


def base() -> str:
    return (os.environ.get("FORMRIG_CLOUD_BASE_TRIPO", "").strip() or DEFAULT_BASE).rstrip("/")


def interval() -> float:
    try:
        return max(0.05, float(os.environ.get("FORMRIG_CLOUD_POLL", "2")))
    except ValueError:
        return 2.0


def reasons() -> list[str]:
    found = []
    if local_only():
        found.append("Local only is on: turn it off in Preferences to use Tripo.")
    if not key():
        found.append("No Tripo API key is saved.")
    return found


def http(method: str, url: str, headers: dict | None = None, body: bytes | None = None, timeout: float = 120) -> tuple[int, bytes]:
    request = urllib.request.Request(url, data=body, method=method, headers=headers or {})
    try:
        with urllib.request.urlopen(request, timeout=timeout) as response:
            return response.status, response.read()
    except urllib.error.HTTPError as e:
        return e.code, e.read()
    except (urllib.error.URLError, OSError) as e:
        raise Failure(f"could not reach Tripo: {type(e).__name__}") from e


def api(method: str, path: str, payload: dict | None = None, form: tuple[bytes, str] | None = None) -> dict:
    headers = {"Authorization": f"Bearer {key()}", "Accept": "application/json"}
    body = None
    if payload is not None:
        headers["Content-Type"] = "application/json"
        body = json.dumps(payload).encode()
    if form is not None:
        body, headers["Content-Type"] = form
    status, raw = http(method, base() + path, headers, body)
    try:
        parsed = json.loads(raw.decode("utf-8", "replace"))
    except ValueError:
        parsed = {}
    if status != 200 or not isinstance(parsed, dict) or parsed.get("code") != 0:
        message = parsed.get("message") if isinstance(parsed, dict) else None
        suggestion = parsed.get("suggestion") if isinstance(parsed, dict) else None
        code = parsed.get("code") if isinstance(parsed, dict) else None
        raise Failure(f"Tripo refused the request (HTTP {status}, code {code}): {message or 'no message'}" + (f". {suggestion}" if suggestion else ""))
    data = parsed.get("data")
    if not isinstance(data, dict):
        raise Failure("Tripo answered without data")
    return data


def multipart(path: str, field: str) -> tuple[bytes, str]:
    boundary = uuid.uuid4().hex
    with open(path, "rb") as f:
        content = f.read()
    name = os.path.basename(path)
    head = f'--{boundary}\r\nContent-Disposition: form-data; name="{field}"; filename="{name}"\r\nContent-Type: application/octet-stream\r\n\r\n'.encode()
    return head + content + f"\r\n--{boundary}--\r\n".encode(), f"multipart/form-data; boundary={boundary}"


def upload(path: str) -> str:
    size = os.path.getsize(path)
    if size > FILE_LIMIT:
        raise Failure("Tripo accepts models up to 150 MB")
    if size <= MULTIPART_LIMIT:
        return str(api("POST", "/v3/files", form=multipart(path, "file")).get("file_token", ""))
    data = api("POST", "/v3/files/presign", {"format": "glb"})
    with open(path, "rb") as f:
        status, _ = http("PUT", str(data["presigned_url"]), {"Content-Type": "application/octet-stream"}, f.read(), timeout=600)
    if status != 200:
        raise Failure(f"Tripo storage refused the upload (HTTP {status})")
    return str(data["file_token"])


def wait_task(task_id: str, low: float, high: float, stage: str, limit: float) -> dict:
    started = time.time()
    while True:
        if cancel.is_set():
            raise Failure("cancelled")
        task = api("GET", f"/v3/tasks/{task_id}")
        status = task.get("status")
        progress = task.get("progress")
        if isinstance(progress, (int, float)):
            emit({"progress": low + (high - low) * max(0, min(100, progress)) / 100.0, "stage": stage})
        if status == "success":
            return task
        if status in ("failed", "cancelled", "banned", "expired"):
            detail = task.get("error_message") or ""
            raise Failure(f"Tripo task {status}" + (f": {detail}" if detail else "") + (f" (error {task['error_code']})" if task.get("error_code") else ""))
        if time.time() - started > limit:
            raise Failure("Tripo did not finish in time")
        cancel.wait(interval())


def download(url: str, target: str) -> None:
    if not (url.startswith("https://") or os.environ.get("FORMRIG_CLOUD_BASE_TRIPO")):
        raise Failure("Tripo returned a result address that is not https")
    status, raw = http("GET", url, {"Accept": "*/*"}, timeout=300)
    if status != 200 or raw[:4] != b"glTF":
        raise Failure(f"the rigged file could not be downloaded (HTTP {status})")
    with open(target, "wb") as f:
        f.write(raw)


def run(request: dict) -> None:
    cancel.clear()
    try:
        if local_only():
            raise Failure("Local only is on, so formrig will not contact Tripo. Turn Local only off in Preferences to allow it.")
        if not key():
            raise Failure("No Tripo API key is saved. Add one in Preferences.")
        mesh = str(request.get("mesh_glb", ""))
        out_dir = str(request.get("out_dir", ""))
        options = request.get("options") or {}
        if not os.path.isfile(mesh) or not out_dir:
            raise Failure("mesh_glb and out_dir are required")
        os.makedirs(out_dir, exist_ok=True)
        limit = float(options.get("timeout_s", 600))
        emit({"progress": 0.02, "stage": "uploading the mesh to Tripo"})
        token = upload(mesh)
        emit({"progress": 0.2, "stage": "checking the mesh can be rigged"})
        check = wait_task(api("POST", "/v3/animations/rig-check", {"input": token})["task_id"], 0.2, 0.3, "checking the mesh can be rigged", limit)
        found = check.get("output") or {}
        if found.get("riggable") is False:
            raise Failure("Tripo says this mesh cannot be rigged")
        rig_type = options.get("rig_type", "auto")
        if rig_type == "auto":
            rig_type = found.get("rig_type") or "biped"
        if rig_type not in RIG_TYPES:
            raise Failure("unsupported rig_type")
        payload = {"input": token, "model": options.get("model", OPTIONS["model"]["default"]), "rig_type": rig_type, "out_format": "glb"}
        if rig_type == "biped":
            payload["spec"] = options.get("spec", "tripo")
        emit({"progress": 0.3, "stage": "rigging on Tripo"})
        done = wait_task(api("POST", "/v3/animations/rig", payload)["task_id"], 0.3, 0.9, "rigging on Tripo", limit)
        url = (done.get("output") or {}).get("model_url")
        if not url:
            raise Failure("Tripo finished without a model_url")
        emit({"progress": 0.92, "stage": "downloading the rigged file"})
        target = os.path.join(out_dir, "tripo_rigged.glb")
        download(str(url), target)
        notes = f"Tripo rig_type {rig_type}, model {payload['model']}" + (f", spec {payload['spec']}" if "spec" in payload else "")
        if done.get("credits_consumed") is not None:
            notes += f", credits {done['credits_consumed']}"
        emit({"progress": 1.0, "stage": "done"})
        emit({"result": {"skeleton": target, "weights": None, "notes": notes}})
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
