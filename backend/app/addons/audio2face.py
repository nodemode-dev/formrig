import os
import shutil
import sys
from pathlib import Path

from app.addons import registry
from app.addons.registry import AddonError, Progress

ID = "audio2face"
NAME = "NVIDIA Audio2Face-3D"
LICENSE_NAME = "NVIDIA Open Model License (models), MIT (SDK)"
LICENSE_URL = "https://www.nvidia.com/en-us/agreements/enterprise-software/nvidia-open-model-license/"
SOURCE_URL = "https://github.com/NVIDIA/Audio2Face-3D"
SIZE_MB = 0
SDK_ENV = "FORMRIG_AUDIO2FACE_SDK"


def sdk_path() -> Path | None:
    raw = os.environ.get(SDK_ENV, "").strip()
    if not raw:
        return None
    path = Path(raw).expanduser()
    return path if path.is_dir() else None


def status() -> dict:
    found = sdk_path()
    if found is None:
        message = "not available on this platform"
        if sys.platform in ("linux", "win32") and shutil.which("nvidia-smi"):
            message = f"not available: NVIDIA's SDK was not found; set {SDK_ENV} to its folder"
        return {"installed": False, "installable": False, "version": None, "message": message, "path": None}
    return {"installed": False, "installable": False, "version": None, "message": "SDK folder found; running it is not connected in this version", "path": str(found)}


def install(progress: Progress) -> None:
    raise AddonError("Audio2Face-3D is licensed and installed by NVIDIA; FormRig never downloads its model weights. Review the licence and get the SDK from NVIDIA.", open_url=LICENSE_URL)


def remove() -> None:
    registry.remove_tree(registry.addon_dir(ID))
