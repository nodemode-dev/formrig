import json
import shutil
import threading
import time
import uuid
from pathlib import Path

from app.core import outbound
from app.models import host, outcome
from app.models import manifest as mf
from app.services import engine, events

KEEP = 20
DEFAULT_LIMIT = 3600.0
FINAL = ("done", "error", "cancelled")
_lock = threading.Lock()
_jobs: dict[str, dict] = {}
_cancels: dict[str, threading.Event] = {}


class JobError(Exception):
    def __init__(self, message: str, code: str = "refused", extra: dict | None = None) -> None:
        super().__init__(message)
        self.message = message
        self.code = code
        self.extra = extra or {}


def jobs_root() -> Path:
    return mf.models_root() / "jobs"


def _view(job: dict) -> dict:
    return {k: v for k, v in job.items() if not k.startswith("_")}


def _publish(job: dict) -> None:
    events.publish("models.job", job=job["id"], adapter=job["adapter"], state=job["state"], fraction=job["fraction"], stage=job["stage"])


def _set(job_id: str, **fields) -> dict | None:
    with _lock:
        job = _jobs.get(job_id)
        if job is None:
            return None
        job.update(fields)
        snapshot = dict(job)
    _publish(snapshot)
    return snapshot


def listing() -> list[dict]:
    with _lock:
        return [_view(j) for j in sorted(_jobs.values(), key=lambda j: j["created"], reverse=True)]


def get(job_id: str) -> dict | None:
    with _lock:
        job = _jobs.get(job_id)
        return _view(job) if job else None


def _prune() -> None:
    with _lock:
        done = sorted((j for j in _jobs.values() if j["state"] in FINAL), key=lambda j: j["created"])
        drop = done[: max(0, len(done) - KEEP)]
        for j in drop:
            _jobs.pop(j["id"], None)
            _cancels.pop(j["id"], None)
    for j in drop:
        shutil.rmtree(jobs_root() / j["id"], ignore_errors=True)


def _stage_mesh(job_dir: Path, mesh) -> tuple[Path, dict]:
    target = job_dir / "mesh.glb"
    if mesh in (None, "current"):
        if not engine.available():
            raise JobError(engine.UNAVAILABLE, "engine_unavailable")
        epoch, data = engine.glb()
        if not data:
            raise JobError("import a mesh first", "no_mesh")
        target.write_bytes(data)
        return target, {"source": "current", "epoch": epoch, "bytes": len(data)}
    if not isinstance(mesh, str) or not mesh.lower().endswith(".glb"):
        raise JobError("mesh must be \"current\" or the path of a .glb file", "bad_mesh")
    source = Path(mesh)
    if not source.is_absolute() or not source.is_file():
        raise JobError("mesh must be the absolute path of an existing .glb file", "bad_mesh")
    shutil.copyfile(source, target)
    return target, {"source": str(source), "epoch": None, "bytes": target.stat().st_size}


def start(adapter: mf.Adapter, options: dict, mesh) -> dict:
    m = adapter.manifest
    if m["kind"] == "cloud":
        try:
            outbound.require("use cloud rigging")
        except outbound.LocalOnlyError as e:
            raise JobError(str(e), "local_only") from e
    state = host.probe(adapter)
    if not state["available"]:
        raise JobError("this model cannot run here: " + "; ".join(state["reasons"]), "unavailable", {"probe": state})
    with _lock:
        busy = next((j for j in _jobs.values() if j["state"] not in FINAL), None)
        if busy is not None:
            raise JobError(f"{busy['adapter']} is already running", "busy", {"job": busy["id"]})
        job_id = uuid.uuid4().hex[:12]
        _jobs[job_id] = {
            "id": job_id,
            "adapter": adapter.id,
            "state": "queued",
            "fraction": 0.0,
            "stage": "starting",
            "error": None,
            "created": time.time(),
            "started": None,
            "finished": None,
            "options": options,
            "mesh": None,
            "summary": None,
            "notes": [],
            "warnings": [],
            "applied": None,
        }
        _cancels[job_id] = threading.Event()
    job_dir = jobs_root() / job_id
    try:
        job_dir.mkdir(parents=True, exist_ok=True)
        (job_dir / "out").mkdir(exist_ok=True)
        path, info = _stage_mesh(job_dir, mesh)
    except Exception as e:
        with _lock:
            _jobs.pop(job_id, None)
            _cancels.pop(job_id, None)
        shutil.rmtree(job_dir, ignore_errors=True)
        if isinstance(e, JobError):
            raise
        raise JobError(f"the mesh could not be prepared: {e}", "bad_mesh") from e
    _set(job_id, mesh=info)
    threading.Thread(target=_work, args=(adapter, job_id, path, job_dir), name=f"model-run-{job_id}", daemon=True).start()
    _prune()
    return get(job_id) or {}


def _work(adapter: mf.Adapter, job_id: str, mesh: Path, job_dir: Path) -> None:
    cancel = _cancels[job_id]
    last = {"fraction": -1.0, "stage": ""}

    def progress(fraction: float, stage: str) -> None:
        if abs(fraction - last["fraction"]) < 0.005 and stage == last["stage"]:
            return
        last["fraction"], last["stage"] = fraction, stage
        _set(job_id, fraction=fraction, stage=stage or last["stage"])

    def started(pid: int) -> None:
        _set(job_id, state="running", started=time.time(), pid=pid)

    with _lock:
        options = dict(_jobs[job_id]["options"])
    limit = float(options.pop("timeout_s", DEFAULT_LIMIT)) if isinstance(options.get("timeout_s"), (int, float)) else DEFAULT_LIMIT
    out_dir = job_dir / "out"
    request = {"mesh_glb": str(mesh), "options": options, "out_dir": str(out_dir)}
    try:
        result = host.run(adapter, request, progress, cancel, started, limit, job_dir / "adapter.log")
        payload = outcome.normalise(result, out_dir)
        payload["source"] = adapter.id
        (job_dir / "apply.json").write_text(json.dumps(payload), encoding="utf-8")
        weights = payload["weights"]
        summary = {
            "joints": len(payload["joints"]),
            "roots": sum(1 for j in payload["joints"] if j["parent"] is None),
            "weights": None if weights is None else {"mesh": weights["mesh"], "rows": len(weights["rows"]), "vertices": weights.get("vertices")},
        }
        _set(job_id, state="done", fraction=1.0, stage="finished", finished=time.time(), summary=summary, notes=payload["notes"], warnings=payload["warnings"])
    except host.Cancelled:
        _set(job_id, state="cancelled", stage="cancelled", finished=time.time())
    except (host.HostError, outcome.OutcomeError) as e:
        _set(job_id, state="error", stage="failed", error=str(e), finished=time.time())
    except Exception as e:
        _set(job_id, state="error", stage="failed", error=f"{e.__class__.__name__}: {e}", finished=time.time())


def cancel(job_id: str) -> dict:
    with _lock:
        job = _jobs.get(job_id)
        event = _cancels.get(job_id)
        if job is None or event is None:
            raise JobError("no such job", "unknown")
        if job["state"] in FINAL:
            return _view(job)
    event.set()
    _set(job_id, stage="cancelling")
    return get(job_id) or {}


def payload(job_id: str) -> dict:
    with _lock:
        job = _jobs.get(job_id)
    if job is None:
        raise JobError("no such job", "unknown")
    if job["state"] != "done":
        raise JobError("the job has no result", "no_result")
    path = jobs_root() / job_id / "apply.json"
    try:
        return json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError) as e:
        raise JobError("the stored result is gone", "no_result") from e


def apply(job_id: str, mode: str, max_influences: int | None = None) -> dict:
    if mode not in ("replace", "candidate"):
        raise JobError("mode must be replace or candidate", "bad_mode")
    data = payload(job_id)
    args = {"joints": data["joints"], "weights": data["weights"] and {"mesh": data["weights"]["mesh"], "rows": data["weights"]["rows"]}, "source": data["source"], "mode": mode}
    if max_influences is not None:
        args["max_influences"] = max_influences
    reply = engine.dispatch("ai.apply", args)
    if reply.get("ok"):
        with _lock:
            if job_id in _jobs:
                _jobs[job_id]["applied"] = {"mode": mode, "at": time.time()}
    return reply


def remove(job_id: str) -> None:
    with _lock:
        job = _jobs.get(job_id)
        if job is None:
            raise JobError("no such job", "unknown")
        if job["state"] not in FINAL:
            raise JobError("cancel the job first", "running")
        _jobs.pop(job_id, None)
        _cancels.pop(job_id, None)
    shutil.rmtree(jobs_root() / job_id, ignore_errors=True)
