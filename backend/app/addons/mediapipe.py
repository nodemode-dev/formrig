import json
import subprocess
import tempfile
from pathlib import Path

from app.addons import registry
from app.addons.registry import AddonError, Progress

ID = "mediapipe"
NAME = "MediaPipe Face Landmarker"
LICENSE_NAME = "Apache-2.0"
LICENSE_URL = "https://www.apache.org/licenses/LICENSE-2.0"
SIZE_MB = 400
PACKAGE = "mediapipe==0.10.32"
MODEL_URL = "https://storage.googleapis.com/mediapipe-models/face_landmarker/face_landmarker/float16/1/face_landmarker.task"
MODEL_SHA256 = "64184e229b263107bc2b804c6625db1341ff2bb731874b0bcc2fe6544e0bc9ff"
MARKER = "installed.json"

RUNNER = """
import json, sys
import mediapipe as mp
from mediapipe.tasks import python as tasks
from mediapipe.tasks.python import vision

request = json.load(open(sys.argv[1]))
confidence = float(request.get("confidence", 0.3))
options = vision.FaceLandmarkerOptions(
    base_options=tasks.BaseOptions(model_asset_path=request["model"]),
    running_mode=vision.RunningMode.IMAGE,
    num_faces=1,
    min_face_detection_confidence=confidence,
    min_face_presence_confidence=confidence,
)
results = []
with vision.FaceLandmarker.create_from_options(options) as landmarker:
    for path in request["images"]:
        outcome = landmarker.detect(mp.Image.create_from_file(path))
        if outcome.face_landmarks:
            results.append({"found": True, "points": [[p.x, p.y, p.z] for p in outcome.face_landmarks[0]]})
        else:
            results.append({"found": False, "points": []})
with open(request["out"], "w") as handle:
    json.dump({"results": results, "version": mp.__version__}, handle)
"""


def _dir() -> Path:
    return registry.addon_dir(ID)


def model_path() -> Path:
    return _dir() / "face_landmarker.task"


def status() -> dict:
    marker = _dir() / MARKER
    ready = marker.is_file() and registry.venv_python(ID).is_file() and model_path().is_file()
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
    registry.pip_install(ID, [PACKAGE], progress, 0.05, 0.8)
    registry.download(MODEL_URL, model_path(), progress, 0.8, 0.94, MODEL_SHA256)
    progress(0.95, "checking the install")
    version = _probe()
    (folder / MARKER).write_text(json.dumps({"version": version, "package": PACKAGE, "model_sha256": MODEL_SHA256}))
    progress(1.0, "installed")


def _probe() -> str:
    done = subprocess.run([str(registry.venv_python(ID)), "-I", "-c", "import mediapipe; print(mediapipe.__version__)"], capture_output=True, text=True, timeout=120)
    if done.returncode != 0:
        raise AddonError("the installed package does not import: " + done.stderr.strip()[-200:])
    return done.stdout.strip()


def remove() -> None:
    registry.remove_tree(_dir())


def detect(images: list[Path], confidence: float = 0.3) -> list[dict]:
    if not status()["installed"]:
        raise AddonError("the MediaPipe add-on is not installed")
    with tempfile.TemporaryDirectory(prefix="frg-mp-") as work:
        request = Path(work) / "request.json"
        out = Path(work) / "out.json"
        request.write_text(json.dumps({"model": str(model_path()), "images": [str(p) for p in images], "confidence": confidence, "out": str(out)}))
        done = subprocess.run([str(registry.venv_python(ID)), "-I", "-c", RUNNER, str(request)], capture_output=True, text=True, timeout=300)
        if done.returncode != 0 or not out.is_file():
            raise AddonError("the landmarker failed: " + done.stderr.strip()[-300:])
        return json.loads(out.read_text())["results"]
