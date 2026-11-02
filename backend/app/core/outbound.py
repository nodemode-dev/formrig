import urllib.request

from app.core import prefs

NAME = "local_only"


class LocalOnlyError(Exception):
    def __init__(self, purpose: str) -> None:
        self.purpose = purpose
        super().__init__(f"Local only is on, so formrig will not {purpose}. Turn Local only off in Preferences to allow it.")


def local_only() -> bool:
    return prefs.load().get(NAME) is not False


def require(purpose: str) -> None:
    if local_only():
        raise LocalOnlyError(purpose)


def urlopen(request: urllib.request.Request, purpose: str, timeout: float = 60):
    require(purpose)
    return urllib.request.urlopen(request, timeout=timeout)


def state() -> dict:
    on = local_only()
    return {
        "local_only": on,
        "reason": "Local only is on: cloud rigging, add-on installs and model installs make no network calls." if on else "Local only is off: features you start may contact the services they name.",
    }
