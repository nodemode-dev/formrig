from fastapi import APIRouter, Depends

from app.core.window_guard import require_window_read
from app.services import clip_library

router = APIRouter()


@router.get("/clips", dependencies=[Depends(require_window_read)])
def clips() -> dict:
    return {"clips": clip_library.listing()}
