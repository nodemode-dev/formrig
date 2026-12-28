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
SIZE_MB = 372
LICENSE_PARTS = (
    {"name": "MediaPipe", "spdx": "Apache-2.0", "url": "https://raw.githubusercontent.com/google-ai-edge/mediapipe/master/LICENSE", "scope": "The MediaPipe package that runs the detector."},
    {"name": "Face Landmarker model bundle", "spdx": "Apache-2.0", "url": "https://raw.githubusercontent.com/google-ai-edge/mediapipe/master/docs/solutions/models.md", "scope": "The face_landmarker.task file, downloaded from Google storage and checked against a fixed checksum."},
    {"name": "OpenCV", "spdx": "Apache-2.0", "url": "https://raw.githubusercontent.com/opencv/opencv/4.x/LICENSE", "scope": "Image library, in its headless build without the Qt window libraries."},
    {"name": "FFmpeg libraries", "spdx": "LGPL-2.1-or-later", "url": "https://ffmpeg.org/legal.html", "scope": "Video and image decoding libraries (libavcodec, libavformat, libavutil, libswscale, libswresample) inside the OpenCV package, kept as separate shared libraries."},
    {"name": "Codec libraries in OpenCV", "spdx": "BSD-3-Clause AND BSD-2-Clause AND libpng-2.0 AND MIT", "url": "https://raw.githubusercontent.com/webmproject/libvpx/main/LICENSE", "scope": "libvpx, libaom, libavif, libpng and libdrm, shipped inside the OpenCV package."},
    {"name": "OpenSSL 1.1.1k", "spdx": "OpenSSL", "url": "https://openssl-library.org/source/license/index.html", "scope": "Encryption library (libcrypto and libssl) shipped inside the OpenCV package."},
    {"name": "OpenBLAS", "spdx": "BSD-3-Clause", "url": "https://raw.githubusercontent.com/OpenMathLib/OpenBLAS/develop/LICENSE", "scope": "Linear algebra library inside the OpenCV and numpy packages."},
    {"name": "GCC runtime libraries", "spdx": "GPL-3.0-or-later WITH GCC-exception-3.1", "url": "https://www.gnu.org/licenses/gcc-exception-3.1.html", "scope": "libgfortran and libquadmath inside the numpy and OpenCV packages. They are separate shared libraries in your add-on folder; the GCC runtime exception lets programs use them without becoming GPL."},
    {"name": "numpy", "spdx": "BSD-3-Clause AND 0BSD AND MIT AND Zlib AND CC0-1.0", "url": "https://raw.githubusercontent.com/numpy/numpy/main/LICENSE.txt", "scope": "Array maths package."},
    {"name": "matplotlib", "spdx": "LicenseRef-Matplotlib", "url": "https://matplotlib.org/stable/project/license.html", "scope": "Plotting package that MediaPipe imports; based on the PSF licence."},
    {"name": "Pillow and its image libraries", "spdx": "MIT-CMU", "url": "https://raw.githubusercontent.com/python-pillow/Pillow/main/LICENSE", "scope": "Image package with its own permissive codec libraries (FreeType, HarfBuzz, libjpeg, libtiff, libwebp, zstd and others)."},
    {"name": "Other Python packages", "spdx": "Apache-2.0 AND BSD-3-Clause AND MIT AND MIT-0", "url": "https://pypi.org/project/mediapipe/0.10.32/", "scope": "absl-py, flatbuffers, sounddevice, cffi, pycparser, contourpy, cycler, fonttools, kiwisolver, packaging, pyparsing, python-dateutil, tzdata."},
)
PACKAGE = "mediapipe==0.10.32"
REQUIREMENTS = [
    "absl-py==2.5.1",
    "flatbuffers==25.12.19",
    "numpy==2.5.4",
    "sounddevice==0.5.6",
    "opencv-contrib-python-headless==5.0.0.93",
    "matplotlib==3.11.2",
    "cffi==2.1.1",
    "pycparser==3.12",
    "contourpy==1.4.0",
    "cycler==0.12.1",
    "fonttools==4.68.0",
    "kiwisolver==1.5.1",
    "packaging==26.3",
    "pillow==13.0.0",
    "pyparsing==3.3.3",
    "python-dateutil==4.0.0",
    "tzdata==2026.6",
]
ENVIRONMENT = "headless"
OLDER_NOTE = "Installed by an earlier version with the larger package set, which also holds the Qt libraries. It works as it is; remove it and install again to get the smaller one."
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
    environment = None
    if ready:
        try:
            info = json.loads(marker.read_text())
            version = info.get("version")
            environment = info.get("environment", "full")
        except (OSError, ValueError):
            version = None
    return {
        "installed": ready,
        "installable": True,
        "version": version,
        "message": "ready" if ready else "not installed",
        "path": str(_dir()) if ready else None,
        "environment": environment,
        "note": OLDER_NOTE if environment == "full" else None,
    }


def install(progress: Progress) -> None:
    folder = _dir()
    registry.remove_tree(folder)
    progress(0.01, "creating environment")
    registry.make_venv(ID)
    progress(0.05, "installing the MediaPipe package")
    registry.pip_install(ID, [PACKAGE], progress, 0.05, 0.2, ("--no-deps",))
    progress(0.2, "installing its pinned packages")
    registry.pip_install(ID, REQUIREMENTS, progress, 0.2, 0.8)
    registry.download(MODEL_URL, model_path(), progress, 0.8, 0.94, MODEL_SHA256)
    progress(0.95, "checking the install")
    version = _probe()
    (folder / MARKER).write_text(json.dumps({"version": version, "package": PACKAGE, "requirements": REQUIREMENTS, "environment": ENVIRONMENT, "model_sha256": MODEL_SHA256}))
    progress(1.0, "installed")


def _probe() -> str:
    done = subprocess.run([str(registry.venv_python(ID)), "-I", "-c", "import mediapipe; print(mediapipe.__version__)"], capture_output=True, text=True, timeout=120, env=registry.child_env())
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
        done = subprocess.run([str(registry.venv_python(ID)), "-I", "-c", RUNNER, str(request)], capture_output=True, text=True, timeout=300, env=registry.child_env())
        if done.returncode != 0 or not out.is_file():
            raise AddonError("the landmarker failed: " + done.stderr.strip()[-300:])
        return json.loads(out.read_text())["results"]
