import re
from pathlib import Path
from typing import Any

from fastapi import APIRouter, Depends, HTTPException, Query, Request, UploadFile
from fastapi.concurrency import run_in_threadpool
from fastapi.responses import Response
from pydantic import BaseModel, Field

from app.core import config
from app.core.window_guard import require_window, require_window_read
from app.services import engine

router = APIRouter()

EXTENSIONS = {".glb", ".gltf", ".fbx", ".obj", ".stl", ".ply", ".vrm", ".frig", ".bvh", ".asf", ".amc"}
UPLOAD_LIMIT = 2 * 1024 * 1024 * 1024
CHUNK = 1024 * 1024
_UNSAFE = re.compile(r"[^A-Za-z0-9._ -]")


class Call(BaseModel):
    name: str = Field(max_length=120)
    args: dict[str, Any] = Field(default_factory=dict)


def _guard() -> None:
    if not engine.available():
        raise HTTPException(status_code=503, detail=engine.UNAVAILABLE)


def safe_name(raw: str | None) -> str:
    base = (raw or "").replace("\\", "/").rsplit("/", 1)[-1]
    base = _UNSAFE.sub("_", base).strip(" .")
    stem, dot, ext = base.rpartition(".")
    if not dot or not stem:
        return ""
    return f"{stem[:120]}.{ext.lower()}"


@router.get("/catalogue")
def catalogue() -> dict:
    _guard()
    return engine.catalogue()


@router.post("/dispatch", dependencies=[Depends(require_window)])
def dispatch(call: Call) -> dict:
    _guard()
    return engine.dispatch(call.name, call.args)


@router.get("/glb", dependencies=[Depends(require_window_read)])
def glb() -> Response:
    _guard()
    epoch, data = engine.glb()
    headers = {"x-frg-epoch": str(epoch), "Cache-Control": "no-store"}
    if not data:
        return Response(status_code=204, headers=headers)
    return Response(content=data, media_type="model/gltf-binary", headers=headers)


@router.get("/weights", dependencies=[Depends(require_window_read)])
def weights(joint: int = Query(-1, ge=-1, le=65535)) -> Response:
    _guard()
    try:
        epoch, counts, data = engine.weights(joint)
    except ValueError as e:
        raise HTTPException(status_code=400, detail=str(e)) from e
    headers = {"x-frg-epoch": str(epoch), "Cache-Control": "no-store"}
    if not data:
        return Response(status_code=204, headers=headers)
    headers["x-frg-counts"] = ",".join(str(c) for c in counts)
    return Response(content=data, media_type="application/octet-stream", headers=headers)


@router.get("/preview_pack", dependencies=[Depends(require_window_read)])
def preview_pack(mesh: int = Query(..., ge=0), iterations: int = Query(10), step: float = Query(0.5)) -> Response:
    _guard()
    try:
        epoch, data = engine.preview_pack(mesh, iterations, step)
    except ValueError as e:
        raise HTTPException(status_code=400, detail=str(e)) from e
    return Response(content=data, media_type="application/octet-stream", headers={"x-frg-epoch": str(epoch), "Cache-Control": "no-store"})


@router.post("/upload", dependencies=[Depends(require_window)])
async def upload(request: Request, file: UploadFile, purpose: str = Query("open", pattern="^(open|clip)$")) -> dict:
    _guard()
    name = safe_name(file.filename)
    ext = Path(name).suffix.lower()
    if not name or ext not in EXTENSIONS:
        raise HTTPException(status_code=415, detail="unsupported file type; use " + ", ".join(sorted(e[1:] for e in EXTENSIONS)))
    declared = request.headers.get("content-length", "")
    if declared.isdigit() and int(declared) > UPLOAD_LIMIT + CHUNK:
        raise HTTPException(status_code=413, detail="file is larger than 2 GB")
    folder = config.data_dir() / "imports"
    folder.mkdir(parents=True, exist_ok=True)
    target = folder / name
    written = 0
    try:
        with target.open("wb") as out:
            while True:
                block = await file.read(CHUNK)
                if not block:
                    break
                written += len(block)
                if written > UPLOAD_LIMIT:
                    raise HTTPException(status_code=413, detail="file is larger than 2 GB")
                await run_in_threadpool(out.write, block)
    except BaseException:
        target.unlink(missing_ok=True)
        raise
    if purpose == "clip":
        if ext == ".asf":
            return {"ok": True, "result": {"stored": str(target), "waiting_for": "amc"}}
        command = "anim.import"
    elif ext in (".bvh", ".asf", ".amc"):
        raise HTTPException(status_code=415, detail="a BVH, ASF or AMC file holds motion only; import it as a clip")
    else:
        command = "file.open" if ext == ".frig" else "file.import"
    return await run_in_threadpool(engine.dispatch, command, {"path": str(target)})
