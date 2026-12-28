import json
import os
import shutil
import subprocess
import threading
import time
from pathlib import Path

from app.addons import registry
from app.addons.registry import AddonError, Progress
from app.core import outbound
from app.models import manifest as mf

MARKER = "installed.json"
_lock = threading.Lock()
_jobs: dict[str, dict] = {}
_EMPTY = {"state": "idle", "fraction": 0.0, "message": "", "error": None, "open_url": None}


def local_only() -> bool:
    return outbound.local_only()


def folder(adapter_id: str) -> Path:
    return mf.model_dir(adapter_id)


def venv_python(adapter_id: str) -> Path:
    base = folder(adapter_id) / "venv"
    return base / ("Scripts/python.exe" if os.name == "nt" else "bin/python")


def python_for(adapter: mf.Adapter) -> Path | None:
    if not adapter.manifest["requirements"]:
        try:
            return Path(registry.host_python())
        except AddonError:
            return None
    python = venv_python(adapter.id)
    return python if python.is_file() else None


def code_dir(adapter_id: str) -> Path:
    return folder(adapter_id) / "code"


def weights_dir(adapter_id: str) -> Path:
    return folder(adapter_id) / "weights"


def status(adapter: mf.Adapter) -> dict:
    m = adapter.manifest
    if not mf.needs_consent(m):
        return {"installed": True, "needs_install": False, "message": "built in", "path": None, "installed_at": None, "weights_bytes": 0}
    marker = folder(adapter.id) / MARKER
    ready = marker.is_file() and python_for(adapter) is not None
    info = {}
    if ready:
        try:
            info = json.loads(marker.read_text())
        except (OSError, ValueError):
            ready = False
    return {
        "installed": ready,
        "needs_install": True,
        "message": "ready" if ready else "not installed",
        "path": str(folder(adapter.id)) if ready else None,
        "installed_at": info.get("installed_at"),
        "weights_bytes": sum(w.get("bytes", 0) for w in info.get("weights", [])),
    }


def plan(adapter: mf.Adapter) -> dict:
    m = adapter.manifest
    total = sum(w["size_mb"] for w in m["weights"])
    licences = []
    if m["code"]["repo"]:
        licences.append({"what": "code", "spdx": m["code"]["licence_spdx"], "url": m["code"]["licence_url"]})
    for w in m["weights"]:
        licences.append({"what": w["name"], "spdx": w["licence_spdx"], "url": w["licence_url"]})
    parts = []
    if m["code"]["repo"]:
        parts.append({"name": f"{m['name']} code", "spdx": m["code"]["licence_spdx"], "url": m["code"]["licence_url"], "scope": "The model's program code, fetched from its repository at one fixed commit."})
    for w in m["weights"]:
        how = "downloaded and checked against a fixed checksum" if w["sha256"] else "downloaded; the checksum of the first download is recorded"
        parts.append({"name": w["name"], "spdx": w["licence_spdx"], "url": w["licence_url"], "scope": f"Model weights file, {how}."})
    return {
        "id": adapter.id,
        "name": m["name"],
        "licence_parts": parts,
        "source_builds": m.get("source_builds") or [],
        "code": m["code"] if m["code"]["repo"] else None,
        "weights": [{"name": w["name"], "url": w["url"], "size_mb": w["size_mb"], "sha256": w["sha256"], "licence_spdx": w["licence_spdx"], "licence_url": w["licence_url"]} for w in m["weights"]],
        "requirements": m["requirements"],
        "python": m["python"],
        "download_mb": total,
        "folder": str(folder(adapter.id)),
        "licences": licences,
        "notes": m["licence_notes"],
        "conflicts": [n for n in m["licence_notes"] if n["severity"] == "conflict"],
        "warnings": [n for n in m["licence_notes"] if n["severity"] == "warn"],
        "local_only": local_only(),
    }


def consent_path() -> Path:
    return mf.models_root() / "consent.json"


def consents() -> dict:
    try:
        data = json.loads(consent_path().read_text())
    except (OSError, ValueError):
        return {}
    return data if isinstance(data, dict) else {}


def record_consent(adapter: mf.Adapter, conflicts_accepted: bool) -> dict:
    p = plan(adapter)
    entry = {
        "accepted_at": time.strftime("%Y-%m-%dT%H:%M:%S%z"),
        "code": p["code"],
        "weights": [{"name": w["name"], "url": w["url"], "licence_spdx": w["licence_spdx"]} for w in p["weights"]],
        "requirements": p["requirements"],
        "source_builds": p["source_builds"],
        "conflicts_accepted": bool(conflicts_accepted and p["conflicts"]),
    }
    data = consents()
    data[adapter.id] = entry
    root = mf.models_root()
    root.mkdir(parents=True, exist_ok=True)
    temp = consent_path().with_suffix(".json.tmp")
    temp.write_text(json.dumps(data, indent=1))
    temp.replace(consent_path())
    return entry


def forget_consent(adapter_id: str) -> None:
    data = consents()
    if data.pop(adapter_id, None) is not None:
        consent_path().write_text(json.dumps(data, indent=1))


def progress_of(adapter_id: str) -> dict:
    with _lock:
        job = _jobs.get(adapter_id)
        if job is None:
            return dict(_EMPTY)
        return {k: job[k] for k in ("state", "fraction", "message", "error", "open_url")}


def _update(adapter_id: str, **fields) -> None:
    with _lock:
        _jobs.setdefault(adapter_id, dict(_EMPTY)).update(fields)


def _tool(name: str) -> str:
    found = shutil.which(name)
    if found is None:
        raise AddonError(f"{name} is not installed on this computer")
    return found


def _python_exe(manifest: dict) -> str:
    want = manifest["python"]
    if not want:
        return registry.host_python()
    found = shutil.which(f"python{want}")
    if found is None:
        raise AddonError(f"this model needs Python {want}, which was not found on this computer", registry.PYTHON_URL)
    return found


def _make_venv(adapter: mf.Adapter) -> Path:
    base = folder(adapter.id) / "venv"
    if base.exists():
        shutil.rmtree(base, ignore_errors=True)
    base.parent.mkdir(parents=True, exist_ok=True)
    done = subprocess.run([_python_exe(adapter.manifest), "-m", "venv", str(base)], capture_output=True, text=True, env=registry.child_env())
    python = venv_python(adapter.id)
    if done.returncode != 0 or not python.is_file():
        raise AddonError("the model environment could not be created: " + (done.stderr.strip()[-200:] or "no python found"))
    return python


def pip_command(adapter: mf.Adapter) -> list[str]:
    args: list[str] = []
    packages: list[str] = []
    for line in adapter.manifest["requirements"]:
        (args.extend if line.startswith("-") else packages.append)(line.split() if line.startswith("-") else line)
    built = adapter.manifest.get("source_builds") or []
    allow = ["--no-binary", ",".join(built)] if built else []
    return [str(venv_python(adapter.id)), "-m", "pip", "install", "--no-input", "--disable-pip-version-check", "--only-binary", ":all:", *allow, *args, *packages]


def _pip(adapter: mf.Adapter, progress: Progress, low: float, high: float) -> None:
    command = pip_command(adapter)
    process = subprocess.Popen(command, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors="replace", env=registry.child_env())
    tail: list[str] = []
    seen = 0
    assert process.stdout is not None
    for line in process.stdout:
        line = line.rstrip()
        tail = (tail + [line])[-12:]
        if line.startswith(("Collecting", "Downloading", "Installing collected")):
            seen += 1
            progress(low + (high - low) * min(0.95, seen / 40), line[:96])
    if process.wait() != 0:
        raise AddonError("pip failed: " + " | ".join(tail[-4:]))
    progress(high, "packages installed")


def _git(args: list[str], cwd: Path | None = None) -> None:
    done = subprocess.run([_tool("git"), *args], cwd=cwd, capture_output=True, text=True, env=registry.child_env({"GIT_TERMINAL_PROMPT": "0"}))
    if done.returncode != 0:
        raise AddonError("git failed: " + done.stderr.strip()[-240:])


def _fetch_code(adapter: mf.Adapter, progress: Progress, low: float, high: float) -> None:
    code = adapter.manifest["code"]
    if not code["repo"]:
        return
    if not code["commit"]:
        raise AddonError("the manifest pins no commit for the code, so it is not downloaded")
    if not code["repo"].startswith("https://"):
        raise AddonError("the code repository must be an https address")
    target = code_dir(adapter.id)
    if target.exists():
        shutil.rmtree(target, ignore_errors=True)
    target.mkdir(parents=True)
    progress(low, "downloading the model code")
    _git(["init", "-q"], target)
    _git(["remote", "add", "origin", code["repo"]], target)
    try:
        _git(["fetch", "-q", "--depth", "1", "origin", code["commit"]], target)
    except AddonError:
        progress(low + (high - low) * 0.3, "fetching the full history")
        _git(["fetch", "-q", "origin"], target)
    _git(["checkout", "-q", "--detach", code["commit"]], target)
    shutil.rmtree(target / ".git", ignore_errors=True)
    progress(high, "model code ready")


def _fetch_weights(adapter: mf.Adapter, progress: Progress, low: float, high: float) -> list[dict]:
    items = adapter.manifest["weights"]
    out = []
    for i, w in enumerate(items):
        if not w["url"].startswith("https://"):
            raise AddonError("weights must come from an https address")
        a = low + (high - low) * i / len(items)
        b = low + (high - low) * (i + 1) / len(items)
        name = Path(w["name"]).name
        target = weights_dir(adapter.id) / name
        digest = registry.download(w["url"], target, progress, a, b, w["sha256"])
        out.append({"name": name, "sha256": digest, "bytes": target.stat().st_size, "pinned": w["sha256"] is not None})
    return out


def _run_install(adapter: mf.Adapter) -> None:
    def report(fraction: float, message: str) -> None:
        _update(adapter.id, fraction=max(0.0, min(1.0, float(fraction))), message=message)

    try:
        try:
            outbound.require("download models")
        except outbound.LocalOnlyError as e:
            raise AddonError(str(e)) from e
        root = folder(adapter.id)
        if root.exists():
            shutil.rmtree(root, ignore_errors=True)
        root.mkdir(parents=True)
        m = adapter.manifest
        if m["requirements"]:
            report(0.01, "creating the environment")
            _make_venv(adapter)
            report(0.04, "installing packages")
            _pip(adapter, report, 0.04, 0.45)
        _fetch_code(adapter, report, 0.45, 0.6)
        got = _fetch_weights(adapter, report, 0.6, 0.95)
        report(0.96, "checking the install")
        from app.models import host

        host.describe(adapter)
        (root / MARKER).write_text(json.dumps({"id": adapter.id, "installed_at": time.strftime("%Y-%m-%dT%H:%M:%S%z"), "commit": m["code"]["commit"], "weights": got, "requirements": m["requirements"]}, indent=1))
    except AddonError as e:
        _update(adapter.id, state="error", error=e.message, message=e.message, open_url=e.open_url)
    except Exception as e:
        _update(adapter.id, state="error", error=str(e) or e.__class__.__name__, message="install failed")
    else:
        _update(adapter.id, state="done", fraction=1.0, message="installed")


def start_install(adapter: mf.Adapter) -> dict:
    with _lock:
        job = _jobs.get(adapter.id)
        if job is not None and job["state"] == "running":
            return {k: job[k] for k in ("state", "fraction", "message", "error", "open_url")}
        _jobs[adapter.id] = {**_EMPTY, "state": "running", "message": "starting"}
    threading.Thread(target=_run_install, args=(adapter,), name=f"model-install-{adapter.id}", daemon=True).start()
    return progress_of(adapter.id)


def remove(adapter: mf.Adapter) -> None:
    with _lock:
        job = _jobs.get(adapter.id)
        if job is not None and job["state"] == "running":
            raise AddonError("an install is running; wait for it to finish")
        _jobs.pop(adapter.id, None)
    root = mf.models_root().resolve()
    target = folder(adapter.id).resolve()
    if target == root or root not in target.parents:
        raise AddonError("refusing to remove a path outside the models folder")
    shutil.rmtree(target, ignore_errors=True)
    forget_consent(adapter.id)
