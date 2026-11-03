# SPDX-License-Identifier: Apache-2.0
"""FormRig GoF receiver for the Unreal Editor.

Watches FormRig's GoF folder and imports what FormRig sends to Unreal (Send to Unreal, which writes an FBX through the
Unreal Mannequin export profile: Z up, centimetres, UE5 joint names) into /Game/GoF, replacing the asset when the
same rig is sent again. A skinned entry imports as a skeletal mesh with its skeleton. Entries for any app in a format
Unreal imports here (fbx, glb) are brought in too.

Start it from the Python console with `import formrig_gof; formrig_gof.start()`, or let the init_unreal.py beside this
file start it when the editor opens. Every Unreal call here is from Epic's Python API reference:
unreal.register_slate_post_tick_callback, AssetImportTask, AssetToolsHelpers.get_asset_tools,
AssetTools.import_asset_tasks, unreal.log and unreal.log_warning.
"""

import json
import os
import struct
import time
import urllib.error
import urllib.request

import unreal

DESTINATION = "/Game/GoF"
TARGETS = ("unreal", "any")
FORMATS = ("fbx", "glb")
INTERVAL = 1.0

_state = {"handle": None, "elapsed": 0.0, "stamp": None}


def gof_folder():
    """FORMRIG_GOF when set, otherwise Formrig/GoF in the home folder (FormRig's data folder)."""
    folder = os.environ.get("FORMRIG_GOF", "").strip()
    return folder or os.path.join(os.path.expanduser("~"), "Formrig", "GoF")


def _seen_path(folder):
    return os.path.join(folder, ".seen", "unreal_formrig.json")


def _load_seen(folder):
    try:
        with open(_seen_path(folder), encoding="utf-8") as f:
            return json.load(f)
    except (OSError, ValueError):
        return {}


def _save_seen(folder, seen):
    os.makedirs(os.path.dirname(_seen_path(folder)), exist_ok=True)
    with open(_seen_path(folder), "w", encoding="utf-8") as f:
        json.dump(seen, f, indent=1)


def entries(folder):
    """gof.json's entries meant for Unreal (or for any app) in a format Unreal imports here."""
    try:
        with open(os.path.join(folder, "gof.json"), encoding="utf-8") as f:
            objects = json.load(f).get("objects", [])
    except (OSError, ValueError):
        return []
    return [o for o in objects if o.get("target") in TARGETS and o.get("format") in FORMATS]


def import_entry(folder, entry):
    """Import one GoF file into DESTINATION, replacing an earlier import of the same file. Returns the asset paths."""
    task = unreal.AssetImportTask()
    task.filename = os.path.join(folder, entry["file"])
    task.destination_path = DESTINATION
    task.destination_name = os.path.splitext(entry["file"])[0]
    task.replace_existing = True
    task.automated = True
    task.save = True
    unreal.AssetToolsHelpers.get_asset_tools().import_asset_tasks([task])
    return list(task.imported_object_paths)


def check(folder=None):
    """Import every Unreal entry that is new or was sent again since it was last imported. Returns how many."""
    folder = folder or gof_folder()
    seen = _load_seen(folder)
    done = 0
    for entry in entries(folder):
        sent = int(entry.get("sent", 0))
        if seen.get(entry["file"], -1) >= sent:
            continue
        if not os.path.isfile(os.path.join(folder, entry["file"])):
            unreal.log_warning(f"FormRig GoF: {entry['file']} is listed but not in {folder}")
            continue
        paths = import_entry(folder, entry)
        if paths:
            seen[entry["file"]] = sent
            done += 1
            rig = f" (skinned, {entry.get('joints', 0)} joints)" if entry.get("skin") else ""
            unreal.log(f"FormRig GoF: imported {entry['file']}{rig} as {', '.join(paths)}")
        else:
            unreal.log_warning(f"FormRig GoF: Unreal imported nothing from {entry['file']}")
    if done:
        _save_seen(folder, seen)
    return done


def _tick(delta):
    _state["elapsed"] += delta
    if _state["elapsed"] < INTERVAL:
        return
    _state["elapsed"] = 0.0
    folder = gof_folder()
    try:
        stamp = os.path.getmtime(os.path.join(folder, "gof.json"))
    except OSError:
        return
    if stamp == _state["stamp"]:
        return
    _state["stamp"] = stamp
    check(folder)


def start():
    """Watch the GoF folder (once a second, on the editor's tick)."""
    if _state["handle"] is None:
        _state["stamp"] = None
        _state["handle"] = unreal.register_slate_post_tick_callback(_tick)
        unreal.log(f"FormRig GoF: watching {gof_folder()}")


def stop():
    if _state["handle"] is not None:
        unreal.unregister_slate_post_tick_callback(_state["handle"])
        _state["handle"] = None


def data_folder():
    """FORMRIG_DATA_DIR when set, otherwise Formrig in the home folder (where FormRig writes engine.json)."""
    folder = os.environ.get("FORMRIG_DATA_DIR", "").strip()
    return folder or os.path.join(os.path.expanduser("~"), "Formrig")


def running_engine():
    """The running FormRig's engine.json (port, return folder) or None."""
    try:
        with open(os.path.join(data_folder(), "engine.json"), encoding="utf-8") as f:
            info = json.load(f)
    except (OSError, ValueError):
        return None
    return info if isinstance(info, dict) and isinstance(info.get("port"), int) else None


def _send_entry(folder, asset_name):
    """The newest unreal entry of gof.json whose file name matches the asset, else the newest unreal entry."""
    best = None
    for entry in entries(folder):
        if entry.get("target") != "unreal":
            continue
        named = os.path.splitext(entry["file"])[0] == asset_name
        key = (named, int(entry.get("sent", 0)))
        if best is None or key > best[0]:
            best = (key, entry)
    return best[1] if best else None


def _skeletal_mesh(asset_path):
    if asset_path:
        asset = unreal.EditorAssetLibrary.load_asset(asset_path)
        if not isinstance(asset, unreal.SkeletalMesh):
            raise ValueError(f"{asset_path} is not a skeletal mesh")
        return asset
    for asset in unreal.EditorUtilityLibrary.get_selected_assets():
        if isinstance(asset, unreal.SkeletalMesh):
            return asset
    raise ValueError("select a skeletal mesh in the Content Browser, or pass its path to send_back")


def _export_gltf(asset, path):
    options = unreal.GLTFExportOptions()
    options.export_vertex_skin_weights = True
    options.export_morph_targets = True
    options.export_source_model = True
    options.default_level_of_detail = 0
    options.use_mesh_quantization = False
    options.export_vertex_colors = False
    for source_model in (True, False):
        options.export_source_model = source_model
        result = unreal.GLTFExporter.export_to_gltf(asset, path, options, set())
        done = result[0] if isinstance(result, tuple) else bool(result)
        if done and os.path.isfile(path):
            return True
    return False


def _export_fbx(asset, path):
    task = unreal.AssetExportTask()
    task.object = asset
    task.filename = path
    task.automated = True
    task.prompt = False
    task.replace_identical = True
    option = unreal.FbxExportOption()
    option.export_morph_targets = True
    task.options = option
    return bool(unreal.Exporter.run_asset_export_task(task)) and os.path.isfile(path)


def _mark_glb(path, mark):
    """Put FormRig's send-record id in asset.extras.formrig of the GLB (the Epic exporter has no extras option)."""
    with open(path, "rb") as f:
        data = f.read()
    if data[:4] != b"glTF":
        return
    jlen = struct.unpack_from("<I", data, 12)[0]
    root = json.loads(data[20:20 + jlen])
    root.setdefault("asset", {}).setdefault("extras", {})["formrig"] = mark
    body = json.dumps(root, separators=(",", ":")).encode("utf-8")
    body += b" " * ((4 - len(body) % 4) % 4)
    rest = data[20 + jlen:]
    out = b"glTF" + struct.pack("<II", 2, 12 + 8 + len(body) + len(rest)) + struct.pack("<I4s", len(body), b"JSON") + body + rest
    with open(path, "wb") as f:
        f.write(out)


def _write_json(path, value):
    temp = path + ".tmp"
    with open(temp, "w", encoding="utf-8") as f:
        json.dump(value, f, indent=1)
    os.replace(temp, path)


def _hop(manifest, info):
    if info:
        body = json.dumps({"command": "apply_return", "path": manifest, "apply": False}).encode("utf-8")
        request = urllib.request.Request(f"http://127.0.0.1:{info['port']}/api/agent", data=body, headers={"Content-Type": "application/json"})
        try:
            urllib.request.urlopen(request, timeout=2).close()
            unreal.log("FormRig return: FormRig is open and has the return")
        except (urllib.error.URLError, OSError):
            unreal.log("FormRig return: FormRig is open and will show the return in a moment (turn on Agent link in FormRig to hand it over at once)")
        return
    app = os.environ.get("FORMRIG_APP", "").strip()
    if app and os.path.isfile(app):
        import subprocess

        subprocess.Popen([app, manifest])
        return
    unreal.log("FormRig return: FormRig is not open; open it and the return will be waiting (set FORMRIG_APP to start it from here)")


def send_back(asset_path=None, fbx=False):
    """Export a skeletal mesh back to FormRig: a GLB (or an FBX when the glTF exporter fails or fbx is True), a
    .frgreturn manifest and a gof.json entry in the Return folder. Returns the manifest path.

    asset_path is the Content Browser path of the skeletal mesh (/Game/GoF/Name); without it the selected skeletal mesh is used.
    """
    asset = _skeletal_mesh(asset_path)
    name = asset.get_name()
    folder = gof_folder()
    entry = _send_entry(folder, name)
    info = running_engine()
    target = info.get("return") if info and info.get("return") else os.path.join(folder, "Return")
    os.makedirs(target, exist_ok=True)
    stem = name[:-len("_unreal")] if name.endswith("_unreal") else name
    send = int(entry["id"]) if entry and entry.get("id") is not None else 0
    doc = entry.get("doc", "") if entry else ""
    notes = []
    wrote = None
    if not fbx:
        path = os.path.join(target, stem + "_unreal_return.glb")
        if _export_gltf(asset, path):
            _mark_glb(path, {"send": send, "doc": doc, "engine": "unreal"})
            wrote = (path, "glb")
        else:
            notes.append("the glTF exporter wrote nothing, so the FBX exporter was used")
    if wrote is None:
        path = os.path.join(target, stem + "_unreal_return.fbx")
        if not _export_fbx(asset, path):
            raise RuntimeError(f"Unreal exported nothing for {name}; see the Output Log")
        wrote = (path, "fbx")
        notes.append("FBX carries no FormRig id and is in centimetres; FormRig fits the scale and matches by joint names and positions")
    file = os.path.basename(wrote[0])
    now = int(time.time())
    manifest = os.path.join(target, stem + "_unreal_return.frgreturn")
    gof_path = os.path.join(target, "gof.json")
    try:
        with open(gof_path, encoding="utf-8") as f:
            listing = json.load(f)
    except (OSError, ValueError):
        listing = {}
    objects = [o for o in listing.get("objects", []) if isinstance(o, dict) and o.get("file") != file]
    objects.append({"id": now % 100000000, "file": file, "format": wrote[1], "target": "formrig", "returns": True, "send": send, "doc": doc, "manifest": os.path.basename(manifest), "sent": now, "skin": True, "app": "unreal"})
    _write_json(gof_path, {"gof": 1, "app": "unreal", "up_axis": "y", "objects": objects})
    _write_json(manifest, {"frgreturn": 1, "app": "unreal", "send": send, "doc": doc, "file": file, "format": wrote[1], "sent": now, "notes": notes})
    unreal.log(f"FormRig return: wrote {manifest}")
    _hop(manifest, info)
    return manifest


def add_menu():
    """Tools > FormRig > Send Edits Back, when the ToolMenus API is there (the Python console works without it)."""
    try:
        menus = unreal.ToolMenus.get()
        tools = menus.find_menu("LevelEditor.MainMenu.Tools")
        entry = unreal.ToolMenuEntry(name="FormRigSendBack", type=unreal.MultiBlockType.MENU_ENTRY)
        entry.set_label("FormRig: Send Edits Back")
        entry.set_string_command(unreal.ToolMenuStringCommandType.PYTHON, "", "import formrig_gof; formrig_gof.send_back()")
        tools.add_menu_entry("FormRig", entry)
        menus.refresh_all_widgets()
    except Exception as err:
        unreal.log_warning(f"FormRig GoF: the Tools menu entry was not added ({err}); use formrig_gof.send_back() in the Python console")
