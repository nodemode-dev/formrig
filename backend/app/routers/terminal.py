import asyncio
import json
import secrets
import time

from fastapi import APIRouter, Depends, HTTPException, Request, WebSocket, WebSocketDisconnect
from pydantic import BaseModel, Field, field_validator

from app.core import android, config
from app.core.window_guard import exact, host_ok, require_window, require_window_read, window_origins
from app.services import agent_programs, claude_code, terminal

router = APIRouter(prefix="/api", tags=["terminal"])
CONTRACT = "2.3.1"
TABS = ["shell", "claude", "codex", "opencode", "grok", "cursor", "antigravity", "ollama"]
TICKET_LIFE = 30.0
TICKETS: dict[str, float] = {}
NO_PTY = "This system has no pseudo-terminal for the engine, so the dock has no terminal tabs here."


def ticket() -> str:
    now = time.monotonic()
    for old in [t for t, at in TICKETS.items() if now - at > TICKET_LIFE]:
        TICKETS.pop(old, None)
    value = secrets.token_urlsafe(24)
    TICKETS[value] = now
    return value


def spend(value) -> bool:
    if not isinstance(value, str) or not value:
        return False
    at = TICKETS.pop(value, None)
    return at is not None and time.monotonic() - at <= TICKET_LIFE


def origin_ok(headers) -> bool:
    if not host_ok(headers):
        return False
    origin = headers.get("origin")
    return origin is None or exact(origin) in window_origins()


def _pty() -> None:
    if config.is_android():
        raise HTTPException(status_code=501, detail=android.TERMINAL)
    if not terminal.available():
        raise HTTPException(status_code=503, detail=NO_PTY)


class SizeBody(BaseModel):
    cols: int = 100
    rows: int = 30

    @field_validator("cols")
    @classmethod
    def _cols(cls, value: int) -> int:
        return min(max(value, 10), 500)

    @field_validator("rows")
    @classmethod
    def _rows(cls, value: int) -> int:
        return min(max(value, 4), 200)


class OpenBody(SizeBody):
    title: str | None = Field(None, max_length=60)
    cwd: str | None = Field(None, max_length=4096)


class ClaudeBody(SizeBody):
    prompt: str | None = Field(None, max_length=100_000)
    fresh: bool = False
    resume: str | None = Field(None, max_length=200)


class AgentBody(SizeBody):
    pass


class InstallBody(SizeBody):
    kind: str = Field(..., max_length=40)


def _session(sid: str) -> terminal.Session:
    try:
        return terminal.get(sid)
    except KeyError:
        raise HTTPException(status_code=404, detail="There is no such terminal.") from None


@router.post("/window/ticket", dependencies=[Depends(require_window)])
def window_ticket() -> dict:
    return {"ticket": ticket()}


@router.get("/dock", dependencies=[Depends(require_window_read)])
def dock_state() -> dict:
    pty = terminal.available() and not config.is_android()
    return {"contract": CONTRACT, "pty": pty, "tabs": TABS if pty else [], **({"android": android.TERMINAL} if config.is_android() else {})}


@router.get("/terminal", dependencies=[Depends(require_window_read)])
def list_terminals() -> dict:
    return {"terminals": terminal.listing()}


@router.post("/terminal", dependencies=[Depends(require_window)])
async def open_terminal(body: OpenBody) -> dict:
    _pty()
    terminal.bind(asyncio.get_running_loop())
    try:
        return terminal.open_session(body.cwd, body.cols, body.rows, body.title).describe()
    except FileNotFoundError as exc:
        raise HTTPException(status_code=404, detail=str(exc)) from None
    except OSError as exc:
        raise HTTPException(status_code=500, detail=f"The shell could not start: {exc}") from None


@router.post("/terminal/{sid}/resize", dependencies=[Depends(require_window)])
def resize_terminal(sid: str, body: SizeBody) -> dict:
    _session(sid)
    terminal.resize(sid, body.cols, body.rows)
    return {"ok": True}


@router.post("/terminal/{sid}/restart", dependencies=[Depends(require_window)])
def restart_terminal(sid: str) -> dict:
    _pty()
    _session(sid)
    try:
        return terminal.restart(sid).describe()
    except OSError as exc:
        raise HTTPException(status_code=500, detail=f"The program could not start again: {exc}") from None


@router.delete("/terminal/{sid}", dependencies=[Depends(require_window)])
def close_terminal(sid: str) -> dict:
    terminal.close(sid)
    return {"ok": True}


@router.get("/agent/status", dependencies=[Depends(require_window_read)])
def agent_status(fresh: bool = False) -> dict:
    return {} if config.is_android() else agent_programs.status(fresh)


@router.get("/agent/claude/status", dependencies=[Depends(require_window_read)])
def claude_status() -> dict:
    return claude_code.status()


@router.post("/agent/claude/open", dependencies=[Depends(require_window)])
async def claude_open(body: ClaudeBody) -> dict:
    _pty()
    terminal.bind(asyncio.get_running_loop())
    try:
        return claude_code.open_tab(body.prompt, body.cols, body.rows, body.fresh, body.resume)
    except LookupError as exc:
        raise HTTPException(status_code=409, detail=str(exc)) from None
    except OSError as exc:
        raise HTTPException(status_code=500, detail=f"Claude Code could not start: {exc}") from None


@router.post("/agent/{kind}/open", dependencies=[Depends(require_window)])
async def agent_open(kind: str, body: AgentBody) -> dict:
    if kind not in agent_programs.PROGRAMS:
        raise HTTPException(status_code=404, detail="There is no such agent program.")
    _pty()
    terminal.bind(asyncio.get_running_loop())
    try:
        return agent_programs.open_tab(kind, body.cols, body.rows)
    except LookupError as exc:
        raise HTTPException(status_code=409, detail=str(exc)) from None
    except OSError as exc:
        raise HTTPException(status_code=500, detail=f"{agent_programs.PROGRAMS[kind]['title']} could not start: {exc}") from None


@router.post("/agents/install", dependencies=[Depends(require_window)])
async def agents_install(body: InstallBody) -> dict:
    if body.kind not in agent_programs.TITLES:
        raise HTTPException(status_code=404, detail="There is no such agent program.")
    _pty()
    terminal.bind(asyncio.get_running_loop())
    try:
        return agent_programs.install_tab(body.kind, body.cols, body.rows)
    except LookupError as exc:
        raise HTTPException(status_code=404, detail=str(exc)) from None
    except OSError as exc:
        raise HTTPException(status_code=500, detail=f"The installer for {agent_programs.TITLES[body.kind]} could not start: {exc}") from None


@router.websocket("/terminal/{sid}/stream")
async def attach(ws: WebSocket, sid: str) -> None:
    if not origin_ok(ws.headers) or not spend(ws.query_params.get("ticket", "")):
        await ws.close(code=4403)
        return
    await ws.accept()
    try:
        session = terminal.get(sid)
    except KeyError:
        await ws.close(code=4404)
        return
    terminal.bind(asyncio.get_running_loop())
    queue: asyncio.Queue = asyncio.Queue()
    session.subscribers.add(queue)

    async def outbound() -> None:
        await ws.send_text(session.scrollback())
        if not session.alive:
            await ws.send_bytes(json.dumps({"type": "exit"}).encode())
        while True:
            text = await queue.get()
            if text is None:
                await ws.send_bytes(json.dumps({"type": "exit"}).encode())
                continue
            await ws.send_text(text)

    sender = asyncio.create_task(outbound())
    try:
        while True:
            try:
                msg = json.loads(await ws.receive_text())
            except ValueError:
                continue
            if not isinstance(msg, dict):
                continue
            if msg.get("type") == "input" and session.alive:
                terminal.write(sid, str(msg.get("data", "")))
            elif msg.get("type") == "resize":
                try:
                    terminal.resize(sid, int(msg.get("cols", 80)), int(msg.get("rows", 24)))
                except (TypeError, ValueError):
                    continue
    except WebSocketDisconnect:
        pass
    finally:
        sender.cancel()
        session.subscribers.discard(queue)
