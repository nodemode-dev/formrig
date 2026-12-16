from fastapi import APIRouter, Depends, HTTPException
from fastapi.concurrency import run_in_threadpool
from pydantic import BaseModel

from app.addons import registry
from app.core import android
from app.core.window_guard import require_window, require_window_read

router = APIRouter(dependencies=[Depends(android.refuse(android.ADDONS))])


class Accept(BaseModel):
    accept_license: bool = False


def _known(addon_id: str):
    module = registry.get(addon_id) if registry.ID_PATTERN.match(addon_id) else None
    if module is None:
        raise HTTPException(status_code=404, detail="unknown add-on")
    return module


@router.get("", dependencies=[Depends(require_window_read)], include_in_schema=False)
@router.get("/", dependencies=[Depends(require_window_read)])
def listing() -> dict:
    return {"items": registry.listing()}


@router.post("/{addon_id}/install", dependencies=[Depends(require_window)], status_code=202)
def install(addon_id: str, body: Accept) -> dict:
    module = _known(addon_id)
    if body.accept_license is not True:
        raise HTTPException(status_code=403, detail={"error": "license_not_accepted", "license_name": module.LICENSE_NAME, "license_url": module.LICENSE_URL, "license_parts": registry.license_parts(module)})
    registry.start_install(addon_id)
    return registry.describe(module)


@router.get("/{addon_id}/progress", dependencies=[Depends(require_window_read)])
def progress(addon_id: str) -> dict:
    _known(addon_id)
    return registry.progress_of(addon_id)


@router.delete("/{addon_id}", dependencies=[Depends(require_window)])
async def remove(addon_id: str) -> dict:
    _known(addon_id)
    try:
        return await run_in_threadpool(registry.remove, addon_id)
    except registry.AddonError as e:
        raise HTTPException(status_code=409, detail=e.message) from e
