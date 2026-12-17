# Agents and MCP

Agents reach FormRig in three ways: the MCP server on stdio that outside clients start, the agent dock inside the window that runs those clients in tabs, and the Assistant, a dock tab that runs FormRig's own commands through a language model provider. All three use the engine's one command catalogue (`native/crates/frg-commands`). The protocol details, the tool and resource list, progress and limits are on [MCP](MCP); this page covers how the pieces fit and how each client connects.

## Layout

| Path | What lives there |
| --- | --- |
| `backend/app/mcp_stdio.py` | The MCP server: JSON-RPC over stdin and stdout, logs on stderr, tools built from the catalogue |
| `backend/formrig_engine.py` | The desktop sidecar entry; `formrig-engine mcp` runs the same server without Python installed |
| `backend/app/routers/agent.py`, `backend/app/routers/terminal.py` | The dock's agent and terminal routes |
| `backend/app/services/claude_code.py`, `backend/app/services/agent_programs.py`, `backend/app/services/agent_lookup.py`, `backend/app/services/agent_extra.py` | Finding, installing and starting Claude Code, Codex, OpenCode, Grok Build, Cursor, Antigravity and Ollama |
| `backend/app/routers/assistant.py`, `frontend/src/ui/assistant.ts` | The Assistant tab |
| `backend/app/services/providers.py`, `frontend/src/ui/providers-prefs.ts` | Language model providers (Preferences, Providers) |
| `backend/app/services/form_secrets.py`, `backend/app/services/keys.py` | Keys in the system password store, or a sealed file where there is none |
| `frontend/src/dock/` | The family's shared agent dock module; FormRig adapts it in `frontend/src/dock-adapter.ts` |
| `frontend/src/ui/termux.ts`, `frontend/src/ui/ollama-tab.ts` | The Termux tab (Android) and the Ollama tab |
| `setup/agents.py` | `./formrig agents install` and `./formrig agents sync` |
| `.claude/skills/formrig-harness/`, `.claude/skills/formrig-rigging/` | The skills; `.agents/skills/` is the mirror |
| `agents/manifest.json` | The family agent manifest: every MCP tool, the skills and the dock tabs |
| `.mcp.json`, `.codex/config.toml`, `.cursor/mcp.json` | The repository's own client configurations |

## How it works

**The MCP server.** `./formrig mcp` runs `python -m app.mcp_stdio` in the backend venv; the installed desktop app answers the same protocol as `formrig-engine mcp`, with no port opened. The client owns the lifetime: closing stdin ends the server. The server loads its own engine in its own process, so it works whether or not the window is open.

**The dock.** The dock sits on the right or at the bottom of the window with tabs for a terminal, Claude Code, Codex, OpenCode, Grok Build, Cursor, Antigravity and Ollama (`DOCK` in `setup/agents.py`). Each agent tab runs the program installed on the computer, connected to FormRig's tools. A program that is not installed has an Install button that runs its maker's official installer in a dock tab, with the command shown.

**The Assistant.** Window, Assistant opens a dock tab that sends your words to the provider chosen in Preferences, Providers (OpenCode, OpenCode Go, Anthropic, OpenAI, xAI, Google, OpenRouter, Ollama, LM Studio, or an OpenAI-compatible address of your own) and runs the commands it picks in the open window, where each change shows and can be undone. It is off until turned on in Preferences, Providers.

## Connecting a client

The repository files already wire FormRig for Claude Code and Grok Build (`.mcp.json`), Codex (`.codex/config.toml`) and Cursor (`.cursor/mcp.json`) when the client starts in this folder. To use FormRig from another project, run `./formrig agents install` from it (`--dry-run` first). It:

- writes `.mcp.json`, `.codex/config.toml`, `.cursor/mcp.json` and an opencode.json entry in the folder you ran it from, keeping every other server and saving a `.bak` copy of a changed file;
- adds FormRig to Antigravity's global `~/.gemini/config/mcp_config.json`;
- installs the two skills into `~/.claude/skills`, `~/.agents/skills` and this repository's `.agents/skills`.

To use the installed app instead of a clone, point the client at the `formrig-engine` program with `mcp` as its only argument; [MCP](MCP) gives the exact entry for each client.

`./formrig agents sync` mirrors `.claude/skills` into `.agents/skills` and writes `agents/manifest.json`; `--check` only reports drift.

## The contract

1. A tool exists because a catalogue command exists; never add a tool name outside `native/crates/frg-commands`.
2. After changing commands or skills, run `./formrig agents sync` and commit what it writes, so FormPortal, FormMCP and FormSkills read the right tools from `agents/manifest.json`.
3. The dock module in `frontend/src/dock/` is the family's shared copy; adapt in `frontend/src/dock-adapter.ts`.
4. Keys go through `backend/app/services/form_secrets.py`, never into a plain file or a process environment.

## Gotchas

- `./formrig mcp` needs the backend venv: run `./formrig install` first.
- On Android there is no MCP server; Claude Code, Codex, OpenCode and Grok Build run in Termux from the dock's Termux tab. See [Android](Android).

## Related

[MCP](MCP) · [Architecture](Architecture) · [Cloud and Local only](Cloud-and-Local-Only)
