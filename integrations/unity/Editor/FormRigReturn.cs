// SPDX-License-Identifier: Apache-2.0
// FormRig return path for the Unity Editor.
//
// Tools > FormRig > Send Edits Back writes the selected character (its SkinnedMeshRenderers) as a GLB with FormRig's
// send-record id and puts it, with a .frgreturn manifest and a gof.json entry, in the Return folder of FormRig's GoF
// folder. A running FormRig finds it within a second and shows what changed (weights per vertex row by joint, joints,
// shapes); Apply there writes the edited rows into the open document as one undo step.
//
// The GLB is written here, with no package: positions, normals and bone matrices are mirrored on X (Unity is left
// handed, glTF right handed, both face +Z), triangle winding is reversed, V is flipped, bone weights come from
// Mesh.GetAllBoneWeights as float32 in up to two sets of four, bind matrices come from Mesh.bindposes unchanged apart
// from the mirror, and each shape contributes its last frame (earlier frames are listed as in-betweens).

using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Net;
using System.Text;
using UnityEditor;
using UnityEngine;

public static class FormRigReturn
{
    const string AppKey = "formrig.app";
    static readonly CultureInfo Inv = CultureInfo.InvariantCulture;
    static readonly double[] Flip = { -1, 1, 1, 1 };

#pragma warning disable 0649
    [Serializable]
    class Record
    {
        public long id;
        public string doc;
        public string[] joint_names;
    }

    [Serializable]
    class Entry
    {
        public long id;
        public string file;
        public string target;
        public string doc;
        public string record;
        public long sent;
    }

    [Serializable]
    class Sent
    {
        public Entry[] objects;
    }

    [Serializable]
    class Back
    {
        public long id;
        public string file;
        public string format;
        public string target;
        public bool returns;
        public long send;
        public string doc;
        public string manifest;
        public long sent;
        public bool skin;
        public int joints;
        public string app;
    }

    [Serializable]
    class BackList
    {
        public int gof;
        public string app;
        public string up_axis;
        public List<Back> objects;
    }

    [Serializable]
    class Notice
    {
        public int frgreturn;
        public string app;
        public long send;
        public string doc;
        public string file;
        public string format;
        public long sent;
        public string[] notes;
    }

    [Serializable]
    class Running
    {
        public int port;
        public string @return;
        public string data;
    }
#pragma warning restore 0649

    [MenuItem("Tools/FormRig/Send Edits Back")]
    static void SendBack()
    {
        GameObject root = Selection.activeGameObject;
        if (root == null)
        {
            EditorUtility.DisplayDialog("FormRig", "Select the character in the Hierarchy or the model in the Project window first.", "OK");
            return;
        }
        try
        {
            string manifest = Export(root);
            Debug.Log("FormRig return: wrote " + manifest);
        }
        catch (Exception e)
        {
            Debug.LogError("FormRig return failed: " + e.Message);
        }
    }

    [MenuItem("Tools/FormRig/Send Edits Back", true)]
    static bool CanSendBack()
    {
        GameObject root = Selection.activeGameObject;
        return root != null && root.GetComponentInChildren<SkinnedMeshRenderer>(true) != null;
    }

    [MenuItem("Tools/FormRig/Set FormRig App")]
    static void SetApp()
    {
        string chosen = EditorUtility.OpenFilePanel("FormRig application", "", "");
        if (!string.IsNullOrEmpty(chosen)) EditorPrefs.SetString(AppKey, chosen);
    }

    static string DataDir()
    {
        string env = Environment.GetEnvironmentVariable("FORMRIG_DATA_DIR");
        if (!string.IsNullOrEmpty(env)) return env;
        return Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.UserProfile), "Formrig");
    }

    static Running Engine()
    {
        string path = Path.Combine(DataDir(), "engine.json");
        if (!File.Exists(path)) return null;
        try
        {
            return JsonUtility.FromJson<Running>(File.ReadAllText(path));
        }
        catch (Exception)
        {
            return null;
        }
    }

    static Entry FindEntry(GameObject root)
    {
        string manifestPath = Path.Combine(FormRigGoF.Folder, "gof.json");
        if (!File.Exists(manifestPath)) return null;
        Sent sent = JsonUtility.FromJson<Sent>(File.ReadAllText(manifestPath));
        if (sent == null || sent.objects == null) return null;
        string stem = root.name;
        UnityEngine.Object source = PrefabUtility.GetCorrespondingObjectFromSource(root);
        string asset = AssetDatabase.GetAssetPath(source != null ? source : root);
        if (!string.IsNullOrEmpty(asset)) stem = Path.GetFileNameWithoutExtension(asset);
        Entry best = null;
        foreach (Entry entry in sent.objects)
        {
            if (entry.target != "unity" && entry.target != "any") continue;
            bool named = Path.GetFileNameWithoutExtension(entry.file) == stem;
            if (named && (best == null || entry.sent >= best.sent)) best = entry;
        }
        if (best != null) return best;
        foreach (Entry entry in sent.objects)
            if (entry.target == "unity" && (best == null || entry.sent >= best.sent)) best = entry;
        return best;
    }

    static double[] Matrix(Matrix4x4 m)
    {
        double[] a = new double[16];
        for (int r = 0; r < 4; r++)
            for (int c = 0; c < 4; c++)
                a[r * 4 + c] = m[r, c];
        return a;
    }

    static double[] Mul(double[] a, double[] b)
    {
        double[] o = new double[16];
        for (int r = 0; r < 4; r++)
            for (int c = 0; c < 4; c++)
            {
                double s = 0;
                for (int k = 0; k < 4; k++) s += a[r * 4 + k] * b[k * 4 + c];
                o[r * 4 + c] = s;
            }
        return o;
    }

    static double[] Invert(double[] m)
    {
        double[] a = (double[])m.Clone();
        double[] inv = new double[16];
        for (int i = 0; i < 4; i++) inv[i * 5] = 1;
        for (int col = 0; col < 4; col++)
        {
            int pivot = col;
            for (int r = col + 1; r < 4; r++)
                if (Math.Abs(a[r * 4 + col]) > Math.Abs(a[pivot * 4 + col])) pivot = r;
            if (Math.Abs(a[pivot * 4 + col]) < 1e-14) throw new InvalidOperationException("a bind pose matrix cannot be inverted");
            if (pivot != col)
                for (int c = 0; c < 4; c++)
                {
                    double t = a[col * 4 + c]; a[col * 4 + c] = a[pivot * 4 + c]; a[pivot * 4 + c] = t;
                    t = inv[col * 4 + c]; inv[col * 4 + c] = inv[pivot * 4 + c]; inv[pivot * 4 + c] = t;
                }
            double d = a[col * 4 + col];
            for (int c = 0; c < 4; c++) { a[col * 4 + c] /= d; inv[col * 4 + c] /= d; }
            for (int r = 0; r < 4; r++)
            {
                if (r == col) continue;
                double f = a[r * 4 + col];
                if (f == 0) continue;
                for (int c = 0; c < 4; c++) { a[r * 4 + c] -= f * a[col * 4 + c]; inv[r * 4 + c] -= f * inv[col * 4 + c]; }
            }
        }
        return inv;
    }

    static double[] Mirror(double[] m)
    {
        double[] o = new double[16];
        for (int r = 0; r < 4; r++)
            for (int c = 0; c < 4; c++)
                o[r * 4 + c] = m[r * 4 + c] * Flip[r] * Flip[c];
        return o;
    }

    static string Num(double v)
    {
        return v.ToString("R", Inv);
    }

    static string ColumnMajor(double[] m)
    {
        StringBuilder sb = new StringBuilder("[");
        for (int c = 0; c < 4; c++)
            for (int r = 0; r < 4; r++)
            {
                if (c + r > 0) sb.Append(',');
                sb.Append(Num(m[r * 4 + c]));
            }
        return sb.Append(']').ToString();
    }

    static string Quote(string s)
    {
        StringBuilder sb = new StringBuilder("\"");
        foreach (char ch in s)
        {
            if (ch == '"' || ch == '\\') sb.Append('\\').Append(ch);
            else if (ch < ' ') sb.Append("\\u").Append(((int)ch).ToString("x4"));
            else sb.Append(ch);
        }
        return sb.Append('"').ToString();
    }

    class Pack
    {
        public MemoryStream Bin = new MemoryStream();
        public List<string> Views = new List<string>();
        public List<string> Accessors = new List<string>();

        public int Add(byte[] data, int component, string type, int count, bool vertex, string bounds)
        {
            while (Bin.Length % 4 != 0) Bin.WriteByte(0);
            long offset = Bin.Length;
            Bin.Write(data, 0, data.Length);
            Views.Add("{\"buffer\":0,\"byteOffset\":" + offset + ",\"byteLength\":" + data.Length + (vertex ? ",\"target\":34962" : "") + "}");
            Accessors.Add("{\"bufferView\":" + (Views.Count - 1) + ",\"componentType\":" + component + ",\"count\":" + count + ",\"type\":\"" + type + "\"" + (bounds ?? "") + "}");
            return Accessors.Count - 1;
        }

        public int Floats(float[] values, string type, int count, bool vertex, string bounds)
        {
            byte[] bytes = new byte[values.Length * 4];
            Buffer.BlockCopy(values, 0, bytes, 0, bytes.Length);
            return Add(bytes, 5126, type, count, vertex, bounds);
        }
    }

    static string Bounds(float[] xyz)
    {
        float[] lo = { float.MaxValue, float.MaxValue, float.MaxValue };
        float[] hi = { float.MinValue, float.MinValue, float.MinValue };
        for (int i = 0; i < xyz.Length; i++)
        {
            lo[i % 3] = Math.Min(lo[i % 3], xyz[i]);
            hi[i % 3] = Math.Max(hi[i % 3], xyz[i]);
        }
        if (xyz.Length == 0) return "";
        return ",\"min\":[" + Num(lo[0]) + "," + Num(lo[1]) + "," + Num(lo[2]) + "],\"max\":[" + Num(hi[0]) + "," + Num(hi[1]) + "," + Num(hi[2]) + "]";
    }

    static int Descending(KeyValuePair<int, float> a, KeyValuePair<int, float> b)
    {
        int c = b.Value.CompareTo(a.Value);
        return c != 0 ? c : a.Key.CompareTo(b.Key);
    }

    /// Writes the GLB, its .frgreturn manifest and the gof.json entry for the skinned meshes under root; returns the manifest path.
    public static string Export(GameObject root)
    {
        SkinnedMeshRenderer[] renderers = root.GetComponentsInChildren<SkinnedMeshRenderer>(true);
        if (renderers.Length == 0) throw new InvalidOperationException("there is no SkinnedMeshRenderer under " + root.name);
        Entry entry = FindEntry(root);
        Record record = null;
        if (entry != null && !string.IsNullOrEmpty(entry.record))
        {
            string recordPath = Path.Combine(FormRigGoF.Folder, entry.record);
            if (File.Exists(recordPath)) record = JsonUtility.FromJson<Record>(File.ReadAllText(recordPath));
        }

        List<Transform> joints = new List<Transform>();
        List<double[]> bind = new List<double[]>();
        Dictionary<Transform, int> index = new Dictionary<Transform, int>();
        int[][] maps = new int[renderers.Length][];
        for (int r = 0; r < renderers.Length; r++)
        {
            Transform[] bones = renderers[r].bones;
            Matrix4x4[] poses = renderers[r].sharedMesh.bindposes;
            maps[r] = new int[bones.Length];
            for (int b = 0; b < bones.Length; b++)
            {
                Transform t = bones[b];
                if (t == null || b >= poses.Length) { maps[r][b] = -1; continue; }
                int j;
                if (!index.TryGetValue(t, out j))
                {
                    j = joints.Count;
                    joints.Add(t);
                    bind.Add(Matrix(poses[b]));
                    index[t] = j;
                }
                maps[r][b] = j;
            }
        }
        if (joints.Count == 0) throw new InvalidOperationException(root.name + " has no bones");

        double[][] world = new double[joints.Count][];
        for (int j = 0; j < joints.Count; j++) world[j] = Mirror(Invert(bind[j]));
        StringBuilder nodes = new StringBuilder();
        List<int> sceneRoots = new List<int>();
        for (int j = 0; j < joints.Count; j++)
        {
            int parent = -1;
            for (Transform p = joints[j].parent; p != null && parent < 0; p = p.parent)
            {
                int found;
                if (index.TryGetValue(p, out found)) parent = found;
            }
            double[] local = parent < 0 ? world[j] : Mul(Invert(world[parent]), world[j]);
            if (parent < 0) sceneRoots.Add(j);
            List<string> kids = new List<string>();
            for (int k = 0; k < joints.Count; k++)
            {
                if (k == j) continue;
                for (Transform p = joints[k].parent; p != null; p = p.parent)
                {
                    int found;
                    if (index.TryGetValue(p, out found)) { if (found == j) kids.Add(k.ToString(Inv)); break; }
                }
            }
            int jid = record != null && record.joint_names != null ? Array.IndexOf(record.joint_names, joints[j].name) : -1;
            if (j > 0) nodes.Append(',');
            nodes.Append("{\"name\":" + Quote(joints[j].name) + ",\"matrix\":" + ColumnMajor(local));
            if (kids.Count > 0) nodes.Append(",\"children\":[" + string.Join(",", kids.ToArray()) + "]");
            if (jid >= 0) nodes.Append(",\"extras\":{\"formrig\":{\"jid\":" + jid + "}}");
            nodes.Append('}');
        }

        Pack pack = new Pack();
        StringBuilder meshes = new StringBuilder();
        List<string> inbetweens = new List<string>();
        for (int r = 0; r < renderers.Length; r++)
        {
            Mesh mesh = renderers[r].sharedMesh;
            int n = mesh.vertexCount;
            Vector3[] v = mesh.vertices;
            Vector3[] nr = mesh.normals;
            Vector2[] uv = mesh.uv;
            int[] tri = mesh.triangles;
            float[] pos = new float[n * 3];
            float[] nrm = new float[nr.Length == n ? n * 3 : 0];
            float[] tex = new float[uv.Length == n ? n * 2 : 0];
            for (int i = 0; i < n; i++)
            {
                pos[i * 3] = -v[i].x; pos[i * 3 + 1] = v[i].y; pos[i * 3 + 2] = v[i].z;
                if (nrm.Length > 0) { nrm[i * 3] = -nr[i].x; nrm[i * 3 + 1] = nr[i].y; nrm[i * 3 + 2] = nr[i].z; }
                if (tex.Length > 0) { tex[i * 2] = uv[i].x; tex[i * 2 + 1] = 1f - uv[i].y; }
            }
            uint[] idx = new uint[tri.Length];
            for (int i = 0; i + 2 < tri.Length; i += 3) { idx[i] = (uint)tri[i]; idx[i + 1] = (uint)tri[i + 2]; idx[i + 2] = (uint)tri[i + 1]; }

            Unity.Collections.NativeArray<byte> per = mesh.GetBonesPerVertex();
            Unity.Collections.NativeArray<BoneWeight1> all = mesh.GetAllBoneWeights();
            if (per.Length != n) throw new InvalidOperationException(renderers[r].name + " has no bone weights");
            ushort[] jointData = new ushort[n * 8];
            float[] weightData = new float[n * 8];
            bool second = false;
            int at = 0;
            for (int i = 0; i < n; i++)
            {
                List<KeyValuePair<int, float>> row = new List<KeyValuePair<int, float>>();
                for (int q = 0; q < per[i]; q++)
                {
                    BoneWeight1 bw = all[at + q];
                    int j = bw.boneIndex >= 0 && bw.boneIndex < maps[r].Length ? maps[r][bw.boneIndex] : -1;
                    if (j < 0 || bw.weight <= 0f) continue;
                    int slot = row.FindIndex(delegate (KeyValuePair<int, float> e) { return e.Key == j; });
                    if (slot >= 0) row[slot] = new KeyValuePair<int, float>(j, row[slot].Value + bw.weight);
                    else row.Add(new KeyValuePair<int, float>(j, bw.weight));
                }
                at += per[i];
                row.Sort(Descending);
                if (row.Count > 8) row.RemoveRange(8, row.Count - 8);
                float total = 0f;
                foreach (KeyValuePair<int, float> e in row) total += e.Value;
                for (int q = 0; q < row.Count; q++)
                {
                    jointData[i * 8 + q] = (ushort)row[q].Key;
                    weightData[i * 8 + q] = total > 0f ? row[q].Value / total : 0f;
                }
                if (row.Count > 4) second = true;
            }
            int sets = second ? 2 : 1;
            StringBuilder attrs = new StringBuilder();
            attrs.Append("\"POSITION\":" + pack.Floats(pos, "VEC3", n, true, Bounds(pos)));
            if (nrm.Length > 0) attrs.Append(",\"NORMAL\":" + pack.Floats(nrm, "VEC3", n, true, null));
            if (tex.Length > 0) attrs.Append(",\"TEXCOORD_0\":" + pack.Floats(tex, "VEC2", n, true, null));
            for (int s = 0; s < sets; s++)
            {
                ushort[] js = new ushort[n * 4];
                float[] ws = new float[n * 4];
                for (int i = 0; i < n; i++)
                    for (int q = 0; q < 4; q++) { js[i * 4 + q] = jointData[i * 8 + s * 4 + q]; ws[i * 4 + q] = weightData[i * 8 + s * 4 + q]; }
                byte[] jb = new byte[js.Length * 2];
                Buffer.BlockCopy(js, 0, jb, 0, jb.Length);
                attrs.Append(",\"JOINTS_" + s + "\":" + pack.Add(jb, 5123, "VEC4", n, true, null));
                attrs.Append(",\"WEIGHTS_" + s + "\":" + pack.Floats(ws, "VEC4", n, true, null));
            }
            byte[] ib = new byte[idx.Length * 4];
            Buffer.BlockCopy(idx, 0, ib, 0, ib.Length);
            int indices = pack.Add(ib, 5125, "SCALAR", idx.Length, false, null);

            List<string> targets = new List<string>();
            List<string> names = new List<string>();
            for (int s = 0; s < mesh.blendShapeCount; s++)
            {
                string shape = mesh.GetBlendShapeName(s);
                int frames = mesh.GetBlendShapeFrameCount(s);
                if (frames > 1) inbetweens.Add(shape);
                Vector3[] dv = new Vector3[n];
                Vector3[] dn = new Vector3[n];
                Vector3[] dt = new Vector3[n];
                mesh.GetBlendShapeFrameVertices(s, frames - 1, dv, dn, dt);
                float[] delta = new float[n * 3];
                for (int i = 0; i < n; i++) { delta[i * 3] = -dv[i].x; delta[i * 3 + 1] = dv[i].y; delta[i * 3 + 2] = dv[i].z; }
                targets.Add("{\"POSITION\":" + pack.Floats(delta, "VEC3", n, true, Bounds(delta)) + "}");
                names.Add(Quote(shape));
            }
            if (r > 0) meshes.Append(',');
            meshes.Append("{\"name\":" + Quote(renderers[r].name) + ",\"primitives\":[{\"attributes\":{" + attrs + "},\"indices\":" + indices + ",\"mode\":4");
            if (targets.Count > 0) meshes.Append(",\"targets\":[" + string.Join(",", targets.ToArray()) + "]");
            meshes.Append("}]");
            if (names.Count > 0) meshes.Append(",\"extras\":{\"targetNames\":[" + string.Join(",", names.ToArray()) + "]}");
            meshes.Append('}');
        }

        float[] ibm = new float[joints.Count * 16];
        for (int j = 0; j < joints.Count; j++)
        {
            double[] m = Mirror(bind[j]);
            for (int c = 0; c < 4; c++)
                for (int r = 0; r < 4; r++)
                    ibm[j * 16 + c * 4 + r] = (float)m[r * 4 + c];
        }
        int ibmAccessor = pack.Floats(ibm, "MAT4", joints.Count, false, null);
        List<string> jointNodes = new List<string>();
        for (int j = 0; j < joints.Count; j++) jointNodes.Add(j.ToString(Inv));
        List<string> scene = new List<string>();
        foreach (int s in sceneRoots) scene.Add(s.ToString(Inv));
        for (int r = 0; r < renderers.Length; r++)
        {
            nodes.Append(",{\"name\":" + Quote(renderers[r].name) + ",\"mesh\":" + r + ",\"skin\":0}");
            scene.Add((joints.Count + r).ToString(Inv));
        }

        long sendId = entry != null ? entry.id : 0;
        string doc = entry != null && entry.doc != null ? entry.doc : "";
        List<string> between = new List<string>();
        foreach (string name in inbetweens) between.Add(Quote(name));
        string json = "{\"asset\":{\"version\":\"2.0\",\"generator\":\"FormRig Unity return\",\"extras\":{\"formrig\":{\"send\":" + sendId + ",\"doc\":" + Quote(doc) + ",\"engine\":\"unity\",\"joints\":" + joints.Count + ",\"inbetweens\":[" + string.Join(",", between.ToArray()) + "]}}}"
            + ",\"scene\":0,\"scenes\":[{\"nodes\":[" + string.Join(",", scene.ToArray()) + "]}]"
            + ",\"nodes\":[" + nodes + "]"
            + ",\"meshes\":[" + meshes + "]"
            + ",\"skins\":[{\"joints\":[" + string.Join(",", jointNodes.ToArray()) + "],\"inverseBindMatrices\":" + ibmAccessor + "}]"
            + ",\"accessors\":[" + string.Join(",", pack.Accessors.ToArray()) + "]"
            + ",\"bufferViews\":[" + string.Join(",", pack.Views.ToArray()) + "]"
            + ",\"buffers\":[{\"byteLength\":" + ((pack.Bin.Length + 3) / 4 * 4) + "}]}";

        Running running = Engine();
        string folder = running != null && !string.IsNullOrEmpty(running.@return) ? running.@return : Path.Combine(FormRigGoF.Folder, "Return");
        Directory.CreateDirectory(folder);
        string stem = entry != null ? Path.GetFileNameWithoutExtension(entry.file) : root.name;
        if (stem.EndsWith("_unity")) stem = stem.Substring(0, stem.Length - 6);
        string glb = stem + "_unity_return.glb";
        WriteGlb(Path.Combine(folder, glb), json, pack.Bin);
        long now = DateTimeOffset.UtcNow.ToUnixTimeSeconds();
        string manifestName = stem + "_unity_return.frgreturn";
        Notice notice = new Notice { frgreturn = 1, app = "unity", send = sendId, doc = doc, file = glb, format = "glb", sent = now, notes = inbetweens.Count > 0 ? new[] { inbetweens.Count + " shapes had in-between frames; only the last frame was written" } : new string[0] };
        string manifestPath = Path.Combine(folder, manifestName);
        RecordBack(folder, glb, manifestName, sendId, doc, now, joints.Count);
        WriteAtomic(manifestPath, JsonUtility.ToJson(notice, true));
        Hop(manifestPath, running);
        return manifestPath;
    }

    static void WriteGlb(string path, string json, MemoryStream bin)
    {
        byte[] j = Encoding.UTF8.GetBytes(json);
        int jpad = (4 - j.Length % 4) % 4;
        int bpad = (int)((4 - bin.Length % 4) % 4);
        int jlen = j.Length + jpad;
        int blen = (int)bin.Length + bpad;
        string temp = path + ".tmp";
        using (FileStream f = new FileStream(temp, FileMode.Create))
        using (BinaryWriter w = new BinaryWriter(f))
        {
            w.Write(0x46546C67u);
            w.Write(2u);
            w.Write((uint)(12 + 8 + jlen + 8 + blen));
            w.Write((uint)jlen);
            w.Write(0x4E4F534Au);
            w.Write(j);
            for (int i = 0; i < jpad; i++) w.Write((byte)0x20);
            w.Write((uint)blen);
            w.Write(0x004E4942u);
            w.Write(bin.ToArray());
            for (int i = 0; i < bpad; i++) w.Write((byte)0);
        }
        if (File.Exists(path)) File.Delete(path);
        File.Move(temp, path);
    }

    static void WriteAtomic(string path, string text)
    {
        string temp = path + ".tmp";
        File.WriteAllText(temp, text);
        if (File.Exists(path)) File.Delete(path);
        File.Move(temp, path);
    }

    static void RecordBack(string folder, string glb, string manifestName, long sendId, string doc, long now, int joints)
    {
        string path = Path.Combine(folder, "gof.json");
        BackList list = File.Exists(path) ? JsonUtility.FromJson<BackList>(File.ReadAllText(path)) : null;
        if (list == null) list = new BackList();
        if (list.objects == null) list.objects = new List<Back>();
        list.gof = 1;
        list.app = "unity";
        list.up_axis = "y";
        list.objects.RemoveAll(delegate (Back b) { return b.file == glb; });
        list.objects.Add(new Back { id = now % 100000000, file = glb, format = "glb", target = "formrig", returns = true, send = sendId, doc = doc, manifest = manifestName, sent = now, skin = true, joints = joints, app = "unity" });
        WriteAtomic(path, JsonUtility.ToJson(list, true));
    }

    static void Hop(string manifestPath, Running running)
    {
        if (running != null && running.port > 0)
        {
            try
            {
                HttpWebRequest request = (HttpWebRequest)WebRequest.Create("http://127.0.0.1:" + running.port + "/api/agent");
                request.Method = "POST";
                request.ContentType = "application/json";
                request.Timeout = 2000;
                byte[] body = Encoding.UTF8.GetBytes("{\"command\":\"apply_return\",\"path\":" + Quote(manifestPath) + ",\"apply\":false}");
                using (Stream s = request.GetRequestStream()) s.Write(body, 0, body.Length);
                using (request.GetResponse()) { }
                Debug.Log("FormRig return: FormRig is open and has the return");
            }
            catch (WebException)
            {
                Debug.Log("FormRig return: FormRig is open and will show the return in a moment (turn on Agent link in FormRig to hand it over at once)");
            }
            return;
        }
        string app = EditorPrefs.GetString(AppKey, "");
        if (!string.IsNullOrEmpty(app) && File.Exists(app))
        {
            System.Diagnostics.Process.Start(app, "\"" + manifestPath + "\"");
            return;
        }
        Debug.Log("FormRig return: FormRig is not open; open it and the return will be waiting (Tools > FormRig > Set FormRig App starts it for you)");
    }
}
