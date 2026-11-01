import json
import threading
import time
from pathlib import Path

from app.core import config

LIMIT = 20
_lock = threading.Lock()


def _store() -> Path:
    return config.data_dir() / "recent.json"


def _read() -> list[dict]:
    try:
        data = json.loads(_store().read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return []
    if not isinstance(data, list):
        return []
    return [e for e in data if isinstance(e, dict) and isinstance(e.get("path"), str) and isinstance(e.get("time"), int)]


def _write(entries: list[dict]) -> None:
    try:
        _store().write_text(json.dumps(entries[:LIMIT]), encoding="utf-8")
    except OSError:
        return


def kind_of(path: str) -> str:
    return "project" if Path(path).suffix.lower() == ".frig" else "model"


def note(path: str) -> None:
    full = str(Path(path).expanduser().resolve())
    with _lock:
        entries = [e for e in _read() if e["path"] != full]
        entries.insert(0, {"path": full, "time": int(time.time())})
        _write(entries)


def listing() -> list[dict]:
    with _lock:
        entries = _read()
        kept = [e for e in entries if Path(e["path"]).is_file()][:LIMIT]
        if len(kept) != len(entries):
            _write(kept)
    return [{"path": e["path"], "name": Path(e["path"]).name, "kind": kind_of(e["path"]), "time": e["time"]} for e in kept]
