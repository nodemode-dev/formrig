import asyncio
import mimetypes
from contextlib import asynccontextmanager

from fastapi import FastAPI
from fastapi.middleware.cors import CORSMiddleware
from fastapi.staticfiles import StaticFiles

from app.core import config, quiet_log
from app.core.isolation import CrossOriginIsolation
from app.core.local_guard import LocalGuard
from app.routers import addons, agent, assistant, audio, cloud, engine, events, export, face, files, gof, library, models, system
from app.services import events as bus
from app.services import gof_return, keys
from app.routers import terminal
from app.services import claude_code
from app.services import terminal as terminals

mimetypes.add_type("text/javascript", ".js")
mimetypes.add_type("text/javascript", ".mjs")
mimetypes.add_type("text/css", ".css")
mimetypes.add_type("application/wasm", ".wasm")


@asynccontextmanager
async def lifespan(_: FastAPI):
    quiet_log.install()
    if not keys.started() and not config.is_android():
        try:
            keys.start()
        except keys.SecretsError as err:
            print(f"[formrig] keys: {err}", flush=True)
    bus.bind(asyncio.get_running_loop())
    gof_return.start()
    claude_code.sweep()
    terminals.bind(asyncio.get_running_loop())
    yield
    shutdown()


def shutdown() -> None:
    gof_return.stop()
    terminals.close_all()
    claude_code.revoke_all()


app = FastAPI(title=config.APP_NAME, version=config.VERSION, lifespan=lifespan)
app.add_middleware(CORSMiddleware, allow_origins=config.cors_origins(), allow_methods=["*"], allow_headers=["*"], expose_headers=["x-frg-epoch", "x-frg-counts"])
app.add_middleware(CrossOriginIsolation)
app.add_middleware(LocalGuard, origins=config.window_origins())
app.include_router(system.router, prefix="/api")
app.include_router(engine.router, prefix="/api/engine")
app.include_router(events.router, prefix="/api")
app.include_router(library.router, prefix="/api/library")
app.include_router(addons.router, prefix="/api/addons")
app.include_router(models.router, prefix="/api/models")
app.include_router(cloud.router, prefix="/api/cloud")
app.include_router(export.router, prefix="/api/export")
app.include_router(face.router, prefix="/api/face")
app.include_router(files.router, prefix="/api/files")
app.include_router(audio.router, prefix="/api/audio")
app.include_router(audio.lipsync_router, prefix="/api/lipsync")
app.include_router(gof.router, prefix="/api/gof")
app.include_router(agent.router, prefix="/api")
app.include_router(terminal.router)
app.include_router(assistant.router, prefix="/api")

dist = config.dist_dir()
if dist is not None:
    app.mount("/", StaticFiles(directory=dist, html=True), name="frontend")
