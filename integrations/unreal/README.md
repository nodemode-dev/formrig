# FormRig GoF for Unreal Engine

A Python script for the Unreal Editor that imports what FormRig sends to Unreal with GoF.

## Install

1. In the Unreal project, turn on the Python Editor Script Plugin (Edit > Plugins).
2. Copy `Content/Python` from here into the project's `Content/Python` (if the project already has an `init_unreal.py`, add its two lines to that file instead of replacing it).
3. Restart the editor: `init_unreal.py` starts the receiver, and the Output Log says which folder it watches.

The folder is `FORMRIG_GOF` when that is set, otherwise `Formrig/GoF` in the home folder.

## Use

In FormRig, send to Unreal (File > Send to... > Unreal). FormRig writes an FBX through the Unreal Mannequin export profile (Z up, centimetres, UE5 joint names) and records it in `gof.json` with `skin`, `joints` and `profile`. Within a second the FBX is imported into `/Game/GoF` under the file's name; sending again re-imports it over the same asset. `formrig_gof.check()` in the Python console imports by hand, and `formrig_gof.stop()` stops watching.

## Status

Not run inside the Unreal Editor: written against Epic's Python API reference (AssetImportTask, AssetToolsHelpers.get_asset_tools, AssetTools.import_asset_tasks, register_slate_post_tick_callback, log), modelled on formsculpt's own receiver. Edits made in Unreal do not come back.

## License

Apache-2.0.
