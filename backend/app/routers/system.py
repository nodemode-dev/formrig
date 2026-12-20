from fastapi import APIRouter, Depends, HTTPException
from fastapi.responses import PlainTextResponse

from app.core import config
from app.core.window_guard import require_window_read
from app.routers import agent
from app.services import engine, recent

router = APIRouter()
NOTICES_CAP = 16 * 1024 * 1024


@router.get("/health")
def health() -> dict:
    status = engine.status()
    return {
        "ok": True,
        "app": config.APP_NAME,
        "version": config.VERSION,
        "data": str(config.data_dir()),
        "editor_linked": agent.link_on(),
        "engine": {"native": status["native"], "version": status["version"], "form3d": status["form3d"]},
    }


@router.get("/version")
def version() -> dict:
    return {"app": config.APP_NAME, "version": config.VERSION}


@router.get("/notices", response_class=PlainTextResponse)
def notices() -> str:
    try:
        with config.notices_path().open("r", encoding="utf-8") as handle:
            text = handle.read(NOTICES_CAP + 1)
    except OSError:
        raise HTTPException(404, detail="The third-party notices are not in this build")
    if len(text) > NOTICES_CAP:
        raise HTTPException(500, detail="The third-party notices file is larger than expected")
    return text


@router.get("/capabilities")
def capabilities() -> dict:
    return {"dataDir": str(config.data_dir()), "dataDirSource": config.data_dir_source(), "native": engine.available(), "agents": {"mcp": True}}


@router.get("/recent", dependencies=[Depends(require_window_read)])
def recent_files() -> dict:
    return {"items": recent.listing()}
