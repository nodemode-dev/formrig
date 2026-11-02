from pathlib import Path
from typing import Literal

from fastapi import APIRouter, Depends, HTTPException, Request, UploadFile
from fastapi.concurrency import run_in_threadpool
from fastapi.responses import FileResponse
from pydantic import BaseModel, Field

from app.addons import registry
from app.core import config
from app.core.window_guard import require_window, require_window_read
from app.routers.engine import safe_name
from app.services import engine

router = APIRouter()
lipsync_router = APIRouter()

EXTENSIONS = {".wav", ".ogg"}
UPLOAD_LIMIT = 512 * 1024 * 1024
CHUNK = 1024 * 1024
MEDIA = {".wav": "audio/wav", ".ogg": "audio/ogg"}


def audio_dir() -> Path:
    folder = config.data_dir() / "audio"
    folder.mkdir(parents=True, exist_ok=True)
    return folder


def resolve(ref: str) -> Path:
    path = Path(ref)
    if not path.is_absolute():
        if path.name != ref:
            raise HTTPException(status_code=400, detail="audio must be a file name or an absolute path inside the audio folder")
        path = audio_dir() / ref
    path = path.resolve()
    if audio_dir().resolve() not in path.parents or path.suffix.lower() not in EXTENSIONS:
        raise HTTPException(status_code=400, detail="audio must be a .wav or .ogg file inside the audio folder")
    if not path.is_file():
        raise HTTPException(status_code=404, detail="no such audio file")
    return path


def _free(folder: Path, name: str) -> Path:
    target = folder / name
    stem, suffix = target.stem, target.suffix
    n = 2
    while target.exists():
        target = folder / f"{stem} {n}{suffix}"
        n += 1
    return target


@router.get("", dependencies=[Depends(require_window_read)], include_in_schema=False)
@router.get("/", dependencies=[Depends(require_window_read)])
def listing() -> dict:
    files = sorted(p for p in audio_dir().iterdir() if p.is_file() and p.suffix.lower() in EXTENSIONS)
    return {"items": [{"name": p.name, "path": str(p), "bytes": p.stat().st_size} for p in files]}


@router.post("/upload", dependencies=[Depends(require_window)])
async def upload(request: Request, file: UploadFile) -> dict:
    name = safe_name(file.filename)
    if not name or Path(name).suffix.lower() not in EXTENSIONS:
        raise HTTPException(status_code=415, detail="unsupported file type; use wav or ogg")
    declared = request.headers.get("content-length", "")
    if declared.isdigit() and int(declared) > UPLOAD_LIMIT + CHUNK:
        raise HTTPException(status_code=413, detail="file is larger than 512 MB")
    target = _free(audio_dir(), name)
    written = 0
    try:
        with target.open("wb") as out:
            while True:
                block = await file.read(CHUNK)
                if not block:
                    break
                written += len(block)
                if written > UPLOAD_LIMIT:
                    raise HTTPException(status_code=413, detail="file is larger than 512 MB")
                await run_in_threadpool(out.write, block)
    except BaseException:
        target.unlink(missing_ok=True)
        raise
    return {"name": target.name, "path": str(target), "bytes": written}


@router.get("/{name}", dependencies=[Depends(require_window_read)])
def fetch(name: str) -> FileResponse:
    path = resolve(name)
    return FileResponse(path, media_type=MEDIA[path.suffix.lower()], headers={"Cache-Control": "no-store"})


class Shared(BaseModel):
    audio: str = Field(max_length=1024)
    name: str | None = Field(default=None, max_length=120)
    fps: float = Field(default=30, ge=1, le=240)
    smoothing: float = Field(default=0.06, ge=0, le=0.5)


class RhubarbBody(Shared):
    dialog: str | None = Field(default=None, max_length=20000)
    recognizer: Literal["pocketSphinx", "phonetic"] = "pocketSphinx"
    extended: str = Field(default="GHX", pattern="^[GHX]{0,3}$")


def _guard() -> None:
    if not engine.available():
        raise HTTPException(status_code=503, detail=engine.UNAVAILABLE)


def _apply(args: dict) -> dict:
    reply = engine.dispatch("lipsync.apply", args)
    if not reply.get("ok"):
        raise HTTPException(status_code=422, detail=reply.get("error"))
    return reply["result"]


@lipsync_router.post("/basic", dependencies=[Depends(require_window)])
def basic(body: Shared) -> dict:
    _guard()
    path = resolve(body.audio)
    if path.suffix.lower() != ".wav":
        raise HTTPException(status_code=415, detail="the basic method reads WAV files only")
    reply = engine.dispatch("lipsync.basic", {"wav": str(path)})
    if not reply.get("ok"):
        raise HTTPException(status_code=422, detail=reply.get("error"))
    made = reply["result"]
    args = {"cues": made["cues"], "jaw": made["jaw"], "audio": str(path), "source": "basic", "fps": body.fps, "smoothing": body.smoothing}
    if body.name:
        args["name"] = body.name
    return {"source": "basic", "duration": made["duration"], "cues": len(made["cues"]), "applied": _apply(args)}


@lipsync_router.post("/rhubarb", dependencies=[Depends(require_window)])
def rhubarb_route(body: RhubarbBody) -> dict:
    _guard()
    module = registry.get("rhubarb")
    if module is None or not module.status()["installed"]:
        raise HTTPException(status_code=409, detail={"addon": "rhubarb"})
    path = resolve(body.audio)
    try:
        made = module.analyze(path, body.dialog, body.recognizer, body.extended)
    except registry.AddonError as e:
        raise HTTPException(status_code=502, detail=e.message) from e
    args = {"cues": made["cues"], "audio": str(path), "source": "rhubarb", "fps": body.fps, "smoothing": body.smoothing}
    if body.name:
        args["name"] = body.name
    return {"source": "rhubarb", "duration": made["duration"], "cues": len(made["cues"]), "applied": _apply(args)}


@lipsync_router.post("/audio2face", dependencies=[Depends(require_window)])
def audio2face_route(body: Shared) -> None:
    raise HTTPException(status_code=409, detail={"addon": "audio2face"})
