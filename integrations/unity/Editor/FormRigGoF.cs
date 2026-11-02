// SPDX-License-Identifier: Apache-2.0
// FormRig GoF receiver for the Unity Editor.
//
// Watches FormRig's GoF folder and brings what FormRig sends to Unity (Send to Unity, which writes an FBX through
// the Unity Humanoid export profile) into Assets/GoF, re-importing when the same rig is sent again. Entries for any
// app in a format Unity reads (fbx, obj) are brought in too. gof.json carries skin, joints and profile for each
// entry; a rigged FBX imports with its skeleton and skin, and the Rig tab can then be set to Humanoid.
//
// Put this file in any Editor folder of the project (Assets/Editor works). Tools > FormRig has Import from GoF,
// Watch GoF and Set GoF Folder.

using System;
using System.IO;
using UnityEditor;
using UnityEngine;

[InitializeOnLoad]
public static class FormRigGoF
{
    const string FolderKey = "formrig.gof.folder";
    const string WatchKey = "formrig.gof.watch";
    const string SentKey = "formrig.gof.sent.";
    const string WatchMenu = "Tools/FormRig/Watch GoF";

#pragma warning disable 0649
    [Serializable]
    class Entry
    {
        public string file;
        public string format;
        public string target;
        public long sent;
        public bool skin;
        public int joints;
        public string profile;
    }

    [Serializable]
    class Manifest
    {
        public Entry[] objects;
    }
#pragma warning restore 0649

    static double next;
    static DateTime stamp;

    static FormRigGoF()
    {
        EditorApplication.update += Tick;
    }

    /// The GoF folder: the one set here, then FORMRIG_GOF, otherwise Formrig/GoF in the home folder (FormRig's data folder).
    public static string Folder
    {
        get
        {
            string set = EditorPrefs.GetString(FolderKey, "");
            if (!string.IsNullOrEmpty(set)) return set;
            string env = Environment.GetEnvironmentVariable("FORMRIG_GOF");
            if (!string.IsNullOrEmpty(env)) return env;
            string home = Environment.GetFolderPath(Environment.SpecialFolder.UserProfile);
            return Path.Combine(home, "Formrig", "GoF");
        }
    }

    static bool Watching => EditorPrefs.GetBool(WatchKey, true);

    [MenuItem("Tools/FormRig/Import from GoF")]
    public static void ImportNow()
    {
        int done = Check();
        Debug.Log(done > 0 ? $"FormRig GoF: imported {done}" : "FormRig GoF: nothing new");
    }

    [MenuItem(WatchMenu)]
    static void ToggleWatch()
    {
        EditorPrefs.SetBool(WatchKey, !Watching);
        Menu.SetChecked(WatchMenu, Watching);
    }

    [MenuItem("Tools/FormRig/Set GoF Folder")]
    static void SetFolder()
    {
        string chosen = EditorUtility.OpenFolderPanel("FormRig GoF folder", Folder, "");
        if (!string.IsNullOrEmpty(chosen)) EditorPrefs.SetString(FolderKey, chosen);
    }

    static void Tick()
    {
        if (EditorApplication.timeSinceStartup < next) return;
        next = EditorApplication.timeSinceStartup + 1.0;
        Menu.SetChecked(WatchMenu, Watching);
        if (!Watching) return;
        string manifest = Path.Combine(Folder, "gof.json");
        if (!File.Exists(manifest)) return;
        DateTime written = File.GetLastWriteTimeUtc(manifest);
        if (written == stamp) return;
        stamp = written;
        Check();
    }

    /// Imports every entry for Unity (or any app) in a format Unity reads that is new or sent again. Returns how many.
    public static int Check()
    {
        string folder = Folder;
        string manifestPath = Path.Combine(folder, "gof.json");
        if (!File.Exists(manifestPath)) return 0;
        Manifest manifest = JsonUtility.FromJson<Manifest>(File.ReadAllText(manifestPath));
        if (manifest == null || manifest.objects == null) return 0;
        string into = Path.Combine(Application.dataPath, "GoF");
        int done = 0;
        foreach (Entry entry in manifest.objects)
        {
            if (entry.target != "unity" && entry.target != "any") continue;
            if (entry.format != "fbx" && entry.format != "obj") continue;
            string key = SentKey + entry.file;
            if (EditorPrefs.GetString(key, "") == entry.sent.ToString()) continue;
            string source = Path.Combine(folder, entry.file);
            if (!File.Exists(source))
            {
                Debug.LogWarning($"FormRig GoF: {entry.file} is listed but not in {folder}");
                continue;
            }
            Directory.CreateDirectory(into);
            File.Copy(source, Path.Combine(into, entry.file), true);
            AssetDatabase.ImportAsset("Assets/GoF/" + entry.file, ImportAssetOptions.ForceUpdate);
            EditorPrefs.SetString(key, entry.sent.ToString());
            string rig = entry.skin ? $", skinned, {entry.joints} joints" : "";
            Debug.Log($"FormRig GoF: imported {entry.file}{rig}");
            done++;
        }
        return done;
    }
}
