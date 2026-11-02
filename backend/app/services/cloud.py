import json
import os
import urllib.error
import urllib.parse
import urllib.request

from app.core import config, outbound
from app.services import secrets

PROVIDERS: dict[str, dict] = {
    "tripo": {"name": "Tripo", "base": "https://openapi.tripo3d.com", "docs": "https://developers.tripo3d.com/en/docs/animations-rig"},
    "meshy": {"name": "Meshy", "base": "https://api.meshy.ai", "docs": "https://docs.meshy.ai/en/api/rigging-and-animation"},
    "anything_world": {"name": "Anything World", "base": "https://api.anything.world", "docs": "https://anything-world.gitbook.io/anything-world/api/rest-api-references"},
}
KEY_MIN = 8
KEY_MAX = 512


class CloudError(Exception):
    def __init__(self, message: str, status: int = 400) -> None:
        super().__init__(message)
        self.message = message
        self.status = status


def _provider(pid: str) -> dict:
    if pid not in PROVIDERS:
        raise CloudError("unknown provider", 404)
    return PROVIDERS[pid]


def base_url(pid: str) -> str:
    override = os.environ.get(f"FORMRIG_CLOUD_BASE_{pid.upper()}", "").strip()
    return (override or _provider(pid)["base"]).rstrip("/")


def _file(pid: str):
    return config.data_dir() / "keys" / f"{pid}.key"


def _reader(pid: str):
    def read() -> str | None:
        try:
            return _file(pid).read_text().strip() or None
        except OSError:
            return None
    return read


def _writer(pid: str):
    def write(value: str) -> None:
        path = _file(pid)
        path.parent.mkdir(parents=True, exist_ok=True)
        os.chmod(path.parent, 0o700)
        temp = path.with_suffix(".tmp")
        fd = os.open(temp, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600)
        with os.fdopen(fd, "w") as f:
            f.write(value)
        os.replace(temp, path)
        os.chmod(path, 0o600)
    return write


def _clearer(pid: str):
    def clear() -> None:
        try:
            _file(pid).unlink()
        except FileNotFoundError:
            pass
    return clear


def key_of(pid: str) -> str | None:
    _provider(pid)
    return secrets.get(pid, _reader(pid), _clearer(pid))


def save_key(pid: str, key: str) -> dict:
    _provider(pid)
    key = key.strip()
    if len(key) < KEY_MIN or len(key) > KEY_MAX or any(c.isspace() for c in key):
        raise CloudError("That does not look like an API key.")
    secrets.put(pid, key, _writer(pid), _clearer(pid))
    return status()


def forget_key(pid: str) -> dict:
    _provider(pid)
    secrets.delete(pid, _clearer(pid))
    return status()


def status() -> dict:
    where = secrets.where()
    items = []
    for pid, info in PROVIDERS.items():
        items.append({"id": pid, "name": info["name"], "configured": bool(key_of(pid)), "docs": info["docs"]})
    return {**outbound.state(), "keys": where, "providers": items}


def env_for(pid: str) -> dict:
    _provider(pid)
    if outbound.local_only():
        return {"FORMRIG_LOCAL_ONLY": "1"}
    env = {"FORMRIG_LOCAL_ONLY": "0"}
    key = key_of(pid)
    if key:
        env["FORMRIG_CLOUD_KEY"] = key
    override = os.environ.get(f"FORMRIG_CLOUD_BASE_{pid.upper()}", "").strip()
    if override:
        env[f"FORMRIG_CLOUD_BASE_{pid.upper()}"] = override
    return env


def launch_env(pid: str) -> dict:
    info = _provider(pid)
    outbound.require(f"contact {info['name']}")
    env = env_for(pid)
    if "FORMRIG_CLOUD_KEY" not in env:
        raise CloudError(f"No {info['name']} key is saved. Add one in Preferences.", 409)
    return env


def _probe(pid: str, key: str) -> urllib.request.Request:
    base = base_url(pid)
    agent = {"User-Agent": f"formrig/{config.VERSION}", "Accept": "application/json"}
    if pid == "tripo":
        return urllib.request.Request(f"{base}/v3/account/balance", headers={**agent, "Authorization": f"Bearer {key}"})
    if pid == "meshy":
        return urllib.request.Request(f"{base}/openapi/v1/rigging?page_size=1", headers={**agent, "Authorization": f"Bearer {key}"})
    return urllib.request.Request(f"{base}/user-processed-models?key={urllib.parse.quote(key)}", headers=agent)


def test(pid: str) -> dict:
    info = _provider(pid)
    outbound.require(f"contact {info['name']}")
    key = key_of(pid)
    if not key:
        raise CloudError(f"No {info['name']} key is saved.", 409)
    try:
        with outbound.urlopen(_probe(pid, key), f"contact {info['name']}", 20) as response:
            code = response.status
            body = response.read(65536)
    except urllib.error.HTTPError as e:
        code = e.code
        body = e.read(65536)
    except (urllib.error.URLError, OSError) as e:
        return {"ok": False, "http": None, "message": f"{info['name']} could not be reached: {type(e).__name__}"}
    detail = None
    try:
        parsed = json.loads(body.decode("utf-8", "replace"))
    except ValueError:
        parsed = None
    if pid == "tripo" and isinstance(parsed, dict):
        data = parsed.get("data") if isinstance(parsed.get("data"), dict) else {}
        if code == 200 and parsed.get("code") == 0:
            detail = {"balance": data.get("balance"), "frozen": data.get("frozen")}
        else:
            return {"ok": False, "http": code, "message": _refusal(info["name"], code)}
    if 200 <= code < 300:
        return {"ok": True, "http": code, "message": f"{info['name']} accepted the key.", "detail": detail}
    return {"ok": False, "http": code, "message": _refusal(info["name"], code)}


def _refusal(name: str, code: int) -> str:
    if code in (401, 403):
        return f"{name} refused the key."
    if code == 402:
        return f"{name} accepted the key but the account has no credits or is on a free plan."
    if code == 429:
        return f"{name} is rate limiting this key or the account has no credits left."
    return f"{name} answered with HTTP {code}."
