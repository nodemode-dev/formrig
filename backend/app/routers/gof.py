import hashlib
import json
import os
import threading
import time
import urllib.error
import urllib.request
from pathlib import Path

from fastapi import APIRouter, Depends, HTTPException
from fastapi.concurrency import run_in_threadpool
from fastapi.responses import JSONResponse
from pydantic import BaseModel, Field

from app.core import config
from app.core.window_guard import require_window, require_window_read
from app.services import engine, formportal_paths, gof_return

router = APIRouter()

MANIFEST = "gof.json"
READABLE = {".glb", ".gltf", ".fbx", ".vrm", ".obj"}
TARGETS = {
    "formcraft": ("glb", "blender"),
    "formfabric": ("glb", "blender"),
    "formsurface": ("glb", "blender"),
    "blender": ("glb", "blender"),
    "unity": ("fbx", "unity"),
    "unreal": ("fbx", "unreal"),
    "any": ("glb", "blender"),
}
_lock = threading.Lock()


def receive_folder() -> Path:
    raw = os.environ.get("FORMSCULPT_GOF", "").strip()
    return Path(raw).expanduser() if raw else Path.home() / "Formsculpt" / "GoF"


def send_folder() -> Path:
    return config.data_dir() / "GoF"


def _seen_path() -> Path:
    return config.data_dir() / "gof_seen.json"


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


def _meant_for_rig(entry: dict) -> bool:
    file = entry.get("file")
    if not isinstance(file, str) or Path(file).name != file:
        return False
    if entry.get("target") == "formrig":
        return True
    return entry.get("format") == "glb" or file.lower().endswith(".glb")


def inbox() -> dict:
    folder = receive_folder()
    objects = _json(folder / MANIFEST).get("objects", [])
    seen = _json(_seen_path())
    items = []
    for entry in objects if isinstance(objects, list) else []:
        if not isinstance(entry, dict) or not _meant_for_rig(entry):
            continue
        sent = gof_return.whole(entry.get("sent"))
        present = (folder / entry["file"]).is_file()
        items.append({**entry, "present": present, "imported": present and gof_return.whole(seen.get(entry["file"]), -1) >= sent})
    return {"folder": str(folder), "exists": folder.is_dir(), "entries": items}


def outbox() -> dict:
    folder = send_folder()
    objects = _json(folder / MANIFEST).get("objects", [])
    return {"folder": str(folder), "objects": objects if isinstance(objects, list) else []}


SERVICES = {
    "formcraft": ("FORMCRAFT_SERVICE", "FORMCRAFT_PORT", 8290),
    "formfabric": ("FORMFABRIC_SERVICE", "FORMFABRIC_PORT", 8280),
    "formsurface": ("FORMSURFACE_SERVICE", "FORMSURFACE_PORT", 8766),
}
PROBE_TTL = 3.0
_opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))
_probes: dict[str, tuple[float, dict]] = {}
_probe_lock = threading.Lock()


def _service(target: str) -> str:
    url_env, port_env, port = SERVICES[target]
    given = os.environ.get(url_env, "").strip()
    if given:
        return given.rstrip("/")
    raw = os.environ.get(port_env, "").strip()
    return f"http://127.0.0.1:{int(raw) if raw.isdigit() and int(raw) > 0 else port}"


def _probe(target: str) -> dict:
    now = time.monotonic()
    with _probe_lock:
        cached = _probes.get(target)
        if cached and now - cached[0] < PROBE_TTL:
            return cached[1]
        try:
            with _opener.open(_service(target) + "/api/health", timeout=0.6) as reply:
                data = json.loads(reply.read().decode() or "{}")
            found = {"running": True}
            if isinstance(data, dict) and isinstance(data.get("version"), str):
                found["version"] = data["version"]
        except (urllib.error.URLError, OSError, ValueError):
            found = {"running": False}
        _probes[target] = (time.monotonic(), found)
        return found


def _installed(target: str) -> dict:
    found = formportal_paths.installed(target)
    return {"installed": found is not None, "install_path": str(found) if found else None, "portal_folder": str(formportal_paths.apps_folder(target) / target)}


@router.get("", dependencies=[Depends(require_window_read)])
def status() -> dict:
    targets = [{"id": t, "format": f, "profile": p, **({**_probe(t), **_installed(t)} if t in SERVICES else {})} for t, (f, p) in TARGETS.items()]
    return {"receive": inbox(), "send": outbox(), "targets": targets, "returns": gof_return.listing()}


class Manifest(BaseModel):
    manifest: str = Field(min_length=1, max_length=4096)
    shapes: bool = False
    method: str = Field(default="rows", pattern="^(rows|transfer)$")


class Opened(BaseModel):
    path: str = Field(min_length=1, max_length=4096)


@router.post("/return/inspect", dependencies=[Depends(require_window)])
async def return_inspect(body: Manifest) -> dict:
    return await run_in_threadpool(gof_return.inspect, body.manifest)


@router.post("/return/apply", dependencies=[Depends(require_window)])
async def return_apply(body: Manifest) -> dict:
    return await run_in_threadpool(gof_return.apply, body.manifest, body.shapes, body.method)


@router.post("/return/dismiss", dependencies=[Depends(require_window)])
async def return_dismiss(body: Manifest) -> dict:
    return await run_in_threadpool(gof_return.dismiss, body.manifest)


@router.post("/return/open", dependencies=[Depends(require_window)])
async def return_open(body: Opened) -> dict:
    return await run_in_threadpool(gof_return.register, body.path)


class Take(BaseModel):
    file: str = Field(min_length=1, max_length=255)


def _take(file: str) -> dict:
    if not engine.available():
        raise HTTPException(status_code=503, detail=engine.UNAVAILABLE)
    folder = receive_folder()
    source = folder / file
    if Path(file).name != file or source.suffix.lower() not in READABLE or not source.is_file():
        raise HTTPException(status_code=404, detail=f"{file} is not a model file in the GoF folder {folder}")
    reply = engine.dispatch("file.import", {"path": str(source)})
    if not reply.get("ok"):
        error = reply.get("error") or {}
        raise HTTPException(status_code=422, detail=error.get("message") or "the engine could not import the file")
    with _lock:
        seen = _json(_seen_path())
        entry = next((e for e in inbox()["entries"] if e["file"] == file), None)
        seen[file] = gof_return.whole((entry or {}).get("sent")) or int(time.time())
        _write_json(_seen_path(), seen)
    return {"file": file, "imported": True, "summary": reply.get("result")}


@router.post("/import", dependencies=[Depends(require_window)])
async def take(body: Take) -> dict:
    return await run_in_threadpool(_take, body.file)


class Send(BaseModel):
    target: str = Field(min_length=1, max_length=40)
    profile: str | None = Field(default=None, max_length=40)
    options: dict = Field(default_factory=dict)
    name: str | None = Field(default=None, max_length=120)


def _stem(name: str) -> str:
    stem = "".join(c if c.isascii() and c.isalnum() else "_" for c in name).strip("_")
    return stem or "FormRig"


def _file_name(name: str, target: str, fmt: str, objects: list) -> str:
    plain = f"{_stem(name)}_{target}.{fmt}"
    taken = [o.get("label") or o.get("name") for o in objects if isinstance(o, dict) and str(o.get("file")).casefold() == plain.casefold()]
    if not taken or name in taken:
        return plain
    mark = hashlib.sha256(name.encode("utf-8", "replace")).hexdigest()[:6]
    return f"{_stem(name)}_{mark}_{target}.{fmt}"


def _profile(profiles: list[dict], wanted: str) -> dict:
    found = next((p for p in profiles if p.get("id") == wanted), None)
    if found is None:
        raise HTTPException(status_code=422, detail=f"no export profile named {wanted}")
    return found


def _send(body: Send) -> dict:
    if not engine.available():
        raise HTTPException(status_code=503, detail=engine.UNAVAILABLE)
    if body.target not in TARGETS:
        raise HTTPException(status_code=422, detail=f"unknown target {body.target}; one of {', '.join(TARGETS)}")
    fmt, profile_id = TARGETS[body.target]
    profile_id = body.profile or profile_id
    summary = engine.dispatch("doc.summary", {})
    if not summary.get("ok"):
        raise HTTPException(status_code=422, detail="there is nothing to send")
    info = summary["result"]
    if not info.get("meshes") and not info.get("skeleton"):
        raise HTTPException(status_code=422, detail="there is nothing to send")
    profiles = (engine.dispatch("export.profiles", {}).get("result") or {}).get("profiles", [])
    profile = _profile(profiles, profile_id)
    options = dict(body.options)
    if "format" not in options and profile_id in {"blender", "maya"}:
        options["format"] = fmt
    fmt = options.get("format") or profile.get("format") or fmt
    name = body.name or info.get("name") or "FormRig"
    folder = send_folder()
    folder.mkdir(parents=True, exist_ok=True)
    file = _file_name(name, body.target, fmt, outbox()["objects"])
    path = folder / file
    reply = engine.dispatch("export.run", {"profile": profile_id, "path": str(path), "options": options, "overwrite": True}, notify=False)
    if not reply.get("ok"):
        error = reply.get("error") or {}
        return JSONResponse(status_code=422, content={"detail": error.get("message") or "the export failed", "code": error.get("code")})
    report = reply["result"]
    if not report.get("written"):
        return JSONResponse(status_code=422, content={"detail": report.get("message") or "nothing was written", "findings": report.get("findings", []), "summary": report.get("summary")})
    fbx = profile.get("fbx") or {}
    unit = options.get("unit") or (fbx.get("unit") if fmt == "fbx" else None) or profile.get("unit") or "m"
    axis = options.get("axis") or (fbx.get("axis") if fmt == "fbx" else None) or profile.get("axis") or "y_up"
    meshes = info.get("meshes") or []
    joints = len((info.get("skeleton") or {}).get("joints") or [])
    entry = {
        "id": int(time.time() * 1000) % 100000000,
        "name": info.get("name") or _stem(name),
        "file": file,
        "format": fmt,
        "target": body.target,
        "revision": engine.epoch(),
        "vertices": sum(int(m.get("vertices", 0)) for m in meshes),
        "triangles": sum(int(m.get("triangles", 0)) for m in meshes),
        "sent": int(time.time()),
        "returns": body.target in ("unity", "unreal"),
        "units": unit,
        "up": "z" if axis == "z_up" else "y",
        "scale": 100.0 if unit == "cm" else 1.0,
        "skin": any(bool(m.get("skinned")) for m in meshes),
        "joints": joints,
        "profile": profile_id,
    }
    if body.name:
        entry["label"] = body.name
    stamp = engine.dispatch("roundtrip.stamp", {}, notify=False)
    if stamp.get("ok"):
        entry["doc"] = stamp["result"].get("doc")
        entry["record"] = gof_return.write_record(entry, stamp["result"])
    with _lock:
        manifest_path = folder / MANIFEST
        objects = _json(manifest_path).get("objects", [])
        objects = [o for o in objects if isinstance(o, dict) and o.get("file") != file]
        objects.append(entry)
        _write_json(
            manifest_path,
            {"gof": 1, "app": "formrig", "version": config.VERSION, "up_axis": "y", "mm_per_unit": None, "objects": objects},
        )
    return {"path": str(path), "manifest": str(manifest_path), "entry": entry, "findings": report.get("findings", []), "fixed": report.get("fixed", []), "bytes": report.get("bytes")}


@router.post("/send", dependencies=[Depends(require_window)])
async def send(body: Send):
    return await run_in_threadpool(_send, body)
