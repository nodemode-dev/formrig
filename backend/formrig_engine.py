import json
import os
import sys

import engine_start


def resource_dir() -> str:
    return getattr(sys, "_MEIPASS", os.path.dirname(os.path.abspath(__file__)))


def selfcheck() -> int:
    info = {"python": sys.version.split()[0]}
    failed = False
    for name in ("fastapi", "uvicorn", "multipart", "pydantic"):
        try:
            module = __import__(name)
            info[name] = getattr(module, "__version__", "ok")
        except Exception as exc:
            info[name] = f"missing: {exc}"
            failed = True
    try:
        from app import __version__
        from app import main, mcp_stdio
        from app.core import config
        from app.services import engine

        info["formrig"] = __version__
        info["app"] = bool(main.app and mcp_stdio.main)
        info["data_dir"] = str(config.data_dir())
        info["engine_built"] = engine.available()
        if engine.available():
            info["engine"] = engine.status()["version"]
            info["form3d"] = engine.status()["form3d"]
            info["engine_commands"] = len(engine.catalogue()["commands"])
    except Exception as exc:
        info["app"] = f"failed: {type(exc).__name__}: {exc}"
        failed = True
    info["dist_bundled"] = os.path.isdir(os.path.join(resource_dir(), "frontend_dist"))
    print(json.dumps(info))
    return 1 if failed else 0


def parent_alive(pid: int) -> bool:
    if os.name == "nt":
        import ctypes

        kernel32 = ctypes.windll.kernel32
        handle = kernel32.OpenProcess(0x00100000, False, pid)
        if not handle:
            return False
        try:
            return kernel32.WaitForSingleObject(handle, 0) == 0x102
        finally:
            kernel32.CloseHandle(handle)
    try:
        os.kill(pid, 0)
    except ProcessLookupError:
        return False
    except PermissionError:
        return True
    return True


def tidy() -> None:
    service = sys.modules.get("app.main")
    try:
        if service is not None:
            service.shutdown()
    except Exception:
        pass


def wait_for_parent(pid: int) -> None:
    import time

    while parent_alive(pid):
        time.sleep(1.5)
    tidy()
    os._exit(0)


def watch_parent() -> None:
    raw = os.environ.get("FORMRIG_PARENT_PID", "")
    if not raw.isdigit():
        return
    import threading

    threading.Thread(target=wait_for_parent, args=(int(raw),), name="parent-watch", daemon=True).start()


def free_port() -> int:
    import socket

    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


def run_mcp() -> int:
    from app import mcp_stdio

    return mcp_stdio.main()


def main() -> int:
    if engine_start.prepare():
        return run_mcp()
    first = sys.argv[1:2]
    if first and not first[0].startswith("-"):
        print(f"formrig-engine: unknown command {first[0]!r}; use 'run mcp' or no arguments.", file=sys.stderr)
        return 2
    if "--selfcheck" in sys.argv:
        return selfcheck()
    from app.core import config, engine_log

    try:
        data = config.data_dir()
        engine_log.start(data)
    except OSError as err:
        print(f"formrig cannot use its data folder: {err}", file=sys.stderr)
        return 5
    starting = engine_start.watch_start("formrig")
    watch_parent()
    bundled = os.path.join(resource_dir(), "frontend_dist")
    if os.path.isdir(bundled):
        os.environ.setdefault("FORMRIG_DIST", bundled)
    raw = os.environ.get("FORMRIG_PORT", "").strip()
    port = int(raw) if raw.isdigit() and int(raw) > 0 else (8370 if raw == "" and os.environ.get("FORMRIG_DESKTOP") != "1" else free_port())
    os.environ["FORMRIG_PORT"] = str(port)
    import uvicorn

    from app.main import app as fastapi_app

    starting.set()
    uvicorn.run(fastapi_app, host="127.0.0.1", port=port, log_level="info", log_config=engine_log.server_config(data))
    return 0


if __name__ == "__main__":
    import multiprocessing

    multiprocessing.freeze_support()
    sys.exit(main())
