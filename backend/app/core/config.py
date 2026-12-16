import os
import sys
from pathlib import Path

from app import __version__

APP_NAME = "formrig"
VERSION = __version__
_frontend_raw = os.environ.get("FORMRIG_FRONTEND_PORT", "").strip()
FRONTEND_PORT = int(_frontend_raw) if _frontend_raw.isdigit() and 0 < int(_frontend_raw) < 65534 else 5370
BACKEND_PORT = 8370
REPO = Path(__file__).resolve().parents[3]
NOTICES_NAME = "THIRD-PARTY-NOTICES.txt"


def notices_path() -> Path:
    given = os.environ.get("FORMRIG_NOTICES", "").strip()
    if given:
        return Path(given)
    bundle = getattr(sys, "_MEIPASS", None)
    return Path(bundle) / NOTICES_NAME if getattr(sys, "frozen", False) and bundle else REPO / NOTICES_NAME


def dist_dir() -> Path | None:
    configured = os.environ.get("FORMRIG_DIST")
    if configured:
        path = Path(configured)
        return path if (path / "index.html").is_file() else None
    path = REPO / "frontend" / "dist"
    return path if (path / "index.html").is_file() else None


def engine_port() -> int:
    raw = os.environ.get("FORMRIG_PORT", "").strip()
    return int(raw) if raw.isdigit() and int(raw) > 0 else BACKEND_PORT


def engine_url() -> str:
    return f"http://127.0.0.1:{engine_port()}"


def data_dir_source() -> str:
    return "env" if os.environ.get("FORMRIG_DATA_DIR", "").strip() else "default"


def data_dir() -> Path:
    raw = os.environ.get("FORMRIG_DATA_DIR", "").strip()
    path = Path(raw).expanduser() if raw else Path.home() / "Formrig"
    path.mkdir(parents=True, exist_ok=True)
    return path


def is_desktop() -> bool:
    return os.environ.get("FORMRIG_DESKTOP") == "1"


def is_android() -> bool:
    return os.environ.get("FORMRIG_PLATFORM") == "android"


def cors_origins() -> list[str]:
    configured = os.environ.get("FORMRIG_CORS_ORIGINS")
    if configured:
        return [o.strip() for o in configured.split(",") if o.strip()]
    return [f"http://localhost:{FRONTEND_PORT}", f"http://127.0.0.1:{FRONTEND_PORT}"]


def window_origins() -> list[str]:
    preview = FRONTEND_PORT + 2
    own = engine_port()
    return [*cors_origins(), f"http://localhost:{preview}", f"http://127.0.0.1:{preview}", f"http://127.0.0.1:{own}", f"http://localhost:{own}", "tauri://localhost", "http://tauri.localhost"]


TOKEN_MIN = 32
_TOKEN = os.environ.pop("FRG_WINDOW_TOKEN", "").strip()


def window_token() -> str | None:
    return _TOKEN if len(_TOKEN) >= TOKEN_MIN else None


def window_token_rejected() -> bool:
    return 0 < len(_TOKEN) < TOKEN_MIN
