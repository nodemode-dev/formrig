#!/usr/bin/env python3
import hashlib
import json
import os
import re
import shutil
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SKILLS = ["formrig-harness", "formrig-rigging"]
REGISTRY_NAME = "formrig"
MANIFEST = ROOT / "agents" / "manifest.json"
SERVER = ROOT / "backend" / "app" / "mcp_stdio.py"
DOCK = {"present": True, "positions": ["right", "bottom"], "tabs": ["terminal", "claude", "codex", "opencode", "grok", "cursor", "antigravity", "ollama"]}
PLATFORMS = {
    "android": {"form_factors": ["desktop", "tablet", "phone"], "min_sdk": 34, "mcp": "none", "skills": "none",
                "agents": ["providers", "ollama", "claude-code", "codex", "opencode", "grok-build"], "formslot": False},
    "desktop": {"agents": ["claude-code", "codex", "opencode", "grok-build", "cursor", "antigravity", "ollama", "providers"]},
    "providers": {"presets": ["opencode-zen", "opencode-go", "anthropic", "openai", "xai", "google", "openrouter", "ollama", "lmstudio"], "custom": True},
    "assistant": {"available": True, "default_enabled": False},
    "menus": {"macos": "global", "linux": "titlebar", "windows": "titlebar", "linux_desktop_titlebar_setting": True},
}
DOCK_MODULE = ROOT / "frontend" / "src" / "dock"
LOOKUP = ROOT / "backend" / "app" / "services" / "agent_lookup.py"
LOOKUP_HASHES = {"1.0.0": "252ea9bb9419d4990f174f91914f09800497bc69e98f849f5643bbf4217cc3f3", "1.0.1": "62667f9b68b7d101e1896ce617240424e33b7e498c560bc79d45f0ab26c77d51", "1.0.2": "040401c31053eb1a71c7545b047776af5b61b28f3e671221bd8300989bf1f01e", "1.1.0": "313fcd40541199c920314516026a0b225aeb4915e9a5dc26bf51d1ba05f1da8e", "1.2.0": "83cce4f6826747d70ade7f0340e69602187ca27b8e386e0f913ac06b5bfd911b"}
PORT = int(os.environ.get("FORMRIG_PORT") or 8370)
USAGE = """usage: ./formrig agents install [--dry-run]   set up Claude Code, Codex, OpenCode, Grok Build, Cursor and Antigravity here and in the folder you ran it from
       ./formrig agents sync [--check]       mirror .claude/skills to .agents/skills and write agents/manifest.json"""


def home() -> Path:
    return Path(os.environ.get("HOME") or Path.home())


def caller() -> Path:
    raw = os.environ.get("FORMRIG_CALLER_DIR")
    return Path(raw).resolve() if raw else ROOT


def server(portable: bool, prefix: str = "${CLAUDE_PROJECT_DIR:-.}") -> tuple[str, list]:
    if portable:
        return f"{prefix}/formrig", ["mcp"]
    if os.name == "nt":
        return str(ROOT / "backend" / "venv" / "Scripts" / "python.exe"), [str(SERVER)]
    return str(ROOT / "formrig"), ["mcp"]


def entries(portable: bool) -> dict:
    command, args = server(portable)
    cursor_command, cursor_args = server(portable, "${workspaceFolder}")
    if portable:
        codex = 'command = "sh"\nargs = ["-c", "exec \\"$(git rev-parse --show-toplevel 2>/dev/null || pwd)/formrig\\" mcp"]\n'
    else:
        codex = f"command = {json.dumps(command)}\nargs = {json.dumps(args)}\n"
    absolute, absolute_args = server(False)
    return {
        "claude": {"formrig": {"type": "stdio", "command": command, "args": args}},
        "codex": "[mcp_servers.formrig]\n" + codex + "startup_timeout_sec = 90\ntool_timeout_sec = 600\n",
        "cursor": {"formrig": {"command": cursor_command, "args": cursor_args}},
        "antigravity": {"formrig": {"command": absolute, "args": absolute_args}},
        "opencode": {"formrig": {"type": "local", "command": [absolute, *absolute_args], "enabled": True}},
    }


def antigravity(dry: bool, said: list) -> None:
    folder = home() / ".gemini"
    said.append("Antigravity:")
    if (folder / "antigravity-cli" / "mcp_config.json").exists() and not (folder / "config" / "mcp_config.json").exists():
        said.append(f"  {folder / 'antigravity-cli' / 'mcp_config.json'} is an older Antigravity file; it was seen and left alone")
    merge_json(folder / "config" / "mcp_config.json", entries(False)["antigravity"], dry, said)


def _backup(path: Path, dry: bool) -> None:
    if path.exists() and not dry:
        shutil.copy2(path, path.with_name(path.name + time.strftime(".bak-%Y%m%d-%H%M%S")))


def _write(path: Path, text: str, dry: bool, said: list) -> None:
    old = path.read_text(encoding="utf-8") if path.exists() else None
    if old == text:
        said.append(f"  {path} already set")
        return
    said.append(f"  {'update' if old is not None else 'write'} {path}")
    if dry:
        return
    _backup(path, dry)
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8")


def merge_json(path: Path, servers: dict, dry: bool, said: list) -> None:
    data: dict = {}
    if path.exists() and path.read_text(encoding="utf-8").strip():
        try:
            data = json.loads(path.read_text(encoding="utf-8"))
        except ValueError:
            said.append(f"  {path} is not valid JSON; left as it is. Add under mcpServers: {json.dumps(servers)}")
            return
    if not isinstance(data, dict):
        said.append(f"  {path} is not a JSON object; left as it is")
        return
    have = data.get("mcpServers") if isinstance(data.get("mcpServers"), dict) else {}
    if all(have.get(k) == v for k, v in servers.items()):
        said.append(f"  {path} already set")
        return
    data["mcpServers"] = {**have, **servers}
    _write(path, json.dumps(data, indent=2) + "\n", dry, said)


def merge_toml(path: Path, block: str, dry: bool, said: list) -> None:
    text = path.read_text(encoding="utf-8") if path.exists() else ""
    found = re.search(r"(?ms)^\[mcp_servers\.formrig\]\s*\n.*?(?=^\[|\Z)", text)
    if found:
        new = text[:found.start()] + block + ("\n" if text[found.end():].strip() else "") + text[found.end():]
    else:
        new = (text.rstrip("\n") + "\n\n" if text.strip() else "") + block
    _write(path, new, dry, said)


def merge_opencode(path: Path, servers: dict, dry: bool, said: list) -> None:
    data: dict = {}
    if path.exists() and path.read_text(encoding="utf-8").strip():
        try:
            data = json.loads(path.read_text(encoding="utf-8"))
        except ValueError:
            said.append(f"  {path} is not valid JSON; left as it is. Add under mcp: {json.dumps(servers)}")
            return
    if not isinstance(data, dict):
        said.append(f"  {path} is not a JSON object; left as it is")
        return
    have = data.get("mcp") if isinstance(data.get("mcp"), dict) else {}
    if all(have.get(k) == v for k, v in servers.items()):
        said.append(f"  {path} already set")
        return
    data.setdefault("$schema", "https://opencode.ai/config.json")
    data["mcp"] = {**have, **servers}
    _write(path, json.dumps(data, indent=2) + "\n", dry, said)


def configure(folder: Path, portable: bool, dry: bool, said: list) -> None:
    e = entries(portable)
    said.append(f"{folder}:")
    merge_json(folder / ".mcp.json", e["claude"], dry, said)
    merge_toml(folder / ".codex" / "config.toml", e["codex"], dry, said)
    merge_json(folder / ".cursor" / "mcp.json", e["cursor"], dry, said)
    if not portable:
        merge_opencode(folder / "opencode.json", e["opencode"], dry, said)


def _files(folder: Path) -> dict:
    return {p.relative_to(folder).as_posix(): p.read_bytes() for p in sorted(folder.rglob("*")) if p.is_file()} if folder.is_dir() else {}


def copy_skill(src: Path, to: Path, dry: bool, said: list) -> bool:
    if to.resolve() == src.resolve():
        return False
    if _files(to) == _files(src):
        said.append(f"  {to} already current")
        return False
    said.append(f"  {'not current:' if dry else 'skill ->'} {to}")
    if not dry:
        shutil.rmtree(to, ignore_errors=True)
        to.parent.mkdir(parents=True, exist_ok=True)
        shutil.copytree(src, to)
    return True


def skills(targets: list, dry: bool, said: list) -> int:
    said.append("Skills:")
    changed = 0
    for name in SKILLS:
        src = ROOT / ".claude" / "skills" / name
        if not (src / "SKILL.md").is_file():
            said.append(f"  {name} is not in {src.parent} yet; skipped")
            continue
        for t in targets:
            changed += copy_skill(src, t / name, dry, said)
    return changed


def _names(folder: Path) -> list:
    return sorted(p.name for p in folder.iterdir() if p.is_dir()) if folder.is_dir() else []


def catalogue() -> list | None:
    try:
        import frg_engine
    except ImportError:
        return None
    return json.loads(frg_engine.catalogue())["commands"]


def _kept_tools() -> tuple[list, list]:
    try:
        mcp = json.loads(MANIFEST.read_text(encoding="utf-8")).get("mcp") or {}
    except (OSError, ValueError):
        return [], []
    tools = mcp.get("tools") if isinstance(mcp.get("tools"), list) else []
    read_only = mcp.get("read_only") if isinstance(mcp.get("read_only"), list) else []
    return tools, read_only


def mcp_tools() -> tuple[list, list]:
    commands = catalogue()
    if commands is None:
        return _kept_tools()
    tools = sorted({c["name"] for c in commands})
    read_only = sorted({c["name"] for c in commands if (c.get("annotations") or {}).get("readOnlyHint")})
    return tools, read_only


def launch() -> dict:
    bins = json.loads((ROOT / "src-tauri" / "tauri.conf.json").read_text(encoding="utf-8"))["bundle"]["externalBin"]
    entry = (ROOT / "backend" / "formrig_engine.py").read_text(encoding="utf-8")
    engine = next((Path(b).name for b in bins if Path(b).name.endswith("-engine")), None)
    if engine is None or "engine_start.prepare()" not in entry:
        raise SystemExit("agents: the bundled engine does not answer run mcp")
    return {"binary": engine, "args": ["run", "mcp"]}


def manifest_data() -> dict:
    tools, read_only = mcp_tools()
    folder = ROOT / ".claude" / "skills"
    return {
        "format": "form-agent-manifest",
        "version": 1,
        "app": REGISTRY_NAME,
        "mcp": {"tools": tools, "read_only": read_only, "approval_gated": [], "transports": ["stdio"], "launch": launch()},
        "skills": [{"name": n, "sub_skills": _names(folder / n / "sub-skills")} for n in _names(folder) if (folder / n / "SKILL.md").is_file()],
        "dock": DOCK,
        "platforms": PLATFORMS,
        "extensions": None,
    }


def manifest(check: bool, said: list) -> int:
    text = json.dumps(manifest_data(), indent=2) + "\n"
    rel = MANIFEST.relative_to(ROOT).as_posix()
    if catalogue() is None:
        said.append("  the engine module frg_engine is not built in this Python, so the MCP tool lists are kept as the manifest has them (./formrig install builds it)")
    if MANIFEST.exists() and MANIFEST.read_text(encoding="utf-8") == text:
        said.append(f"  {rel} already current")
        return 0
    said.append(f"  {rel} {'is not what sync would write' if check else 'written'}")
    if not check:
        MANIFEST.parent.mkdir(parents=True, exist_ok=True)
        MANIFEST.write_text(text, encoding="utf-8")
    return 1


def dock_module(said: list, folder: Path = DOCK_MODULE) -> int:
    rel = "frontend/src/dock"
    if not (folder / "MANIFEST.json").is_file():
        said.append(f"  {rel} is not in this copy yet; nothing to check")
        return 0
    listed = json.loads((folder / "MANIFEST.json").read_text(encoding="utf-8"))["files"]
    have = {p.name for p in folder.iterdir() if p.name != "MANIFEST.json"}
    bad = [f"{name} is not the family's file" for name in sorted(have & set(listed)) if hashlib.sha256((folder / name).read_bytes()).hexdigest() != listed[name]]
    bad += [f"{name} is missing" for name in sorted(set(listed) - have)]
    bad += [f"{name} is not in MANIFEST.json" for name in sorted(have - set(listed))]
    for name in sorted(n for n in have if n.endswith(".ts")):
        for spec in re.findall(r"""(?:\bfrom|\bimport)\s*\(?\s*['"]([^'"]+)['"]""", (folder / name).read_text(encoding="utf-8")):
            if not (re.fullmatch(r"\./[\w.-]+", spec) or spec.startswith("@xterm/")):
                bad.append(f"{name} imports {spec} from outside the folder")
    said.extend(f"  {rel}/{line}" for line in bad)
    if not bad:
        said.append(f"  {rel} matches its MANIFEST.json ({len(listed)} files) and imports nothing of formrig's")
    return len(bad)


def lookup_problems() -> list:
    rel = LOOKUP.relative_to(ROOT).as_posix()
    if not LOOKUP.is_file():
        return []
    raw = LOOKUP.read_bytes()
    said = re.search(rb'^VERSION = "([^"\r\n]+)"\r?$', raw, re.M)
    version = said.group(1).decode("ascii", "replace") if said else "unknown"
    if LOOKUP_HASHES.get(version) != hashlib.sha256(raw).hexdigest():
        return [f"{rel}: does not match the hash recorded for version {version} (the shared finder changes only as a whole new version)"]
    return []


def install(dry: bool) -> int:
    said: list = []
    configure(ROOT, True, dry, said)
    if caller() != ROOT:
        configure(caller(), False, dry, said)
    antigravity(dry, said)
    targets = [home() / ".claude" / "skills", home() / ".agents" / "skills", ROOT / ".agents" / "skills"]
    if caller() != ROOT:
        targets += [caller() / ".claude" / "skills", caller() / ".agents" / "skills"]
    skills(targets, dry, said)
    print(("Would do (dry run):\n" if dry else "") + "\n".join(said))
    if not dry:
        print(f"""
Next:
  1. Run ./formrig install once so the backend venv and the engine exist; the MCP server needs them.
  2. Open Claude Code, Codex, OpenCode, Grok Build, Cursor or Antigravity in {caller()} and approve the formrig MCP server.
  3. Ask: "Import /path/to/hero.glb, check it and build a humanoid rig". The server holds its own document; to see
     it in the window, save a .frig and open it there (the window at http://localhost:5370, the engine at http://127.0.0.1:{PORT}).""")
    return 0


def sync(check: bool) -> int:
    said: list = []
    n = skills([ROOT / ".agents" / "skills"], check, said)
    said.append("Manifest:")
    m = manifest(check, said)
    said.append("Dock module:")
    d = dock_module(said)
    said.append("Agent finder:")
    finder = lookup_problems()
    said.extend(f"  {line}" for line in finder or [f"{LOOKUP.relative_to(ROOT).as_posix()} is absent or matches the hash recorded for its version"])
    d += len(finder)
    print("\n".join(said))
    if check:
        print("agents: in step" if n == 0 and m == 0 and d == 0 else "agents: .agents/skills, agents/manifest.json, frontend/src/dock or the agent finder drifted (run ./formrig agents sync; the dock folder and the finder are copied from the family, never edited here)")
        return 1 if n or m or d else 0
    print(f"agents: {n} skill cop{'ies' if n != 1 else 'y'} updated, manifest {'written' if m else 'already current'}")
    return 1 if d else 0


def main(argv: list) -> int:
    cmd = argv[0] if argv else "help"
    rest = argv[1:]
    if cmd == "install":
        return install("--dry-run" in rest)
    if cmd == "sync":
        return sync("--check" in rest)
    print(USAGE)
    return 0 if cmd in ("help", "-h", "--help") else 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
