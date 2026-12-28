import json
import os
import threading
import time
from pathlib import Path

from fastapi import HTTPException

from app.core import config
from app.services import engine, events

SUFFIX = ".frgreturn"
FORMATS = {".glb", ".gltf", ".fbx"}
INTERVAL = 0.5
ENGINES = {"unity", "unreal"}
_lock = threading.RLock()
_stop = threading.Event()
_thread: threading.Thread | None = None
_cache: dict[str, tuple[float, int, dict]] = {}


def send_folder() -> Path:
    return config.data_dir() / "GoF"


def return_folder() -> Path:
    return send_folder() / "Return"


def records_folder() -> Path:
    return send_folder() / ".sends"


def _state_path() -> Path:
    return config.data_dir() / "gof_returns.json"


def _engine_path() -> Path:
    return config.data_dir() / "engine.json"


def _json(path: Path) -> dict:
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return {}
    return data if isinstance(data, dict) else {}


def _write_json(path: Path, data: dict) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = path.with_suffix(path.suffix + ".tmp")
    tmp.write_text(json.dumps(data, indent=2), encoding="utf-8")
    tmp.replace(path)


def whole(value, other: int = 0) -> int:
    try:
        return int(value)
    except (TypeError, ValueError, OverflowError):
        return other


def _state() -> dict:
    return _json(_state_path())


def _set_state(manifest: str, **fields) -> dict:
    with _lock:
        state = _state()
        entry = {**(state.get(manifest) if isinstance(state.get(manifest), dict) else {}), **fields}
        entry = {k: v for k, v in entry.items() if v is not None}
        state[manifest] = entry
        _write_json(_state_path(), state)
        return entry


def write_record(entry: dict, stamp: dict) -> str:
    name = f"{int(entry['id'])}.json"
    record = {**stamp, "id": entry["id"], "doc": stamp.get("doc"), "name": entry.get("name"), "sent": entry.get("sent"), "target": entry.get("target"), "file": entry.get("file")}
    record["joint_names"] = record.pop("joints", [])
    _write_json(records_folder() / name, record)
    return f".sends/{name}"


def record_for(send_id) -> dict | None:
    try:
        number = int(send_id)
    except (TypeError, ValueError):
        return None
    found = _json(records_folder() / f"{number}.json")
    return found or None


def read_manifest(path: Path) -> dict:
    data = _json(path)
    file = data.get("file")
    if data.get("frgreturn") != 1 or not isinstance(file, str) or Path(file).name != file or Path(file).suffix.lower() not in FORMATS:
        raise HTTPException(status_code=422, detail=f"{path.name} is not a FormRig return: it needs frgreturn 1 and the name of a glb, gltf or fbx file beside it")
    if not (path.parent / file).is_file():
        raise HTTPException(status_code=404, detail=f"{file} is listed in {path.name} but is not in {path.parent}")
    return data


def _manifest_path(raw: str) -> Path:
    path = Path(raw)
    if not path.is_absolute() or path.suffix.lower() != SUFFIX:
        raise HTTPException(status_code=422, detail=f"the path must be an absolute path to a {SUFFIX} file")
    if not path.is_file():
        raise HTTPException(status_code=404, detail=f"{path} is not a file")
    return path


def _mark(path: Path, data: dict) -> dict:
    try:
        written = path.stat().st_mtime_ns
    except OSError as e:
        raise HTTPException(status_code=404, detail=f"{path} is not a file") from e
    return {"sent": whole(data.get("sent")), "written": written}


def _changed(kept, mark: dict) -> bool:
    return "sent" in kept and any(kept.get(k) != v for k, v in mark.items())


def _item(path: Path, state: dict) -> dict | None:
    try:
        data = read_manifest(path)
    except HTTPException:
        return None
    kept = state.get(str(path)) if isinstance(state.get(str(path)), dict) else {}
    out = {
        "manifest": str(path),
        "file": data["file"],
        "app": data.get("app") if data.get("app") in ENGINES else "other",
        "send": data.get("send"),
        "doc": data.get("doc"),
        "sent": whole(data.get("sent")),
        "status": kept.get("status", "new"),
    }
    if isinstance(kept.get("summary"), dict):
        out["summary"] = kept["summary"]
    return out


def _paths() -> list[Path]:
    seen: dict[str, Path] = {}
    folder = return_folder()
    if folder.is_dir():
        for p in folder.glob(f"*{SUFFIX}"):
            seen[str(p)] = p
    for key in _state():
        p = Path(key)
        if key not in seen and p.suffix.lower() == SUFFIX and p.is_file():
            seen[key] = p
    return list(seen.values())


def listing() -> list[dict]:
    state = _state()
    items = [i for i in (_item(p, state) for p in _paths()) if i]
    items.sort(key=lambda i: i["sent"], reverse=True)
    return items


def _announce(item: dict) -> None:
    events.publish("gof.return", manifest=item["manifest"], file=item["file"], app=item["app"], status=item["status"])


def register(raw: str, announce: bool = True) -> dict:
    path = _manifest_path(raw)
    data = read_manifest(path)
    mark = _mark(path, data)
    with _lock:
        kept = _state().get(str(path))
        fresh = not isinstance(kept, dict) or _changed(kept, mark)
        if fresh:
            _set_state(str(path), status="new", at=int(time.time()), summary=None, applied_at=None, **mark)
        elif kept.get("status") == "dismissed" and announce:
            _set_state(str(path), status="new", **mark)
        elif "sent" not in kept:
            _set_state(str(path), **mark)
    item = _item(path, _state())
    if item is None:
        raise HTTPException(status_code=422, detail=f"{path.name} could not be read")
    if announce and (fresh or item["status"] == "new"):
        _announce(item)
    return item


def _args(path: Path, data: dict) -> dict:
    args = {"path": str((path.parent / data["file"]).resolve()), "engine": data.get("app") if data.get("app") in ENGINES else "other"}
    record = record_for(data.get("send"))
    if record:
        args["record"] = record
    return args


def _run(command: str, args: dict) -> dict:
    if not engine.available():
        raise HTTPException(status_code=503, detail=engine.UNAVAILABLE)
    reply = engine.dispatch(command, args)
    if not reply.get("ok"):
        error = reply.get("error") or {}
        status = 409 if error.get("code") == "not_lined_up" else 422
        raise HTTPException(status_code=status, detail=error.get("message") or "the engine could not read the returned file")
    return reply.get("result") or {}


def _summary(report: dict) -> dict:
    rows = report.get("rows") or {}
    joints = report.get("joints") or {}
    shapes = report.get("shapes") or {}
    return {
        "lined_up": report.get("lined_up"),
        "rows_edited": rows.get("edited"),
        "joints_added": len(joints.get("added") or []),
        "joints_renamed": len(joints.get("renamed") or []),
        "shapes_changed": len(shapes.get("changed") or []),
    }


def inspect(raw: str) -> dict:
    path = _manifest_path(raw)
    data = read_manifest(path)
    mark = _mark(path, data)
    report = _run("roundtrip.inspect", _args(path, data))
    with _lock:
        kept = _state().get(str(path)) or {}
        if not _changed(kept, mark):
            if kept.get("status") not in ("applied", "dismissed"):
                _set_state(str(path), status="inspected")
            _set_state(str(path), summary=_summary(report))
    return {"manifest": str(path), "report": report}


def apply(raw: str, shapes: bool = False, method: str = "rows") -> dict:
    path = _manifest_path(raw)
    data = read_manifest(path)
    mark = _mark(path, data)
    result = _run("roundtrip.apply", {**_args(path, data), "shapes": shapes, "method": method})
    report = result.get("roundtrip") or {}
    _set_state(str(path), status="applied", summary=_summary(report), applied_at=int(time.time()), **mark)
    return {"manifest": str(path), "report": report, "applied": result.get("applied")}


def dismiss(raw: str) -> dict:
    path = _manifest_path(raw)
    _set_state(str(path), status="dismissed")
    return {"manifest": str(path), "status": "dismissed"}


def _scan() -> None:
    folder = return_folder()
    if not folder.is_dir():
        return
    state = _state()
    for p in folder.glob(f"*{SUFFIX}"):
        key = str(p)
        try:
            info = p.stat()
        except OSError:
            continue
        stamp = (info.st_mtime, info.st_size)
        kept = state.get(key)
        known = isinstance(kept, dict)
        if known and kept.get("written") == info.st_mtime_ns:
            continue
        old = _cache.get(key)
        if old is None or (old[0], old[1]) != (stamp[0], stamp[1]):
            _cache[key] = (stamp[0], stamp[1], {})
            continue
        try:
            register(key, announce=not known or "sent" in kept)
        except HTTPException:
            continue


def _loop() -> None:
    while not _stop.wait(INTERVAL):
        try:
            _scan()
        except Exception:
            continue


def publish_engine() -> None:
    _write_json(
        _engine_path(),
        {
            "port": config.engine_port(),
            "pid": os.getpid(),
            "started": int(time.time()),
            "version": config.VERSION,
            "data": str(config.data_dir()),
            "gof": str(send_folder()),
            "return": str(return_folder()),
        },
    )


def retract_engine() -> None:
    path = _engine_path()
    if _json(path).get("pid") == os.getpid():
        try:
            path.unlink()
        except OSError:
            return


def start() -> None:
    global _thread
    publish_engine()
    if _thread is not None and _thread.is_alive():
        return
    _stop.clear()
    _thread = threading.Thread(target=_loop, name="gof-return", daemon=True)
    _thread.start()


def stop() -> None:
    _stop.set()
    retract_engine()
