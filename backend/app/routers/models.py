from fastapi import APIRouter, Depends, HTTPException
from fastapi.concurrency import run_in_threadpool
from pydantic import BaseModel, Field

from app.addons.registry import AddonError
from app.core import android, outbound
from app.core.window_guard import require_window, require_window_read
from app.models import device, host, installer, jobs
from app.models import manifest as mf
from app.services import engine

router = APIRouter(dependencies=[Depends(android.refuse(android.MODELS))])
STATUS = {"busy": 409, "local_only": 409, "unavailable": 409, "no_mesh": 422, "bad_mesh": 422, "unknown": 404, "running": 409, "no_result": 409, "bad_mode": 422, "engine_unavailable": 503}


class Consent(BaseModel):
    accept_license: bool = False
    accept_conflicts: bool = False


class RunBody(BaseModel):
    options: dict = Field(default_factory=dict)
    mesh: str = "current"


class ApplyBody(BaseModel):
    mode: str = "replace"
    max_influences: int | None = Field(default=None, ge=1, le=8)


def _adapter(adapter_id: str) -> mf.Adapter:
    found = mf.get(adapter_id)
    if found is None:
        raise HTTPException(status_code=404, detail="unknown model")
    return found


def _item(adapter: mf.Adapter) -> dict:
    out = host.facts(adapter)
    found = host.hardware(adapter)
    out["hardware"] = {"ok": found["ok"], "device": found["device"], "reasons": found["reasons"], "codes": found["codes"]}
    out["install"] = installer.progress_of(adapter.id)
    out["consented"] = adapter.id in installer.consents()
    return out


def _job_error(e: jobs.JobError) -> HTTPException:
    return HTTPException(status_code=STATUS.get(e.code, 409), detail={"error": e.code, "message": e.message, **e.extra})


@router.get("", dependencies=[Depends(require_window_read)], include_in_schema=False)
@router.get("/", dependencies=[Depends(require_window_read)])
def listing() -> dict:
    found, skipped = mf.discover()
    return {"items": [_item(a) for a in found.values()], "skipped": skipped, "host": device.host(), "local_only": installer.local_only(), "byo_folder": str(mf.byo_root())}


@router.get("/recipes", dependencies=[Depends(require_window_read)])
def recipe_listing() -> dict:
    items = []
    for adapter in mf.recipes():
        plan = installer.plan(adapter)
        line = f"python backend/adapters/byo/loader.py install {adapter.id} --accept-license" + (" --accept-conflicts" if plan["conflicts"] else "")
        items.append(
            {
                "id": adapter.id,
                "name": plan["name"],
                "task": adapter.manifest["task"],
                "categories": adapter.manifest["categories"],
                "description": adapter.manifest["description"],
                "recipe_installed": (mf.byo_root() / adapter.id / "recipe.json").is_file(),
                "install_line": line,
                "download_mb": plan["download_mb"],
                "python": plan["python"],
                "device": adapter.manifest["device"],
                "source_builds": plan["source_builds"],
                "licence_parts": plan["licence_parts"],
                "notes": plan["notes"],
                "conflicts": plan["conflicts"],
                "warnings": plan["warnings"],
            }
        )
    return {"items": items, "byo_folder": str(mf.byo_root())}


@router.get("/jobs", dependencies=[Depends(require_window_read)])
def job_listing() -> dict:
    return {"items": jobs.listing()}


@router.get("/jobs/{job_id}", dependencies=[Depends(require_window_read)])
def job_view(job_id: str) -> dict:
    job = jobs.get(job_id)
    if job is None:
        raise HTTPException(status_code=404, detail="unknown job")
    return job


@router.get("/jobs/{job_id}/result", dependencies=[Depends(require_window_read)])
def job_result(job_id: str, rows: bool = False) -> dict:
    try:
        data = jobs.payload(job_id)
    except jobs.JobError as e:
        raise _job_error(e) from e
    if not rows and data["weights"] is not None:
        data["weights"] = {**data["weights"], "rows": len(data["weights"]["rows"])}
    return data


@router.post("/jobs/{job_id}/cancel", dependencies=[Depends(require_window)])
def job_cancel(job_id: str) -> dict:
    try:
        return jobs.cancel(job_id)
    except jobs.JobError as e:
        raise _job_error(e) from e


@router.post("/jobs/{job_id}/apply", dependencies=[Depends(require_window)])
async def job_apply(job_id: str, body: ApplyBody) -> dict:
    try:
        reply = await run_in_threadpool(jobs.apply, job_id, body.mode, body.max_influences)
    except jobs.JobError as e:
        raise _job_error(e) from e
    except engine.EngineUnavailable as e:
        raise HTTPException(status_code=503, detail=str(e)) from e
    if not reply.get("ok"):
        raise HTTPException(status_code=422, detail=reply.get("error"))
    return reply


@router.delete("/jobs/{job_id}", dependencies=[Depends(require_window)])
def job_remove(job_id: str) -> dict:
    try:
        jobs.remove(job_id)
    except jobs.JobError as e:
        raise _job_error(e) from e
    return {"ok": True}


@router.get("/{adapter_id}", dependencies=[Depends(require_window_read)])
async def describe(adapter_id: str) -> dict:
    adapter = _adapter(adapter_id)
    try:
        out = await run_in_threadpool(host.describe, adapter)
    except host.HostError as e:
        raise HTTPException(status_code=502, detail=str(e)) from e
    out["hardware"] = _item(adapter)["hardware"]
    return out


@router.get("/{adapter_id}/probe", dependencies=[Depends(require_window_read)])
async def probe(adapter_id: str, fresh: bool = False) -> dict:
    return await run_in_threadpool(host.probe, _adapter(adapter_id), fresh)


@router.get("/{adapter_id}/consent", dependencies=[Depends(require_window_read)])
def consent(adapter_id: str) -> dict:
    adapter = _adapter(adapter_id)
    return {**installer.plan(adapter), "needs_consent": mf.needs_consent(adapter.manifest), "consented": adapter_id in installer.consents()}


@router.post("/{adapter_id}/install", dependencies=[Depends(require_window)], status_code=202)
def install(adapter_id: str, body: Consent) -> dict:
    adapter = _adapter(adapter_id)
    if not mf.needs_consent(adapter.manifest):
        return _item(adapter)
    plan = installer.plan(adapter)
    try:
        outbound.require("download models")
    except outbound.LocalOnlyError as e:
        raise HTTPException(status_code=409, detail={"error": "local_only", "message": str(e)}) from e
    if body.accept_license is not True:
        raise HTTPException(status_code=403, detail={"error": "consent_required", **plan})
    if plan["conflicts"] and body.accept_conflicts is not True:
        raise HTTPException(status_code=403, detail={"error": "conflict_not_accepted", **plan})
    installer.record_consent(adapter, body.accept_conflicts)
    installer.start_install(adapter)
    return _item(adapter)


@router.get("/{adapter_id}/install/progress", dependencies=[Depends(require_window_read)])
def install_progress(adapter_id: str) -> dict:
    _adapter(adapter_id)
    return installer.progress_of(adapter_id)


@router.delete("/{adapter_id}", dependencies=[Depends(require_window)])
async def remove(adapter_id: str) -> dict:
    adapter = _adapter(adapter_id)
    if not mf.needs_consent(adapter.manifest):
        raise HTTPException(status_code=409, detail="this model is built in and has nothing to remove")
    try:
        await run_in_threadpool(installer.remove, adapter)
    except AddonError as e:
        raise HTTPException(status_code=409, detail=e.message) from e
    return _item(adapter)


@router.post("/{adapter_id}/run", dependencies=[Depends(require_window)], status_code=202)
async def run(adapter_id: str, body: RunBody) -> dict:
    adapter = _adapter(adapter_id)
    try:
        return await run_in_threadpool(jobs.start, adapter, body.options, body.mesh)
    except jobs.JobError as e:
        raise _job_error(e) from e
