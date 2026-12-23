import json
import os
import urllib.error
import urllib.parse
import urllib.request

from app.core import config, outbound
from app.services import keys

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


def _key(pid: str) -> str | None:
    try:
        return keys.get(pid)
    except keys.SecretsError as err:
        raise CloudError(f"The saved {PROVIDERS[pid]['name']} key cannot be opened: {err}", 409) from None


def key_of(pid: str) -> str | None:
    _provider(pid)
    return _key(pid)


def save_key(pid: str, key: str) -> dict:
    _provider(pid)
    key = key.strip()
    if len(key) < KEY_MIN or len(key) > KEY_MAX or any(c.isspace() for c in key):
        raise CloudError("That does not look like an API key.")
    try:
        keys.put(pid, key)
    except keys.SecretsError as err:
        raise CloudError(f"The key was not saved: {err}", 409) from None
    return status()


def forget_key(pid: str) -> dict:
    _provider(pid)
    try:
        keys.delete(pid)
    except keys.SecretsError as err:
        raise CloudError(f"The key was not removed: {err}", 409) from None
    return status()


def status() -> dict:
    try:
        where = keys.where()
    except keys.SecretsError as err:
        where = {"store": "unavailable", "backend": "", "message": str(err)}
    items = []
    for pid, info in PROVIDERS.items():
        try:
            configured, problem = keys.summary(pid)[0], None
        except keys.SecretsError as err:
            configured, problem = False, str(err)
        items.append({"id": pid, "name": info["name"], "configured": configured, "docs": info["docs"], **({"problem": problem} if problem else {})})
    return {**outbound.state(), "keys": where, "providers": items}


def env_for(pid: str) -> dict:
    _provider(pid)
    if outbound.local_only():
        return {"FORMRIG_LOCAL_ONLY": "1"}
    env = {"FORMRIG_LOCAL_ONLY": "0"}
    override = os.environ.get(f"FORMRIG_CLOUD_BASE_{pid.upper()}", "").strip()
    if override:
        env[f"FORMRIG_CLOUD_BASE_{pid.upper()}"] = override
    return env


def key_message(pid: str) -> dict | None:
    _provider(pid)
    if outbound.local_only():
        return None
    key = _key(pid)
    return {"op": "key", "key": key} if key else None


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
