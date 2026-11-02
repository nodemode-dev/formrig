from fastapi import APIRouter, Depends, HTTPException
from fastapi.concurrency import run_in_threadpool
from pydantic import BaseModel

from app.core import outbound, prefs
from app.core.window_guard import require_window, require_window_read
from app.services import cloud

router = APIRouter()


class KeyBody(BaseModel):
    key: str


class LocalOnlyBody(BaseModel):
    local_only: bool


def _raise(e: cloud.CloudError) -> HTTPException:
    return HTTPException(status_code=e.status, detail=e.message)


@router.get("/status", dependencies=[Depends(require_window_read)])
def status() -> dict:
    return cloud.status()


@router.get("/local-only", dependencies=[Depends(require_window_read)])
def get_local_only() -> dict:
    return outbound.state()


@router.put("/local-only", dependencies=[Depends(require_window)])
def set_local_only(body: LocalOnlyBody) -> dict:
    prefs.update({"local_only": body.local_only})
    return outbound.state()


@router.put("/{provider}/key", dependencies=[Depends(require_window)])
def save_key(provider: str, body: KeyBody) -> dict:
    try:
        return cloud.save_key(provider, body.key)
    except cloud.CloudError as e:
        raise _raise(e) from e


@router.delete("/{provider}/key", dependencies=[Depends(require_window)])
def forget_key(provider: str) -> dict:
    try:
        return cloud.forget_key(provider)
    except cloud.CloudError as e:
        raise _raise(e) from e


@router.post("/{provider}/test", dependencies=[Depends(require_window)])
async def test_key(provider: str) -> dict:
    try:
        return await run_in_threadpool(cloud.test, provider)
    except outbound.LocalOnlyError as e:
        raise HTTPException(status_code=403, detail={"error": "local_only", "message": str(e)}) from e
    except cloud.CloudError as e:
        raise _raise(e) from e
