import asyncio
import json

from fastapi import APIRouter, Depends, Request
from fastapi.responses import StreamingResponse

from app.core.window_guard import require_window_read
from app.services import events

router = APIRouter(tags=["events"])


@router.get("/events", dependencies=[Depends(require_window_read)])
async def stream(request: Request) -> StreamingResponse:
    queue = events.subscribe()

    async def gen():
        try:
            yield f"retry: 1500\ndata: {json.dumps({'type': 'hello'})}\n\n"
            while True:
                if await request.is_disconnected():
                    break
                try:
                    message = await asyncio.wait_for(queue.get(), timeout=15.0)
                except asyncio.TimeoutError:
                    yield ": ping\n\n"
                    continue
                yield f"data: {message}\n\n"
        finally:
            events.unsubscribe(queue)

    return StreamingResponse(gen(), media_type="text/event-stream", headers={"Cache-Control": "no-store", "X-Accel-Buffering": "no"})
