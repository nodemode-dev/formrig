import json
import os
import pathlib
import struct
import subprocess
import types

import pytest

from rb04_helpers import load_gof


@pytest.fixture
def gof(monkeypatch, tmp_path):
    module, fake = load_gof(monkeypatch)
    home = tmp_path / "home"
    home.mkdir()
    monkeypatch.setenv("HOME", str(home))
    monkeypatch.setenv("USERPROFILE", str(home))
    monkeypatch.delenv("FORMRIG_GOF", raising=False)
    monkeypatch.delenv("FORMRIG_DATA_DIR", raising=False)
    monkeypatch.delenv("FORMRIG_APP", raising=False)
    module.fake = fake
    module.home = home
    return module


def write_listing(folder, objects):
    folder.mkdir(parents=True, exist_ok=True)
    (folder / "gof.json").write_text(json.dumps({"gof": 1, "objects": objects}), encoding="utf-8")


def make_glb(path, root, binary=b"BINDATA"):
    body = json.dumps(root).encode("utf-8")
    body += b" " * ((4 - len(body) % 4) % 4)
    total = 12 + 8 + len(body) + len(binary)
    path.write_bytes(b"glTF" + struct.pack("<II", 2, total) + struct.pack("<I4s", len(body), b"JSON") + body + binary)


def read_glb(path):
    data = path.read_bytes()
    assert data[:4] == b"glTF"
    version, total = struct.unpack_from("<II", data, 4)
    jlen, kind = struct.unpack_from("<I4s", data, 12)
    assert kind == b"JSON"
    assert total == len(data)
    assert jlen % 4 == 0
    return version, json.loads(data[20:20 + jlen]), data[20 + jlen:]


def test_gof_folder_uses_the_environment_variable(gof, monkeypatch, tmp_path):
    monkeypatch.setenv("FORMRIG_GOF", str(tmp_path / "custom"))
    assert gof.gof_folder() == str(tmp_path / "custom")


def test_gof_folder_ignores_a_blank_variable(gof, monkeypatch):
    monkeypatch.setenv("FORMRIG_GOF", "   ")
    assert gof.gof_folder() == os.path.join(os.path.expanduser("~"), "Formrig", "GoF")


def test_data_folder_defaults_under_home_and_follows_the_variable(gof, monkeypatch, tmp_path):
    assert gof.data_folder() == os.path.join(os.path.expanduser("~"), "Formrig")
    monkeypatch.setenv("FORMRIG_DATA_DIR", str(tmp_path / "d"))
    assert gof.data_folder() == str(tmp_path / "d")


def test_entries_keeps_only_unreal_or_any_targets_in_known_formats(gof, tmp_path):
    folder = tmp_path / "gof"
    write_listing(
        folder,
        [
            {"file": "a.fbx", "target": "unreal", "format": "fbx"},
            {"file": "b.glb", "target": "any", "format": "glb"},
            {"file": "c.fbx", "target": "blender", "format": "fbx"},
            {"file": "d.obj", "target": "unreal", "format": "obj"},
            {"file": "e.glb", "format": "glb"},
        ],
    )
    assert [e["file"] for e in gof.entries(str(folder))] == ["a.fbx", "b.glb"]


def test_entries_is_empty_for_a_missing_or_malformed_listing(gof, tmp_path):
    folder = tmp_path / "gof"
    assert gof.entries(str(folder)) == []
    folder.mkdir()
    (folder / "gof.json").write_text("{broken", encoding="utf-8")
    assert gof.entries(str(folder)) == []


def test_entries_tolerates_a_listing_without_objects(gof, tmp_path):
    folder = tmp_path / "gof"
    folder.mkdir()
    (folder / "gof.json").write_text("{}", encoding="utf-8")
    assert gof.entries(str(folder)) == []


def test_seen_records_round_trip_and_default_to_empty(gof, tmp_path):
    folder = str(tmp_path / "gof")
    assert gof._load_seen(folder) == {}
    gof._save_seen(folder, {"a.fbx": 5})
    assert gof._load_seen(folder) == {"a.fbx": 5}
    assert os.path.isfile(os.path.join(folder, ".seen", "unreal_formrig.json"))


def test_a_corrupt_seen_file_reads_as_empty(gof, tmp_path):
    folder = tmp_path / "gof"
    (folder / ".seen").mkdir(parents=True)
    (folder / ".seen" / "unreal_formrig.json").write_text("not json", encoding="utf-8")
    assert gof._load_seen(str(folder)) == {}


def test_import_entry_describes_the_import_task(gof, tmp_path):
    paths = gof.import_entry(str(tmp_path), {"file": "hero.fbx"})
    task = gof.fake.imported[0]
    assert task.filename == os.path.join(str(tmp_path), "hero.fbx")
    assert task.destination_path == "/Game/GoF"
    assert task.destination_name == "hero"
    assert task.replace_existing and task.automated and task.save
    assert paths == ["/Game/GoF/hero"]


def test_import_entry_keeps_inner_dots_in_the_asset_name(gof, tmp_path):
    gof.import_entry(str(tmp_path), {"file": "hero.v2.glb"})
    assert gof.fake.imported[0].destination_name == "hero.v2"


def test_check_imports_new_entries_and_remembers_them(gof, tmp_path):
    folder = tmp_path / "gof"
    write_listing(folder, [{"file": "a.fbx", "target": "unreal", "format": "fbx", "sent": 3}])
    (folder / "a.fbx").write_bytes(b"x")
    assert gof.check(str(folder)) == 1
    assert gof._load_seen(str(folder)) == {"a.fbx": 3}
    assert any("imported a.fbx" in line for line in gof.fake.logs)


def test_check_does_not_import_the_same_send_twice(gof, tmp_path):
    folder = tmp_path / "gof"
    write_listing(folder, [{"file": "a.fbx", "target": "unreal", "format": "fbx", "sent": 3}])
    (folder / "a.fbx").write_bytes(b"x")
    gof.check(str(folder))
    assert gof.check(str(folder)) == 0
    assert len(gof.fake.imported) == 1


def test_check_imports_again_when_the_send_counter_grows(gof, tmp_path):
    folder = tmp_path / "gof"
    (folder).mkdir()
    (folder / "a.fbx").write_bytes(b"x")
    write_listing(folder, [{"file": "a.fbx", "target": "unreal", "format": "fbx", "sent": 3}])
    gof.check(str(folder))
    write_listing(folder, [{"file": "a.fbx", "target": "unreal", "format": "fbx", "sent": 4}])
    assert gof.check(str(folder)) == 1
    assert gof._load_seen(str(folder)) == {"a.fbx": 4}


def test_check_treats_a_missing_sent_field_as_zero_and_imports_once(gof, tmp_path):
    folder = tmp_path / "gof"
    folder.mkdir()
    (folder / "a.glb").write_bytes(b"x")
    write_listing(folder, [{"file": "a.glb", "target": "any", "format": "glb"}])
    assert gof.check(str(folder)) == 1
    assert gof.check(str(folder)) == 0


def test_check_warns_about_a_listed_file_that_is_missing(gof, tmp_path):
    folder = tmp_path / "gof"
    write_listing(folder, [{"file": "gone.fbx", "target": "unreal", "format": "fbx", "sent": 1}])
    assert gof.check(str(folder)) == 0
    assert any("gone.fbx is listed but not in" in w for w in gof.fake.warnings)
    assert gof.fake.imported == []
    assert not os.path.exists(os.path.join(str(folder), ".seen"))


def test_check_does_not_remember_an_entry_unreal_imported_nothing_from(gof, tmp_path):
    folder = tmp_path / "gof"
    (folder).mkdir()
    (folder / "bad.fbx").write_bytes(b"x")
    write_listing(folder, [{"file": "bad.fbx", "target": "unreal", "format": "fbx", "sent": 1}])
    gof.fake.fail.add(os.path.join(str(folder), "bad.fbx"))
    assert gof.check(str(folder)) == 0
    assert any("imported nothing from bad.fbx" in w for w in gof.fake.warnings)
    assert gof._load_seen(str(folder)) == {}


def test_check_reports_joints_for_skinned_entries(gof, tmp_path):
    folder = tmp_path / "gof"
    folder.mkdir()
    (folder / "rig.glb").write_bytes(b"x")
    write_listing(folder, [{"file": "rig.glb", "target": "unreal", "format": "glb", "sent": 1, "skin": True, "joints": 52}])
    gof.check(str(folder))
    assert any("skinned, 52 joints" in line for line in gof.fake.logs)


def test_check_continues_past_a_failed_entry(gof, tmp_path):
    folder = tmp_path / "gof"
    folder.mkdir()
    for name in ("a.fbx", "b.fbx"):
        (folder / name).write_bytes(b"x")
    write_listing(
        folder,
        [
            {"file": "a.fbx", "target": "unreal", "format": "fbx", "sent": 1},
            {"file": "b.fbx", "target": "unreal", "format": "fbx", "sent": 1},
        ],
    )
    gof.fake.fail.add(os.path.join(str(folder), "a.fbx"))
    assert gof.check(str(folder)) == 1
    assert gof._load_seen(str(folder)) == {"b.fbx": 1}


def test_check_defaults_to_the_environment_folder(gof, monkeypatch, tmp_path):
    folder = tmp_path / "envgof"
    folder.mkdir()
    (folder / "a.fbx").write_bytes(b"x")
    write_listing(folder, [{"file": "a.fbx", "target": "unreal", "format": "fbx", "sent": 1}])
    monkeypatch.setenv("FORMRIG_GOF", str(folder))
    assert gof.check() == 1


def test_start_registers_one_tick_callback_and_stop_removes_it(gof):
    gof.start()
    gof.start()
    assert len(gof.fake.callbacks) == 1
    assert any("watching" in line for line in gof.fake.logs)
    gof.stop()
    assert gof.fake.callbacks == {}
    gof.stop()


def test_tick_waits_for_the_polling_interval(gof, monkeypatch, tmp_path):
    folder = tmp_path / "gof"
    folder.mkdir()
    (folder / "a.fbx").write_bytes(b"x")
    write_listing(folder, [{"file": "a.fbx", "target": "unreal", "format": "fbx", "sent": 1}])
    monkeypatch.setenv("FORMRIG_GOF", str(folder))
    gof.start()
    tick = next(iter(gof.fake.callbacks.values()))
    tick(0.4)
    tick(0.4)
    assert gof.fake.imported == []
    tick(0.4)
    assert len(gof.fake.imported) == 1


def test_tick_only_rescans_when_the_listing_changed(gof, monkeypatch, tmp_path):
    folder = tmp_path / "gof"
    folder.mkdir()
    (folder / "a.fbx").write_bytes(b"x")
    write_listing(folder, [{"file": "a.fbx", "target": "unreal", "format": "fbx", "sent": 1}])
    os.utime(folder / "gof.json", (1000, 1000))
    monkeypatch.setenv("FORMRIG_GOF", str(folder))
    gof.start()
    tick = next(iter(gof.fake.callbacks.values()))
    tick(2.0)
    assert len(gof.fake.imported) == 1
    write_listing(folder, [{"file": "a.fbx", "target": "unreal", "format": "fbx", "sent": 2}])
    os.utime(folder / "gof.json", (1000, 1000))
    tick(2.0)
    assert len(gof.fake.imported) == 1
    os.utime(folder / "gof.json", (2000, 2000))
    tick(2.0)
    assert len(gof.fake.imported) == 2


def test_tick_ignores_a_missing_listing(gof, monkeypatch, tmp_path):
    monkeypatch.setenv("FORMRIG_GOF", str(tmp_path / "nothing"))
    gof.start()
    tick = next(iter(gof.fake.callbacks.values()))
    tick(5.0)
    assert gof.fake.imported == []


def test_running_engine_reads_a_valid_engine_file(gof, monkeypatch, tmp_path):
    monkeypatch.setenv("FORMRIG_DATA_DIR", str(tmp_path))
    (tmp_path / "engine.json").write_text(json.dumps({"port": 8370, "return": "/r"}), encoding="utf-8")
    assert gof.running_engine() == {"port": 8370, "return": "/r"}


@pytest.mark.parametrize("text", ["not json", "[1, 2]", json.dumps({"port": "8370"}), json.dumps({}), json.dumps({"port": 1.5})])
def test_running_engine_rejects_unusable_engine_files(gof, monkeypatch, tmp_path, text):
    monkeypatch.setenv("FORMRIG_DATA_DIR", str(tmp_path))
    (tmp_path / "engine.json").write_text(text, encoding="utf-8")
    assert gof.running_engine() is None


def test_running_engine_is_none_without_an_engine_file(gof, monkeypatch, tmp_path):
    monkeypatch.setenv("FORMRIG_DATA_DIR", str(tmp_path / "empty"))
    assert gof.running_engine() is None


def test_send_entry_prefers_the_entry_named_like_the_asset(gof, tmp_path):
    folder = tmp_path / "gof"
    write_listing(
        folder,
        [
            {"file": "other.fbx", "target": "unreal", "format": "fbx", "sent": 99},
            {"file": "hero.fbx", "target": "unreal", "format": "fbx", "sent": 1},
        ],
    )
    assert gof._send_entry(str(folder), "hero")["file"] == "hero.fbx"


def test_send_entry_falls_back_to_the_latest_send(gof, tmp_path):
    folder = tmp_path / "gof"
    write_listing(
        folder,
        [
            {"file": "a.fbx", "target": "unreal", "format": "fbx", "sent": 5},
            {"file": "b.fbx", "target": "unreal", "format": "fbx", "sent": 9},
            {"file": "c.fbx", "target": "unreal", "format": "fbx", "sent": 2},
        ],
    )
    assert gof._send_entry(str(folder), "unrelated")["file"] == "b.fbx"


def test_send_entry_ignores_entries_for_other_targets(gof, tmp_path):
    folder = tmp_path / "gof"
    write_listing(folder, [{"file": "hero.glb", "target": "any", "format": "glb", "sent": 1}])
    assert gof._send_entry(str(folder), "hero") is None


def test_send_entry_is_none_for_an_empty_listing(gof, tmp_path):
    assert gof._send_entry(str(tmp_path / "none"), "hero") is None


def test_mark_glb_adds_the_formrig_mark_and_keeps_the_binary_chunk(gof, tmp_path):
    path = tmp_path / "m.glb"
    make_glb(path, {"asset": {"version": "2.0"}, "scenes": []}, b"ABCDEFGH")
    gof._mark_glb(str(path), {"send": 7, "doc": "d", "engine": "unreal"})
    version, root, rest = read_glb(path)
    assert version == 2
    assert root["asset"]["extras"]["formrig"] == {"send": 7, "doc": "d", "engine": "unreal"}
    assert root["asset"]["version"] == "2.0"
    assert root["scenes"] == []
    assert rest == b"ABCDEFGH"


def test_mark_glb_creates_missing_asset_and_extras_objects(gof, tmp_path):
    path = tmp_path / "m.glb"
    make_glb(path, {"nodes": []})
    gof._mark_glb(str(path), {"send": 1})
    _, root, _ = read_glb(path)
    assert root["asset"]["extras"]["formrig"] == {"send": 1}


def test_mark_glb_preserves_existing_extras(gof, tmp_path):
    path = tmp_path / "m.glb"
    make_glb(path, {"asset": {"extras": {"keep": 1}}})
    gof._mark_glb(str(path), {"send": 1})
    _, root, _ = read_glb(path)
    assert root["asset"]["extras"] == {"keep": 1, "formrig": {"send": 1}}


@pytest.mark.parametrize("pad", [0, 1, 2, 3])
def test_mark_glb_always_pads_the_json_chunk_to_four_bytes(gof, tmp_path, pad):
    path = tmp_path / "m.glb"
    make_glb(path, {"asset": {"version": "2.0", "generator": "g" * pad}})
    gof._mark_glb(str(path), {"send": 1, "doc": "x" * pad})
    read_glb(path)


def test_mark_glb_leaves_a_file_that_is_not_a_glb_untouched(gof, tmp_path):
    path = tmp_path / "m.glb"
    path.write_bytes(b"FBXBinary data here")
    gof._mark_glb(str(path), {"send": 1})
    assert path.read_bytes() == b"FBXBinary data here"


def test_write_json_replaces_the_file_atomically(gof, tmp_path):
    path = tmp_path / "out.json"
    gof._write_json(str(path), {"a": 1})
    gof._write_json(str(path), {"a": 2})
    assert json.loads(path.read_text(encoding="utf-8")) == {"a": 2}
    assert not (tmp_path / "out.json.tmp").exists()


class Skeletal:
    def __init__(self, name):
        self.name = name

    def get_name(self):
        return self.name


def install_assets(gof, assets=None, selected=()):
    unreal = gof.fake
    unreal.SkeletalMesh = Skeletal
    unreal.EditorAssetLibrary = types.SimpleNamespace(load_asset=lambda path: (assets or {}).get(path))
    unreal.EditorUtilityLibrary = types.SimpleNamespace(get_selected_assets=lambda: list(selected))
    return unreal


def test_skeletal_mesh_loads_the_named_asset(gof):
    mesh = Skeletal("hero")
    install_assets(gof, {"/Game/hero": mesh})
    assert gof._skeletal_mesh("/Game/hero") is mesh


def test_skeletal_mesh_refuses_an_asset_of_another_kind(gof):
    install_assets(gof, {"/Game/tex": object()})
    with pytest.raises(ValueError, match="is not a skeletal mesh"):
        gof._skeletal_mesh("/Game/tex")


def test_skeletal_mesh_refuses_a_path_that_loads_nothing(gof):
    install_assets(gof, {})
    with pytest.raises(ValueError, match="is not a skeletal mesh"):
        gof._skeletal_mesh("/Game/missing")


def test_skeletal_mesh_picks_the_first_selected_skeletal_mesh(gof):
    mesh = Skeletal("picked")
    install_assets(gof, selected=[object(), mesh, Skeletal("later")])
    assert gof._skeletal_mesh(None) is mesh


def test_skeletal_mesh_asks_for_a_selection_when_nothing_fits(gof):
    install_assets(gof, selected=[object()])
    with pytest.raises(ValueError, match="select a skeletal mesh"):
        gof._skeletal_mesh(None)


@pytest.fixture
def sender(gof, monkeypatch, tmp_path):
    folder = tmp_path / "gof"
    folder.mkdir()
    monkeypatch.setenv("FORMRIG_GOF", str(folder))
    monkeypatch.setenv("FORMRIG_DATA_DIR", str(tmp_path / "data"))
    gof.folder = folder
    gof.exports = []

    def export_gltf(asset, path, ok=True):
        gof.exports.append(("glb", path))
        if ok:
            make_glb(pathlib.Path(path), {"asset": {"version": "2.0"}})
        return ok

    def export_fbx(asset, path):
        gof.exports.append(("fbx", path))
        with open(path, "wb") as f:
            f.write(b"fbx")
        return True

    monkeypatch.setattr(gof, "_export_gltf", export_gltf)
    monkeypatch.setattr(gof, "_export_fbx", export_fbx)
    install_assets(gof, {"/Game/hero_unreal": Skeletal("hero_unreal")})
    return gof


def test_send_back_writes_a_marked_glb_a_manifest_and_a_listing(sender):
    write_listing(sender.folder, [{"file": "hero_unreal.fbx", "target": "unreal", "format": "fbx", "sent": 5, "id": 41, "doc": "doc-1"}])
    manifest = sender.send_back("/Game/hero_unreal")
    target = sender.folder / "Return"
    assert manifest == str(target / "hero_unreal_return.frgreturn")
    _, root, _ = read_glb(target / "hero_unreal_return.glb")
    assert root["asset"]["extras"]["formrig"] == {"send": 41, "doc": "doc-1", "engine": "unreal"}
    written = json.loads((target / "hero_unreal_return.frgreturn").read_text(encoding="utf-8"))
    assert written["frgreturn"] == 1
    assert written["send"] == 41 and written["doc"] == "doc-1"
    assert written["file"] == "hero_unreal_return.glb" and written["format"] == "glb"
    assert written["notes"] == []
    listing = json.loads((target / "gof.json").read_text(encoding="utf-8"))
    assert listing["up_axis"] == "y"
    row = listing["objects"][0]
    assert row["file"] == "hero_unreal_return.glb"
    assert row["target"] == "formrig" and row["returns"] is True
    assert row["send"] == 41 and row["manifest"] == "hero_unreal_return.frgreturn"
    assert row["id"] == row["sent"] % 100000000


def test_send_back_strips_only_the_unreal_suffix_from_the_name(sender):
    sender.send_back("/Game/hero_unreal")
    assert (sender.folder / "Return" / "hero_unreal_return.glb").is_file()
    install_assets(sender, {"/Game/plain": Skeletal("plain")})
    sender.send_back("/Game/plain")
    assert (sender.folder / "Return" / "plain_unreal_return.glb").is_file()


def test_send_back_without_a_matching_send_records_zero_and_empty_doc(sender):
    sender.send_back("/Game/hero_unreal")
    written = json.loads((sender.folder / "Return" / "hero_unreal_return.frgreturn").read_text(encoding="utf-8"))
    assert written["send"] == 0
    assert written["doc"] == ""


def test_send_back_falls_back_to_fbx_when_the_glb_exporter_writes_nothing(sender, monkeypatch):
    monkeypatch.setattr(sender, "_export_gltf", lambda asset, path: False)
    sender.send_back("/Game/hero_unreal")
    target = sender.folder / "Return"
    assert (target / "hero_unreal_return.fbx").is_file()
    assert not (target / "hero_unreal_return.glb").exists()
    written = json.loads((target / "hero_unreal_return.frgreturn").read_text(encoding="utf-8"))
    assert written["format"] == "fbx"
    assert len(written["notes"]) == 2
    assert "glTF exporter wrote nothing" in written["notes"][0]
    assert "centimetres" in written["notes"][1]


def test_send_back_fbx_option_skips_the_glb_exporter(sender):
    sender.send_back("/Game/hero_unreal", fbx=True)
    assert [kind for kind, _ in sender.exports] == ["fbx"]
    written = json.loads((sender.folder / "Return" / "hero_unreal_return.frgreturn").read_text(encoding="utf-8"))
    assert written["format"] == "fbx"
    assert len(written["notes"]) == 1


def test_send_back_fails_loudly_when_nothing_could_be_exported(sender, monkeypatch):
    monkeypatch.setattr(sender, "_export_gltf", lambda asset, path: False)
    monkeypatch.setattr(sender, "_export_fbx", lambda asset, path: False)
    with pytest.raises(RuntimeError, match="exported nothing for hero_unreal"):
        sender.send_back("/Game/hero_unreal")
    assert not (sender.folder / "Return" / "hero_unreal_return.frgreturn").exists()


def test_send_back_replaces_an_earlier_listing_row_for_the_same_file(sender):
    target = sender.folder / "Return"
    target.mkdir()
    old = [
        {"file": "hero_unreal_return.glb", "id": 1},
        {"file": "keep.glb", "id": 2},
        "junk",
    ]
    (target / "gof.json").write_text(json.dumps({"objects": old}), encoding="utf-8")
    sender.send_back("/Game/hero_unreal")
    objects = json.loads((target / "gof.json").read_text(encoding="utf-8"))["objects"]
    assert [o["file"] for o in objects] == ["keep.glb", "hero_unreal_return.glb"]


def test_send_back_survives_a_corrupt_return_listing(sender):
    target = sender.folder / "Return"
    target.mkdir()
    (target / "gof.json").write_text("{nope", encoding="utf-8")
    sender.send_back("/Game/hero_unreal")
    objects = json.loads((target / "gof.json").read_text(encoding="utf-8"))["objects"]
    assert len(objects) == 1


def test_send_back_writes_into_the_running_engines_return_folder(sender, tmp_path, monkeypatch):
    data = tmp_path / "data"
    data.mkdir()
    returns = tmp_path / "engine-return"
    (data / "engine.json").write_text(json.dumps({"port": 8370, "return": str(returns)}), encoding="utf-8")
    calls = []

    def fake_urlopen(request, timeout):
        calls.append((request.full_url, json.loads(request.data), timeout))
        return types.SimpleNamespace(close=lambda: None)

    monkeypatch.setattr(sender.urllib.request, "urlopen", fake_urlopen)
    manifest = sender.send_back("/Game/hero_unreal")
    assert manifest.startswith(str(returns))
    url, body, timeout = calls[0]
    assert url == "http://127.0.0.1:8370/api/agent"
    assert body == {"command": "apply_return", "path": manifest, "apply": False}
    assert timeout == 2
    assert any("has the return" in line for line in sender.fake.logs)


def test_send_back_tells_the_user_when_the_engine_does_not_answer(sender, tmp_path, monkeypatch):
    data = tmp_path / "data"
    data.mkdir()
    (data / "engine.json").write_text(json.dumps({"port": 8370}), encoding="utf-8")

    def refuse(request, timeout):
        raise sender.urllib.error.URLError("refused")

    monkeypatch.setattr(sender.urllib.request, "urlopen", refuse)
    manifest = sender.send_back("/Game/hero_unreal")
    assert manifest.startswith(str(sender.folder / "Return"))
    assert any("turn on Agent link" in line for line in sender.fake.logs)


@pytest.mark.parametrize("closed", [lambda e: e.URLError(ConnectionRefusedError(61, "refused")), lambda e: ConnectionRefusedError(61, "refused")])
def test_send_back_starts_the_app_when_a_left_over_engine_file_names_a_closed_port(sender, tmp_path, monkeypatch, closed):
    data = tmp_path / "data"
    data.mkdir()
    (data / "engine.json").write_text(json.dumps({"port": 8370, "pid": 999999}), encoding="utf-8")
    app = tmp_path / "formrig-app"
    app.write_text("x", encoding="utf-8")
    monkeypatch.setenv("FORMRIG_APP", str(app))

    def refuse(request, timeout):
        raise closed(sender.urllib.error)

    launched = []
    monkeypatch.setattr(sender.urllib.request, "urlopen", refuse)
    monkeypatch.setattr(subprocess, "Popen", lambda argv: launched.append(argv))
    manifest = sender.send_back("/Game/hero_unreal")
    assert launched == [[str(app), manifest]]
    assert not any("FormRig is open" in line for line in sender.fake.logs)


def test_send_back_says_formrig_is_closed_when_no_engine_and_no_app(sender):
    sender.send_back("/Game/hero_unreal")
    assert any("FormRig is not open" in line for line in sender.fake.logs)


def test_send_back_does_not_start_an_app_that_does_not_exist(sender, monkeypatch, tmp_path):
    monkeypatch.setenv("FORMRIG_APP", str(tmp_path / "no-such-app"))
    sender.send_back("/Game/hero_unreal")
    assert any("FormRig is not open" in line for line in sender.fake.logs)


def test_send_back_launches_the_configured_app_with_the_manifest(sender, monkeypatch, tmp_path):
    app = tmp_path / "formrig-app"
    app.write_text("x", encoding="utf-8")
    monkeypatch.setenv("FORMRIG_APP", str(app))
    launched = []
    monkeypatch.setattr(subprocess, "Popen", lambda argv: launched.append(argv))
    manifest = sender.send_back("/Game/hero_unreal")
    assert launched == [[str(app), manifest]]


def test_add_menu_reports_a_failure_instead_of_raising(gof):
    gof.fake.ToolMenus = types.SimpleNamespace(get=lambda: (_ for _ in ()).throw(RuntimeError("no menus")))
    gof.add_menu()
    assert any("Tools menu entry was not added (no menus)" in w for w in gof.fake.warnings)
