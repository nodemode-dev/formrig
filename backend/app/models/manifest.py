import json
import os
import re
from dataclasses import dataclass
from pathlib import Path

from app.core import config

ID_PATTERN = re.compile(r"^[a-z][a-z0-9_]{0,31}$")
KINDS = ("local", "cloud", "byo")
TASKS = ("skeleton", "skin", "skeleton+skin")
SEVERITIES = ("info", "warn", "conflict")
BYO_FOLDER = "byo"
DEV_ONLY = ("stub",)
RESERVED = (BYO_FOLDER, "jobs")
PACKAGE_NAME = re.compile(r"^[A-Za-z0-9][A-Za-z0-9._-]*$")
PINNED = re.compile(r"^([A-Za-z0-9][A-Za-z0-9._-]*)==\S+$")
MAX_SOURCE_BUILDS = 8


def normal(name: str) -> str:
    return re.sub(r"[-_.]+", "-", name).lower()


def source_builds_of(raw: object, requirements: list[str]) -> list[str]:
    if raw is None:
        return []
    if not isinstance(raw, list) or len(raw) > MAX_SOURCE_BUILDS or not all(isinstance(n, str) and PACKAGE_NAME.match(n) for n in raw):
        raise ValueError(f"source_builds must list at most {MAX_SOURCE_BUILDS} exact package names")
    pinned = {normal(m.group(1)) for m in (PINNED.match(r.strip()) for r in requirements if not r.startswith("-")) if m}
    out: list[str] = []
    for name in raw:
        if normal(name) not in pinned:
            raise ValueError(f"source_builds names {name}, which the requirements do not pin with ==")
        if name not in out:
            out.append(name)
    return out


@dataclass
class Adapter:
    id: str
    folder: Path
    manifest: dict
    builtin: bool

    @property
    def kind(self) -> str:
        return self.manifest["kind"]

    @property
    def script(self) -> Path:
        return self.folder / "adapter.py"


def builtin_root() -> Path:
    return Path(__file__).resolve().parents[2] / "adapters"


def models_root() -> Path:
    return config.data_dir() / "models"


def byo_root() -> Path:
    return models_root() / BYO_FOLDER


def model_dir(adapter_id: str) -> Path:
    if not ID_PATTERN.match(adapter_id):
        raise ValueError("invalid adapter id")
    return models_root() / adapter_id


def _text(value, limit: int = 400) -> str:
    return value.strip()[:limit] if isinstance(value, str) else ""


def _list(raw: dict, key: str) -> list:
    value = raw.get(key)
    if not value:
        return []
    if not isinstance(value, list):
        raise ValueError(f"{key} must be a list")
    return value


def _number(value, field: str) -> float:
    try:
        return float(value or 0)
    except TypeError:
        raise ValueError(f"{field} must be a number") from None


def clean(raw: dict, folder_name: str, is_byo: bool) -> dict:
    if not isinstance(raw, dict):
        raise ValueError("manifest.json must hold an object")
    adapter_id = _text(raw.get("id"), 32)
    if not ID_PATTERN.match(adapter_id) or adapter_id in RESERVED:
        raise ValueError("id must match [a-z][a-z0-9_]{0,31} and not be byo or jobs")
    if adapter_id != folder_name:
        raise ValueError(f"id {adapter_id} does not match its folder {folder_name}")
    kind = "byo" if is_byo else _text(raw.get("kind"), 8)
    if kind not in KINDS:
        raise ValueError("kind must be local, cloud or byo")
    task = _text(raw.get("task"), 16)
    if task not in TASKS:
        raise ValueError("task must be skeleton, skin or skeleton+skin")
    categories = [c for c in _list(raw, "categories") if c in ("humanoid", "quadruped", "any")]
    if not categories:
        raise ValueError("categories must list humanoid, quadruped or any")
    code = raw.get("code") if isinstance(raw.get("code"), dict) else {}
    weights = []
    for w in _list(raw, "weights"):
        if isinstance(w, dict) and isinstance(w.get("url"), str):
            weights.append(
                {
                    "url": w["url"],
                    "sha256": w.get("sha256") if isinstance(w.get("sha256"), str) else None,
                    "size_mb": _number(w.get("size_mb"), "size_mb"),
                    "licence_spdx": _text(w.get("licence_spdx"), 64),
                    "licence_url": _text(w.get("licence_url"), 400),
                    "name": _text(w.get("name"), 120) or Path(w["url"].split("?")[0]).name or "weights.bin",
                }
            )
    device = raw.get("device") if isinstance(raw.get("device"), dict) else {}
    notes = []
    for n in _list(raw, "licence_notes"):
        if not isinstance(n, dict) or n.get("severity") not in SEVERITIES:
            continue
        text = next((n[k] for k in ("text", "note", "finding", "message", "summary") if isinstance(n.get(k), str)), None)
        source = next((n[k] for k in ("source", "cite", "url", "cites") if isinstance(n.get(k), str)), "")
        if text is not None:
            notes.append({"severity": n["severity"], "text": text, "source": _text(source, 400)})
    requirements = [r for r in _list(raw, "requirements") if isinstance(r, str) and r.strip()]
    out = {
        "id": adapter_id,
        "name": _text(raw.get("name"), 80) or adapter_id,
        "kind": kind,
        "task": task,
        "categories": categories,
        "code": {
            "repo": code.get("repo") if isinstance(code.get("repo"), str) else None,
            "commit": code.get("commit") if isinstance(code.get("commit"), str) else None,
            "licence_spdx": _text(code.get("licence_spdx"), 64),
            "licence_url": _text(code.get("licence_url"), 400),
        },
        "weights": weights,
        "python": _text(raw.get("python"), 16) or None,
        "requirements": requirements,
        "source_builds": source_builds_of(raw.get("source_builds"), requirements),
        "device": {
            "cuda_min_vram_gb": _number(device.get("cuda_min_vram_gb"), "cuda_min_vram_gb"),
            "mps": bool(device.get("mps")),
            "cpu": bool(device.get("cpu")),
        },
        "licence_notes": notes,
        "cites": [c for c in _list(raw, "cites") if isinstance(c, str)],
        "description": _text(raw.get("description"), 600),
        "options": raw.get("options") if isinstance(raw.get("options"), dict) else None,
    }
    return out


def _scan(root: Path, is_byo: bool, found: dict[str, Adapter], skipped: list[dict]) -> None:
    if not root.is_dir():
        return
    for folder in sorted(root.iterdir()):
        if not folder.is_dir() or folder.name.startswith(("_", ".")):
            continue
        if not is_byo and folder.name == BYO_FOLDER:
            continue
        if not is_byo and folder.name in DEV_ONLY and os.environ.get("FORMRIG_DEV_ADAPTERS") != "1":
            continue
        path = folder / "manifest.json"
        if not path.is_file():
            continue
        try:
            manifest = clean(json.loads(path.read_text(encoding="utf-8")), folder.name, is_byo)
            if not (folder / "adapter.py").is_file():
                raise ValueError("adapter.py is missing")
            if manifest["id"] in found:
                raise ValueError("id is already taken by another adapter")
        except (OSError, ValueError) as e:
            skipped.append({"id": folder.name, "folder": str(folder), "error": str(e)})
            continue
        found[manifest["id"]] = Adapter(manifest["id"], folder, manifest, not is_byo)


def discover() -> tuple[dict[str, Adapter], list[dict]]:
    found: dict[str, Adapter] = {}
    skipped: list[dict] = []
    _scan(builtin_root(), False, found, skipped)
    _scan(byo_root(), True, found, skipped)
    return found, skipped


def recipes_root() -> Path:
    return builtin_root() / BYO_FOLDER / "recipes"


def recipes() -> list[Adapter]:
    out: list[Adapter] = []
    root = recipes_root()
    if not root.is_dir():
        return out
    for folder in sorted(root.iterdir()):
        path = folder / "manifest.json"
        if not folder.is_dir() or not path.is_file() or not (folder / "adapter.py").is_file():
            continue
        try:
            out.append(Adapter(folder.name, folder, clean(json.loads(path.read_text(encoding="utf-8")), folder.name, True), False))
        except (OSError, ValueError):
            continue
    return out


def get(adapter_id: str) -> Adapter | None:
    if not ID_PATTERN.match(adapter_id):
        return None
    return discover()[0].get(adapter_id)


def needs_consent(manifest: dict) -> bool:
    return bool(manifest["code"]["repo"] or manifest["weights"] or manifest["requirements"])
