import hashlib
import importlib
import os
import re
import shutil
import subprocess
import sys
import threading
import time
import urllib.request
from pathlib import Path
from types import ModuleType
from typing import Callable

from app.core import config, outbound

MODULES = ("mediapipe", "rhubarb", "audio2face", "usd", "motion")
ID_PATTERN = re.compile(r"^[a-z][a-z0-9_]{0,31}$")
PYTHON_URL = "https://www.python.org/downloads/"
NO_PYTHON = "Python was not found on this computer. Install Python 3.12 from python.org (on Windows, tick Add python.exe to PATH), then start FormRig again."
Progress = Callable[[float, str], None]
_lock = threading.Lock()
_jobs: dict[str, dict] = {}
_cache: dict[str, ModuleType] | None = None


class AddonError(Exception):
    def __init__(self, message: str, open_url: str | None = None) -> None:
        super().__init__(message)
        self.message = message
        self.open_url = open_url


def addons_root() -> Path:
    return config.data_dir() / "addons"


def addon_dir(addon_id: str) -> Path:
    if not ID_PATTERN.match(addon_id):
        raise AddonError("invalid add-on id")
    return addons_root() / addon_id


def modules() -> dict[str, ModuleType]:
    global _cache
    if _cache is None:
        found: dict[str, ModuleType] = {}
        for name in MODULES:
            full = f"{__package__}.{name}"
            try:
                module = importlib.import_module(full)
            except ModuleNotFoundError as e:
                if e.name == full:
                    continue
                raise
            found[module.ID] = module
        _cache = found
    return _cache


def get(addon_id: str) -> ModuleType | None:
    return modules().get(addon_id)


def _job_view(addon_id: str) -> dict:
    job = _jobs.get(addon_id)
    if job is None:
        return {"state": "idle", "fraction": 0.0, "message": "", "error": None, "open_url": None}
    return {key: job[key] for key in ("state", "fraction", "message", "error", "open_url")}


def progress_of(addon_id: str) -> dict:
    with _lock:
        return _job_view(addon_id)


def license_parts(module: ModuleType) -> list[dict]:
    parts = getattr(module, "LICENSE_PARTS", None)
    if parts:
        return [dict(p) for p in parts]
    return [{"name": module.NAME, "spdx": module.LICENSE_NAME, "url": module.LICENSE_URL, "scope": "the add-on"}]


def describe(module: ModuleType) -> dict:
    try:
        status = module.status()
    except Exception as e:
        status = {"installed": False, "installable": False, "version": None, "message": f"status failed: {e}", "path": None}
    return {
        "id": module.ID,
        "name": module.NAME,
        "license_name": module.LICENSE_NAME,
        "license_url": module.LICENSE_URL,
        "license_parts": license_parts(module),
        "size_mb": module.SIZE_MB,
        "status": status,
        "job": progress_of(module.ID),
    }


def listing() -> list[dict]:
    return [describe(m) for m in modules().values()]


def _update(addon_id: str, **fields) -> None:
    with _lock:
        job = _jobs.setdefault(addon_id, {"state": "idle", "fraction": 0.0, "message": "", "error": None, "open_url": None})
        job.update(fields)


def _run_install(module: ModuleType) -> None:
    addon_id = module.ID

    def report(fraction: float, message: str) -> None:
        _update(addon_id, fraction=max(0.0, min(1.0, float(fraction))), message=message)

    try:
        module.install(report)
    except AddonError as e:
        _update(addon_id, state="error", error=e.message, message=e.message, open_url=e.open_url)
    except Exception as e:
        _update(addon_id, state="error", error=str(e) or e.__class__.__name__, message="install failed")
    else:
        _update(addon_id, state="done", fraction=1.0, message="installed")


def start_install(addon_id: str) -> dict:
    module = get(addon_id)
    if module is None:
        raise KeyError(addon_id)
    with _lock:
        job = _jobs.get(addon_id)
        if job is not None and job["state"] == "running":
            return _job_view(addon_id)
        _jobs[addon_id] = {"state": "running", "fraction": 0.0, "message": "starting", "error": None, "open_url": None, "started": time.time()}
    threading.Thread(target=_run_install, args=(module,), name=f"addon-install-{addon_id}", daemon=True).start()
    return progress_of(addon_id)


def remove(addon_id: str) -> dict:
    module = get(addon_id)
    if module is None:
        raise KeyError(addon_id)
    with _lock:
        job = _jobs.get(addon_id)
        if job is not None and job["state"] == "running":
            raise AddonError("an install is running; wait for it to finish")
        _jobs.pop(addon_id, None)
    module.remove()
    return describe(module)


def remove_tree(path: Path) -> None:
    root = addons_root().resolve()
    target = path.resolve()
    if target == root or root not in target.parents:
        raise AddonError("refusing to remove a path outside the add-ons folder")
    shutil.rmtree(target, ignore_errors=True)


def venv_python(addon_id: str) -> Path:
    base = addon_dir(addon_id) / "venv"
    return base / ("Scripts/python.exe" if os.name == "nt" else "bin/python")


def child_env(extra: dict | None = None) -> dict:
    env = dict(os.environ)
    if getattr(sys, "frozen", False):
        for name in ("LD_LIBRARY_PATH", "DYLD_LIBRARY_PATH"):
            env.pop(name, None)
            original = env.pop(name + "_ORIG", None)
            if original is not None:
                env[name] = original
    return {**env, **(extra or {})}


def make_venv(addon_id: str) -> Path:
    base = addon_dir(addon_id) / "venv"
    if base.exists():
        shutil.rmtree(base, ignore_errors=True)
    base.parent.mkdir(parents=True, exist_ok=True)
    done = subprocess.run([host_python(), "-m", "venv", str(base)], capture_output=True, text=True, env=child_env())
    python = venv_python(addon_id)
    if done.returncode != 0 or not python.is_file():
        raise AddonError("the add-on environment could not be created: " + (done.stderr.strip()[-200:] or "no python found"))
    return python


def _answers(program: str) -> bool:
    if os.name != "nt" or "windowsapps" not in program.lower():
        return True
    try:
        return subprocess.run([program, "--version"], capture_output=True, timeout=20).returncode == 0
    except (OSError, subprocess.SubprocessError):
        return False


def host_python() -> str:
    for name in ("python3.12", "python3.11", "python3", "python"):
        found = shutil.which(name)
        if found and _answers(found):
            return found
    if getattr(sys, "frozen", False):
        raise AddonError(NO_PYTHON, PYTHON_URL)
    return sys.executable


def pip_install(addon_id: str, requirements: list[str], progress: Progress, low: float, high: float, flags: tuple[str, ...] = ()) -> None:
    outbound.require("download packages for this add-on")
    python = venv_python(addon_id)
    command = [str(python), "-m", "pip", "install", "--no-input", "--disable-pip-version-check", "--only-binary", ":all:", *flags, *requirements]
    process = subprocess.Popen(command, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors="replace", env=child_env())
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


def download(url: str, target: Path, progress: Progress, low: float, high: float, sha256: str | None = None) -> str:
    target.parent.mkdir(parents=True, exist_ok=True)
    part = target.with_name(target.name + ".part")
    digest = hashlib.sha256()
    request = urllib.request.Request(url, headers={"User-Agent": f"formrig/{config.VERSION}"})
    try:
        with outbound.urlopen(request, f"download {target.name}", 60) as response, part.open("wb") as out:
            total = int(response.headers.get("Content-Length") or 0)
            done = 0
            while True:
                block = response.read(1024 * 256)
                if not block:
                    break
                out.write(block)
                digest.update(block)
                done += len(block)
                if total:
                    progress(low + (high - low) * done / total, f"downloading {target.name}")
    except Exception as e:
        part.unlink(missing_ok=True)
        raise AddonError(f"download failed: {e}") from e
    found = digest.hexdigest()
    if sha256 is not None and found != sha256:
        part.unlink(missing_ok=True)
        raise AddonError(f"{target.name} did not match its expected checksum")
    part.replace(target)
    progress(high, f"downloaded {target.name}")
    return found
