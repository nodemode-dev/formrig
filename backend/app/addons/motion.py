import hashlib
import json
import os
import shutil
import tarfile
from pathlib import Path

from app.addons import registry
from app.addons.registry import AddonError, Progress
from app.services import engine

ID = "motion"
NAME = "Motion library"
LICENSE_NAME = "MIT"
LICENSE_URL = "https://raw.githubusercontent.com/microsoft/Microsoft-Rocketbox/master/LICENSE.md"
SIZE_MB = 82
LICENSE_PARTS = (
    {"name": "Microsoft Rocketbox animations", "spdx": "MIT", "url": LICENSE_URL, "scope": "The 471 motion clips, the name map and the index. Copyright (c) 2020 Microsoft, converted to form3d's clip format."},
    {"name": "form3d-motion text", "spdx": "Apache-2.0", "url": "https://www.apache.org/licenses/LICENSE-2.0", "scope": "The pack's own notice, record and read-me text and the tools that made it."},
)
MARKER = "installed.json"
ARCHIVE_ENV = "FORM3D_MOTION_ARCHIVE"
MAX_FILES = 2000
MAX_BYTES = 400 * 1024 * 1024


def _dir() -> Path:
    return registry.addon_dir(ID)


def record() -> dict:
    if not engine.available():
        raise AddonError(engine.UNAVAILABLE)
    reply = engine.dispatch("motion.library.record", {}, notify=False)
    if not reply.get("ok"):
        raise AddonError("the engine could not read the motion library record")
    return reply["result"]


def _marker() -> dict | None:
    try:
        return json.loads((_dir() / MARKER).read_text())
    except (OSError, ValueError):
        return None


def pack_root() -> Path | None:
    marker = _marker()
    if marker is None:
        return None
    root = _dir() / str(marker.get("folder", ""))
    return root if (root / "index.f3midx").is_file() else None


def status() -> dict:
    marker = _marker()
    root = pack_root()
    ready = root is not None
    return {
        "installed": ready,
        "installable": True,
        "version": marker.get("version") if ready and marker else None,
        "message": "ready" if ready else "not installed",
        "path": str(root) if ready else None,
    }


def _digest(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as handle:
        for block in iter(lambda: handle.read(1024 * 1024), b""):
            h.update(block)
    return h.hexdigest()


def unpack(archive: Path, target: Path, folder: str) -> None:
    root = target.resolve()
    target.mkdir(parents=True, exist_ok=True)
    total = 0
    with tarfile.open(archive) as bundle:
        members = bundle.getmembers()
        if len(members) > MAX_FILES:
            raise AddonError("the archive holds more files than a motion library does")
        for member in members:
            if not (member.isreg() or member.isdir()):
                raise AddonError(f"the archive holds an entry that is not a plain file: {member.name}")
            parts = Path(member.name).parts
            if not parts or parts[0] != folder or ".." in parts or Path(member.name).is_absolute():
                raise AddonError(f"the archive holds a path outside {folder}: {member.name}")
            out = (target / member.name).resolve()
            if out != root and root not in out.parents:
                raise AddonError("the archive holds a path outside its folder")
            total += max(0, member.size)
        if total > MAX_BYTES:
            raise AddonError("the archive unpacks larger than a motion library does")
        for member in members:
            out = target / member.name
            if member.isdir():
                out.mkdir(parents=True, exist_ok=True)
                continue
            out.parent.mkdir(parents=True, exist_ok=True)
            source = bundle.extractfile(member)
            if source is None:
                raise AddonError(f"could not read {member.name} from the archive")
            with source, out.open("wb") as handle:
                shutil.copyfileobj(source, handle)


def install(progress: Progress) -> None:
    folder = _dir()
    registry.remove_tree(folder)
    progress(0.01, "reading the pack record")
    info = record()
    name = str(info["folder"])
    archive = folder / f"{name}.tar"
    local = os.environ.get(ARCHIVE_ENV, "").strip()
    if local:
        source = Path(local).expanduser()
        if not source.is_file():
            raise AddonError(f"{ARCHIVE_ENV} does not name a file")
        folder.mkdir(parents=True, exist_ok=True)
        progress(0.05, "copying the local archive")
        shutil.copyfile(source, archive)
        if _digest(archive) != info["sha256"]:
            archive.unlink(missing_ok=True)
            raise AddonError("the local archive did not match the pack record")
    else:
        registry.download(str(info["url"]), archive, progress, 0.03, 0.8, str(info["sha256"]))
    progress(0.82, "unpacking")
    unpack(archive, folder, name)
    archive.unlink(missing_ok=True)
    if not (folder / name / "index.f3midx").is_file():
        raise AddonError("the archive does not hold the clip index")
    (folder / MARKER).write_text(json.dumps({"version": info["version"], "sha256": info["sha256"], "folder": name}))
    progress(1.0, "installed")


def remove() -> None:
    registry.remove_tree(_dir())
