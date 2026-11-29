import json
import os
import sys
from pathlib import Path

from app.core import config


def folder() -> Path | None:
    configured = os.environ.get("FORMRIG_CLIPS")
    candidates = [Path(configured)] if configured else []
    bundle = getattr(sys, "_MEIPASS", None)
    if bundle:
        candidates.append(Path(bundle) / "clips")
    candidates.append(config.REPO / "assets" / "clips")
    return next((c for c in candidates if (c / "index.json").is_file()), None)


def listing() -> list[dict]:
    base = folder()
    if base is None:
        return []
    try:
        entries = json.loads((base / "index.json").read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return []
    root = base.resolve()
    out = []
    for entry in entries if isinstance(entries, list) else []:
        if not isinstance(entry, dict):
            continue
        file = base / str(entry.get("file", ""))
        skeleton = base / str(entry["skeleton"]) if entry.get("skeleton") else None
        paired = file.suffix == ".amc" and skeleton is not None and skeleton.suffix == ".asf" and skeleton.is_file() and skeleton.resolve().is_relative_to(root)
        if file.resolve().is_relative_to(root) and file.is_file() and (file.suffix == ".bvh" or paired):
            item = {"name": entry.get("name", file.stem), "path": str(file.resolve()), "licence": entry.get("licence", ""), "credit": entry.get("credit", "")}
            if paired:
                item["skeleton"] = str(skeleton.resolve())
            out.append(item)
    return out
