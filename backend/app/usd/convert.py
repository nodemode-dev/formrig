import bisect
import json
import math
import os
import shutil
import struct
import sys
import tempfile
from array import array

from pxr import Gf, Sdf, Tf, Usd, UsdGeom, UsdShade, UsdSkel, UsdUtils, Vt

CODES = {5120: "b", 5121: "B", 5122: "h", 5123: "H", 5125: "I", 5126: "f"}
COUNTS = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}
NORMALIZER = {5120: 127.0, 5121: 255.0, 5122: 32767.0, 5123: 65535.0}
EPSILON = 1e-9


class Gltf:
    def __init__(self, path):
        data = open(path, "rb").read()
        if data[:4] != b"glTF":
            raise ValueError("the input is not a GLB file")
        offset = 12
        self.json = None
        self.bin = b""
        while offset + 8 <= len(data):
            size, kind = struct.unpack_from("<II", data, offset)
            body = data[offset + 8 : offset + 8 + size]
            if kind == 0x4E4F534A:
                self.json = json.loads(body.decode("utf-8"))
            elif kind == 0x004E4942 and not self.bin:
                self.bin = body
            offset += 8 + size
        if self.json is None:
            raise ValueError("the GLB has no JSON chunk")

    def accessor(self, index):
        spec = self.json["accessors"][index]
        if "sparse" in spec:
            raise ValueError("sparse accessors are not supported")
        count = spec["count"]
        width = COUNTS[spec["type"]]
        code = CODES[spec["componentType"]]
        size = struct.calcsize("<" + code)
        if "bufferView" not in spec:
            return [0.0] * (count * width), width
        view = self.json["bufferViews"][spec["bufferView"]]
        start = view.get("byteOffset", 0) + spec.get("byteOffset", 0)
        stride = view.get("byteStride") or size * width
        if stride == size * width:
            values = array(code)
            values.frombytes(self.bin[start : start + count * width * size])
            if sys.byteorder == "big":
                values.byteswap()
            flat = values.tolist()
        else:
            flat = []
            for i in range(count):
                flat.extend(struct.unpack_from("<" + code * width, self.bin, start + i * stride))
        if spec.get("normalized") and spec["componentType"] in NORMALIZER:
            divisor = NORMALIZER[spec["componentType"]]
            flat = [max(v / divisor, -1.0) for v in flat]
        return flat, width


def identifier(name, fallback):
    text = Tf.MakeValidIdentifier(name) if name else ""
    return text if text and text != "_" else fallback


def unique(name, taken):
    out = name
    n = 1
    while out in taken:
        n += 1
        out = f"{name}_{n}"
    taken.add(out)
    return out


def trs_matrix(t, r, s):
    q = Gf.Quatd(r[3], r[0], r[1], r[2])
    length = q.GetLength()
    if length > 0:
        q = q / length
    scale = Gf.Matrix4d(1)
    scale.SetScale(Gf.Vec3d(*s))
    rotate = Gf.Matrix4d(1)
    rotate.SetRotate(q)
    move = Gf.Matrix4d(1)
    move.SetTranslate(Gf.Vec3d(*t))
    return scale * rotate * move


def node_local(node):
    if "matrix" in node:
        return Gf.Matrix4d(*node["matrix"])
    return trs_matrix(node.get("translation", (0, 0, 0)), node.get("rotation", (0, 0, 0, 1)), node.get("scale", (1, 1, 1)))


def slerp(a, b, s):
    dot = a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3]
    if dot < 0:
        b = (-b[0], -b[1], -b[2], -b[3])
        dot = -dot
    if dot > 0.9995:
        out = [a[i] + (b[i] - a[i]) * s for i in range(4)]
    else:
        theta = math.acos(min(1.0, dot))
        sin = math.sin(theta)
        wa = math.sin((1 - s) * theta) / sin
        wb = math.sin(s * theta) / sin
        out = [a[i] * wa + b[i] * wb for i in range(4)]
    length = math.sqrt(sum(v * v for v in out)) or 1.0
    return tuple(v / length for v in out)


class Channel:
    def __init__(self, times, values, width, step):
        self.times = times
        self.values = values
        self.width = width
        self.step = step

    def at(self, t, rotation):
        times = self.times
        w = self.width
        if t <= times[0]:
            i, j, s = 0, 0, 0.0
        elif t >= times[-1]:
            i = j = len(times) - 1
            s = 0.0
        else:
            j = bisect.bisect_right(times, t)
            i = j - 1
            span = times[j] - times[i]
            s = 0.0 if self.step or span <= EPSILON else (t - times[i]) / span
        a = tuple(self.values[i * w : i * w + w])
        if s == 0.0:
            return a
        b = tuple(self.values[j * w : j * w + w])
        if rotation:
            return slerp(a, b, s)
        return tuple(a[k] + (b[k] - a[k]) * s for k in range(w))


class Converter:
    def __init__(self, source, request):
        self.gltf = Gltf(source)
        self.js = self.gltf.json
        self.request = request
        self.warnings = []
        self.nodes = self.js.get("nodes", [])
        self.parent = {}
        for i, n in enumerate(self.nodes):
            for c in n.get("children", []):
                self.parent[c] = i
        self.locals = [node_local(n) for n in self.nodes]
        self.worlds = [None] * len(self.nodes)
        self.material_names = set()

    def world(self, i):
        if self.worlds[i] is None:
            p = self.parent.get(i)
            self.worlds[i] = self.locals[i] * (self.world(p) if p is not None else Gf.Matrix4d(1))
        return self.worlds[i]

    def run(self, target):
        js = self.js
        stage_path = target
        work = tempfile.mkdtemp(prefix="frg-usd-")
        extension = os.path.splitext(target)[1].lower()
        packed = extension == ".usdz"
        if packed:
            stage_path = os.path.join(work, "model.usdc")
        else:
            stage_path = os.path.join(work, "model" + extension)
        stage = Usd.Stage.CreateNew(stage_path)
        UsdGeom.SetStageUpAxis(stage, UsdGeom.Tokens.y)
        UsdGeom.SetStageMetersPerUnit(stage, 1.0)
        scenes = js.get("scenes", [])
        scene = scenes[js.get("scene", 0)] if scenes else {}
        name = identifier(self.request.get("name") or scene.get("name") or "Model", "Model")
        skins = js.get("skins", [])
        skin = skins[0] if skins else None
        root_path = Sdf.Path("/" + name)
        root = UsdSkel.Root.Define(stage, root_path) if skin else UsdGeom.Xform.Define(stage, root_path)
        stage.SetDefaultPrim(root.GetPrim())
        stage.GetRootLayer().customLayerData = {"generator": "FormRig " + str(self.request.get("version", ""))}
        self.stats = {"joints": 0, "meshes": 0, "vertices": 0, "influences": 0, "blendshapes": 0, "frames": 0, "fps": 0, "animation": None, "warnings": self.warnings}
        self.root_path = root_path
        self.materials = {}
        skeleton_path = None
        self.joint_info = None
        if skin:
            self.joint_info = self.build_skeleton(stage, skin, root_path)
            skeleton_path = self.joint_info["path"]
        self.build_meshes(stage, root_path, skeleton_path)
        if skin and js.get("animations"):
            self.build_animation(stage, root_path, skeleton_path)
        elif js.get("animations"):
            self.warnings.append("the document has animation but no skeleton, so the clip was not written")
        stage.GetRootLayer().Save()
        if packed:
            if not UsdUtils.CreateNewUsdzPackage(Sdf.AssetPath(stage_path), target):
                raise RuntimeError("the USDZ package could not be created")
        else:
            shutil.copyfile(stage_path, target)
        shutil.rmtree(work, ignore_errors=True)
        self.stats["bytes"] = os.path.getsize(target)
        return self.stats

    def build_skeleton(self, stage, skin, root_path):
        nodes = skin["joints"]
        count = len(nodes)
        index_of = {n: i for i, n in enumerate(nodes)}
        parent_joint = []
        pre = []
        for n in nodes:
            chain = Gf.Matrix4d(1)
            at = self.parent.get(n)
            while at is not None and at not in index_of:
                chain = chain * self.locals[at]
                at = self.parent.get(at)
            parent_joint.append(index_of.get(at) if at is not None else None)
            pre.append(chain)
        children = [[] for _ in range(count)]
        roots = []
        for i, p in enumerate(parent_joint):
            if p is None:
                roots.append(i)
            else:
                children[p].append(i)
        order = []
        stack = list(reversed(roots))
        while stack:
            i = stack.pop()
            order.append(i)
            stack.extend(reversed(children[i]))
        if len(order) != count:
            raise ValueError("the skeleton hierarchy has a cycle")
        new_of = {old: new for new, old in enumerate(order)}
        paths = [None] * count
        taken = {}
        for old in order:
            node = self.nodes[nodes[old]]
            base = identifier(node.get("name", ""), f"joint{old}")
            p = parent_joint[old]
            siblings = taken.setdefault(p, set())
            leaf = unique(base, siblings)
            paths[old] = leaf if p is None else paths[p] + "/" + leaf
        ibm = None
        if "inverseBindMatrices" in skin:
            flat, _ = self.gltf.accessor(skin["inverseBindMatrices"])
            ibm = [Gf.Matrix4d(*flat[i * 16 : i * 16 + 16]) for i in range(count)]
        bind = [m.GetInverse() for m in ibm] if ibm else [self.world(n) for n in nodes]
        rest = []
        for old in order:
            world = self.world(nodes[old])
            p = parent_joint[old]
            rest.append(world if p is None else world * self.world(nodes[p]).GetInverse())
        skeleton = UsdSkel.Skeleton.Define(stage, root_path.AppendChild("Skeleton"))
        skeleton.CreateJointsAttr(Vt.TokenArray([paths[old] for old in order]))
        skeleton.CreateBindTransformsAttr(Vt.Matrix4dArray([bind[old] for old in order]))
        skeleton.CreateRestTransformsAttr(Vt.Matrix4dArray(rest))
        names = Vt.StringArray([self.nodes[nodes[old]].get("name", "") for old in order])
        skeleton.GetPrim().CreateAttribute("formrig:jointNames", Sdf.ValueTypeNames.StringArray, custom=True).Set(names)
        skeleton.GetPrim().CreateAttribute("formrig:jointNodes", Sdf.ValueTypeNames.IntArray, custom=True).Set(Vt.IntArray([nodes[old] for old in order]))
        topology = UsdSkel.Topology([Sdf.Path(paths[old]) for old in order])
        valid, reason = topology.Validate()
        if not valid:
            raise ValueError("the skeleton topology is not valid: " + str(reason))
        self.stats["joints"] = count
        return {
            "path": skeleton.GetPath(),
            "prim": skeleton,
            "nodes": nodes,
            "order": order,
            "new_of": new_of,
            "paths": paths,
            "parent_joint": parent_joint,
            "pre": pre,
        }

    def material(self, stage, index):
        if index is None or index >= len(self.js.get("materials", [])):
            return None
        if index in self.materials:
            return self.materials[index]
        spec = self.js["materials"][index]
        scope = self.root_path.AppendChild("Looks")
        if not stage.GetPrimAtPath(scope):
            UsdGeom.Scope.Define(stage, scope)
        leaf = unique(identifier(spec.get("name", ""), f"Material{index}"), self.material_names)
        material = UsdShade.Material.Define(stage, scope.AppendChild(leaf))
        shader = UsdShade.Shader.Define(stage, material.GetPath().AppendChild("Surface"))
        shader.CreateIdAttr("UsdPreviewSurface")
        pbr = spec.get("pbrMetallicRoughness", {})
        color = pbr.get("baseColorFactor", [0.8, 0.8, 0.8, 1.0])
        shader.CreateInput("diffuseColor", Sdf.ValueTypeNames.Color3f).Set(Gf.Vec3f(color[0], color[1], color[2]))
        shader.CreateInput("opacity", Sdf.ValueTypeNames.Float).Set(float(color[3]))
        shader.CreateInput("metallic", Sdf.ValueTypeNames.Float).Set(float(pbr.get("metallicFactor", 0.0)))
        shader.CreateInput("roughness", Sdf.ValueTypeNames.Float).Set(float(pbr.get("roughnessFactor", 0.8)))
        material.CreateSurfaceOutput().ConnectToSource(shader.ConnectableAPI(), "surface")
        self.materials[index] = material
        return material

    def build_meshes(self, stage, root_path, skeleton_path):
        geom = root_path.AppendChild("Geom")
        UsdGeom.Scope.Define(stage, geom)
        taken = set()
        self.blend_names = []
        for ni, node in enumerate(self.nodes):
            if "mesh" not in node:
                continue
            mesh = self.js["meshes"][node["mesh"]]
            skinned = "skin" in node and self.joint_info is not None
            targets = mesh.get("extras", {}).get("targetNames", [])
            for pi, prim in enumerate(mesh["primitives"]):
                if prim.get("mode", 4) != 4:
                    self.warnings.append(f"mesh {mesh.get('name', node['mesh'])} has a primitive that is not a triangle list; it was skipped")
                    continue
                label = identifier(node.get("name") or mesh.get("name", ""), f"Mesh{ni}")
                if len(mesh["primitives"]) > 1:
                    label = f"{label}_{pi}"
                leaf = unique(label, taken)
                self.build_primitive(stage, geom.AppendChild(leaf), ni, prim, targets, skinned, skeleton_path)

    def build_primitive(self, stage, path, node_index, prim, target_names, skinned, skeleton_path):
        accessor = self.gltf.accessor
        attributes = prim["attributes"]
        flat, _ = accessor(attributes["POSITION"])
        points = [(flat[i], flat[i + 1], flat[i + 2]) for i in range(0, len(flat), 3)]
        count = len(points)
        if "indices" in prim:
            indices, _ = accessor(prim["indices"])
        else:
            indices = list(range(count))
        mesh = UsdGeom.Mesh.Define(stage, path)
        mesh.CreateSubdivisionSchemeAttr(UsdGeom.Tokens.none)
        mesh.CreatePointsAttr(Vt.Vec3fArray(points))
        mesh.CreateFaceVertexCountsAttr(Vt.IntArray([3] * (len(indices) // 3)))
        mesh.CreateFaceVertexIndicesAttr(Vt.IntArray(indices[: len(indices) // 3 * 3]))
        if count:
            lo = [min(p[k] for p in points) for k in range(3)]
            hi = [max(p[k] for p in points) for k in range(3)]
            mesh.CreateExtentAttr(Vt.Vec3fArray([tuple(lo), tuple(hi)]))
        if "NORMAL" in attributes:
            flat, _ = accessor(attributes["NORMAL"])
            mesh.CreateNormalsAttr(Vt.Vec3fArray([(flat[i], flat[i + 1], flat[i + 2]) for i in range(0, len(flat), 3)]))
            mesh.SetNormalsInterpolation(UsdGeom.Tokens.vertex)
        if "TEXCOORD_0" in attributes:
            flat, _ = accessor(attributes["TEXCOORD_0"])
            st = UsdGeom.PrimvarsAPI(mesh).CreatePrimvar("st", Sdf.ValueTypeNames.TexCoord2fArray, UsdGeom.Tokens.vertex)
            st.Set(Vt.Vec2fArray([(flat[i], 1.0 - flat[i + 1]) for i in range(0, len(flat), 2)]))
        material = self.material(stage, prim.get("material"))
        if material is not None:
            UsdShade.MaterialBindingAPI.Apply(mesh.GetPrim()).Bind(material)
        if not skinned:
            world = self.world(node_index)
            if world != Gf.Matrix4d(1):
                UsdGeom.Xformable(mesh).AddTransformOp().Set(world)
        self.stats["meshes"] += 1
        self.stats["vertices"] += count
        morphs = prim.get("targets", [])
        if not (skinned or morphs):
            return
        binding = UsdSkel.BindingAPI.Apply(mesh.GetPrim())
        if skeleton_path is not None:
            binding.CreateSkeletonRel().SetTargets([skeleton_path])
        if skinned:
            self.write_weights(binding, attributes, count)
            binding.CreateGeomBindTransformAttr(Gf.Matrix4d(1))
        if morphs:
            self.write_blendshapes(stage, mesh, binding, morphs, target_names, count)

    def write_weights(self, binding, attributes, count):
        new_of = self.joint_info["new_of"]
        sets = []
        k = 0
        while f"JOINTS_{k}" in attributes and f"WEIGHTS_{k}" in attributes:
            joints, _ = self.gltf.accessor(attributes[f"JOINTS_{k}"])
            weights, _ = self.gltf.accessor(attributes[f"WEIGHTS_{k}"])
            sets.append((joints, weights))
            k += 1
        rows = []
        width = 1
        loose = 0
        for v in range(count):
            row = []
            for joints, weights in sets:
                for c in range(4):
                    w = weights[v * 4 + c]
                    if w > 0.0:
                        row.append((new_of[int(joints[v * 4 + c])], w))
            if not row:
                row = [(0, 1.0)]
                loose += 1
            row.sort(key=lambda e: -e[1])
            rows.append(row)
            width = max(width, len(row))
        index_values = []
        weight_values = []
        for row in rows:
            total = sum(w for _, w in row)
            for j, w in row:
                index_values.append(j)
                weight_values.append(w / total if total > 0 else w)
            for _ in range(width - len(row)):
                index_values.append(0)
                weight_values.append(0.0)
        binding.CreateJointIndicesPrimvar(False, width).Set(Vt.IntArray(index_values))
        binding.CreateJointWeightsPrimvar(False, width).Set(Vt.FloatArray(weight_values))
        self.stats["influences"] = max(self.stats["influences"], width)
        if loose:
            self.warnings.append(f"{loose} vertex(es) had no weights and were bound to the first joint")

    def write_blendshapes(self, stage, mesh, binding, morphs, target_names, count):
        accessor = self.gltf.accessor
        names = []
        paths = []
        taken = set()
        for ti, target in enumerate(morphs):
            raw = target_names[ti] if ti < len(target_names) else f"target{ti}"
            leaf = unique(identifier(raw, f"target{ti}"), taken)
            shape = UsdSkel.BlendShape.Define(stage, mesh.GetPath().AppendChild(leaf))
            flat, _ = accessor(target["POSITION"]) if "POSITION" in target else ([0.0] * (count * 3), 3)
            nflat = accessor(target["NORMAL"])[0] if "NORMAL" in target else None
            kept = []
            for v in range(count):
                a = v * 3
                moved = abs(flat[a]) > EPSILON or abs(flat[a + 1]) > EPSILON or abs(flat[a + 2]) > EPSILON
                if not moved and nflat is not None:
                    moved = abs(nflat[a]) > EPSILON or abs(nflat[a + 1]) > EPSILON or abs(nflat[a + 2]) > EPSILON
                if moved:
                    kept.append(v)
            shape.CreateOffsetsAttr(Vt.Vec3fArray([(flat[v * 3], flat[v * 3 + 1], flat[v * 3 + 2]) for v in kept]))
            if nflat is not None:
                shape.CreateNormalOffsetsAttr(Vt.Vec3fArray([(nflat[v * 3], nflat[v * 3 + 1], nflat[v * 3 + 2]) for v in kept]))
            shape.CreatePointIndicesAttr(Vt.IntArray(kept))
            names.append(leaf)
            paths.append(shape.GetPath())
            if leaf not in self.blend_names:
                self.blend_names.append(leaf)
        binding.CreateBlendShapesAttr(Vt.TokenArray(names))
        binding.CreateBlendShapeTargetsRel().SetTargets(paths)
        self.stats["blendshapes"] += len(names)

    def build_animation(self, stage, root_path, skeleton_path):
        info = self.joint_info
        animation = self.js["animations"][0]
        samplers = animation["samplers"]
        node_channels = {}
        weight_channels = {}
        for ch in animation["channels"]:
            target = ch["target"]
            node = target.get("node")
            path = target.get("path")
            sampler = samplers[ch["sampler"]]
            times, _ = self.gltf.accessor(sampler["input"])
            values, width = self.gltf.accessor(sampler["output"])
            interpolation = sampler.get("interpolation", "LINEAR")
            if interpolation == "CUBICSPLINE":
                self.warnings.append("a cubic spline channel was read as linear")
                stride = width * 3
                values = [values[i * stride + width + c] for i in range(len(times)) for c in range(width)]
            if path == "weights":
                if not times:
                    continue
                per = len(values) // len(times)
                weight_channels[node] = Channel(times, values, per, interpolation == "STEP")
            elif path in ("translation", "rotation", "scale"):
                if times:
                    node_channels.setdefault(node, {})[path] = Channel(times, values, width, interpolation == "STEP")
        joint_set = set(info["nodes"])
        used = {n for n in node_channels if n in joint_set}
        dropped = [n for n in node_channels if n not in joint_set]
        if dropped:
            self.warnings.append(f"{len(dropped)} animated node(s) are not joints and were left out")
        stamps = set()
        for n in used:
            for c in node_channels[n].values():
                stamps.update(round(t, 6) for t in c.times)
        weight_nodes = [n for n in weight_channels if "mesh" in self.nodes[n]]
        for n in weight_nodes:
            stamps.update(round(t, 6) for t in weight_channels[n].times)
        times = sorted(stamps)
        if not times:
            self.warnings.append("the first clip has no joint or morph channels")
            return
        fps = float(self.request.get("fps") or 0.0)
        if fps <= 0:
            deltas = sorted(times[i + 1] - times[i] for i in range(len(times) - 1) if times[i + 1] > times[i])
            fps = round(1.0 / deltas[len(deltas) // 2]) if deltas else 30.0
        fps = max(1.0, fps)
        anim = UsdSkel.Animation.Define(stage, root_path.AppendChild("Animation"))
        order = info["order"]
        anim.CreateJointsAttr(Vt.TokenArray([info["paths"][old] for old in order]))
        blend_names = [n for n in self.blend_names]
        wire = []
        for n in weight_nodes:
            mesh = self.js["meshes"][self.nodes[n]["mesh"]]
            labels = mesh.get("extras", {}).get("targetNames", [])
            taken = set()
            wire.append((weight_channels[n], [unique(identifier(labels[i] if i < len(labels) else f"target{i}", f"target{i}"), taken) for i in range(weight_channels[n].width)]))
        if wire:
            anim.CreateBlendShapesAttr(Vt.TokenArray(blend_names))
        defaults = []
        for old in order:
            node = self.nodes[info["nodes"][old]]
            local = self.locals[info["nodes"][old]]
            if "matrix" in node:
                t, q, s = UsdSkel.DecomposeTransform(local)
                defaults.append(((t[0], t[1], t[2]), (q.GetImaginary()[0], q.GetImaginary()[1], q.GetImaginary()[2], q.GetReal()), (s[0], s[1], s[2])))
            else:
                defaults.append((tuple(node.get("translation", (0, 0, 0))), tuple(node.get("rotation", (0, 0, 0, 1))), tuple(node.get("scale", (1, 1, 1)))))
        identity = Gf.Matrix4d(1)
        translations = anim.CreateTranslationsAttr()
        rotations = anim.CreateRotationsAttr()
        scales = anim.CreateScalesAttr()
        weights_attr = anim.CreateBlendShapeWeightsAttr() if wire else None
        for t in times:
            tv, rv, sv = [], [], []
            for old in order:
                node_index = info["nodes"][old]
                base_t, base_r, base_s = defaults[len(tv)]
                chans = node_channels.get(node_index, {})
                tt = chans["translation"].at(t, False) if "translation" in chans else base_t
                rr = chans["rotation"].at(t, True) if "rotation" in chans else base_r
                ss = chans["scale"].at(t, False) if "scale" in chans else base_s
                pre = info["pre"][old]
                if pre != identity:
                    m = trs_matrix(tt, rr, ss) * pre
                    tr, q, sc = UsdSkel.DecomposeTransform(m)
                    tv.append(tr)
                    rv.append(q)
                    sv.append(sc)
                else:
                    length = math.sqrt(sum(c * c for c in rr)) or 1.0
                    tv.append(Gf.Vec3f(*tt))
                    rv.append(Gf.Quatf(rr[3] / length, rr[0] / length, rr[1] / length, rr[2] / length))
                    sv.append(Gf.Vec3h(*ss))
            code = t * fps
            code = float(round(code)) if abs(code - round(code)) < 0.02 else round(code, 6)
            translations.Set(Vt.Vec3fArray(tv), code)
            rotations.Set(Vt.QuatfArray(rv), code)
            scales.Set(Vt.Vec3hArray(sv), code)
            if weights_attr is not None:
                merged = {}
                for channel, labels in wire:
                    row = channel.at(t, False)
                    for label, value in zip(labels, row):
                        merged[label] = max(merged.get(label, value), value)
                weights_attr.Set(Vt.FloatArray([float(merged.get(n, 0.0)) for n in blend_names]), code)
        skeleton = UsdSkel.BindingAPI.Apply(info["prim"].GetPrim())
        skeleton.CreateAnimationSourceRel().SetTargets([anim.GetPath()])
        stage.SetStartTimeCode(round(times[0] * fps, 6))
        stage.SetEndTimeCode(float(round(times[-1] * fps)) if abs(times[-1] * fps - round(times[-1] * fps)) < 0.02 else round(times[-1] * fps, 6))
        stage.SetTimeCodesPerSecond(fps)
        stage.SetFramesPerSecond(fps)
        self.stats["frames"] = len(times)
        self.stats["fps"] = fps
        self.stats["animation"] = animation.get("name", "")


def main():
    request = json.load(open(sys.argv[1]))
    converter = Converter(request["input"], request)
    stats = converter.run(request["output"])
    with open(request["result"], "w") as handle:
        json.dump(stats, handle)


if __name__ == "__main__":
    main()
