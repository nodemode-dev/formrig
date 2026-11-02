import tempfile
from pathlib import Path

from fastapi import APIRouter, Depends, HTTPException
from fastapi.responses import JSONResponse
from pydantic import BaseModel, Field

from app.addons import usd
from app.addons.registry import AddonError
from app.core import config
from app.core.window_guard import require_window
from app.services import engine

router = APIRouter()


class UsdExport(BaseModel):
    path: str = Field(min_length=1, max_length=4096)


@router.post("/usd", dependencies=[Depends(require_window)])
def export_usd(body: UsdExport):
    target = Path(body.path)
    if not target.is_absolute():
        raise HTTPException(status_code=422, detail="the path must be absolute")
    if target.suffix.lower() not in usd.EXTENSIONS:
        raise HTTPException(status_code=422, detail="the file must end in .usd, .usda, .usdc or .usdz")
    if not target.parent.is_dir():
        raise HTTPException(status_code=422, detail="the folder does not exist")
    if target.exists() and not target.is_file():
        raise HTTPException(status_code=422, detail="the path is not a file")
    if not engine.available():
        raise HTTPException(status_code=503, detail=engine.UNAVAILABLE)
    if not usd.status()["installed"]:
        return JSONResponse(status_code=409, content={"addon": "usd", "message": "install the OpenUSD add-on first"})
    with tempfile.TemporaryDirectory(prefix="frg-usd-src-") as work:
        glb = Path(work) / "model.glb"
        reply = engine.dispatch("file.export", {"path": str(glb), "format": "glb"})
        if not reply.get("ok"):
            error = reply.get("error") or {}
            raise HTTPException(status_code=422, detail=error.get("message") or "the engine could not write the model")
        try:
            stats = usd.convert(glb, target, name=target.stem, version=config.VERSION)
        except AddonError as e:
            raise HTTPException(status_code=500, detail=e.message) from e
    return {"path": str(target), "bytes": stats.get("bytes", 0), "usd": stats}
