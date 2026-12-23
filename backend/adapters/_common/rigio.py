from __future__ import annotations

import collections
import itertools
import json
import math
import os
import re
import shutil
import signal
import struct
import subprocess
import sys
import tarfile
import threading
import time
from pathlib import Path

import numpy as np

PROTOCOL = 1
_out_lock = threading.Lock()


class Cancelled(Exception):
    pass


class AdapterError(Exception):
    pass


def emit(message: dict) -> None:
    line = json.dumps(message, separators=(",", ":"), allow_nan=False)
    with _out_lock:
        sys.stdout.write(line + "\n")
        sys.stdout.flush()


def log(text: str) -> None:
    sys.stderr.write(str(text).rstrip() + "\n")
    sys.stderr.flush()


def model_paths() -> dict:
    root = Path(os.environ.get("FRG_MODEL_DIR") or Path.cwd())
    return {
        "dir": root,
        "code": Path(os.environ.get("FRG_MODEL_CODE") or root / "code"),
        "weights": Path(os.environ.get("FRG_MODEL_WEIGHTS") or root / "weights"),
    }


def kill_tree(process: subprocess.Popen, grace: float = 4.0) -> None:
    if process.poll() is not None:
        return
    try:
        if os.name == "nt":
            subprocess.run(["taskkill", "/PID", str(process.pid), "/T", "/F"], capture_output=True)
        else:
            os.killpg(process.pid, signal.SIGTERM)
    except (OSError, ProcessLookupError):
        pass
    try:
        process.wait(grace)
    except subprocess.TimeoutExpired:
        try:
            if os.name == "nt":
                process.kill()
            else:
                os.killpg(process.pid, signal.SIGKILL)
        except (OSError, ProcessLookupError):
            pass


class Job:
    def __init__(self, out_dir: str | Path) -> None:
        self.out_dir = Path(out_dir)
        self.out_dir.mkdir(parents=True, exist_ok=True)
        self.cancelled = threading.Event()
        self._procs: list[subprocess.Popen] = []
        self._lock = threading.Lock()

    def check(self) -> None:
        if self.cancelled.is_set():
            raise Cancelled()

    def progress(self, fraction: float, stage: str) -> None:
        self.check()
        emit({"progress": round(max(0.0, min(1.0, float(fraction))), 4), "stage": stage})

    def cancel(self) -> None:
        self.cancelled.set()
        with self._lock:
            procs = list(self._procs)
        for p in procs:
            kill_tree(p)

    def run(self, command: list[str], cwd: Path, label: str, env: dict | None = None, timeout: float | None = None) -> list[str]:
        self.check()
        log("$ " + " ".join(str(c) for c in command))
        merged = {**os.environ, **(env or {}), "PYTHONUNBUFFERED": "1"}
        process = subprocess.Popen(
            [str(c) for c in command],
            cwd=str(cwd),
            env=merged,
            stdin=subprocess.DEVNULL,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            text=True,
            errors="replace",
            start_new_session=(os.name != "nt"),
        )
        with self._lock:
            self._procs.append(process)
        tail: collections.deque = collections.deque(maxlen=30)
        started = time.monotonic()

        def watchdog() -> None:
            while process.poll() is None:
                if timeout is not None and time.monotonic() - started > timeout:
                    kill_tree(process)
                    return
                time.sleep(0.5)

        threading.Thread(target=watchdog, daemon=True).start()
        try:
            assert process.stdout is not None
            for line in process.stdout:
                line = line.rstrip()
                tail.append(line[:300])
                log(line)
            code = process.wait()
        finally:
            kill_tree(process)
            with self._lock:
                if process in self._procs:
                    self._procs.remove(process)
        self.check()
        if code != 0:
            raise AdapterError(f"{label} failed with exit code {code}: " + " | ".join(list(tail)[-3:]))
        return list(tail)


def own_stdin() -> None:
    if sys.platform == "win32" and "GFORTRAN_STDIN_UNIT" not in os.environ:
        os.putenv("GFORTRAN_STDIN_UNIT", "-1")
    try:
        if sys.stdin.fileno() != 0 or sys.stdin.isatty():
            return
        pipe = os.dup(0)
    except (AttributeError, OSError, ValueError):
        return
    if pipe < 3:
        os.close(pipe)
        return
    empty = os.open(os.devnull, os.O_RDONLY)
    os.dup2(empty, 0)
    os.close(empty)
    if sys.platform == "win32":
        import ctypes
        import msvcrt

        ctypes.windll.kernel32.SetStdHandle(-10, ctypes.c_void_p(msvcrt.get_osfhandle(0)))
    sys.stdin = open(pipe, encoding=sys.stdin.encoding, errors=sys.stdin.errors)


def serve(describe, probe, run) -> None:
    own_stdin()
    state: dict = {"job": None, "thread": None}

    def answer(fn) -> None:
        try:
            emit(fn())
        except Exception as e:
            emit({"error": f"{e.__class__.__name__}: {e}"[:500]})

    def work(job: Job, request: dict) -> None:
        try:
            emit({"result": run(job, request)})
        except Cancelled:
            emit({"cancelled": True})
        except AdapterError as e:
            emit({"error": str(e)[:600]})
        except Exception as e:
            log(f"unexpected {e.__class__.__name__}: {e}")
            emit({"error": f"{e.__class__.__name__}: {e}"[:600]})

    for raw in sys.stdin:
        raw = raw.strip()
        if not raw:
            continue
        try:
            request = json.loads(raw)
        except ValueError:
            emit({"error": "request is not JSON"})
            continue
        op = request.get("op") if isinstance(request, dict) else None
        if op == "describe":
            answer(describe)
        elif op == "probe":
            answer(probe)
        elif op == "run":
            thread = state["thread"]
            if thread is not None and thread.is_alive():
                emit({"error": "a run is already active"})
                continue
            mesh = request.get("mesh_glb")
            out_dir = request.get("out_dir")
            if not isinstance(mesh, str) or not isinstance(out_dir, str):
                emit({"error": "run needs mesh_glb and out_dir"})
                continue
            try:
                job = Job(out_dir)
            except OSError as e:
                emit({"error": f"cannot create the output folder: {e}"})
                continue
            state["job"] = job
            state["thread"] = threading.Thread(target=work, args=(job, request), daemon=True)
            state["thread"].start()
        elif op == "cancel":
            if state["job"] is not None:
                state["job"].cancel()
        else:
            emit({"error": f"unknown op {op}"})
    job = state["job"]
    thread = state["thread"]
    if job is not None and thread is not None and thread.is_alive():
        job.cancel()
        thread.join(10)


def describe_from_manifest(folder: Path, options: dict, note: str = "") -> dict:
    data = json.loads((folder / "manifest.json").read_text(encoding="utf-8"))
    keys = ("id", "name", "kind", "task", "categories", "code", "weights", "python", "device", "licence_notes", "cites")
    out = {k: data.get(k) for k in keys}
    out["options"] = options
    out["version"] = str(PROTOCOL)
    if note:
        out["note"] = note
    return out


def _nvidia_smi() -> tuple[str | None, float | None]:
    exe = shutil.which("nvidia-smi")
    if exe is None:
        return None, None
    try:
        done = subprocess.run([exe, "--query-gpu=name,memory.total", "--format=csv,noheader,nounits"], capture_output=True, text=True, timeout=10)
    except (OSError, subprocess.SubprocessError):
        return None, None
    if done.returncode != 0 or not done.stdout.strip():
        return None, None
    best = (None, 0.0)
    for line in done.stdout.strip().splitlines():
        name, _, mem = line.rpartition(",")
        try:
            gb = float(mem.strip()) / 1024.0
        except ValueError:
            continue
        if gb >= best[1]:
            best = (name.strip(), gb)
    return best[0], (round(best[1], 1) if best[0] else None)


def probe_device(min_vram_gb: float, cuda_only_reason: str, allow_cpu: bool = False) -> dict:
    reasons: list[str] = []
    torch = None
    try:
        import torch as torch_module

        torch = torch_module
    except Exception as e:
        reasons.append(f"torch cannot be imported in the model environment ({e.__class__.__name__})")
    device = None
    vram = None
    if torch is not None:
        try:
            if torch.cuda.is_available():
                props = torch.cuda.get_device_properties(0)
                vram = round(props.total_memory / (1024.0**3), 1)
                if vram >= min_vram_gb:
                    device = "cuda"
                    reasons.append(f"CUDA device {props.name} with {vram:g} GB (needs {min_vram_gb:g} GB)")
                else:
                    reasons.append(f"CUDA device {props.name} has {vram:g} GB but the model needs {min_vram_gb:g} GB")
            else:
                reasons.append("torch reports no CUDA device (torch.cuda.is_available() is False)")
        except Exception as e:
            reasons.append(f"CUDA query failed ({e.__class__.__name__}: {e})")
        try:
            mps = bool(torch.backends.mps.is_available())
        except Exception:
            mps = False
        if mps and device is None:
            reasons.append(f"an Apple GPU (MPS) is present but cannot be used: {cuda_only_reason}")
    if torch is None or device is None:
        name, smi_vram = _nvidia_smi()
        if name is None:
            reasons.append("nvidia-smi found no NVIDIA GPU")
        else:
            vram = vram or smi_vram
            reasons.append(f"nvidia-smi sees {name} with {smi_vram:g} GB")
    if device is None and allow_cpu and os.environ.get("FORMRIG_ALLOW_CPU") == "1":
        device = "cpu"
        reasons.append("running on the CPU because FORMRIG_ALLOW_CPU=1; this is untested and slow")
    if device is None:
        reasons.append(cuda_only_reason)
    return {"available": device is not None, "device": device, "reasons": reasons, "vram_gb": vram}


def missing_files(base: Path, relative: list[str]) -> list[str]:
    return [r for r in relative if not (base / r).exists()]


def place(source: Path, target: Path) -> None:
    if target.is_symlink() or target.exists():
        try:
            if target.stat().st_size == source.stat().st_size:
                return
        except OSError:
            pass
        target.unlink()
    target.parent.mkdir(parents=True, exist_ok=True)
    try:
        os.symlink(source, target)
        return
    except (OSError, NotImplementedError):
        pass
    try:
        os.link(source, target)
        return
    except OSError:
        pass
    shutil.copy2(source, target)


def extract_tarball(archive: Path, target: Path, marker: str = ".frg_unpacked") -> None:
    if (target / marker).is_file():
        return
    target.mkdir(parents=True, exist_ok=True)
    root = target.resolve()
    with tarfile.open(archive) as tar:
        members = []
        for m in tar.getmembers():
            parts = Path(m.name).parts[1:]
            if not parts or m.issym() or m.islnk() or m.isdev():
                continue
            dest = (root / Path(*parts)).resolve()
            if root != dest and root not in dest.parents:
                continue
            m.name = str(Path(*parts))
            members.append(m)
        tar.extractall(target, members=members)
    (target / marker).write_text("ok", encoding="utf-8")


def load_glb(path: Path) -> tuple[dict, bytes]:
    data = Path(path).read_bytes()
    if len(data) < 20 or data[:4] != b"glTF":
        raise AdapterError("the input is not a binary glTF file")
    gltf = None
    blob = b""
    at = 12
    while at + 8 <= len(data):
        size, kind = struct.unpack_from("<II", data, at)
        chunk = data[at + 8 : at + 8 + size]
        if kind == 0x4E4F534A:
            gltf = json.loads(chunk.decode("utf-8"))
        elif kind == 0x004E4942 and not blob:
            blob = bytes(chunk)
        at += 8 + size
    if gltf is None:
        raise AdapterError("the glTF file has no JSON chunk")
    return gltf, blob


_COMPONENT = {5120: np.int8, 5121: np.uint8, 5122: np.int16, 5123: np.uint16, 5125: np.uint32, 5126: np.float32}
_WIDTH = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT2": 4, "MAT3": 9, "MAT4": 16}
_SCALE = {5120: 127.0, 5121: 255.0, 5122: 32767.0, 5123: 65535.0}


def accessor(gltf: dict, blob: bytes, index: int) -> np.ndarray:
    acc = gltf["accessors"][index]
    if "sparse" in acc:
        raise AdapterError("sparse glTF accessors are not supported")
    dtype = np.dtype(_COMPONENT[acc["componentType"]]).newbyteorder("<")
    width = _WIDTH[acc["type"]]
    count = acc["count"]
    if "bufferView" not in acc:
        return np.zeros((count, width), dtype=np.float64)
    view = gltf["bufferViews"][acc["bufferView"]]
    base = view.get("byteOffset", 0) + acc.get("byteOffset", 0)
    elem = dtype.itemsize * width
    stride = view.get("byteStride") or elem
    if stride == elem:
        arr = np.frombuffer(blob, dtype=dtype, count=count * width, offset=base).reshape(count, width)
    else:
        raw = np.frombuffer(blob, dtype=np.uint8, count=(count - 1) * stride + elem, offset=base)
        rows = np.lib.stride_tricks.as_strided(raw, shape=(count, elem), strides=(stride, 1))
        arr = np.ascontiguousarray(rows).view(dtype).reshape(count, width)
    if acc.get("normalized") and acc["componentType"] in _SCALE:
        return np.maximum(arr.astype(np.float64) / _SCALE[acc["componentType"]], -1.0)
    return arr.astype(np.float64) if arr.dtype.kind == "f" else arr.copy()


def _local_matrix(node: dict) -> np.ndarray:
    if "matrix" in node:
        return np.array(node["matrix"], dtype=np.float64).reshape(4, 4).T
    t = node.get("translation", [0, 0, 0])
    x, y, z, w = node.get("rotation", [0, 0, 0, 1])
    s = node.get("scale", [1, 1, 1])
    rot = np.array(
        [
            [1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
            [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
            [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)],
        ]
    )
    m = np.eye(4)
    m[:3, :3] = rot * np.array(s, dtype=np.float64)[None, :]
    m[:3, 3] = t
    return m


def world_matrices(gltf: dict) -> tuple[list[np.ndarray], dict[int, int]]:
    nodes = gltf.get("nodes", [])
    up: dict[int, int] = {}
    for i, node in enumerate(nodes):
        for child in node.get("children", []):
            up[child] = i
    memo: dict[int, np.ndarray] = {}

    def of(i: int, depth: int = 0) -> np.ndarray:
        if i in memo:
            return memo[i]
        if depth > len(nodes):
            raise AdapterError("the glTF node hierarchy loops")
        local = _local_matrix(nodes[i])
        memo[i] = of(up[i], depth + 1) @ local if i in up else local
        return memo[i]

    return [of(i) for i in range(len(nodes))], up


def _triangles(gltf: dict, blob: bytes, prim: dict, count: int) -> np.ndarray:
    if prim.get("mode", 4) != 4:
        raise AdapterError("only triangle-list glTF primitives are supported")
    if "indices" in prim:
        idx = accessor(gltf, blob, prim["indices"]).astype(np.int64).reshape(-1)
    else:
        idx = np.arange(count, dtype=np.int64)
    return idx[: (len(idx) // 3) * 3].reshape(-1, 3)


def read_mesh_glb(path: Path) -> dict:
    gltf, blob = load_glb(path)
    world, _ = world_matrices(gltf)
    positions, faces, ranges = [], [], []
    offset = 0
    visited = False
    for ni, node in enumerate(gltf.get("nodes", [])):
        if "mesh" not in node:
            continue
        visited = True
        start = offset
        m = np.eye(4) if "skin" in node else world[ni]
        for prim in gltf["meshes"][node["mesh"]].get("primitives", []):
            pos = accessor(gltf, blob, prim["attributes"]["POSITION"])
            pos = pos @ m[:3, :3].T + m[:3, 3]
            positions.append(pos)
            faces.append(_triangles(gltf, blob, prim, len(pos)) + offset)
            offset += len(pos)
        ranges.append((start, offset))
    if not visited:
        for mesh in gltf.get("meshes", []):
            start = offset
            for prim in mesh.get("primitives", []):
                pos = accessor(gltf, blob, prim["attributes"]["POSITION"])
                positions.append(pos)
                faces.append(_triangles(gltf, blob, prim, len(pos)) + offset)
                offset += len(pos)
            ranges.append((start, offset))
    if not positions:
        raise AdapterError("the glTF file holds no mesh")
    return {"positions": np.concatenate(positions), "faces": np.concatenate(faces) if faces else np.zeros((0, 3), dtype=np.int64), "ranges": ranges}


def unique_names(names: list[str]) -> list[str]:
    used: dict[str, int] = {}
    taken: set[str] = set()
    out = []
    for i, raw in enumerate(names):
        base = re.sub(r"\s+", "_", str(raw).strip()) or f"joint_{i}"
        used[base] = used.get(base, 0) + 1
        name = base if used[base] == 1 else f"{base}_{used[base]}"
        while name in taken:
            used[base] += 1
            name = f"{base}_{used[base]}"
        taken.add(name)
        out.append(name)
    return out


def read_rig_glb(path: Path) -> dict:
    gltf, blob = load_glb(path)
    skins = gltf.get("skins") or []
    if not skins or not skins[0].get("joints"):
        raise AdapterError("the model's output GLB holds no skin")
    nodes = gltf.get("nodes", [])
    skin = skins[0]
    members = list(skin["joints"])
    world, up = world_matrices(gltf)
    in_skin = {n: i for i, n in enumerate(members)}
    names = unique_names([nodes[n].get("name") or "" for n in members])
    ibm = None
    if "inverseBindMatrices" in skin:
        flat = accessor(gltf, blob, skin["inverseBindMatrices"])
        ibm = [np.linalg.inv(flat[i].reshape(4, 4).T) for i in range(len(members))]
    parents: list[int | None] = []
    positions = []
    for i, n in enumerate(members):
        at, parent = n, None
        while at in up:
            at = up[at]
            if at in in_skin:
                parent = in_skin[at]
                break
        parents.append(parent)
        m = ibm[i] if ibm is not None else world[n]
        positions.append(m[:3, 3].copy())
    verts, idx_parts, w_parts = [], [], []
    for ni, node in enumerate(nodes):
        if node.get("skin") != 0 or "mesh" not in node:
            continue
        for prim in gltf["meshes"][node["mesh"]].get("primitives", []):
            attrs = prim["attributes"]
            if "JOINTS_0" not in attrs or "WEIGHTS_0" not in attrs:
                continue
            verts.append(accessor(gltf, blob, attrs["POSITION"]))
            js, ws = [], []
            k = 0
            while f"JOINTS_{k}" in attrs and f"WEIGHTS_{k}" in attrs:
                js.append(accessor(gltf, blob, attrs[f"JOINTS_{k}"]).astype(np.int64))
                ws.append(accessor(gltf, blob, attrs[f"WEIGHTS_{k}"]))
                k += 1
            idx_parts.append(np.concatenate(js, axis=1))
            w_parts.append(np.concatenate(ws, axis=1))
    if not verts:
        raise AdapterError("the model's output GLB has a skin but no skinned mesh")
    return {
        "names": names,
        "parents": parents,
        "joint_positions": np.array(positions, dtype=np.float64),
        "vertices": np.concatenate(verts),
        "skin_index": np.concatenate(idx_parts),
        "skin_weight": np.concatenate(w_parts),
    }


def write_obj(path: Path, positions: np.ndarray, faces: np.ndarray) -> None:
    with open(path, "w", encoding="utf-8") as f:
        f.write("\n".join("v %.9g %.9g %.9g" % (p[0], p[1], p[2]) for p in positions))
        f.write("\n")
        f.write("\n".join("f %d %d %d" % (a + 1, b + 1, c + 1) for a, b, c in faces))
        f.write("\n")


def parse_rig_txt(path: Path) -> dict:
    positions: dict[str, list[float]] = {}
    hier: list[tuple[str, str]] = []
    root = None
    skin: list[tuple[int, list[tuple[str, float]]]] = []
    for line in Path(path).read_text(encoding="utf-8", errors="replace").splitlines():
        word = line.split()
        if not word:
            continue
        if word[0] == "joints" and len(word) >= 5:
            positions[word[1]] = [float(word[2]), float(word[3]), float(word[4])]
        elif word[0] == "root" and len(word) >= 2:
            root = word[1]
        elif word[0] == "hier" and len(word) >= 3:
            hier.append((word[1], word[2]))
        elif word[0] == "skin" and len(word) >= 2:
            pairs = [(word[i], float(word[i + 1])) for i in range(2, len(word) - 1, 2)]
            skin.append((int(word[1]), pairs))
    if not positions or root is None or root not in positions:
        raise AdapterError("the rig file holds no joints or no valid root")
    parent_of = {child: parent for parent, child in hier}
    return {"positions": positions, "root": root, "parent_of": parent_of, "skin": skin}


def rig_txt_joints(rig: dict) -> list[dict]:
    names = list(rig["positions"].keys())
    out = []
    for name in names:
        parent = rig["parent_of"].get(name)
        if name == rig["root"]:
            parent = None
        elif parent is None or parent not in rig["positions"]:
            parent = rig["root"]
        out.append({"name": name, "parent": parent, "position": [float(x) for x in rig["positions"][name]]})
    return out


def joint_list(names: list[str], parents: list[int | None], positions: np.ndarray) -> list[dict]:
    clean = unique_names(names)
    return [
        {
            "name": clean[i],
            "parent": clean[parents[i]] if parents[i] is not None and 0 <= parents[i] < len(clean) and parents[i] != i else None,
            "position": [float(x) for x in positions[i][:3]],
        }
        for i in range(len(clean))
    ]


def _rotations() -> list[np.ndarray]:
    out = []
    for perm in itertools.permutations(range(3)):
        for signs in itertools.product((1.0, -1.0), repeat=3):
            m = np.zeros((3, 3))
            for row, (col, sign) in enumerate(zip(perm, signs)):
                m[row, col] = sign
            if np.linalg.det(m) > 0:
                out.append(m)
    return out


ROTATIONS = _rotations()


def nearest(query: np.ndarray, reference: np.ndarray) -> tuple[np.ndarray, np.ndarray]:
    try:
        from scipy.spatial import cKDTree

        dist, idx = cKDTree(reference).query(query)
        return idx.astype(np.int64), dist
    except Exception:
        pass
    step = max(1, int(2e7 // max(1, len(reference))))
    idx = np.zeros(len(query), dtype=np.int64)
    dist = np.zeros(len(query))
    r2 = (reference**2).sum(axis=1)
    for a in range(0, len(query), step):
        q = query[a : a + step]
        d2 = (q**2).sum(axis=1)[:, None] - 2.0 * q @ reference.T + r2[None, :]
        pick = d2.argmin(axis=1)
        idx[a : a + step] = pick
        dist[a : a + step] = np.sqrt(np.maximum(d2[np.arange(len(q)), pick], 0.0))
    return idx, dist


class Frame:
    def __init__(self, rotation: np.ndarray, source_center: np.ndarray, source_scale: float, target_center: np.ndarray, target_scale: float, error: float) -> None:
        self.rotation = rotation
        self.source_center = source_center
        self.source_scale = source_scale
        self.target_center = target_center
        self.target_scale = target_scale
        self.error = error

    def apply(self, points: np.ndarray) -> np.ndarray:
        unit = (np.asarray(points, dtype=np.float64) - self.source_center) / self.source_scale
        return (unit @ self.rotation.T) * self.target_scale + self.target_center


def _extent(points: np.ndarray) -> tuple[np.ndarray, float]:
    lo, hi = points.min(axis=0), points.max(axis=0)
    return (lo + hi) / 2.0, max(float((hi - lo).max()) / 2.0, 1e-9)


def _sample(points: np.ndarray, limit: int) -> np.ndarray:
    if len(points) <= limit:
        return points
    return points[np.linspace(0, len(points) - 1, limit).astype(np.int64)]


def fit_frame(source: np.ndarray, target: np.ndarray, limit: int = 2500) -> Frame:
    sc, ss = _extent(source)
    tc, ts = _extent(target)
    a = (_sample(source, limit) - sc) / ss
    b = (_sample(target, limit) - tc) / ts
    best = None
    for rot in ROTATIONS:
        _, dist = nearest(a @ rot.T, b)
        err = float(dist.mean())
        if best is None or err < best[0] - 1e-12:
            best = (err, rot)
    assert best is not None
    return Frame(best[1], sc, ss, tc, ts, best[0])


def pick_rows(skin_index: np.ndarray, skin_weight: np.ndarray, names: list[str], vertex_map: np.ndarray | None, count: int, max_influences: int = 4, min_weight: float = 1e-3) -> list[list]:
    rows: list[list] = []
    n_names = len(names)
    for a in range(0, count, 100000):
        b = min(count, a + 100000)
        src = np.arange(a, b) if vertex_map is None else vertex_map[a:b]
        idx = skin_index[src]
        w = skin_weight[src].astype(np.float64)
        w = np.where(idx < n_names, w, 0.0)
        k = min(max_influences, w.shape[1])
        order = np.argsort(-w, axis=1)[:, :k]
        top_w = np.take_along_axis(w, order, axis=1)
        top_i = np.take_along_axis(idx, order, axis=1)
        top_w = np.where(top_w >= min_weight, top_w, 0.0)
        total = top_w.sum(axis=1)
        for r in range(b - a):
            if total[r] <= 0:
                continue
            seen: dict[int, float] = {}
            for c in range(k):
                if top_w[r, c] > 0:
                    seen[int(top_i[r, c])] = seen.get(int(top_i[r, c]), 0.0) + float(top_w[r, c])
            norm = sum(seen.values())
            for j, wv in seen.items():
                rows.append([a + r, names[j], round(wv / norm, 5)])
    return rows


def dense_to_sparse(skin: np.ndarray, width: int = 8) -> tuple[np.ndarray, np.ndarray]:
    k = min(width, skin.shape[1])
    order = np.argsort(-skin, axis=1)[:, :k]
    return order.astype(np.int64), np.take_along_axis(skin, order, axis=1)


def write_weights(out_dir: Path, ranges: list[tuple[int, int]], rows: list[list]) -> dict:
    first, last = ranges[0]
    kept = [[r[0] - first, r[1], r[2]] for r in rows if first <= r[0] < last]
    path = Path(out_dir) / "weights.json"
    path.write_text(json.dumps({"mesh": 0, "vertices": int(last - first), "rows": kept}, separators=(",", ":")), encoding="utf-8")
    return {"format": "json_rows", "path": str(path)}


def finish(job: Job, joints: list[dict], weights: dict | None, notes: list[str]) -> dict:
    result: dict = {"joints": joints, "notes": notes}
    if weights is not None:
        result["weights"] = weights
    return result


def missing_modules(names: list[str]) -> list[str]:
    import importlib.util

    out = []
    for name in names:
        try:
            if importlib.util.find_spec(name) is None:
                out.append(name)
        except (ImportError, ValueError):
            out.append(name)
    return out


def link_dir(source: Path, target: Path) -> None:
    if target.is_symlink() or target.exists():
        return
    target.parent.mkdir(parents=True, exist_ok=True)
    try:
        os.symlink(source, target, target_is_directory=True)
    except (OSError, NotImplementedError):
        shutil.copytree(source, target)


def rows_from_skin_lines(skin: list[tuple[int, list[tuple[str, float]]]], known: set[str], max_influences: int = 4, min_weight: float = 1e-3) -> list[list]:
    rows: list[list] = []
    for vertex, pairs in skin:
        kept = sorted(((n, w) for n, w in pairs if n in known and w >= min_weight), key=lambda p: -p[1])[:max_influences]
        total = sum(w for _, w in kept)
        if total <= 0:
            continue
        for n, w in kept:
            rows.append([int(vertex), n, round(w / total, 5)])
    return rows


def stop_stray(code_dir: Path, script_name: str) -> None:
    if os.name == "nt" or not Path("/proc").is_dir():
        return
    for entry in Path("/proc").iterdir():
        if not entry.name.isdigit():
            continue
        try:
            command = (entry / "cmdline").read_bytes().split(b"\0")
            if not any(part.endswith(script_name.encode()) for part in command):
                continue
            if Path(os.readlink(entry / "cwd")).resolve() != Path(code_dir).resolve():
                continue
            os.kill(int(entry.name), signal.SIGTERM)
        except (OSError, ValueError):
            continue
