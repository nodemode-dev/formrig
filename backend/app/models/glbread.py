import json
import struct
from pathlib import Path

_COMPONENT = {5120: ("b", 1), 5121: ("B", 1), 5122: ("h", 2), 5123: ("H", 2), 5125: ("I", 4), 5126: ("f", 4)}
_WIDTH = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}
_SCALE = {5120: 127.0, 5121: 255.0, 5122: 32767.0, 5123: 65535.0}
IDENTITY = [1.0, 0, 0, 0, 0, 1.0, 0, 0, 0, 0, 1.0, 0, 0, 0, 0, 1.0]


class GlbError(Exception):
    pass


def load(path: Path) -> tuple[dict, bytes]:
    data = path.read_bytes()
    if len(data) < 20 or data[:4] != b"glTF":
        raise GlbError("not a binary glTF file")
    gltf: dict | None = None
    blob = b""
    at = 12
    while at + 8 <= len(data):
        size, kind = struct.unpack_from("<II", data, at)
        chunk = data[at + 8 : at + 8 + size]
        if kind == 0x4E4F534A:
            gltf = json.loads(chunk.decode("utf-8"))
        elif kind == 0x004E4942 and not blob:
            blob = chunk
        at += 8 + size
    if gltf is None:
        raise GlbError("the file has no JSON chunk")
    return gltf, blob


def read_accessor(gltf: dict, blob: bytes, index: int) -> list[tuple]:
    acc = gltf["accessors"][index]
    if "sparse" in acc:
        raise GlbError("sparse accessors are not supported")
    fmt, size = _COMPONENT[acc["componentType"]]
    width = _WIDTH[acc["type"]]
    count = acc["count"]
    if "bufferView" not in acc:
        return [tuple([0] * width) for _ in range(count)]
    view = gltf["bufferViews"][acc["bufferView"]]
    base = view.get("byteOffset", 0) + acc.get("byteOffset", 0)
    stride = view.get("byteStride") or size * width
    unit = struct.Struct("<" + fmt * width)
    scale = _SCALE.get(acc["componentType"]) if acc.get("normalized") else None
    out = []
    for i in range(count):
        row = unit.unpack_from(blob, base + i * stride)
        if scale is not None:
            row = tuple(max(x / scale, -1.0) for x in row)
        out.append(row)
    return out


def local_matrix(node: dict) -> list[float]:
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


def multiply(a: list[float], b: list[float]) -> list[float]:
    return [sum(a[k * 4 + r] * b[c * 4 + k] for k in range(4)) for c in range(4) for r in range(4)]


def parents_of(gltf: dict) -> dict[int, int]:
    up: dict[int, int] = {}
    for i, node in enumerate(gltf.get("nodes", [])):
        for child in node.get("children", []):
            up[child] = i
    return up


def world_matrices(gltf: dict) -> list[list[float]]:
    nodes = gltf.get("nodes", [])
    up = parents_of(gltf)
    out: dict[int, list[float]] = {}

    def of(i: int, depth: int = 0) -> list[float]:
        if i in out:
            return out[i]
        if depth > len(nodes):
            raise GlbError("the node hierarchy loops")
        local = local_matrix(nodes[i])
        out[i] = multiply(of(up[i], depth + 1), local) if i in up else local
        return out[i]

    return [of(i) for i in range(len(nodes))]


def bounds(path: Path) -> tuple[list[float], list[float]] | None:
    gltf, _ = load(path)
    world = world_matrices(gltf)
    lo = [float("inf")] * 3
    hi = [float("-inf")] * 3
    for ni, node in enumerate(gltf.get("nodes", [])):
        if "mesh" not in node:
            continue
        skinned = "skin" in node
        m = IDENTITY if skinned else world[ni]
        for prim in gltf["meshes"][node["mesh"]].get("primitives", []):
            acc = gltf["accessors"][prim["attributes"]["POSITION"]]
            if "min" not in acc or "max" not in acc:
                continue
            for cx in (acc["min"][0], acc["max"][0]):
                for cy in (acc["min"][1], acc["max"][1]):
                    for cz in (acc["min"][2], acc["max"][2]):
                        p = [m[0] * cx + m[4] * cy + m[8] * cz + m[12], m[1] * cx + m[5] * cy + m[9] * cz + m[13], m[2] * cx + m[6] * cy + m[10] * cz + m[14]]
                        lo = [min(a, b) for a, b in zip(lo, p)]
                        hi = [max(a, b) for a, b in zip(hi, p)]
    return (lo, hi) if lo[0] <= hi[0] else None


def read_rig(path: Path) -> dict:
    gltf, blob = load(path)
    nodes = gltf.get("nodes", [])
    skins = gltf.get("skins") or []
    if not skins or not skins[0].get("joints"):
        raise GlbError("the file holds no skin")
    skin = skins[0]
    members: list[int] = list(skin["joints"])
    in_skin = {n: i for i, n in enumerate(members)}
    world = world_matrices(gltf)
    up = parents_of(gltf)
    used: dict[str, int] = {}
    names: list[str] = []
    for n in members:
        base = nodes[n].get("name") or f"joint_{len(names)}"
        used[base] = used.get(base, 0) + 1
        names.append(base if used[base] == 1 else f"{base}_{used[base]}")
    joints = []
    for i, n in enumerate(members):
        at, parent = n, None
        while at in up:
            at = up[at]
            if at in in_skin:
                parent = names[in_skin[at]]
                break
        m = world[n]
        joints.append({"name": names[i], "parent": parent, "position": [m[12], m[13], m[14]]})
    weights = None
    for ni, node in enumerate(nodes):
        if node.get("skin") != 0 or "mesh" not in node:
            continue
        prim = gltf["meshes"][node["mesh"]]["primitives"][0]
        attrs = prim["attributes"]
        if "JOINTS_0" not in attrs or "WEIGHTS_0" not in attrs:
            continue
        sets = []
        k = 0
        while f"JOINTS_{k}" in attrs and f"WEIGHTS_{k}" in attrs:
            sets.append((read_accessor(gltf, blob, attrs[f"JOINTS_{k}"]), read_accessor(gltf, blob, attrs[f"WEIGHTS_{k}"])))
            k += 1
        count = len(sets[0][0])
        rows = []
        for v in range(count):
            for jset, wset in sets:
                for j, w in zip(jset[v], wset[v]):
                    if w > 0 and j < len(names):
                        rows.append([v, names[j], float(w)])
        weights = {"mesh": 0, "vertices": count, "rows": rows}
        break
    return {"joints": joints, "weights": weights}
