from fastapi import APIRouter, Depends

from app.core import config
from app.core.window_guard import require_window_read
from app.routers import agent
from app.services import engine, recent

router = APIRouter()


@router.get("/health")
def health() -> dict:
    status = engine.status()
    return {
        "ok": True,
        "app": config.APP_NAME,
        "version": config.VERSION,
        "data": str(config.data_dir()),
        "editor_linked": agent.link_on(),
        "engine": {"native": status["native"], "version": status["version"]},
    }


@router.get("/version")
def version() -> dict:
    return {"app": config.APP_NAME, "version": config.VERSION}


@router.get("/capabilities")
def capabilities() -> dict:
    return {"dataDir": str(config.data_dir()), "dataDirSource": config.data_dir_source(), "native": engine.available(), "agents": {"mcp": True}}


@router.get("/recent", dependencies=[Depends(require_window_read)])
def recent_files() -> dict:
    return {"items": recent.listing()}
