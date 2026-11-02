import json
import os
import sys
from pathlib import Path

from fastapi import APIRouter, Depends

from app.core import config
from app.core.window_guard import require_window_read

router = APIRouter()


def _clips_dir() -> Path | None:
    configured = os.environ.get("FORMRIG_CLIPS")
    candidates = [Path(configured)] if configured else []
    bundle = getattr(sys, "_MEIPASS", None)
    if bundle:
        candidates.append(Path(bundle) / "clips")
    candidates.append(config.REPO / "assets" / "clips")
    return next((c for c in candidates if (c / "index.json").is_file()), None)


@router.get("/clips", dependencies=[Depends(require_window_read)])
def clips() -> dict:
    folder = _clips_dir()
    if folder is None:
        return {"clips": []}
    try:
        entries = json.loads((folder / "index.json").read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return {"clips": []}
    out = []
    for entry in entries if isinstance(entries, list) else []:
        file = folder / str(entry.get("file", ""))
        skeleton = folder / str(entry["skeleton"]) if entry.get("skeleton") else None
        root = folder.resolve()
        paired = file.suffix == ".amc" and skeleton is not None and skeleton.suffix == ".asf" and skeleton.is_file() and skeleton.resolve().is_relative_to(root)
        if file.resolve().is_relative_to(root) and file.is_file() and (file.suffix == ".bvh" or paired):
            item = {"name": entry.get("name", file.stem), "path": str(file.resolve()), "licence": entry.get("licence", ""), "credit": entry.get("credit", "")}
            if paired:
                item["skeleton"] = str(skeleton.resolve())
            out.append(item)
    return {"clips": out}
