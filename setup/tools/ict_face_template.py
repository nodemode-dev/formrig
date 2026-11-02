#!/usr/bin/env python3
"""Convert an ICT-FaceKit (Light, MIT) checkout into FormRig's ict_face.bin.

usage: ict_face_template.py <ictfk checkout> <output ict_face.bin>

Python 3 and numpy only. Output units are metres (ICT is centimetres), +Y up,
+Z forward, subject's left at +X. Layout (little endian):

  magic "ICTF", u32 version(1)
  u32 nverts, ntris, nparts, nlandmarks, npoints, nshapes
  f32 verts[nverts*3]
  u16 tris[ntris*3]
  u32 mirror[nverts]
  parts:      u8 len, name, u32 start, u32 end
  landmarks:  u8 len, name, u32 vertex
  points:     u8 len, name, f32 xyz
  shapes:     u8 len, name, u32 count, f32 scale, u16 idx[count], i16 q[count*3]
              delta = q * scale
"""
import collections
import json
import os
import struct
import sys

import numpy as np

KEEP = 24591
SCALE = 0.01
EPS = 2e-3

ARKIT = [
    "eyeBlinkLeft", "eyeLookDownLeft", "eyeLookInLeft", "eyeLookOutLeft", "eyeLookUpLeft",
    "eyeSquintLeft", "eyeWideLeft", "eyeBlinkRight", "eyeLookDownRight", "eyeLookInRight",
    "eyeLookOutRight", "eyeLookUpRight", "eyeSquintRight", "eyeWideRight", "jawForward",
    "jawLeft", "jawRight", "jawOpen", "mouthClose", "mouthFunnel", "mouthPucker", "mouthLeft",
    "mouthRight", "mouthSmileLeft", "mouthSmileRight", "mouthFrownLeft", "mouthFrownRight",
    "mouthDimpleLeft", "mouthDimpleRight", "mouthStretchLeft", "mouthStretchRight",
    "mouthRollLower", "mouthRollUpper", "mouthShrugLower", "mouthShrugUpper", "mouthPressLeft",
    "mouthPressRight", "mouthLowerDownLeft", "mouthLowerDownRight", "mouthUpperUpLeft",
    "mouthUpperUpRight", "browDownLeft", "browDownRight", "browInnerUp", "browOuterUpLeft",
    "browOuterUpRight", "cheekPuff", "cheekSquintLeft", "cheekSquintRight", "noseSneerLeft",
    "noseSneerRight", "tongueOut",
]

SUM_PAIRS = {"browInnerUp": ("browInnerUp_L", "browInnerUp_R"), "cheekPuff": ("cheekPuff_L", "cheekPuff_R")}

EXTENSIONS = {
    "ext_browInnerUpLeft": "browInnerUp_L",
    "ext_browInnerUpRight": "browInnerUp_R",
    "ext_cheekPuffLeft": "cheekPuff_L",
    "ext_cheekPuffRight": "cheekPuff_R",
    "ext_cheekRaiserLeft": "cheekRaiser_L",
    "ext_cheekRaiserRight": "cheekRaiser_R",
    "ext_pupilDilateLeft": "PupilDilate_L",
    "ext_pupilDilateRight": "PupilDilate_R",
}


def ict_name(arkit):
    if arkit in ("jawLeft", "jawRight", "mouthLeft", "mouthRight"):
        return arkit
    if arkit.endswith("Left"):
        return arkit[:-4] + "_L"
    if arkit.endswith("Right"):
        return arkit[:-5] + "_R"
    return arkit


def read_obj(path):
    verts, faces = [], []
    with open(path) as fh:
        for line in fh:
            if line.startswith("v "):
                verts.append([float(x) for x in line.split()[1:4]])
            elif line.startswith("f "):
                faces.append([int(t.split("/")[0]) - 1 for t in line.split()[1:]])
    return np.array(verts, dtype=np.float64), faces


def read_verts(path):
    return read_obj(path)[0]


def triangulate(faces):
    out = []
    for f in faces:
        out.append((f[0], f[1], f[2]))
        if len(f) == 4:
            out.append((f[0], f[2], f[3]))
    return np.array(out, dtype=np.int64)


def classify_gums(neutral, jaw, tris):
    a, b = 14062, 17039
    inside = np.all((tris >= a) & (tris < b), axis=1)
    t = tris[inside]
    nrm = np.cross(neutral[t[:, 1]] - neutral[t[:, 0]], neutral[t[:, 2]] - neutral[t[:, 0]])
    nrm /= np.linalg.norm(nrm, axis=1, keepdims=True) + 1e-12
    edges = collections.defaultdict(list)
    for k, (p, q, r) in enumerate(t):
        for e in ((p, q), (q, r), (r, p)):
            edges[(min(e), max(e))].append(k)
    adj = collections.defaultdict(list)
    for ts in edges.values():
        if len(ts) == 2:
            c = float(nrm[ts[0]] @ nrm[ts[1]])
            adj[ts[0]].append((ts[1], c))
            adj[ts[1]].append((ts[0], c))
    centroid = neutral[t].mean(axis=1)
    seed = int(np.argmin(np.linalg.norm(centroid - np.array([0.0, -3.5, 8.0]), axis=1)))
    seen, stack = {seed}, [seed]
    while stack:
        k = stack.pop()
        for u, c in adj[k]:
            if c > 0.8 and u not in seen:
                seen.add(u)
                stack.append(u)
    tongue = set(int(v) for v in t[list(seen)].ravel())
    vadj = collections.defaultdict(set)
    for tri in t:
        for p in tri:
            for q in tri:
                if p != q:
                    vadj[int(p)].add(int(q))
    jm = np.linalg.norm(jaw, axis=1)
    for _ in range(3):
        grown = set(tongue)
        for p in tongue:
            for q in vadj[p]:
                if jm[q] >= 0.05:
                    grown.add(q)
        tongue = grown
    cls = np.zeros(b - a, dtype=np.int64)
    for i in range(a, b):
        if i in tongue:
            cls[i - a] = 2
        elif jm[i] < 0.05:
            cls[i - a] = 0
        else:
            cls[i - a] = 1
    return cls


def fit_sphere(p):
    a = np.c_[2 * p, np.ones(len(p))]
    b = (p ** 2).sum(1)
    sol = np.linalg.lstsq(a, b, rcond=None)[0]
    return sol[:3]


def mirror_map(v):
    key = {tuple(np.round(p, 4)): i for i, p in enumerate(v)}
    out = np.zeros(len(v), dtype=np.uint32)
    miss = []
    for i, p in enumerate(v):
        j = key.get((round(-p[0], 4) + 0.0, round(p[1], 4), round(p[2], 4)))
        if j is None:
            miss.append(i)
        else:
            out[i] = j
    for s in range(0, len(miss), 256):
        ids = miss[s:s + 256]
        q = v[ids] * np.array([-1.0, 1.0, 1.0])
        d = ((q[:, None, :] - v[None, :, :]) ** 2).sum(-1)
        out[ids] = d.argmin(1)
    return out


def nearest(v, point, lo=0, hi=9409):
    d = np.linalg.norm(v[lo:hi] - point, axis=1)
    return lo + int(np.argmin(d))


def build_landmarks(v, mirror, mp):
    lm = {}
    face = np.arange(0, 9409)

    top = int(np.argmax(v[9409:11248, 1]) + 9409)
    lm["head_top"] = top
    c = face[np.abs(v[face, 0]) < 0.2]
    sel = c[(v[c, 1] > 7.5) & (v[c, 1] < 8.5)]
    lm["forehead"] = int(sel[np.argmax(v[sel, 2])])

    lm["brow_l_inner"], lm["brow_l_mid"], lm["brow_l_outer"] = mp[22], mp[24], mp[26]
    lm["brow_r_inner"], lm["brow_r_mid"], lm["brow_r_outer"] = mp[21], mp[19], mp[17]

    lm["eye_l_inner"], lm["eye_l_outer"] = mp[42], mp[45]
    lm["eye_l_upper"] = nearest(v, (v[mp[43]] + v[mp[44]]) / 2)
    lm["eye_l_lower"] = nearest(v, (v[mp[47]] + v[mp[46]]) / 2)
    lm["eye_r_inner"], lm["eye_r_outer"] = mp[39], mp[36]
    lm["eye_r_upper"] = nearest(v, (v[mp[37]] + v[mp[38]]) / 2)
    lm["eye_r_lower"] = nearest(v, (v[mp[41]] + v[mp[40]]) / 2)

    lm["nose_bridge"], lm["nose_tip"], lm["nose_base"] = mp[27], mp[30], mp[33]
    lm["nostril_l"], lm["nostril_r"] = mp[35], mp[31]

    w = face[(np.abs(v[face, 0] - 5.0) < 0.5) & (np.abs(v[face, 1] - 0.2) < 0.5)]
    cl = int(w[np.argmax(v[w, 2])])
    lm["cheek_l"], lm["cheek_r"] = cl, int(mirror[cl])

    lm["mouth_l"], lm["mouth_r"] = mp[54], mp[48]
    lm["mouth_center"] = nearest(v, (v[mp[62]] + v[mp[66]]) / 2)
    lm["lip_upper_mid"] = nearest(v, (v[mp[51]] + v[mp[62]]) / 2)
    lm["lip_lower_mid"] = nearest(v, (v[mp[57]] + v[mp[66]]) / 2)
    lm["lip_upper_l"], lm["lip_upper_r"] = mp[53], mp[49]
    lm["lip_lower_l"], lm["lip_lower_r"] = mp[55], mp[59]

    lm["chin"] = mp[8]
    ear_pool = face[(v[face, 1] > -2.0) & (v[face, 1] < 4.0) & (v[face, 0] > 0)]
    el = int(ear_pool[np.argmax(v[ear_pool, 0])])
    lm["ear_l"], lm["ear_r"] = el, int(mirror[el])
    target = v[el] + np.array([-1.4, -1.2, 3.0])
    pl = nearest(v, target)
    lm["jaw_pivot_l"], lm["jaw_pivot_r"] = pl, int(mirror[pl])
    jl = nearest(v, v[pl] + np.array([-0.8, -5.5, 0.9]))
    lm["jaw_l"], lm["jaw_r"] = jl, int(mirror[jl])
    return lm


def main(src, dst):
    fx = os.path.join(src, "FaceXModel")
    neutral_all, faces = read_obj(os.path.join(fx, "generic_neutral_mesh.obj"))
    tris_all = triangulate(faces)
    jaw_all = read_verts(os.path.join(fx, "jawOpen.obj")) - neutral_all

    cls = classify_gums(neutral_all, jaw_all, tris_all)
    perm = np.arange(KEEP, dtype=np.int64)
    base = 14062
    order = []
    for c in (0, 1, 2):
        order.extend([base + i for i in np.where(cls == c)[0]])
    for new, old in enumerate(order):
        perm[old] = base + new
    n_up, n_lo, n_tg = (int((cls == c).sum()) for c in (0, 1, 2))

    keep_t = tris_all[np.all(tris_all < KEEP, axis=1)]
    tris = perm[keep_t]

    inv = np.empty(KEEP, dtype=np.int64)
    inv[perm] = np.arange(KEEP)
    verts = neutral_all[:KEEP][inv] * SCALE

    def reorder(d):
        return d[:KEEP][inv] * SCALE

    parts = [
        ("skin", 0, 9409),
        ("head_neck", 9409, 11248),
        ("mouth_socket", 11248, 13294),
        ("eye_socket_l", 13294, 13678),
        ("eye_socket_r", 13678, 14062),
        ("gums_upper", 14062, 14062 + n_up),
        ("gums_lower", 14062 + n_up, 14062 + n_up + n_lo),
        ("tongue", 14062 + n_up + n_lo, 17039),
        ("teeth_upper", 17039, 19247),
        ("teeth_lower", 19247, 21451),
        ("eyeball_l", 21451, 23021),
        ("eyeball_r", 23021, 24591),
    ]
    assert parts[7][2] - parts[7][1] == n_tg

    vi = json.load(open(os.path.join(fx, "vertex_indices.json")))
    mp = [int(i) for i in vi["idx_to_landmark_verts"]]
    verts_cm = verts / SCALE
    mirror = mirror_map(verts_cm)
    lm = build_landmarks(verts_cm, mirror, mp)

    pts = {}
    for side, (a, b) in (("l", (21451, 22221)), ("r", (23021, 23791))):
        pts["eye_%s_center" % side] = fit_sphere(verts[a:b])

    neutral_cm = neutral_all
    ict_delta = {}

    def load(name):
        if name not in ict_delta:
            ict_delta[name] = read_verts(os.path.join(fx, name + ".obj")) - neutral_cm
        return ict_delta[name]

    shapes = []
    for ak in ARKIT:
        if ak == "tongueOut":
            d = np.zeros((KEEP, 3))
            t0, t1 = parts[7][1], parts[7][2]
            z = verts[t0:t1, 2]
            s = np.clip((z - z.min()) / (z.max() - z.min()), 0.0, 1.0)
            s = s * s * (3 - 2 * s)
            d[t0:t1, 2] = 0.028 * (0.25 + 0.75 * s)
            d[t0:t1, 1] = -0.002 * s
            shapes.append((ak, d))
            continue
        if ak in SUM_PAIRS:
            a, b = SUM_PAIRS[ak]
            shapes.append((ak, reorder(load(a) + load(b))))
            continue
        shapes.append((ak, reorder(load(ict_name(ak)))))
    for name, src_name in EXTENSIONS.items():
        shapes.append((name, reorder(load(src_name))))

    out = bytearray()
    out += b"ICTF" + struct.pack("<I", 1)
    out += struct.pack("<6I", KEEP, len(tris), len(parts), len(lm), len(pts), len(shapes))
    out += verts.astype("<f4").tobytes()
    out += tris.astype("<u2").tobytes()
    out += mirror.astype("<u4").tobytes()

    def name_bytes(s):
        b = s.encode("ascii")
        return struct.pack("<B", len(b)) + b

    for n, a, b in parts:
        out += name_bytes(n) + struct.pack("<2I", a, b)
    for n, i in lm.items():
        out += name_bytes(n) + struct.pack("<I", int(i))
    for n, p in pts.items():
        out += name_bytes(n) + struct.pack("<3f", *p)
    report = []
    for n, d in shapes:
        mag = np.linalg.norm(d, axis=1)
        idx = np.where(mag > EPS * SCALE)[0]
        mx = float(np.abs(d[idx]).max()) if len(idx) else 0.0
        scale = mx / 32767.0 if mx > 0 else 1.0
        q = np.round(d[idx] / scale).astype("<i2")
        out += name_bytes(n) + struct.pack("<If", len(idx), scale)
        out += idx.astype("<u2").tobytes() + q.tobytes()
        report.append((n, len(idx), mx))
    os.makedirs(os.path.dirname(os.path.abspath(dst)), exist_ok=True)
    with open(dst, "wb") as fh:
        fh.write(out)
    print("bytes", len(out), "verts", KEEP, "tris", len(tris), "shapes", len(shapes))
    for n, a, b in parts:
        print("part", n, a, b)
    print("landmarks", len(lm), "points", sorted(pts))
    for n, c, mx in report:
        print("shape", n, c, round(mx * 1000, 2), "mm")


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    main(sys.argv[1], sys.argv[2])
