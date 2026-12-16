import logging
import os
import secrets
import socket
import threading
import time
from pathlib import Path

START_LIMIT = 90.0
_HELD: dict = {}


def _free_port() -> int:
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as probe:
        probe.bind(("127.0.0.1", 0))
        return probe.getsockname()[1]


def _environment(home: str, here: Path, port: int, token: str) -> Path:
    data = Path(home) / "FormRig"
    data.mkdir(parents=True, exist_ok=True)
    os.environ["HOME"] = home
    os.environ["FORMRIG_DATA_DIR"] = str(data)
    os.environ["FORMRIG_PORT"] = str(port)
    os.environ["FORMRIG_PLATFORM"] = "android"
    os.environ["FRG_WINDOW_TOKEN"] = token
    dist = here / "formrig_dist"
    if (dist / "index.html").is_file():
        os.environ["FORMRIG_DIST"] = str(dist)
    clips = here / "formrig_clips"
    if clips.is_dir():
        os.environ["FORMRIG_CLIPS"] = str(clips)
    notices = here / "THIRD-PARTY-NOTICES.txt"
    if notices.is_file():
        os.environ["FORMRIG_NOTICES"] = str(notices)
    return data


def start(home: str, secret_key=None) -> str:
    """Starts the engine on 127.0.0.1 in this process and answers its address and the window key, one per line.
    secret_key: the data key FormSecretKey.load unwrapped with the Android Keystore. It stays in this process; it is
    never put in os.environ or handed to another program."""
    if _HELD.get("address"):
        return _HELD["address"]
    if secret_key is None:
        raise RuntimeError("the app gave the engine no data key from the Android Keystore, so saved keys cannot be opened")
    here = Path(__file__).resolve().parent
    port = _free_port()
    token = secrets.token_hex(32)
    data = _environment(home, here, port, token)

    import uvicorn

    from app.services import keys

    keys.start(android_key=bytes(secret_key))
    from app.core import config
    from app.main import app

    log = logging.getLogger("formrig")
    server = uvicorn.Server(uvicorn.Config(app, host="127.0.0.1", port=port, loop="asyncio", http="h11", ws="wsproto",
                                           lifespan="on", log_level="info", access_log=False))
    failure: list[BaseException] = []

    def serve() -> None:
        try:
            server.run()
        except BaseException as err:
            failure.append(err)
            log.exception("the engine stopped on an error")

    thread = threading.Thread(target=serve, name="formrig-engine", daemon=True)
    thread.start()
    deadline = time.monotonic() + START_LIMIT
    while not server.started:
        if failure or not thread.is_alive():
            raise RuntimeError(f"the engine stopped before it served: {failure[0] if failure else 'no reason given'}")
        if time.monotonic() > deadline:
            raise RuntimeError(f"the engine did not start within {int(START_LIMIT)} seconds")
        time.sleep(0.05)
    log.info("android engine serving on 127.0.0.1:%s with data in %s", port, data)
    _HELD.update(server=server, thread=thread, address=f"http://127.0.0.1:{port}\n{config.window_token()}")
    return _HELD["address"]


def alive() -> bool:
    thread = _HELD.get("thread")
    server = _HELD.get("server")
    return bool(thread and thread.is_alive() and server and not server.should_exit)


def stop() -> None:
    server = _HELD.get("server")
    if server is not None:
        server.should_exit = True
    _HELD.pop("address", None)
