import asyncio
import mimetypes
from contextlib import asynccontextmanager

from fastapi import FastAPI
from fastapi.middleware.cors import CORSMiddleware
from fastapi.staticfiles import StaticFiles

from app.core import config, quiet_log
from app.core.isolation import CrossOriginIsolation
from app.core.local_guard import LocalGuard
from app.routers import addons, audio, engine, events, export, face, library, system
from app.services import events as bus

mimetypes.add_type("text/javascript", ".js")
mimetypes.add_type("text/javascript", ".mjs")
mimetypes.add_type("text/css", ".css")
mimetypes.add_type("application/wasm", ".wasm")


@asynccontextmanager
async def lifespan(_: FastAPI):
    quiet_log.install()
    bus.bind(asyncio.get_running_loop())
    yield


app = FastAPI(title=config.APP_NAME, version=config.VERSION, lifespan=lifespan)
app.add_middleware(CORSMiddleware, allow_origins=config.cors_origins(), allow_methods=["*"], allow_headers=["*"], expose_headers=["x-frg-epoch", "x-frg-counts"])
app.add_middleware(CrossOriginIsolation)
app.add_middleware(LocalGuard, origins=config.window_origins())
app.include_router(system.router, prefix="/api")
app.include_router(engine.router, prefix="/api/engine")
app.include_router(events.router, prefix="/api")
app.include_router(library.router, prefix="/api/library")
app.include_router(addons.router, prefix="/api/addons")
app.include_router(export.router, prefix="/api/export")
app.include_router(face.router, prefix="/api/face")
app.include_router(audio.router, prefix="/api/audio")
app.include_router(audio.lipsync_router, prefix="/api/lipsync")

dist = config.dist_dir()
if dist is not None:
    app.mount("/", StaticFiles(directory=dist, html=True), name="frontend")
