import json
from pathlib import Path

from fastapi import APIRouter, Depends, HTTPException, Request
from fastapi.concurrency import run_in_threadpool
from pydantic import BaseModel

from app.core import config
from app.core.window_guard import from_window, require_window, require_window_read
from app.services import engine, gof_return

router = APIRouter()

RIGS = {".glb", ".gltf", ".fbx", ".vrm", ".frig"}
REFUSAL = "turn on Agent link in FormRig, or send the window token, to push a file to an open FormRig"
UNSAVED = "FormRig has unsaved changes; save or close the open project in the window before opening another .frig"


def _link_path() -> Path:
    return config.data_dir() / "agent_link.json"


def link_on() -> bool:
    try:
        return bool(json.loads(_link_path().read_text()).get("link"))
    except (OSError, ValueError, AttributeError):
        return False


class Link(BaseModel):
    on: bool


@router.get("/agent/link", dependencies=[Depends(require_window_read)])
def link_status() -> dict:
    return {"link": link_on()}


@router.post("/agent/link", dependencies=[Depends(require_window)])
def link_set(body: Link) -> dict:
    path = _link_path()
    tmp = path.with_suffix(".json.tmp")
    tmp.write_text(json.dumps({"link": body.on}))
    tmp.replace(path)
    return {"link": body.on}


def _unsaved() -> bool:
    reply = engine.dispatch("doc.summary", {}, notify=False)
    return not reply.get("ok") or bool((reply.get("result") or {}).get("dirty"))


def _load_rig(args: dict, window: bool = False) -> dict:
    raw = args.get("path")
    if not isinstance(raw, str) or not raw:
        raise HTTPException(status_code=400, detail="load_rig needs a path")
    path = Path(raw)
    if not path.is_absolute():
        raise HTTPException(status_code=422, detail="the path must be absolute")
    if path.suffix.lower() not in RIGS:
        raise HTTPException(status_code=415, detail=f"load_rig reads {', '.join(sorted(RIGS))}")
    if not path.is_file():
        raise HTTPException(status_code=404, detail=f"{path} is not a file")
    if not engine.available():
        raise HTTPException(status_code=503, detail=engine.UNAVAILABLE)
    command = "file.open" if path.suffix.lower() == ".frig" else "file.import"
    if command == "file.open" and not window and _unsaved():
        raise HTTPException(status_code=409, detail=UNSAVED)
    reply = engine.dispatch(command, {"path": str(path)})
    if not reply.get("ok"):
        error = reply.get("error") or {}
        raise HTTPException(status_code=422, detail=error.get("message") or "the engine could not load the file")
    return reply.get("result") or {}


def _apply_return(args: dict) -> dict:
    raw = args.get("path")
    if not isinstance(raw, str) or not raw:
        raise HTTPException(status_code=400, detail="apply_return needs the path of a .frgreturn file")
    item = gof_return.register(raw)
    done = gof_return.apply(raw) if args.get("apply") is True else gof_return.inspect(raw)
    return {"return": item, **done}


@router.post("/agent")
async def agent(request: Request) -> dict:
    window = from_window(request.headers)
    if not (window or link_on()):
        raise HTTPException(status_code=403, detail=REFUSAL)
    try:
        body = await request.json()
    except ValueError:
        body = None
    if not isinstance(body, dict):
        raise HTTPException(status_code=400, detail="the body must be a JSON object")
    command = body.get("command")
    args = body.get("args") if isinstance(body.get("args"), dict) else {k: v for k, v in body.items() if k != "command"}
    if command == "apply_return":
        return {"command": command, "result": await run_in_threadpool(_apply_return, args)}
    if command != "load_rig":
        raise HTTPException(status_code=400, detail="the command must be load_rig or apply_return")
    return {"command": command, "result": await run_in_threadpool(_load_rig, args, window)}
