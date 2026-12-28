import json
import os
import shutil
import subprocess
import tempfile
from pathlib import Path

from app.addons import registry
from app.addons.registry import AddonError, Progress

ID = "usd"
NAME = "OpenUSD (usd-core)"
LICENSE_NAME = "TOST-1.0"
LICENSE_URL = "https://openusd.org/license"
SIZE_MB = 230
PACKAGE = "usd-core==26.11"
MARKER = "installed.json"
SCRIPT = Path(__file__).resolve().parents[1] / "usd" / "convert.py"
EXTENSIONS = (".usd", ".usda", ".usdc", ".usdz")


def _dir() -> Path:
    return registry.addon_dir(ID)


def status() -> dict:
    marker = _dir() / MARKER
    ready = marker.is_file() and registry.venv_python(ID).is_file()
    version = None
    if ready:
        try:
            version = json.loads(marker.read_text()).get("version")
        except (OSError, ValueError):
            version = None
    return {
        "installed": ready,
        "installable": True,
        "version": version,
        "message": "ready" if ready else "not installed",
        "path": str(_dir()) if ready else None,
    }


def install(progress: Progress) -> None:
    folder = _dir()
    registry.remove_tree(folder)
    progress(0.01, "creating environment")
    registry.make_venv(ID)
    progress(0.05, "installing packages")
    registry.pip_install(ID, [PACKAGE], progress, 0.05, 0.92)
    progress(0.94, "checking the install")
    version = _probe()
    (folder / MARKER).write_text(json.dumps({"version": version, "package": PACKAGE}))
    progress(1.0, "installed")


def _probe() -> str:
    done = subprocess.run([str(registry.venv_python(ID)), "-I", "-c", "from pxr import Usd; print('.'.join(str(n) for n in Usd.GetVersion()))"], capture_output=True, text=True, timeout=120, env=registry.child_env())
    if done.returncode != 0:
        raise AddonError("the installed package does not import: " + done.stderr.strip()[-200:])
    return done.stdout.strip()


def remove() -> None:
    registry.remove_tree(_dir())


def convert(source: Path, target: Path, name: str | None = None, fps: float | None = None, version: str = "") -> dict:
    if not status()["installed"]:
        raise AddonError("the OpenUSD add-on is not installed")
    if not SCRIPT.is_file():
        raise AddonError("the USD converter script is missing from this build")
    with tempfile.TemporaryDirectory(prefix="frg-usd-") as work:
        folder = Path(work)
        staged = folder / ("out" + target.suffix.lower())
        request = folder / "request.json"
        result = folder / "result.json"
        request.write_text(json.dumps({"input": str(source), "output": str(staged), "result": str(result), "name": name, "fps": fps, "version": version}))
        done = subprocess.run([str(registry.venv_python(ID)), "-I", str(SCRIPT), str(request)], capture_output=True, text=True, timeout=900, env=registry.child_env())
        if done.returncode != 0 or not result.is_file() or not staged.is_file():
            raise AddonError("the USD converter failed: " + (done.stderr.strip()[-400:] or "no output"))
        stats = json.loads(result.read_text())
        partial = target.with_name("." + target.name + ".part")
        try:
            shutil.copyfile(staged, partial)
            os.replace(partial, target)
        finally:
            partial.unlink(missing_ok=True)
        return stats
