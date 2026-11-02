"""API keys: kept in the system password store (macOS Keychain, Windows Credential Manager, the Secret Service on
Linux) through keyring (MIT) when the package and a working store exist. Where there is none, the key is kept in a
plain file readable only by the user, and every status says so. A key found in a file is moved to the password store
the first time it is read, and the file copy removed. A store that fails leaves the key in the file: a key is never
lost. Adapted from formvis."""

SERVICE = "formrig"


def _store():
    try:
        import keyring
        from keyring.backends import fail, null
        kr = keyring.get_keyring()
    except Exception:
        return None
    if isinstance(kr, (fail.Keyring, null.Keyring)) or getattr(kr, "priority", 1) <= 0:
        return None
    return kr


def where() -> dict:
    kr = _store()
    if kr:
        return {"store": "system", "backend": type(kr).__name__, "message": "Keys are kept in this computer's password store."}
    return {"store": "file", "backend": "file readable only by you", "message": "No system password store is available here, so keys are kept in a plain file in the formrig data folder, readable only by your account."}


def get(name: str, file_read, file_clear) -> str | None:
    kr = _store()
    if not kr:
        return file_read()
    try:
        value = kr.get_password(SERVICE, name)
    except Exception:
        value = None
    if value:
        return value
    legacy = file_read()
    if legacy:
        try:
            kr.set_password(SERVICE, name, legacy)
            if kr.get_password(SERVICE, name) == legacy:
                file_clear()
        except Exception:
            pass
    return legacy


def put(name: str, value: str, file_write, file_clear) -> str:
    kr = _store()
    if kr:
        try:
            kr.set_password(SERVICE, name, value)
            if kr.get_password(SERVICE, name) == value:
                file_clear()
                return "system"
        except Exception:
            pass
    file_write(value)
    return "file"


def delete(name: str, file_clear) -> None:
    kr = _store()
    if kr:
        try:
            kr.delete_password(SERVICE, name)
        except Exception:
            pass
    file_clear()
