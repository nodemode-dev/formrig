# FormRig GoF for Unreal Engine

A Python script for the Unreal Editor that imports what FormRig sends to Unreal with GoF.

## Install

1. In the Unreal project, turn on the Python Editor Script Plugin (Edit > Plugins).
2. Copy `Content/Python` from here into the project's `Content/Python` (if the project already has an `init_unreal.py`, add its two lines to that file instead of replacing it).
3. Restart the editor: `init_unreal.py` starts the receiver, and the Output Log says which folder it watches.

The folder is `FORMRIG_GOF` when that is set, otherwise `Formrig/GoF` in the home folder.

## Use

In FormRig, send to Unreal (File > Send to... > Unreal). FormRig writes an FBX through the Unreal Mannequin export profile (Z up, centimetres, UE5 joint names) and records it in `gof.json` with `skin`, `joints` and `profile`. Within a second the FBX is imported into `/Game/GoF` under the file's name; sending again re-imports it over the same asset. `formrig_gof.check()` in the Python console imports by hand, and `formrig_gof.stop()` stops watching.

## Send edits back

Select the skeletal mesh in the Content Browser and run `import formrig_gof; formrig_gof.send_back()` in the Python console (or `formrig_gof.send_back('/Game/GoF/Name')`; Tools > FormRig: Send Edits Back is added when `formrig_gof.add_menu()` works in your engine version). The script exports a GLB through `unreal.GLTFExporter.export_to_gltf` with skin weights and morph targets on and the default 0.01 scale (so FormRig receives metres), writes FormRig's send-record id into the GLB, and puts it with a `.frgreturn` manifest and a `gof.json` entry in the `Return` folder (FormRig's own `Return` folder when FormRig is running, found through `engine.json` in its data folder; `FORMRIG_DATA_DIR` moves that lookup). `send_back(fbx=True)` uses the FBX exporter instead, which is also the fallback when the glTF exporter writes nothing; that file is in centimetres and carries no id, and FormRig fits the scale and matches joints by name and position. FormRig finds the return within a second, reports what changed and applies it on request. Set `FORMRIG_APP` to the FormRig executable to have the script start it when it is closed.

## Status

Not run inside the Unreal Editor: written against Epic's Python API reference (AssetImportTask, AssetToolsHelpers.get_asset_tools, AssetTools.import_asset_tasks, register_slate_post_tick_callback, log, GLTFExporter.export_to_gltf, GLTFExportOptions, AssetExportTask, Exporter.run_asset_export_task, FbxExportOption), modelled on formsculpt's own receiver. The return code compiles with `python -m py_compile` and ran against a stand-in `unreal` module whose exporter wrote a simulated Unreal GLB. `EditorAssetLibrary.load_asset`, `EditorUtilityLibrary.get_selected_assets` and the ToolMenus calls are not in the pages read for the research and are untested.

After importing, check the bind pose, the scale and the up axis first.

## License

Apache-2.0.
