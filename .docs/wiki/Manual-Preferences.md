# Manual: Preferences

Edit > Preferences... (Ctrl or Cmd+,) opens Preferences. The rail on the left lists the sections; click one to jump to it, or click a section's heading to fold it. Edit > Preferences also opens a section directly. Preferences and the theme live in this window (or the app); projects, imports and engine files live in the data folder.

## General

- **Startup:** Show Home at start; Show Home when the last document closes.
- **Settings Storage:** the data folder's location (`FORMRIG_DATA_DIR` moves it; `~/Formrig` by default).
- **Reset:** Reset All Preferences... puts every preference and the theme back to how FormRig comes. Your projects are kept, and FormRig reloads.
- **About FormRig.**

## Interface

- **Theme:** Match system appearance, Light theme, Dark theme, and an accent colour. Right-click a theme to favorite it. Theme and accent are shared with the other NodeMode apps on this device.
- **Language and Text:** Language (English and 29 translations, including Simplified and Traditional Chinese, Japanese, Korean, Arabic and Hindi) and Interface text size. The window changes language at once.
- **Interface size:** the zoom of the whole window, also View > Zoom In, Zoom Out and Actual Size.
- **Motion and Notices:** Enable animations; Notice stays (seconds, 0 is automatic).

## Workspace

- **Viewport:** View style at start; Show the skeleton when a character opens.
- **Window:** Use the desktop's titlebar (Linux, next start). On Linux and Windows FormRig draws its own titlebar with the menus in it; on a Mac the menus are in the menu bar at the top of the screen.

## Performance

- **Graphics:** Use the graphics processor; Renderer; Antialiasing; Frame pacing.
- **Threads:** Worker threads (0 is automatic).

## Rigging Defaults

- **Skinning:** Default bind method; Maximum influences per vertex.
- **Hands:** Finger detail.
- **Export:** Default export profile.

## File Handling

- **Recent Files:** how many recent files are listed.
- **Opening:** Ask before replacing an open document.
- **Export:** Default export format.

## Plugins

- **Connected Apps:** characters sent from other Form apps arrive through the GoF folder; see [GoF](GoF).
- **Outside Agents:** Allow outside agents. Every command in the menus is also a tool for them; see [Manual: Assistant and agents](Manual-Assistant-and-Agents).
- **Keys and Models:** cloud rigging models need your own key; nothing is sent while Local only is on.
- **Updates:** FormPortal handles updates; FormRig does not check for them itself.

## AI Models

- **Local only:** while it is on, FormRig makes no outbound network call for models. Cloud rigging, model downloads and add-on installs are refused until you turn it off. See [Cloud and Local only](Cloud-and-Local-Only) and [AI models](AI-Models).

## Providers

- **Assistant and language model provider:** the providers the Assistant can use: OpenCode, OpenCode Go, Anthropic, OpenAI, xAI, Google, OpenRouter, Ollama, LM Studio, and any OpenAI-compatible provider you add with its address, key and model (typed, or picked from the provider's list). The switch that turns the Assistant on is here. Keys go to the system's password store, or, where there is none, to an encrypted file only you can read.

## Related

[User manual](User-Manual) · [Manual: Menus and commands](Manual-Menus-and-Commands)
