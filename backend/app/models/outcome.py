import array
import ast
import json
import math
import struct
import sys
import zipfile
from pathlib import Path

from app.models import glbread

MAX_JOINTS = 512
MAX_ROWS = 4_000_000


class OutcomeError(Exception):
    pass


def _inside(path_text, root: Path) -> Path:
    if not isinstance(path_text, str) or not path_text:
        raise OutcomeError("the adapter returned an empty path")
    path = Path(path_text).resolve()
    base = root.resolve()
    if base != path and base not in path.parents:
        raise OutcomeError("the adapter returned a path outside its output folder")
    if not path.is_file():
        raise OutcomeError(f"the adapter's file {path.name} does not exist")
    return path


def _path_of(value) -> str | None:
    if isinstance(value, str):
        return value
    if isinstance(value, dict) and isinstance(value.get("path"), str):
        return value["path"]
    return None


def _joints(raw) -> list[dict]:
    if not isinstance(raw, list) or not raw:
        raise OutcomeError("the adapter returned no joints")
    if len(raw) > MAX_JOINTS:
        raise OutcomeError(f"too many joints: {len(raw)}, the limit is {MAX_JOINTS}")
    out, seen = [], set()
    for j in raw:
        name = j.get("name") if isinstance(j, dict) else None
        pos = j.get("position") if isinstance(j, dict) else None
        parent = j.get("parent") if isinstance(j, dict) else None
        if not isinstance(name, str) or not name or name in seen:
            raise OutcomeError("joint names must be unique non-empty strings")
        if not isinstance(pos, list) or len(pos) != 3 or not all(isinstance(x, (int, float)) and math.isfinite(x) for x in pos):
            raise OutcomeError(f"joint {name} has no valid position")
        if parent is not None and not isinstance(parent, str):
            raise OutcomeError(f"joint {name} has a bad parent")
        seen.add(name)
        out.append({"name": name, "parent": parent, "position": [float(x) for x in pos]})
    for j in out:
        if j["parent"] is not None and j["parent"] not in seen:
            raise OutcomeError(f"joint {j['name']} names an unknown parent {j['parent']}")
    return out


def _read_npy(data: bytes):
    if data[:6] != b"\x93NUMPY":
        raise OutcomeError("not an npy array")
    major = data[6]
    size, at = (struct.unpack_from("<H", data, 8)[0], 10) if major == 1 else (struct.unpack_from("<I", data, 8)[0], 12)
    header = ast.literal_eval(data[at : at + size].decode("latin1"))
    body = data[at + size :]
    shape, descr = header["shape"], header["descr"]
    if header.get("fortran_order"):
        raise OutcomeError("fortran order arrays are not supported")
    count = 1
    for n in shape:
        count *= n
    if descr in ("<f4", "float32", "|f4"):
        values = array.array("f")
        values.frombytes(body[: count * 4])
        if sys.byteorder == "big":
            values.byteswap()
        return shape, values
    if descr in ("<f8", "float64"):
        values = array.array("d")
        values.frombytes(body[: count * 8])
        if sys.byteorder == "big":
            values.byteswap()
        return shape, values
    if descr.startswith("<U"):
        width = int(descr[2:])
        step = width * 4
        names = [body[i * step : (i + 1) * step].decode("utf-32-le").rstrip("\x00") for i in range(count)]
        return shape, names
    raise OutcomeError(f"array type {descr} is not supported")


def _npz_rows(path: Path) -> dict:
    with zipfile.ZipFile(path) as z:
        members = {n[:-4] if n.endswith(".npy") else n: n for n in z.namelist()}
        if "weights" not in members or "joint_names" not in members:
            raise OutcomeError("the .npz must hold weights (vertices by joints) and joint_names")
        shape, values = _read_npy(z.read(members["weights"]))
        _, names = _read_npy(z.read(members["joint_names"]))
    if len(shape) != 2 or shape[1] != len(names):
        raise OutcomeError("weights must be vertices by joints, matching joint_names")
    vertices, width = shape
    rows = []
    for v in range(vertices):
        line = values[v * width : (v + 1) * width]
        for j in range(width):
            if line[j] > 1e-4:
                rows.append([v, names[j], float(line[j])])
        if len(rows) > MAX_ROWS:
            raise OutcomeError("too many weight rows")
    return {"mesh": 0, "vertices": vertices, "rows": rows}


def _weights(raw, root: Path) -> dict | None:
    if raw is None:
        return None
    if isinstance(raw, dict) and isinstance(raw.get("rows"), list):
        data = raw
    else:
        path = _inside(_path_of(raw), root)
        if path.suffix.lower() == ".npz":
            data = _npz_rows(path)
        else:
            try:
                data = json.loads(path.read_text(encoding="utf-8"))
            except ValueError:
                raise OutcomeError(f"the weights file {path.name} is not valid JSON") from None
    rows = data.get("rows") if isinstance(data, dict) else None
    if not isinstance(rows, list):
        raise OutcomeError("weights hold no rows")
    if len(rows) > MAX_ROWS:
        raise OutcomeError("too many weight rows")
    clean = []
    for r in rows:
        if isinstance(r, (list, tuple)) and len(r) == 3 and isinstance(r[0], int) and isinstance(r[1], str) and isinstance(r[2], (int, float)) and math.isfinite(r[2]) and r[2] > 0:
            clean.append([r[0], r[1], float(r[2])])
    mesh = data.get("mesh", 0)
    return {"mesh": int(mesh) if isinstance(mesh, int) else 0, "rows": clean, "vertices": data.get("vertices")}


def normalise(result: dict, root: Path) -> dict:
    if not isinstance(result, dict):
        raise OutcomeError("the adapter returned no result")
    notes = result.get("notes")
    notes = [str(n) for n in notes] if isinstance(notes, list) else ([str(notes)] if notes else [])
    warnings: list[str] = []
    skeleton = _path_of(result.get("skeleton"))
    if result.get("joints") is not None:
        joints = _joints(result["joints"])
        weights = _weights(result.get("weights"), root)
    elif skeleton is not None:
        try:
            rig = glbread.read_rig(_inside(skeleton, root))
        except (glbread.GlbError, KeyError, IndexError, ValueError, struct.error) as e:
            raise OutcomeError(f"the rigged file could not be read: {e}") from e
        joints = _joints(rig["joints"])
        weights = _weights(result.get("weights"), root) or rig["weights"]
    else:
        raise OutcomeError("the result holds neither joints nor a skeleton file")
    if weights is not None and not weights["rows"]:
        warnings.append("the adapter's weights held no usable rows and were dropped")
        weights = None
    return {"joints": joints, "weights": weights, "notes": notes, "warnings": warnings}
