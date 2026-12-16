import json
import os
import secrets
import subprocess
import threading
import time
from pathlib import Path

from app.core import config, prefs
from app.services import agent_extra, agent_lookup, claude_code, providers, terminal

CLAUDE_INSTALL = agent_lookup.install("claude")
PROGRAMS = {
    "codex": {"title": "Codex", "install": agent_lookup.install("codex"), "config": (".codex", "config.toml")},
    "opencode": {"title": "OpenCode", "install": agent_lookup.install("opencode"), "config": ("", "opencode.json")},
    "grok": {"title": "Grok Build", "install": agent_lookup.install("grok"), "config": ("", ".mcp.json")},
    "cursor": {"title": "Cursor", "install": agent_lookup.install("cursor"), "config": (".cursor", "mcp.json")},
    "antigravity": {"title": "Antigravity", "install": agent_lookup.install("antigravity"), "config": (".agents", "mcp_config.json")},
    "ollama": {"title": "Ollama", "install": agent_lookup.install("ollama"), "config": None},
}
OWN_FOLDER = ("antigravity", "grok", "opencode")
TITLES = agent_extra.TITLES
OPENCODE_VAR = "OPENCODE_CONFIG"
OLLAMA_WAIT = 15.0
TAB_ENTRY = claude_code.TAB_ENTRY
TAB_MARK = "FORMRIG_TAB"
_cache: dict = {"at": 0.0, "value": None}


def claude_signed_in(path: str) -> bool | None:
    if os.environ.get("ANTHROPIC_API_KEY") or os.environ.get("CLAUDE_CODE_OAUTH_TOKEN"):
        return True
    try:
        out = agent_lookup.run([path, "auth", "status"], claude_code.child_env(path), claude_code.CHECK_WAIT)
        data = json.loads(out.stdout)
    except (OSError, subprocess.SubprocessError, ValueError):
        return None
    return bool(data.get("loggedIn")) if isinstance(data, dict) and "loggedIn" in data else None


def status(fresh: bool = False) -> dict:
    if not fresh and _cache["value"] is not None and time.time() - _cache["at"] < 60:
        return _cache["value"]
    found = claude_code.located("claude", fresh)
    out = {"claude": agent_lookup.answer(found, CLAUDE_INSTALL, claude_code.OTHERWISE)
           | {"signedIn": claude_signed_in(found.path) if found.state == "runs" else None, "install": CLAUDE_INSTALL, "title": "Claude Code"}}
    for kind, program in PROGRAMS.items():
        found = claude_code.located(kind, fresh)
        out[kind] = agent_lookup.answer(found, program["install"], claude_code.otherwise(kind)) | {"signedIn": None, "install": program["install"], "title": program["title"], "label": program["title"]}
    address = ollama_entry().get("base_url") or ""
    if address and providers.answers({**ollama_entry(), "name": "Ollama"}):
        out["ollama"]["server"] = address
        if not out["ollama"]["installed"]:
            out["ollama"]["said"] = f"An Ollama server answers at {address}. Choose Ollama in Preferences, Providers to use its models in the Assistant tab."
    _cache["value"], _cache["at"] = out, time.time()
    return out


def ollama_entry() -> dict:
    return providers.find(providers.normalised(prefs.section("providers")), "ollama") or {}


def ollama_model(path: str, env: dict) -> str | None:
    chosen = ollama_entry().get("model")
    if chosen:
        return chosen
    try:
        out = agent_lookup.run([path, "list"], env, OLLAMA_WAIT)
    except (OSError, subprocess.SubprocessError, agent_lookup.CommandLineRefused):
        return None
    rows = [line.split()[0] for line in (out.stdout or "").splitlines()[1:] if line.strip()]
    return rows[0] if rows else None


def tab_folder(kind: str) -> Path:
    folder = config.data_dir() / "agent-tabs" / kind
    folder.mkdir(mode=0o700, parents=True, exist_ok=True)
    return folder


def _mcp_file(folder: Path, kind: str = "antigravity") -> Path:
    sub, name = PROGRAMS[kind]["config"]
    return folder / sub / name


def _servers(path: Path) -> dict:
    data = json.loads(path.read_text(encoding="utf-8") or "{}") if path.exists() else {}
    if not isinstance(data, dict) or not isinstance(data.get("mcpServers", {}), dict):
        raise OSError(f"{path} is not an MCP servers file FormRig can read, so it was left alone")
    return data


def _replace(path: Path, data: dict) -> None:
    path.parent.mkdir(mode=0o700, parents=True, exist_ok=True)
    part = path.with_name(path.name + f".part-{os.getpid()}")
    with os.fdopen(os.open(part, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600), "w", encoding="utf-8") as f:
        f.write(json.dumps(data, indent=2) + "\n")
    os.replace(part, path)


def write_tab_entry(folder: Path, mark: str, kind: str = "antigravity") -> None:
    path = _mcp_file(folder, kind)
    data = _servers(path)
    entry = claude_code.mcp_entry({"env": {TAB_MARK: mark}})
    if kind == "antigravity":
        entry.pop("type", None)
    data.setdefault("mcpServers", {})[TAB_ENTRY] = entry
    _replace(path, data)


def remove_tab_entry(folder: Path, mark: str, kind: str = "antigravity") -> None:
    path = _mcp_file(folder, kind)
    try:
        data = _servers(path)
        entry = data.get("mcpServers", {}).get(TAB_ENTRY)
        if not isinstance(entry, dict) or (entry.get("env") or {}).get(TAB_MARK) != mark:
            return
        del data["mcpServers"][TAB_ENTRY]
        _replace(path, data)
    except (OSError, ValueError):
        return


def config_text(kind: str) -> str:
    command = claude_code.mcp_command()
    if kind == "codex":
        return f"[mcp_servers.{TAB_ENTRY}]\ncommand = {json.dumps(command[0])}\nargs = {json.dumps(command[1:])}\n"
    return json.dumps({"mcpServers": {TAB_ENTRY: {"command": command[0], "args": command[1:]}}}, indent=2) + "\n"


def ours(kind: str, text: str) -> bool:
    if kind == "codex":
        lines = [line for line in text.splitlines() if line.strip()]
        return len(lines) == 3 and lines[0] == f"[mcp_servers.{TAB_ENTRY}]" and lines[1].startswith("command = ") and lines[2].startswith("args = ")
    try:
        data = json.loads(text)
    except ValueError:
        return False
    return isinstance(data, dict) and list(data) == ["mcpServers"] and isinstance(data["mcpServers"], dict) and list(data["mcpServers"]) == [TAB_ENTRY]


def write_config(kind: str, folder: Path) -> bool:
    sub, name = PROGRAMS[kind]["config"]
    path = folder / sub / name
    text = config_text(kind)
    try:
        if path.exists():
            had = path.read_text(encoding="utf-8", errors="replace")
            if had == text:
                return True
            if not ours(kind, had):
                return False
            path.unlink()
        path.parent.mkdir(mode=0o700, parents=True, exist_ok=True)
        fd = os.open(path, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
        with os.fdopen(fd, "w", encoding="utf-8") as f:
            f.write(text)
    except OSError:
        return False
    return True


def opencode_config(folder: Path) -> Path:
    command = claude_code.mcp_command()
    path = folder / "opencode.json"
    _replace(path, {"$schema": "https://opencode.ai/config.json", "mcp": {TAB_ENTRY: {"type": "local", "command": command, "enabled": True}}})
    return path


def open_plain_tab(kind: str, found: agent_lookup.Found, cols: int, rows: int) -> dict:
    env = claude_code.child_env(found.path)
    if kind == "ollama":
        model = ollama_model(found.path, env)
        folder, words = claude_code.workdir(), [found.path, "run", model] if model else [found.path, "list"]
    else:
        folder = tab_folder(kind)
        env[OPENCODE_VAR] = str(opencode_config(folder))
        words = [found.path]
    session = terminal.open_session(str(folder), cols, rows, PROGRAMS[kind]["title"], agent_lookup.start_argv(words, env), env, kind)
    return session.describe() | {"mcpConfig": kind == "opencode"}


def open_tab(kind: str, cols: int = 100, rows: int = 30) -> dict:
    program = PROGRAMS[kind]
    found = claude_code.usable(kind)
    if found.state != "runs":
        raise LookupError(claude_code.said(found))
    if kind in ("opencode", "ollama"):
        return open_plain_tab(kind, found, cols, rows)
    own = tab_folder(kind) if kind in OWN_FOLDER else None
    folder = own or claude_code.workdir()
    mark = secrets.token_hex(8)
    try:
        if own:
            write_tab_entry(own, mark, kind)
        wrote = True if own else write_config(kind, folder)
        env = claude_code.child_env(found.path)
        session = terminal.open_session(str(folder), cols, rows, program["title"], agent_lookup.start_argv([found.path], env), env, kind)
    except BaseException:
        if own:
            remove_tab_entry(own, mark, kind)
        raise
    if own:
        session.on_close.append(lambda: remove_tab_entry(own, mark, kind))
    return session.describe() | {"mcpConfig": wrote}


def reset() -> None:
    agent_lookup.forget()
    _cache["value"] = None
    claude_code._cache["value"] = None


def _forget_when_done(session: terminal.Session) -> None:
    def wait() -> None:
        while session.alive and session.id in terminal.SESSIONS:
            time.sleep(1.0)
        reset()
    threading.Thread(target=wait, name=f"install-{session.id}", daemon=True).start()


def install_tab(kind: str, cols: int = 100, rows: int = 30) -> dict:
    title = f"Install {TITLES[kind]}"
    line = agent_lookup.install(kind)
    running = next((s for s in terminal.SESSIONS.values() if s.kind == "shell" and s.alive and s.title == title), None)
    if running is not None:
        return running.describe() | {"install": line}
    words = agent_lookup.install_argv(kind)
    if not words:
        raise LookupError(f"FormRig has no install command for {TITLES[kind]} on this computer.")
    session = terminal.open_session(str(Path.home()), cols, rows, title, words, terminal.base_env(), "shell")
    terminal.show(session.id, f"$ {line}\r\n")
    _forget_when_done(session)
    return session.describe() | {"install": line}
