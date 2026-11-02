import base64
import tempfile
from pathlib import Path

from fastapi import APIRouter, Depends, HTTPException
from fastapi.responses import JSONResponse
from pydantic import BaseModel, Field

from app.addons import mediapipe
from app.addons.registry import AddonError
from app.core.window_guard import require_window
from app.services import engine

router = APIRouter()


class AiLandmarks(BaseModel):
    count: int = Field(3, ge=3, le=5)
    size: int = Field(512, ge=128, le=1024)
    confidence: float = Field(0.3, ge=0.05, le=0.95)
    forward: list[float] | None = Field(None, min_length=3, max_length=3)
    dry_run: bool = False


def _fail(reply: dict, status: int = 422) -> HTTPException:
    error = reply.get("error") or {}
    return HTTPException(status_code=status, detail=error.get("message") or "the engine refused the request")


@router.post("/landmarks/ai", dependencies=[Depends(require_window)])
def landmarks_ai(body: AiLandmarks):
    if not engine.available():
        raise HTTPException(status_code=503, detail=engine.UNAVAILABLE)
    if not mediapipe.status()["installed"]:
        return JSONResponse(status_code=409, content={"addon": "mediapipe", "message": "install the MediaPipe add-on first"})
    args: dict = {"count": body.count, "size": body.size}
    if body.forward is not None:
        args["forward"] = body.forward
    before = engine.epoch()
    rendered = engine.dispatch("face.views", args)
    if not rendered.get("ok"):
        raise _fail(rendered)
    views = rendered["result"]["views"]
    with tempfile.TemporaryDirectory(prefix="frg-views-") as work:
        paths = []
        for view in views:
            path = Path(work) / f"{view['name']}.png"
            path.write_bytes(base64.b64decode(view["png"]))
            paths.append(path)
        try:
            found = mediapipe.detect(paths, body.confidence)
        except AddonError as e:
            raise HTTPException(status_code=500, detail=e.message) from e
    usable = []
    report = []
    for view, outcome in zip(views, found):
        report.append({"view": view["name"], "found": outcome["found"]})
        if outcome["found"]:
            points = {str(i): [p[0], p[1]] for i, p in enumerate(outcome["points"])}
            usable.append({"camera": {"view": view["camera"]["view"], "proj": view["camera"]["proj"]}, "points": points})
    if not usable:
        return JSONResponse(status_code=422, content={"detail": "no face was detected in any view; place the landmarks by hand", "views": report})
    if engine.epoch() != before:
        raise HTTPException(status_code=409, detail="the document changed while the landmarks were detected; run it again")
    fuse_args: dict = {"views": usable, "dry_run": body.dry_run}
    if body.forward is not None:
        fuse_args["forward"] = body.forward
    fused = engine.dispatch("face.landmarks.fuse", fuse_args)
    if not fused.get("ok"):
        raise _fail(fused)
    return {**fused["result"], "views": report, "detector": mediapipe.status().get("version")}
