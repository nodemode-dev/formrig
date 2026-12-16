import os
import secrets
import tempfile
from pathlib import Path

import pytest

_SESSION = Path(tempfile.mkdtemp(prefix="formrig-tests-"))
os.environ["FORMRIG_DATA_DIR"] = str(_SESSION / "data")
os.environ["FORMRIG_DIST"] = str(_SESSION / "no-dist")
os.environ["FORMSCULPT_GOF"] = str(_SESSION / "gof-in")
os.environ["FRG_WINDOW_TOKEN"] = secrets.token_hex(24)
os.environ["PYTHON_KEYRING_BACKEND"] = "keyring.backends.null.Keyring"
os.environ["XDG_CONFIG_HOME"] = str(_SESSION / "config")
for _name in (
    "FORMRIG_PORT",
    "FORMRIG_FRONTEND_PORT",
    "FORMRIG_CORS_ORIGINS",
    "FORMRIG_DESKTOP",
    "FORMRIG_CLIPS",
    "FORMRIG_ACCESS_LOG",
    "FORMRIG_AUDIO2FACE_SDK",
    "FORMRIG_PARENT_PID",
    "FORMRIG_CLOUD_KEY",
    "FORMRIG_LOCAL_ONLY",
    "FORMRIG_CLOUD_BASE_TRIPO",
    "FORMRIG_CLOUD_BASE_MESHY",
    "FORMRIG_CLOUD_BASE_ANYTHING_WORLD",
    "FORMRIG_AGENT_DIR",
    "FORMRIG_CLAUDE_BIN",
    "FORMRIG_CODEX_BIN",
    "FORMRIG_CURSOR_BIN",
    "FORMRIG_ANTIGRAVITY_BIN",
    "FORMCRAFT_SERVICE",
    "FORMCRAFT_PORT",
    "FORMFABRIC_SERVICE",
    "FORMFABRIC_PORT",
    "FORMSURFACE_SERVICE",
    "FORMSURFACE_PORT",
):
    os.environ.pop(_name, None)

LOOPBACK = "http://127.0.0.1:8370"


@pytest.fixture
def data_dir(tmp_path, monkeypatch) -> Path:
    from app.services import keys

    path = tmp_path / "data"
    monkeypatch.setenv("FORMRIG_DATA_DIR", str(path))
    monkeypatch.setenv("FORMSCULPT_GOF", str(tmp_path / "gof-in"))
    monkeypatch.setenv("XDG_CONFIG_HOME", str(tmp_path / "config"))
    monkeypatch.setitem(keys._started, "done", False)
    path.mkdir(parents=True, exist_ok=True)
    return path


@pytest.fixture
def window_headers() -> dict:
    from app.core import config, window_guard

    return {window_guard.WINDOW_HEADER: config.window_token()}


@pytest.fixture
def client(data_dir, window_headers):
    from fastapi.testclient import TestClient

    from app.main import app

    return TestClient(app, base_url=LOOPBACK, headers=window_headers)


@pytest.fixture
def anon_client(data_dir):
    from fastapi.testclient import TestClient

    from app.main import app

    return TestClient(app, base_url=LOOPBACK)
