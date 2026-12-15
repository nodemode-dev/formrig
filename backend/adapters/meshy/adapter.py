import base64
import json
import os
import queue
import sys
import threading
import time
import urllib.error
import urllib.request

ID = "meshy"
NAME = "Meshy"
DEFAULT_BASE = "https://api.meshy.ai"
DATA_URI_LIMIT = 100 * 1024 * 1024
OPTIONS = {
    "height_meters": {"type": "number", "default": 1.7, "min": 0},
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
    return text.replace(secret, "[key]") if secret else text


def local_only() -> bool:
    return os.environ.get("FORMRIG_LOCAL_ONLY", "1") != "0"


def base() -> str:
    return (os.environ.get("FORMRIG_CLOUD_BASE_MESHY", "").strip() or DEFAULT_BASE).rstrip("/")


def interval() -> float:
    try:
        return max(0.05, float(os.environ.get("FORMRIG_CLOUD_POLL", "3")))
    except ValueError:
        return 3.0


def reasons() -> list[str]:
    found = []
    if local_only():
        found.append("Local only is on: turn it off in Preferences to use Meshy.")
    if not key():
        found.append("No Meshy API key is saved.")
    return found


def http(method: str, url: str, headers: dict | None = None, body: bytes | None = None, timeout: float = 120) -> tuple[int, bytes]:
    request = urllib.request.Request(url, data=body, method=method, headers=headers or {})
    try:
        with urllib.request.urlopen(request, timeout=timeout) as response:
            return response.status, response.read()
    except urllib.error.HTTPError as e:
        return e.code, e.read()
    except (urllib.error.URLError, OSError) as e:
        raise Failure(f"could not reach Meshy: {type(e).__name__}") from e


REFUSALS = {
    400: "the request was invalid: Meshy needs a textured humanoid .glb under 380,000 triangles, facing +Z, without Draco compression",
    401: "the API key is missing or invalid",
    402: "the account has no credits or is on a free plan",
    403: "the model cannot be rigged",
    422: "pose estimation failed: the model may not be a valid humanoid, or does not face +Z",
    429: "the rate limit was exceeded",
}


def api(method: str, path: str, payload: dict | None = None) -> dict:
    headers = {"Authorization": f"Bearer {key()}", "Accept": "application/json"}
    body = None
    if payload is not None:
        headers["Content-Type"] = "application/json"
        body = json.dumps(payload).encode()
    status, raw = http(method, base() + path, headers, body)
    try:
        parsed = json.loads(raw.decode("utf-8", "replace"))
    except ValueError:
        parsed = None
    if status not in (200, 202) or not isinstance(parsed, dict):
        detail = parsed.get("message") if isinstance(parsed, dict) else None
        raise Failure(f"Meshy refused the request (HTTP {status}): {REFUSALS.get(status, 'unexpected answer')}" + (f" ({detail})" if detail else ""))
    return parsed


def data_uri(path: str) -> str:
    with open(path, "rb") as f:
        raw = f.read()
    if raw[:4] != b"glTF":
        raise Failure("Meshy rigging takes a binary .glb file")
    uri = "data:application/octet-stream;base64," + base64.b64encode(raw).decode("ascii")
    if len(uri) > DATA_URI_LIMIT:
        raise Failure("Meshy takes at most 100 MB as an inline upload; this mesh is larger")
    return uri


def wait_task(task_id: str, limit: float) -> dict:
    started = time.time()
    while True:
        if cancel.is_set():
            raise Failure("cancelled")
        task = api("GET", f"/openapi/v1/rigging/{task_id}")
        status = task.get("status")
        progress = task.get("progress")
        if isinstance(progress, (int, float)):
            emit({"progress": 0.1 + 0.8 * max(0, min(100, progress)) / 100.0, "stage": "rigging on Meshy" if status != "PENDING" else "waiting in the Meshy queue"})
        if status == "SUCCEEDED":
            return task
        if status in ("FAILED", "CANCELED"):
            error = task.get("task_error") if isinstance(task.get("task_error"), dict) else {}
            raise Failure(f"Meshy task {status.lower()}" + (f": {error['message']}" if error.get("message") else ""))
        if time.time() - started > limit:
            raise Failure("Meshy did not finish in time")
        cancel.wait(interval())


def download(url: str, target: str) -> None:
    if not (url.startswith("https://") or os.environ.get("FORMRIG_CLOUD_BASE_MESHY")):
        raise Failure("Meshy returned a result address that is not https")
    status, raw = http("GET", url, {"Accept": "*/*"}, timeout=300)
    if status != 200 or raw[:4] != b"glTF":
        raise Failure(f"the rigged file could not be downloaded (HTTP {status})")
    with open(target, "wb") as f:
        f.write(raw)


def run(request: dict) -> None:
    cancel.clear()
    try:
        if local_only():
            raise Failure("Local only is on, so formrig will not contact Meshy. Turn Local only off in Preferences to allow it.")
        if not key():
            raise Failure("No Meshy API key is saved. Add one in Preferences.")
        mesh = str(request.get("mesh_glb", ""))
        out_dir = str(request.get("out_dir", ""))
        options = request.get("options") or {}
        if not os.path.isfile(mesh) or not out_dir:
            raise Failure("mesh_glb and out_dir are required")
        height = float(options.get("height_meters", 1.7))
        if height < 0:
            raise Failure("height_meters cannot be negative")
        os.makedirs(out_dir, exist_ok=True)
        emit({"progress": 0.02, "stage": "encoding the mesh"})
        uri = data_uri(mesh)
        emit({"progress": 0.05, "stage": "sending the mesh to Meshy"})
        created = api("POST", "/openapi/v1/rigging", {"model_url": uri, "height_meters": height})
        task_id = created.get("result")
        if not isinstance(task_id, str) or not task_id:
            raise Failure("Meshy answered without a task id")
        done = wait_task(task_id, float(options.get("timeout_s", 900)))
        url = (done.get("result") or {}).get("rigged_character_glb_url")
        if not url:
            raise Failure("Meshy finished without a rigged_character_glb_url")
        emit({"progress": 0.92, "stage": "downloading the rigged file"})
        target = os.path.join(out_dir, "meshy_rigged.glb")
        download(str(url), target)
        notes = "Meshy auto-rig, height_meters " + str(height)
        if done.get("consumed_credits") is not None:
            notes += f", credits {done['consumed_credits']}"
        emit({"progress": 1.0, "stage": "done"})
        emit({"result": {"skeleton": target, "weights": None, "notes": notes}})
    except Failure as e:
        emit({"error": scrub(str(e)), "cancelled": str(e) == "cancelled"})
    except Exception as e:
        log(f"unexpected {type(e).__name__}: {e}")
        emit({"error": f"unexpected failure: {type(e).__name__}"})


def describe() -> dict:
    return {"id": ID, "name": NAME, "kind": "cloud", "task": "skeleton+skin", "categories": ["humanoid"], "options": OPTIONS}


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
