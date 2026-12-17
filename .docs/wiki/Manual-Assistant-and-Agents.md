# Manual: Assistant and agents

FormRig can be driven by AI in three ways. Every one of them runs the same commands you find in the menus, so you see each change in the window and can undo it with Edit > Undo.

## The Assistant

The Assistant is a tab of the agent dock. You ask in words ("bind the skin with heat weights and show me the report") and it runs FormRig's own commands with the language model provider you chose.

1. Open Edit > Preferences > Providers.
2. Pick a provider (OpenCode, OpenCode Go, Anthropic, OpenAI, xAI, Google, OpenRouter, Ollama, LM Studio, or your own OpenAI-compatible address), enter its key if it needs one, and choose a model.
3. Turn the Assistant on there. It is off until you do.
4. Window > Assistant opens it.

Keys are kept in your system's password store and sent only to their own provider. With Ollama or LM Studio the model runs on your own computer.

## The agent dock

The dock opens on the right or at the bottom of the window (View > Terminal, Ctrl or Cmd+`). Its tabs:

- **Terminal:** a shell in a tab (View > New Terminal for another).
- **Claude Code, Codex, OpenCode, Grok Build, Cursor, Antigravity:** each runs that program from your computer, already connected to FormRig's tools (View > Claude Code is Ctrl or Cmd+Shift+`).
- **Ollama:** runs the model chosen for Ollama in Providers.
- **Assistant:** as above.

If a program is not installed, its tab shows the install line and an Install button that runs the maker's official installer in a dock tab, with the command shown. The palette's Install Claude Code, Install Codex, Install Cursor, Install Antigravity, Install Grok Build, Install OpenCode and Install Ollama do the same.

## Outside agents

An agent you start yourself (Claude Code, Codex, OpenCode, Grok Build, Cursor or Antigravity) can use FormRig as an MCP server. Preferences > Plugins > Outside Agents holds the Allow outside agents switch. Setting a client up is one command in a terminal, run from the FormRig folder or the folder of your own project:

```bash
./formrig agents install
```

With the installed desktop app, point the agent at the `formrig-engine` program with the argument `mcp`; [MCP](MCP) shows the exact entry for each client. The `formrig-rigging` skill teaches an agent to rig a character end to end.

## On Android

The Assistant and Ollama (by its address) work in the Android app. Claude Code, Codex, OpenCode and Grok Build run in Termux, started from the dock's Termux tab; see [Manual: Android and touch](Manual-Android-and-Touch).

## Related

[User manual](User-Manual) · [Agents and MCP](Agents-and-MCP) · [MCP](MCP)
