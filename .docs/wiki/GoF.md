# GoF

GoF is the Form family's hand-off: a shared folder with the model as a GLB or FBX and a small `gof.json` that describes it. FormRig sends rigged characters out with their skeleton and skin, and receives models from formsculpt.

## Send

File, Send to..., or the Send to block in the Export tab. Targets:

| Target | File | How it is made |
| --- | --- | --- |
| formcraft, formfabric, formsurface, Blender, any app | GLB | the Blender export profile |
| Unity | FBX | the Unity profile |
| Unreal | FBX | the Unreal profile |

Files go to `<data>/GoF` as `<stem>_<target>.<ext>`, so targets never overwrite each other. `gof.json` follows formsculpt's shape (`gof`, `app`, `version`, `up_axis`, `mm_per_unit`, `objects`) plus `skin`, `joints`, `profile` and `up` for each entry. The profile's check runs first; a profile with error findings writes nothing and says why. The window shows which of formcraft, formfabric and formsurface are running (a green dot) by asking their local health route; Blender, Unity, Unreal and Any show no dot.

## Receive

The receive folder is `FORMSCULPT_GOF` when set, otherwise `~/Formsculpt/GoF`. Entries addressed to FormRig, or any GLB there, appear in the Received section on Home. Import opens the file in the current session through the normal unsaved changes prompt. A model is marked seen when imported, so a resend appears as new. A new arrival while FormRig is open raises a toast with Import.

## Unity and Unreal

`integrations/unity` is an editor script that watches the GoF folder and imports the FBX into `Assets/GoF` with its skeleton and skin. `integrations/unreal` is a Python script that imports into `/Game/GoF`. Each has its own README. Neither was run inside the real editor; they follow the vendors' API references and formsculpt's receivers. Edits made in Unity or Unreal do not come back.

## Agent link

Another app can push a file into an open FormRig with `POST /api/agent {"command":"load_rig","path":...}`. It is accepted when the request carries the window token, or when Agent link is on (a switch stored in `<data>/agent_link.json`). Only `load_rig` exists; a `.frig` opens as a project and anything else imports.

## Limits

- No skin data flows from other apps into FormRig except as a model with a skin.
- Hopping into an already running sister app after a send is not built.
- formcraft's FBX converter fails on a FormRig FBX that embeds an animation with morph tracks; turn off embedded animation for that target.
