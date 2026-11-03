from pathlib import Path
from typing import Literal

from fastapi import APIRouter, Depends, HTTPException, Request, UploadFile
from fastapi.concurrency import run_in_threadpool

from app.core import config
from app.core.window_guard import require_window
from app.routers import audio
from app.routers.engine import CHUNK, UPLOAD_LIMIT, safe_name

router = APIRouter()

MOTION = {".fbx", ".bvh", ".asf", ".amc", ".glb", ".gltf"}
WEIGHTS = {".json", ".xml"}


def imports_dir() -> Path:
    folder = config.data_dir() / "imports"
    folder.mkdir(parents=True, exist_ok=True)
    return folder


async def _keep(file: UploadFile, target: Path, limit: int) -> int:
    written = 0
    try:
        with target.open("wb") as out:
            while True:
                block = await file.read(CHUNK)
                if not block:
                    break
                written += len(block)
                if written > limit:
                    raise HTTPException(status_code=413, detail="file is larger than " + ("2 GB" if limit == UPLOAD_LIMIT else "512 MB"))
                await run_in_threadpool(out.write, block)
    except BaseException:
        target.unlink(missing_ok=True)
        raise
    return written


@router.post("/store", dependencies=[Depends(require_window)])
async def store(request: Request, file: UploadFile, kind: Literal["motion", "audio", "weights"] = "motion") -> dict:
    name = safe_name(file.filename)
    allowed = {"motion": MOTION, "audio": audio.EXTENSIONS, "weights": WEIGHTS}[kind]
    if not name or Path(name).suffix.lower() not in allowed:
        raise HTTPException(status_code=415, detail="unsupported file type; use " + ", ".join(sorted(e[1:] for e in allowed)))
    limit = UPLOAD_LIMIT if kind == "motion" else audio.UPLOAD_LIMIT
    declared = request.headers.get("content-length", "")
    if declared.isdigit() and int(declared) > limit + CHUNK:
        raise HTTPException(status_code=413, detail="file is larger than " + ("2 GB" if kind == "motion" else "512 MB"))
    target = audio._free(audio.audio_dir(), name) if kind == "audio" else imports_dir() / name
    written = await _keep(file, target, limit)
    return {"name": target.name, "path": str(target), "bytes": written, "kind": kind}
