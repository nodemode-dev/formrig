"""FormRig's keys through the family's shared store (app/services/form_secrets.py, CONTRACTS.md C5).

start() runs once when the engine starts, before any key is read. It configures the store, then seals each key an
earlier FormRig kept in a plain keys/<name>.key file, removing the plain file only after migrate_plain returned. A
key that cannot be sealed stays in its plain file and is reported when read, never treated as absent.
"""

from app.core import config
from app.services import form_secrets, key_index

APP_ID = "formrig"
LEGACY_FOLDER = "keys"
SecretsError = form_secrets.SecretsError
_failed: dict[str, str] = {}
_started = {"done": False}


def _legacy_files() -> list:
    folder = config.data_dir() / LEGACY_FOLDER
    return sorted(folder.glob("*.key")) if folder.is_dir() else []


def migrate() -> None:
    _failed.clear()
    for path in _legacy_files():
        name = path.stem
        try:
            value = path.read_text(encoding="utf-8").strip()
        except OSError as err:
            _failed[name] = f"The plain key file {path} cannot be read ({type(err).__name__}); it was left as it is."
            continue
        if not value:
            path.unlink(missing_ok=True)
            continue
        try:
            form_secrets.migrate_plain(name, value)
            key_index.get(name)
        except SecretsError as err:
            _failed[name] = str(err)
            continue
        path.unlink(missing_ok=True)
    folder = config.data_dir() / LEGACY_FOLDER
    if folder.is_dir() and not any(folder.iterdir()):
        folder.rmdir()


def start(android_key=None) -> None:
    form_secrets.configure(APP_ID, config.data_dir(), android_key=android_key)
    key_index._held.clear()
    key_index._asked["once"] = False
    _started["done"] = True
    migrate()


def started() -> bool:
    return _started["done"]


def _ready() -> None:
    if _started["done"]:
        return
    if config.is_android():
        raise SecretsError("the engine was started without its Android data key, so keys cannot be opened")
    start()


def get(name: str) -> str | None:
    _ready()
    value = key_index.get(name)
    if value is None and name in _failed:
        raise SecretsError(_failed[name])
    return value or None


def summary(name: str) -> tuple[bool, str]:
    _ready()
    present, last4 = key_index.summary(name)
    if not present and name in _failed:
        raise SecretsError(_failed[name])
    return present, last4


def put(name: str, value: str) -> None:
    _ready()
    key_index.put(name, value)
    _failed.pop(name, None)
    (config.data_dir() / LEGACY_FOLDER / f"{name}.key").unlink(missing_ok=True)


def delete(name: str) -> None:
    _ready()
    key_index.delete(name)
    _failed.pop(name, None)
    (config.data_dir() / LEGACY_FOLDER / f"{name}.key").unlink(missing_ok=True)


def where() -> dict:
    _ready()
    if config.is_android():
        return {"store": "file", "message": "Keys are kept in an encrypted file in FormRig's own storage, its key held by the Android Keystore."}
    if key_index.store() == "system":
        return {"store": "system", "message": "Keys are kept in this computer's password store."}
    return {"store": "file", "message": "No system password store answers here, so keys are kept in an encrypted file in the FormRig data folder, readable only by your account, with its key in your config folder."}
