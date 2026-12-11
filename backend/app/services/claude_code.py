import json
import os
import secrets
import sys
import threading
import time
from pathlib import Path

from app.core import config
from app.services import agent_lookup, terminal

OVERRIDES = {"claude": ("FORMRIG_CLAUDE_BIN",), "codex": ("FORMRIG_CODEX_BIN",), "cursor": ("FORMRIG_CURSOR_BIN",), "antigravity": ("FORMRIG_ANTIGRAVITY_BIN",), "grok": ("FORMRIG_GROK_BIN",)}
OTHERWISE = ""
SHELL_WAIT = 10.0
CHECK_WAIT = 15.0
TAB_ENTRY = "formrig_tab"
CONFIG_DIR = "AgentConfigs"
FILES: set[Path] = set()
EXTRA: dict[str, list[Path]] = {}
BESIDE = ".formrig-tab"
PASTE = ("\x1b[200~", "\x1b[201~")
NOTE = ("You are Claude Code running inside FormRig, the character rigging app open on this computer. "
        "Rig with the formrig_tab MCP server's tools and follow the formrig-rigging skill when it is available: "
        "read formrig://guide/rigging for the order of work. That server holds its own document, separate from the one in the window, "
        "so save a .frig with file_save and tell the person its path.")
_cache: dict = {"at": 0.0, "value": None}


def setting(kind: str) -> str | None:
    return None


def otherwise(kind: str) -> str:
    return OTHERWISE


def child_env(path: str | None = None, extra: dict | None = None) -> dict:
    env = agent_lookup.child_env(path, base=terminal.base_env(), extra=extra, shell_timeout=SHELL_WAIT)
    env.setdefault("ENABLE_TOOL_SEARCH", "false")
    return env


def located(kind: str, fresh: bool = False) -> agent_lookup.Found:
    found = agent_lookup.find(kind, setting=setting(kind), override_vars=OVERRIDES.get(kind, ()), shell_timeout=SHELL_WAIT, fresh=fresh)
    return agent_lookup.check(found, child_env(found.path), CHECK_WAIT, fresh)


def usable(kind: str) -> agent_lookup.Found:
    found = located(kind)
    return found if found.state == "runs" else located(kind, fresh=True)


def said(found: agent_lookup.Found) -> str:
    return agent_lookup.sentence(found, agent_lookup.install(found.program), otherwise(found.program))


def info(fresh: bool = False) -> dict:
    if not fresh and _cache["value"] is not None and time.time() - _cache["at"] < 60:
        return _cache["value"]
    found = located("claude", fresh)
    _cache["value"], _cache["at"] = agent_lookup.answer(found, agent_lookup.install("claude"), OTHERWISE), time.time()
    return _cache["value"]


def mcp_command() -> list[str]:
    if getattr(sys, "frozen", False):
        return [sys.executable, "mcp"]
    return [sys.executable, str(Path(__file__).resolve().parents[1] / "mcp_stdio.py")]


def mcp_entry(extra: dict | None = None) -> dict:
    command = mcp_command()
    return {"type": "stdio", "command": command[0], "args": command[1:], **(extra or {})}


def issue() -> str:
    folder = config.data_dir() / CONFIG_DIR
    folder.mkdir(mode=0o700, parents=True, exist_ok=True)
    path = folder / f"mcp-{secrets.token_hex(8)}.json"
    fd = os.open(path, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
    with os.fdopen(fd, "w", encoding="utf-8") as f:
        f.write(json.dumps({"mcpServers": {TAB_ENTRY: mcp_entry()}}))
    FILES.add(path)
    return str(path)


def revoke(path: str | Path) -> None:
    held = Path(path)
    FILES.discard(held)
    for gone in [held, *EXTRA.pop(str(held), [])]:
        try:
            gone.unlink()
            if gone.parent.name == BESIDE:
                gone.parent.rmdir()
        except OSError:
            pass


def _private_file(path: Path, text: str) -> Path:
    fd = os.open(path, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
    with os.fdopen(fd, "w", encoding="utf-8") as f:
        f.write(text)
    return path


def note_file(mcp_file: str) -> str:
    folder = config.data_dir() / CONFIG_DIR
    folder.mkdir(mode=0o700, parents=True, exist_ok=True)
    path = _private_file(folder / f"note-{secrets.token_hex(8)}.txt", NOTE)
    EXTRA.setdefault(mcp_file, []).append(path)
    return str(path)


def spaced(word: str) -> bool:
    return any(c in word for c in " \t")


def beside(folder: Path, mcp_file: str, *paths: str) -> list[str]:
    home = folder / BESIDE
    home.mkdir(mode=0o700, exist_ok=True)
    out = []
    for path in paths:
        copy = _private_file(home / f"{secrets.token_hex(8)}{Path(path).suffix}", Path(path).read_text(encoding="utf-8"))
        EXTRA.setdefault(mcp_file, []).append(copy)
        out.append(os.path.join(BESIDE, copy.name))
    return out


def windows_words(path: str, mcp_file: str, folder: Path) -> tuple[str, str, str]:
    note = note_file(mcp_file)
    path, config_file, note = agent_lookup.short_name(path), agent_lookup.short_name(mcp_file), agent_lookup.short_name(note)
    if spaced(config_file) or spaced(note):
        config_file, note = beside(folder, mcp_file, config_file, note)
    return path, config_file, note


def type_when_ready(session: terminal.Session, text: str, limit: float = 45.0) -> None:
    def wait() -> None:
        started, seen, still = time.time(), "", 0.0
        while session.alive and time.time() - started < limit:
            time.sleep(0.3)
            now = session.scrollback()[-2000:]
            still = still + 0.3 if now and now == seen else 0.0
            seen = now
            if still >= 1.5:
                terminal.write(session.id, PASTE[0] + text + PASTE[1] + "\r")
                return
    threading.Thread(target=wait, name=f"first-message-{session.id}", daemon=True).start()


def revoke_all() -> None:
    for path in list(FILES):
        revoke(path)


def sweep() -> None:
    folder = config.data_dir() / CONFIG_DIR
    for stale in [*folder.glob("mcp-*.json"), *folder.glob("note-*.txt")] if folder.is_dir() else []:
        try:
            stale.unlink()
        except OSError:
            pass


def workdir() -> Path:
    raw = os.environ.get("FORMRIG_AGENT_DIR", "").strip()
    folder = Path(raw).expanduser() if raw else config.data_dir() / "Agent"
    folder.mkdir(parents=True, exist_ok=True)
    return folder


def tab_argv(path: str, mcp_file: str, prompt: str | None, resume: str | None = None, env: dict | None = None, note: str | None = None) -> list[str]:
    cmd = [path, "--mcp-config", mcp_file, "--allowedTools", f"mcp__{TAB_ENTRY}"] + (["--append-system-prompt-file", note] if note else ["--append-system-prompt", NOTE])
    if resume:
        cmd += ["--resume", resume]
    if prompt:
        cmd.append(prompt)
    return agent_lookup.start_argv(cmd, env)


def launch(path: str, mcp_file: str, prompt: str | None, resume: str | None, env: dict, folder: Path) -> tuple[list[str], str | None]:
    try:
        return tab_argv(path, mcp_file, prompt, resume, env), None
    except agent_lookup.CommandLineRefused:
        if not agent_lookup.windows():
            raise
    path, config_file, note = windows_words(path, mcp_file, folder)
    try:
        return tab_argv(path, config_file, prompt, resume, env, note), None
    except agent_lookup.CommandLineRefused:
        if not prompt:
            raise
    return tab_argv(path, config_file, None, resume, env, note), prompt


def status() -> dict:
    tab = next((s.describe() for s in terminal.SESSIONS.values() if s.kind == "claude" and s.alive), None)
    note = ""
    try:
        folder = str(workdir())
    except OSError as exc:
        folder, note = "", f"The agent folder cannot be created: {exc.strerror or exc}"
    return info(fresh=True) | {"folder": folder, "terminal": tab, "binNote": note}


def open_tab(prompt: str | None = None, cols: int = 100, rows: int = 30, fresh: bool = False, resume: str | None = None) -> dict:
    running = next((s for s in terminal.SESSIONS.values() if s.kind == "claude" and s.alive), None)
    if running is not None and not fresh and not resume:
        if prompt:
            terminal.write(running.id, PASTE[0] + prompt + PASTE[1] + "\r")
        return running.describe()
    found = usable("claude")
    if found.state != "runs":
        raise LookupError(said(found))
    mcp_file = issue()
    try:
        env = child_env(found.path)
        folder = workdir()
        cmd, later = launch(found.path, mcp_file, prompt, resume, env, folder)
        session = terminal.open_session(str(folder), cols, rows, "Claude Code", cmd, env, "claude")
    except BaseException:
        revoke(mcp_file)
        raise
    session.on_close.append(lambda: revoke(mcp_file))
    if later:
        type_when_ready(session, later)
    return session.describe()
