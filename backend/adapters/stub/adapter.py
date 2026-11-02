import json
import math
import queue
import struct
import sys
import threading
from pathlib import Path

OPTIONS = {
    "type": "object",
    "properties": {
        "pose": {"type": "string", "enum": ["auto", "t", "a"], "default": "auto", "description": "Arm pose. auto picks T when the mesh is wider than 0.6 of its height."},
        "weights": {"type": "string", "enum": ["none", "nearest"], "default": "none", "description": "nearest also writes soft weights to the two closest bones."},
        "delay": {"type": "number", "minimum": 0, "maximum": 5, "default": 0.25, "description": "Seconds spent in each stage, to make progress and cancel visible."},
    },
    "additionalProperties": False,
}
COMPONENT = {5120: ("b", 1), 5121: ("B", 1), 5122: ("h", 2), 5123: ("H", 2), 5125: ("I", 4), 5126: ("f", 4)}
WIDTH = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}
cancel = threading.Event()
inbox: queue.Queue = queue.Queue()


class Stop(Exception):
    pass


def emit(message: dict) -> None:
    sys.stdout.write(json.dumps(message) + "\n")
    sys.stdout.flush()


def listen() -> None:
    for line in sys.stdin:
        try:
            message = json.loads(line)
        except ValueError:
            continue
        if isinstance(message, dict) and message.get("op") == "cancel":
            cancel.set()
        else:
            inbox.put(message)
    cancel.set()
    inbox.put(None)


def check() -> None:
    if cancel.is_set():
        raise Stop()


def pause(seconds: float) -> None:
    if cancel.wait(seconds):
        raise Stop()


def load(path: str):
    data = Path(path).read_bytes()
    if data[:4] != b"glTF":
        raise ValueError("not a binary glTF file")
    gltf, blob, at = None, b"", 12
    while at + 8 <= len(data):
        size, kind = struct.unpack_from("<II", data, at)
        chunk = data[at + 8 : at + 8 + size]
        if kind == 0x4E4F534A:
            gltf = json.loads(chunk.decode("utf-8"))
        elif kind == 0x004E4942 and not blob:
            blob = chunk
        at += 8 + size
    if gltf is None:
        raise ValueError("no JSON chunk")
    return gltf, blob


def matrix(node: dict) -> list:
    if "matrix" in node:
        return [float(x) for x in node["matrix"]]
    t = node.get("translation", [0, 0, 0])
    x, y, z, w = node.get("rotation", [0, 0, 0, 1])
    s = node.get("scale", [1, 1, 1])
    return [
        (1 - 2 * (y * y + z * z)) * s[0], (2 * (x * y + z * w)) * s[0], (2 * (x * z - y * w)) * s[0], 0,
        (2 * (x * y - z * w)) * s[1], (1 - 2 * (x * x + z * z)) * s[1], (2 * (y * z + x * w)) * s[1], 0,
        (2 * (x * z + y * w)) * s[2], (2 * (y * z - x * w)) * s[2], (1 - 2 * (x * x + y * y)) * s[2], 0,
        t[0], t[1], t[2], 1,
    ]


def mul(a: list, b: list) -> list:
    return [sum(a[k * 4 + r] * b[c * 4 + k] for k in range(4)) for c in range(4) for r in range(4)]


def worlds(gltf: dict) -> list:
    nodes = gltf.get("nodes", [])
    up = {}
    for i, n in enumerate(nodes):
        for c in n.get("children", []):
            up[c] = i
    done = {}

    def of(i, depth=0):
        if i not in done:
            if depth > len(nodes):
                raise ValueError("node loop")
            m = matrix(nodes[i])
            done[i] = mul(of(up[i], depth + 1), m) if i in up else m
        return done[i]

    return [of(i) for i in range(len(nodes))]


def apply(m: list, p) -> tuple:
    return (m[0] * p[0] + m[4] * p[1] + m[8] * p[2] + m[12], m[1] * p[0] + m[5] * p[1] + m[9] * p[2] + m[13], m[2] * p[0] + m[6] * p[1] + m[10] * p[2] + m[14])


def mesh_nodes(gltf: dict):
    for ni, node in enumerate(gltf.get("nodes", [])):
        if "mesh" in node:
            yield ni, node


def bounds(gltf: dict):
    world = worlds(gltf)
    lo, hi = [math.inf] * 3, [-math.inf] * 3
    for ni, node in mesh_nodes(gltf):
        m = [1.0, 0, 0, 0, 0, 1.0, 0, 0, 0, 0, 1.0, 0, 0, 0, 0, 1.0] if "skin" in node else world[ni]
        for prim in gltf["meshes"][node["mesh"]].get("primitives", []):
            acc = gltf["accessors"][prim["attributes"]["POSITION"]]
            if "min" not in acc or "max" not in acc:
                continue
            for cx in (acc["min"][0], acc["max"][0]):
                for cy in (acc["min"][1], acc["max"][1]):
                    for cz in (acc["min"][2], acc["max"][2]):
                        p = apply(m, (cx, cy, cz))
                        lo = [min(a, b) for a, b in zip(lo, p)]
                        hi = [max(a, b) for a, b in zip(hi, p)]
    if lo[0] > hi[0]:
        raise ValueError("the mesh has no positions")
    return lo, hi


def first_positions(gltf: dict, blob: bytes) -> list:
    world = worlds(gltf)
    for ni, node in mesh_nodes(gltf):
        prim = gltf["meshes"][node["mesh"]]["primitives"][0]
        acc = gltf["accessors"][prim["attributes"]["POSITION"]]
        view = gltf["bufferViews"][acc["bufferView"]]
        base = view.get("byteOffset", 0) + acc.get("byteOffset", 0)
        stride = view.get("byteStride") or 12
        m = None if "skin" in node else world[ni]
        out = []
        for i in range(acc["count"]):
            p = struct.unpack_from("<3f", blob, base + i * stride)
            out.append(apply(m, p) if m else p)
        return out
    return []


def skeleton(lo: list, hi: list, pose: str) -> list:
    h = hi[1] - lo[1]
    cx, cz = (lo[0] + hi[0]) / 2, (lo[2] + hi[2]) / 2
    wide = (hi[0] - lo[0]) / h > 0.6 if h > 0 else False
    tee = pose == "t" or (pose == "auto" and wide)
    d = (1.0, 0.0, 0.0) if tee else (0.25 / math.hypot(0.25, 0.97), -0.97 / math.hypot(0.25, 0.97), 0.0)

    def at(x, y, z=0.0):
        return [cx + x * h, lo[1] + y * h, cz + z * h]

    joints = [
        {"name": "hips", "parent": None, "position": at(0, 0.53)},
        {"name": "spine", "parent": "hips", "position": at(0, 0.58)},
        {"name": "chest", "parent": "spine", "position": at(0, 0.66)},
        {"name": "upperChest", "parent": "chest", "position": at(0, 0.72)},
        {"name": "neck", "parent": "upperChest", "position": at(0, 0.80)},
        {"name": "head", "parent": "neck", "position": at(0, 0.86)},
    ]
    for side, sign in (("left", 1), ("right", -1)):
        cap = side.capitalize()
        shoulder = at(sign * 0.04, 0.78)
        upper = at(sign * 0.09, 0.77)
        lower = [upper[0] + sign * d[0] * 0.17 * h, upper[1] + d[1] * 0.17 * h, upper[2]]
        hand = [lower[0] + sign * d[0] * 0.15 * h, lower[1] + d[1] * 0.15 * h, lower[2]]
        joints += [
            {"name": f"{side}Shoulder", "parent": "upperChest", "position": shoulder},
            {"name": f"{side}UpperArm", "parent": f"{side}Shoulder", "position": upper},
            {"name": f"{side}LowerArm", "parent": f"{side}UpperArm", "position": lower},
            {"name": f"{side}Hand", "parent": f"{side}LowerArm", "position": hand},
            {"name": f"{side}UpperLeg", "parent": "hips", "position": at(sign * 0.06, 0.50)},
            {"name": f"{side}LowerLeg", "parent": f"{side}UpperLeg", "position": at(sign * 0.065, 0.27)},
            {"name": f"{side}Foot", "parent": f"{side}LowerLeg", "position": at(sign * 0.065, 0.045)},
            {"name": f"{side}Toes", "parent": f"{side}Foot", "position": at(sign * 0.065, 0.015, 0.07)},
        ]
    return [{**j, "position": [round(float(x), 6) for x in j["position"]]} for j in joints]


def segments(joints: list) -> list:
    by = {j["name"]: j for j in joints}
    has_child = {j["parent"] for j in joints if j["parent"]}
    out = []
    for j in joints:
        if j["parent"]:
            out.append((by[j["parent"]]["position"], j["position"], j["parent"]))
        if j["name"] not in has_child and j["parent"]:
            a, b = j["position"], by[j["parent"]]["position"]
            out.append((a, [a[i] + (a[i] - b[i]) * 0.5 for i in range(3)], j["name"]))
    return out


def near(p, a, b):
    ab = [b[i] - a[i] for i in range(3)]
    l2 = sum(x * x for x in ab)
    t = 0.0 if l2 < 1e-14 else max(0.0, min(1.0, sum((p[i] - a[i]) * ab[i] for i in range(3)) / l2))
    return math.sqrt(sum((p[i] - (a[i] + ab[i] * t)) ** 2 for i in range(3)))


def weights_for(points: list, joints: list, progress) -> list:
    segs = segments(joints)
    rows = []
    for v, p in enumerate(points):
        best: dict = {}
        for a, b, name in segs:
            d = near(p, a, b)
            if name not in best or d < best[name]:
                best[name] = d
        two = sorted(best.items(), key=lambda e: e[1])[:2]
        raw = [(name, 1.0 / (d + 1e-4) ** 3) for name, d in two]
        total = sum(w for _, w in raw)
        for name, w in raw:
            if w / total > 0.01:
                rows.append([v, name, round(w / total, 6)])
        if v % 1024 == 0:
            check()
            progress(0.45 + 0.45 * v / max(1, len(points)), "weights")
    return rows


def run(request: dict) -> None:
    options = request.get("options") or {}
    delay = float(options.get("delay", 0.25))
    pose = options.get("pose", "auto")
    wants = options.get("weights", "none")
    out_dir = Path(request["out_dir"])
    out_dir.mkdir(parents=True, exist_ok=True)

    def progress(fraction: float, stage: str) -> None:
        emit({"progress": round(fraction, 4), "stage": stage})

    progress(0.0, "reading mesh")
    gltf, blob = load(request["mesh_glb"])
    pause(delay)
    progress(0.15, "measuring")
    lo, hi = bounds(gltf)
    pause(delay)
    progress(0.3, "placing joints")
    joints = skeleton(lo, hi, pose)
    pause(delay)
    notes = [f"humanoid skeleton of {len(joints)} joints from the mesh bounds, height {hi[1] - lo[1]:.3f}"]
    weights = None
    if wants == "nearest":
        progress(0.45, "weights")
        points = first_positions(gltf, blob)
        rows = weights_for(points, joints, progress)
        target = out_dir / "weights.json"
        target.write_text(json.dumps({"mesh": 0, "vertices": len(points), "rows": rows}))
        weights = {"format": "json_rows", "path": str(target)}
        notes.append(f"nearest-bone weights for {len(points)} vertices of mesh 0")
        pause(delay)
    check()
    progress(0.95, "finishing")
    pause(delay / 2)
    emit({"result": {"joints": joints, "weights": weights, "notes": notes}})


def main() -> None:
    threading.Thread(target=listen, daemon=True).start()
    while True:
        message = inbox.get()
        if message is None:
            return
        op = message.get("op")
        if op == "describe":
            emit({"id": "stub", "name": "Stub rigger", "kind": "local", "task": "skeleton+skin", "categories": ["humanoid"], "version": "1", "options": OPTIONS})
        elif op == "probe":
            emit({"available": True, "device": "cpu", "reasons": [], "vram_gb": None})
        elif op == "run":
            try:
                run(message)
            except Stop:
                emit({"cancelled": True})
                return
            except Exception as e:
                emit({"error": f"{e.__class__.__name__}: {e}"})
        else:
            emit({"error": f"unknown op {op}"})


main()
