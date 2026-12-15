import asyncio
import re
import secrets
import threading

from fastapi import APIRouter, Body, Depends, HTTPException

from app.core import prefs
from app.core.window_guard import require_window, require_window_read
from app.services import providers

router = APIRouter(tags=["assistant"])
KEPT = 8
TOOL_NAME = re.compile(r"^[A-Za-z0-9_-]{1,64}$")
SYSTEM = ("You are the Assistant inside FormRig, the Form family's character rigging app: a model is imported, checked, given markers, "
          "a skeleton, skin weights, controls and a face rig, then retargeted and exported for game engines. You act only through the tools "
          "you are given; each one runs one of FormRig's own window commands, the same ones its menus and shortcuts run, in the open window, "
          "where the person sees every change and can undo it. Use a tool only when the person asks for that action. Answer in short, plain "
          "sentences and say which commands you ran.")
_talks: dict[str, providers.Conversation] = {}
_lock = threading.Lock()


def _stored() -> tuple[dict, dict]:
    return providers.normalised(prefs.section("providers")), {"enabled": bool(prefs.section("assistant").get("enabled"))}


def _view(data: dict, assistant: dict) -> dict:
    return {"providers": data, "assistant": assistant, "keys": providers.key_views(data), "kept": providers.where_kept(),
            "presets": [{"id": p.id, "name": p.name, "base_url": p.base_url, "local": p.local} for p in providers.PRESETS]}


@router.get("/providers", dependencies=[Depends(require_window_read)])
async def read() -> dict:
    return await asyncio.to_thread(lambda: _view(*_stored()))


@router.put("/providers", dependencies=[Depends(require_window)])
async def write(body: dict = Body(...)) -> dict:
    data, assistant = _stored()
    patch: dict = {}
    if "providers" in body:
        data = providers.normalised(body["providers"])
        try:
            providers.check(data)
        except providers.ProviderError as exc:
            raise HTTPException(400, str(exc)) from None
        patch["providers"] = data
    if isinstance(body.get("assistant"), dict):
        assistant = {"enabled": bool(body["assistant"].get("enabled"))}
        patch["assistant"] = assistant
    if patch:
        prefs.set_sections(patch)
    return await asyncio.to_thread(_view, data, assistant)


@router.post("/providers/key", dependencies=[Depends(require_window)])
async def set_key(body: dict = Body(...)) -> dict:
    data, assistant = _stored()
    if not providers.find(data, str(body.get("id") or "")):
        raise HTTPException(404, "There is no such provider.")
    try:
        if body.get("key"):
            await asyncio.to_thread(providers.key_set, str(body["id"]), str(body["key"]))
        else:
            await asyncio.to_thread(providers.key_clear, str(body["id"]))
    except providers.ProviderError as exc:
        raise HTTPException(400, str(exc)) from None
    return await asyncio.to_thread(_view, data, assistant)


@router.post("/providers/models", dependencies=[Depends(require_window)])
async def list_models(body: dict = Body(...)) -> dict:
    data, _ = _stored()
    p = providers.find(data, str(body.get("id") or ""))
    if p is None:
        raise HTTPException(404, "There is no such provider.")
    try:
        return {"models": await asyncio.to_thread(providers.models, p)}
    except providers.ProviderError as exc:
        raise HTTPException(502, str(exc)) from None


@router.post("/providers/answers", dependencies=[Depends(require_window)])
async def answers(body: dict = Body(...)) -> dict:
    data, _ = _stored()
    p = providers.find(data, str(body.get("id") or ""))
    if p is None:
        raise HTTPException(404, "There is no such provider.")
    return {"id": p["id"], "address": p["base_url"], "answers": await asyncio.to_thread(providers.answers, p)}


def _tools(raw: object) -> list[dict]:
    out = []
    for t in raw if isinstance(raw, list) else []:
        if isinstance(t, dict) and TOOL_NAME.match(str(t.get("name") or "")):
            out.append({"name": t["name"], "description": str(t.get("description") or t["name"])[:1024], "schema": {"type": "object", "properties": {}}})
    return out[:200]


def _keep(talk: providers.Conversation) -> str:
    sid = secrets.token_urlsafe(12)
    with _lock:
        _talks[sid] = talk
        for old in list(_talks)[:-KEPT]:
            del _talks[old]
    return sid


@router.post("/assistant", dependencies=[Depends(require_window)])
async def ask(body: dict = Body(...)) -> dict:
    data, assistant = _stored()
    if not assistant["enabled"]:
        raise HTTPException(409, "The Assistant is off. Turn it on in Preferences, Providers.")
    p = providers.find(data)
    if p is None:
        raise HTTPException(409, "Choose a provider in Preferences, Providers.")
    sid = str(body.get("session") or "")
    try:
        if sid:
            with _lock:
                talk = _talks.get(sid)
            if talk is None:
                raise HTTPException(410, "That conversation has ended; ask again.")
            results = [r for r in body.get("results") or [] if isinstance(r, dict)]
            talk.answer([({"id": str(r.get("id") or "")}, str(r.get("text") or "")[:20000]) for r in results])
        else:
            question = str(body.get("question") or "").strip()
            if not question:
                raise HTTPException(400, "Ask the Assistant something first.")
            talk = providers.Conversation(p, SYSTEM, question[:20000], _tools(body.get("tools")))
            sid = _keep(talk)
        text, calls = await asyncio.to_thread(talk.step)
    except providers.ProviderError as exc:
        raise HTTPException(502, str(exc)) from None
    return {"session": sid, "text": text, "calls": [{"id": c["id"], "name": c["name"]} for c in calls], "provider": p["name"], "model": p["model"]}
