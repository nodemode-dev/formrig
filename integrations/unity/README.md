# FormRig GoF for Unity

An editor script that imports what FormRig sends to Unity with GoF.

## Install

Copy `Editor/FormRigGoF.cs` into an `Editor` folder of the Unity project (`Assets/Editor` works). Unity compiles it and it starts watching.

## Use

In FormRig, send to Unity (File > Send to... > Unity). FormRig writes an FBX through the Unity Humanoid export profile into `Formrig/GoF` (or `<data dir>/GoF`) and records it in `gof.json` with `skin`, `joints` and `profile`. Within a second the FBX is copied into `Assets/GoF` and imported with its skeleton and skin; sending again re-imports it. The Tools > FormRig menu has Import from GoF, Watch GoF and Set GoF Folder; the folder is the one set there, then `FORMRIG_GOF`, then `Formrig/GoF` in the home folder.

## Status

Not run inside Unity: written against the Unity Scripting Reference (InitializeOnLoad, EditorApplication.update, EditorPrefs, JsonUtility.FromJson, Application.dataPath, AssetDatabase.ImportAsset, MenuItem, Menu.SetChecked, EditorUtility.OpenFolderPanel), modelled on formsculpt's own receiver. Edits made in Unity do not come back.

## License

Apache-2.0.
