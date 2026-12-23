import copy
import logging
import os
from logging.handlers import RotatingFileHandler
from pathlib import Path

NAME = "formrig-engine.log"
FORMAT = "%(asctime)s %(levelname)s %(name)s %(message)s"
BYTES = 1_048_576
KEEP = 3


def path(data: Path) -> Path:
    folder = data / "Logs"
    folder.mkdir(parents=True, exist_ok=True)
    return folder / NAME


def start(data: Path) -> Path:
    target = path(data)
    handler = RotatingFileHandler(target, maxBytes=BYTES, backupCount=KEEP, encoding="utf-8")
    handler.setFormatter(logging.Formatter(FORMAT))
    log = logging.getLogger("formrig")
    log.setLevel(logging.INFO)
    log.addHandler(handler)
    log.info("engine started, pid %s, data folder %s", os.getpid(), data)
    return target


def server_config(data: Path) -> dict:
    from uvicorn.config import LOGGING_CONFIG

    config = copy.deepcopy(LOGGING_CONFIG)
    config["formatters"]["file"] = {"format": FORMAT}
    config["handlers"]["file"] = {"class": "logging.handlers.RotatingFileHandler", "filename": str(path(data)), "maxBytes": BYTES, "backupCount": KEEP, "encoding": "utf-8", "formatter": "file"}
    for name in ("uvicorn", "uvicorn.access"):
        config["loggers"][name]["handlers"] = [*config["loggers"][name]["handlers"], "file"]
    return config
