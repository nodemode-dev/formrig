import io
import json
import struct
import zipfile
from pathlib import Path


def glb_bytes(gltf: dict, blob: bytes = b"") -> bytes:
    text = json.dumps(gltf).encode("utf-8")
    text += b" " * ((4 - len(text) % 4) % 4)
    blob += b"\x00" * ((4 - len(blob) % 4) % 4)
    body = struct.pack("<II", len(text), 0x4E4F534A) + text
    if blob:
        body += struct.pack("<II", len(blob), 0x004E4942) + blob
    return b"glTF" + struct.pack("<II", 2, 12 + len(body)) + body


def write_glb(path: Path, gltf: dict, blob: bytes = b"") -> Path:
    path.write_bytes(glb_bytes(gltf, blob))
    return path


def rigged_gltf() -> tuple[dict, bytes]:
    joints = struct.pack("<8B", 0, 1, 0, 0, 2, 0, 0, 0)
    weights = struct.pack("<8f", 0.75, 0.25, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0)
    positions = struct.pack("<6f", 0, 0, 0, 1, 1, 1)
    blob = joints + weights + positions
    gltf = {
        "asset": {"version": "2.0"},
        "nodes": [
            {"name": "root", "children": [1], "translation": [0, 1, 0]},
            {"name": "helper", "children": [2], "translation": [0, 1, 0]},
            {"name": "bone", "children": [3], "translation": [1, 0, 0]},
            {"name": "bone", "translation": [0, 0, 2]},
            {"name": "body", "mesh": 0, "skin": 0},
        ],
        "skins": [{"joints": [0, 2, 3]}],
        "meshes": [{"primitives": [{"attributes": {"POSITION": 2, "JOINTS_0": 0, "WEIGHTS_0": 1}}]}],
        "buffers": [{"byteLength": len(blob)}],
        "bufferViews": [
            {"buffer": 0, "byteOffset": 0, "byteLength": 8},
            {"buffer": 0, "byteOffset": 8, "byteLength": 32},
            {"buffer": 0, "byteOffset": 40, "byteLength": 24},
        ],
        "accessors": [
            {"bufferView": 0, "componentType": 5121, "count": 2, "type": "VEC4"},
            {"bufferView": 1, "componentType": 5126, "count": 2, "type": "VEC4"},
            {"bufferView": 2, "componentType": 5126, "count": 2, "type": "VEC3", "min": [0, 0, 0], "max": [1, 1, 1]},
        ],
    }
    return gltf, blob


def npy_bytes(descr: str, shape: tuple, body: bytes, fortran: bool = False) -> bytes:
    header = repr({"descr": descr, "fortran_order": fortran, "shape": shape}).encode("latin1")
    pad = 64 - (10 + len(header) + 1) % 64
    header = header + b" " * pad + b"\n"
    return b"\x93NUMPY\x01\x00" + struct.pack("<H", len(header)) + header + body


def f4(values) -> bytes:
    return struct.pack("<" + "f" * len(values), *values)


def names_npy(names: list[str]) -> bytes:
    width = max(len(n) for n in names)
    body = b"".join(n.ljust(width, "\x00").encode("utf-32-le") for n in names)
    return npy_bytes(f"<U{width}", (len(names),), body)


def write_npz(path: Path, members: dict[str, bytes]) -> Path:
    buffer = io.BytesIO()
    with zipfile.ZipFile(buffer, "w") as z:
        for name, data in members.items():
            z.writestr(name, data)
    path.write_bytes(buffer.getvalue())
    return path
