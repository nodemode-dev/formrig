import importlib.util
import io
import json
import struct
import sys
import types
from pathlib import Path

ADAPTERS = Path(__file__).resolve().parents[2] / "adapters"


def load(name, relative):
    spec = importlib.util.spec_from_file_location(name, ADAPTERS / relative)
    module = importlib.util.module_from_spec(spec)
    before = sys.dont_write_bytecode
    sys.dont_write_bytecode = True
    try:
        spec.loader.exec_module(module)
    finally:
        sys.dont_write_bytecode = before
    return module


class _Mat:
    def __init__(self, shape):
        self.rows = [[0.0] * shape[1] for _ in range(shape[0])]

    def __setitem__(self, key, value):
        self.rows[key[0]][key[1]] = value

    def __getitem__(self, key):
        return self.rows[key[0]][key[1]]


def _det(m):
    a = m.rows
    return (
        a[0][0] * (a[1][1] * a[2][2] - a[1][2] * a[2][1])
        - a[0][1] * (a[1][0] * a[2][2] - a[1][2] * a[2][0])
        + a[0][2] * (a[1][0] * a[2][1] - a[1][1] * a[2][0])
    )


def numpy_stub():
    stub = types.ModuleType("numpy")
    for name in ("int8", "uint8", "int16", "uint16", "uint32", "float32", "float64", "int64", "ndarray"):
        setattr(stub, name, type(name, (), {}))
    stub.zeros = lambda shape, dtype=None: _Mat(shape)
    stub.linalg = types.SimpleNamespace(det=_det)
    return stub


def load_rigio(monkeypatch):
    monkeypatch.setitem(sys.modules, "numpy", numpy_stub())
    module = load("rigio", "_common/rigio.py")
    monkeypatch.setitem(sys.modules, "rigio", module)
    return module


def load_recipe(monkeypatch, name):
    rigio = load_rigio(monkeypatch)
    monkeypatch.setattr(sys, "path", list(sys.path))
    module = load(f"rb03_recipe_{name}", f"byo/recipes/{name}/adapter.py")
    return module, rigio


def capture(monkeypatch):
    out = io.StringIO()
    monkeypatch.setattr(sys, "stdout", out)
    monkeypatch.setattr(sys, "stderr", io.StringIO())
    return out


def lines(out):
    return [json.loads(x) for x in out.getvalue().splitlines() if x.strip()]


def feed(monkeypatch, messages):
    text = "".join((m if isinstance(m, str) else json.dumps(m)) + "\n" for m in messages)
    monkeypatch.setattr(sys, "stdin", io.StringIO(text))


def glb_bytes(gltf, blob=b"", extra=b""):
    js = json.dumps(gltf).encode()
    js += b" " * (-len(js) % 4)
    body = struct.pack("<II", len(js), 0x4E4F534A) + js
    if blob:
        blob = blob + b"\0" * (-len(blob) % 4)
        body += struct.pack("<II", len(blob), 0x004E4942) + blob
    body += extra
    return b"glTF" + struct.pack("<II", 2, 12 + len(body)) + body


def mesh_gltf(points, node=None):
    blob = b"".join(struct.pack("<3f", *p) for p in points)
    lo = [min(p[i] for p in points) for i in range(3)]
    hi = [max(p[i] for p in points) for i in range(3)]
    gltf = {
        "asset": {"version": "2.0"},
        "buffers": [{"byteLength": len(blob)}],
        "bufferViews": [{"buffer": 0, "byteLength": len(blob)}],
        "accessors": [{"bufferView": 0, "componentType": 5126, "count": len(points), "type": "VEC3", "min": lo, "max": hi}],
        "meshes": [{"primitives": [{"attributes": {"POSITION": 0}}]}],
        "nodes": [{"mesh": 0, **(node or {})}],
    }
    return gltf, blob


def write_mesh(path, points, node=None):
    gltf, blob = mesh_gltf(points, node)
    Path(path).write_bytes(glb_bytes(gltf, blob))
    return Path(path)


class FakeProcess:
    def __init__(self, args, output=(), code=0, on_start=None, **kwargs):
        self.args = args
        self.kwargs = kwargs
        self.pid = 4242
        self.code = code
        self.stdout = iter([line + "\n" for line in output])
        if on_start is not None:
            on_start(args, kwargs)

    def poll(self):
        return self.code

    def wait(self, timeout=None):
        return self.code

    def kill(self):
        pass

    def terminate(self):
        pass


def popen_factory(calls, output=(), code=0, on_start=None):
    def make(args, **kwargs):
        process = FakeProcess(args, output, code, on_start, **kwargs)
        calls.append(process)
        return process

    return make
