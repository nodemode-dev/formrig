import json
import os
import platform
import re
import subprocess
import sys
import tempfile
import urllib.request
import zipfile
from pathlib import Path

from app.addons import registry
from app.addons.registry import AddonError, Progress
from app.core import config, outbound

ID = "rhubarb"
NAME = "Rhubarb Lip Sync"
LICENSE_NAME = "MIT"
LICENSE_URL = "https://raw.githubusercontent.com/DanielSWolf/rhubarb-lip-sync/master/LICENSE.md"
SIZE_MB = 90
LICENSE_PARTS = (
    {"name": "Rhubarb Lip Sync", "spdx": "MIT", "url": LICENSE_URL, "scope": "The program that finds the mouth shapes in your audio."},
    {"name": "Speech and audio libraries and models", "spdx": "BSD-2-Clause AND BSD-3-Clause", "url": LICENSE_URL, "scope": "CMU Sphinx models, PocketSphinx and Sphinxbase, Flite, libogg, libvorbis, WebRTC and C++ Format, bundled with the program. Flite uses a BSD-style licence."},
    {"name": "Boost and UTF8-CPP", "spdx": "BSL-1.0", "url": LICENSE_URL, "scope": "C++ libraries bundled with the program."},
    {"name": "Small MIT libraries", "spdx": "MIT", "url": LICENSE_URL, "scope": "Guidelines Support Library, TCLAP, Sound Change Applier and utf8proc (its Unicode data has its own permissive Unicode licence)."},
    {"name": "Where Am I?", "spdx": "WTFPL", "url": LICENSE_URL, "scope": "A small bundled library that finds the program's own folder. WTFPL is a very permissive licence that the Free Software Foundation lists as GPL-compatible."},
)
RELEASES_API = "https://api.github.com/repos/DanielSWolf/rhubarb-lip-sync/releases/latest"
DOWNLOAD_PREFIX = "https://github.com/DanielSWolf/rhubarb-lip-sync/releases/download/"
MARKER = "installed.json"
SHAPES = "ABCDEFGHX"
RECOGNIZERS = ("pocketSphinx", "phonetic")
PLATFORMS = {"linux": "Linux", "darwin": "macOS", "win32": "Windows"}
_VERSION = re.compile(r"(\d+\.\d+\.\d+)")


def _dir() -> Path:
    return registry.addon_dir(ID)


def _marker() -> dict | None:
    try:
        return json.loads((_dir() / MARKER).read_text())
    except (OSError, ValueError):
        return None


def executable() -> Path | None:
    marker = _marker()
    if marker is None:
        return None
    exe = _dir() / str(marker.get("exe", ""))
    return exe if exe.is_file() else None


def status() -> dict:
    marker = _marker()
    exe = executable()
    ready = exe is not None
    return {
        "installed": ready,
        "installable": sys.platform in PLATFORMS,
        "version": marker.get("version") if ready and marker else None,
        "message": "ready" if ready else "not installed",
        "path": str(exe) if ready else None,
    }


def _fetch_release() -> dict:
    request = urllib.request.Request(RELEASES_API, headers={"User-Agent": f"formrig/{config.VERSION}", "Accept": "application/vnd.github+json"})
    try:
        with outbound.urlopen(request, "read the Rhubarb release list", 30) as response:
            return json.loads(response.read().decode("utf-8"))
    except Exception as e:
        raise AddonError(f"could not read the Rhubarb release list: {e}") from e


def _pick_asset(release: dict) -> dict:
    tag = PLATFORMS.get(sys.platform)
    if tag is None:
        raise AddonError("Rhubarb has no release for this operating system")
    if tag != "macOS" and platform.machine().lower() not in ("x86_64", "amd64"):
        raise AddonError(f"Rhubarb publishes {tag} builds for x86-64 only")
    for asset in release.get("assets", []):
        name = str(asset.get("name", ""))
        url = str(asset.get("browser_download_url", ""))
        if name.endswith(".zip") and f"-{tag}." in name and url.startswith(DOWNLOAD_PREFIX):
            return asset
    raise AddonError(f"the latest Rhubarb release has no {tag} archive")


def _unpack(archive: Path, target: Path) -> None:
    root = target.resolve()
    target.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(archive) as bundle:
        for member in bundle.infolist():
            out = (target / member.filename).resolve()
            if out != root and root not in out.parents:
                raise AddonError("the archive holds a path outside its folder")
        bundle.extractall(target)


def _find_exe(base: Path) -> Path:
    name = "rhubarb.exe" if os.name == "nt" else "rhubarb"
    for found in sorted(base.rglob(name)):
        if found.is_file() and (found.parent / "res").is_dir():
            return found
    raise AddonError("the archive does not contain the rhubarb program with its res folder")


def _version_of(exe: Path) -> str:
    done = subprocess.run([str(exe), "--version"], capture_output=True, text=True, timeout=60, env=registry.child_env())
    found = _VERSION.search(done.stdout + done.stderr)
    if done.returncode != 0 or found is None:
        raise AddonError("the installed program did not report a version: " + (done.stderr.strip()[-200:] or "no output"))
    return found.group(1)


def install(progress: Progress) -> None:
    folder = _dir()
    registry.remove_tree(folder)
    progress(0.01, "reading the release list")
    release = _fetch_release()
    asset = _pick_asset(release)
    digest = str(asset.get("digest") or "")
    expected = digest.split(":", 1)[1] if digest.startswith("sha256:") else None
    archive = folder / "archive.zip"
    registry.download(str(asset["browser_download_url"]), archive, progress, 0.03, 0.8, expected)
    progress(0.82, "unpacking")
    _unpack(archive, folder / "app")
    archive.unlink(missing_ok=True)
    exe = _find_exe(folder / "app")
    exe.chmod(0o755)
    progress(0.95, "checking the program")
    version = _version_of(exe)
    marker = {"version": version, "tag": release.get("tag_name"), "asset": asset.get("name"), "exe": str(exe.relative_to(folder))}
    (folder / MARKER).write_text(json.dumps(marker))
    progress(1.0, "installed")


def remove() -> None:
    registry.remove_tree(_dir())


def command(exe: Path, audio: Path, dialog: Path | None, recognizer: str, extended: str) -> list[str]:
    if recognizer not in RECOGNIZERS:
        raise AddonError("recognizer must be pocketSphinx or phonetic")
    if not re.fullmatch(r"[GHX]*", extended):
        raise AddonError("extended shapes may only use the letters G, H and X")
    line = [str(exe), "-f", "json", "--machineReadable", "-r", recognizer, "--extendedShapes", extended]
    if dialog is not None:
        line += ["-d", str(dialog)]
    return [*line, str(audio)]


def parse_cues(text: str) -> dict:
    try:
        data = json.loads(text)
    except ValueError as e:
        raise AddonError(f"Rhubarb did not return JSON: {e}") from e
    raw = data.get("mouthCues") if isinstance(data, dict) else None
    if not isinstance(raw, list) or not raw:
        raise AddonError("Rhubarb returned no mouth cues")
    cues = []
    for item in raw:
        try:
            start, end, value = float(item["start"]), float(item["end"]), str(item["value"])
        except (KeyError, TypeError, ValueError) as e:
            raise AddonError(f"a Rhubarb cue is malformed: {item!r}") from e
        if value not in tuple(SHAPES) or not (0 <= start <= end):
            raise AddonError(f"a Rhubarb cue is out of range: {item!r}")
        cues.append({"start": start, "end": end, "value": value})
    cues.sort(key=lambda c: c["start"])
    meta = data.get("metadata") if isinstance(data.get("metadata"), dict) else {}
    duration = meta.get("duration")
    return {"cues": cues, "duration": float(duration) if isinstance(duration, (int, float)) else cues[-1]["end"]}


def _failure(stderr: str) -> str:
    reason = ""
    for line in stderr.splitlines():
        try:
            event = json.loads(line)
        except ValueError:
            continue
        if isinstance(event, dict) and event.get("type") == "failure":
            reason = str(event.get("reason", ""))
    return reason or stderr.strip()[-300:] or "no error text"


def analyze(audio: Path, dialog: str | None = None, recognizer: str = "pocketSphinx", extended: str = "GHX") -> dict:
    exe = executable()
    if exe is None:
        raise AddonError("the Rhubarb add-on is not installed")
    with tempfile.TemporaryDirectory(prefix="frg-rhubarb-") as work:
        dialog_file = None
        if dialog and dialog.strip():
            dialog_file = Path(work) / "dialog.txt"
            dialog_file.write_text(dialog, encoding="utf-8")
        line = command(exe, audio, dialog_file, recognizer, extended)
        try:
            done = subprocess.run(line, capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=900, env=registry.child_env())
        except subprocess.TimeoutExpired as e:
            raise AddonError("Rhubarb took longer than 15 minutes") from e
        if done.returncode != 0:
            raise AddonError("Rhubarb failed: " + _failure(done.stderr))
        return parse_cues(done.stdout)
