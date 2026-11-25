import io
import json
import urllib.error

import pytest

from app.routers import gof
from rb02_helpers import install_engine

SUMMARY = {"ok": True, "result": {"name": "Hero Rig", "meshes": [{"vertices": 10, "triangles": 4, "skinned": True}, {"vertices": 5, "triangles": 2}], "skeleton": {"joints": [1, 2, 3]}}}
PROFILES = {"ok": True, "result": {"profiles": [{"id": "blender", "format": "glb"}, {"id": "unity", "format": "fbx", "fbx": {"unit": "cm", "axis": "y_up"}}, {"id": "unreal", "format": "fbx", "fbx": {"unit": "cm", "axis": "z_up"}}]}}


@pytest.fixture(autouse=True)
def offline(monkeypatch):
    class Opener:
        def open(self, url, timeout=None):
            raise urllib.error.URLError("offline")

    monkeypatch.setattr(gof, "_opener", Opener())
    monkeypatch.setattr(gof, "_probes", {})


def inbox_manifest(folder, objects):
    folder.mkdir(parents=True, exist_ok=True)
    (folder / "gof.json").write_text(json.dumps({"objects": objects}))


def send_engine(monkeypatch, written=True, stamp=None):
    replies = {
        "doc.summary": SUMMARY,
        "export.profiles": PROFILES,
        "export.run": {"ok": True, "result": {"written": written, "bytes": 42, "findings": ["f"], "message": "blocked"}},
        "roundtrip.stamp": stamp or {"ok": False},
    }
    return install_engine(monkeypatch, replies)


def test_routes_refuse_a_caller_without_the_window_key(anon_client):
    assert anon_client.get("/api/gof").status_code == 403
    assert anon_client.post("/api/gof/send", json={"target": "unity"}).status_code == 403
    assert anon_client.post("/api/gof/import", json={"file": "a.glb"}).status_code == 403


def test_inbox_keeps_only_entries_meant_for_the_rig(data_dir, tmp_path):
    folder = tmp_path / "gof-in"
    inbox_manifest(folder, [
        {"file": "a.glb", "sent": 5},
        {"file": "b.fbx", "target": "formrig"},
        {"file": "c.fbx"},
        {"file": "../d.glb"},
        {"file": "e.bin", "format": "glb"},
        "junk",
    ])
    (folder / "a.glb").write_bytes(b"x")
    out = gof.inbox()
    assert [e["file"] for e in out["entries"]] == ["a.glb", "b.fbx", "e.bin"]
    assert out["entries"][0]["present"] is True and out["entries"][1]["present"] is False
    assert out["exists"] is True


def test_status_reports_targets_and_services_that_do_not_answer(client):
    out = client.get("/api/gof").json()
    targets = {t["id"]: t for t in out["targets"]}
    assert targets["unity"] == {"id": "unity", "format": "fbx", "profile": "unity"}
    assert targets["formcraft"]["running"] is False
    assert out["returns"] == [] and out["send"]["objects"] == []


def test_probe_reads_the_version_and_keeps_the_answer_briefly(monkeypatch):
    opened = []

    class Opener:
        def open(self, url, timeout=None):
            opened.append(url)
            return io.BytesIO(b'{"version": "3.1.0"}')

    monkeypatch.setattr(gof, "_opener", Opener())
    monkeypatch.setenv("FORMCRAFT_PORT", "9001")
    assert gof._probe("formcraft") == {"running": True, "version": "3.1.0"}
    assert gof._probe("formcraft") == {"running": True, "version": "3.1.0"}
    assert opened == ["http://127.0.0.1:9001/api/health"]


def test_service_address_prefers_the_url_then_a_valid_port(monkeypatch):
    assert gof._service("formfabric") == "http://127.0.0.1:8280"
    monkeypatch.setenv("FORMFABRIC_PORT", "0")
    assert gof._service("formfabric") == "http://127.0.0.1:8280"
    monkeypatch.setenv("FORMFABRIC_PORT", "abc")
    assert gof._service("formfabric") == "http://127.0.0.1:8280"
    monkeypatch.setenv("FORMFABRIC_SERVICE", "http://host:1/ ")
    assert gof._service("formfabric") == "http://host:1"


def test_stem_keeps_ascii_letters_and_digits_only():
    assert gof._stem("Hero Rig 2") == "Hero_Rig_2"
    assert gof._stem("__caf" + chr(233) + "__") == "caf"
    assert gof._stem("***") == "FormRig"


def test_import_needs_the_engine(client, monkeypatch):
    install_engine(monkeypatch, available=False)
    assert client.post("/api/gof/import", json={"file": "a.glb"}).status_code == 503


@pytest.mark.parametrize("name", ["../a.glb", "a.txt", "missing.glb"])
def test_import_refuses_files_outside_the_folder_or_not_models(client, monkeypatch, tmp_path, name):
    fake = install_engine(monkeypatch)
    (tmp_path / "a.glb").write_bytes(b"x")
    (tmp_path / "gof-in").mkdir()
    (tmp_path / "gof-in" / "a.txt").write_text("x")
    assert client.post("/api/gof/import", json={"file": name}).status_code == 404
    assert fake.calls == []


def test_import_marks_the_entry_imported_at_its_send_time(client, monkeypatch, tmp_path):
    folder = tmp_path / "gof-in"
    inbox_manifest(folder, [{"file": "a.glb", "sent": 77}])
    (folder / "a.glb").write_bytes(b"x")
    fake = install_engine(monkeypatch, {"file.import": {"ok": True, "result": {"meshes": 1}}})
    out = client.post("/api/gof/import", json={"file": "a.glb"}).json()
    assert out == {"file": "a.glb", "imported": True, "summary": {"meshes": 1}}
    assert fake.calls == [("file.import", {"path": str(folder / "a.glb")})]
    assert gof.inbox()["entries"][0]["imported"] is True
    inbox_manifest(folder, [{"file": "a.glb", "sent": 78}])
    assert gof.inbox()["entries"][0]["imported"] is False


def test_import_passes_on_the_engine_message(client, monkeypatch, tmp_path):
    (tmp_path / "gof-in").mkdir()
    (tmp_path / "gof-in" / "a.fbx").write_bytes(b"x")
    install_engine(monkeypatch, {"file.import": {"ok": False, "error": {"message": "corrupt"}}})
    r = client.post("/api/gof/import", json={"file": "a.fbx"})
    assert (r.status_code, r.json()["detail"]) == (422, "corrupt")


def test_send_refuses_an_unknown_target(client, monkeypatch):
    send_engine(monkeypatch)
    assert client.post("/api/gof/send", json={"target": "maya"}).status_code == 422


def test_send_refuses_an_empty_document(client, monkeypatch):
    install_engine(monkeypatch, {"doc.summary": {"ok": True, "result": {"meshes": [], "skeleton": None}}})
    r = client.post("/api/gof/send", json={"target": "unity"})
    assert (r.status_code, r.json()["detail"]) == (422, "there is nothing to send")


def test_send_refuses_an_unknown_profile(client, monkeypatch):
    send_engine(monkeypatch)
    r = client.post("/api/gof/send", json={"target": "unity", "profile": "nope"})
    assert r.status_code == 422 and "nope" in r.json()["detail"]


def test_send_to_unreal_writes_the_manifest_with_centimetres_and_z_up(client, monkeypatch, data_dir):
    fake = send_engine(monkeypatch, stamp={"ok": True, "result": {"doc": "D9", "joints": ["root"]}})
    out = client.post("/api/gof/send", json={"target": "unreal"}).json()
    entry = out["entry"]
    assert entry["file"] == "Hero_Rig_unreal.fbx"
    assert (entry["units"], entry["up"], entry["scale"]) == ("cm", "z", 100.0)
    assert (entry["vertices"], entry["triangles"], entry["joints"], entry["skin"]) == (15, 6, 3, True)
    assert entry["returns"] is True and entry["doc"] == "D9"
    assert entry["record"].startswith(".sends/")
    run = next(a for n, a in fake.calls if n == "export.run")
    assert run["path"] == str(data_dir / "GoF" / "Hero_Rig_unreal.fbx")
    manifest = json.loads((data_dir / "GoF" / "gof.json").read_text())
    assert manifest["gof"] == 1 and manifest["app"] == "formrig"
    assert [o["file"] for o in manifest["objects"]] == ["Hero_Rig_unreal.fbx"]


def test_send_to_blender_defaults_to_glb_in_metres(client, monkeypatch):
    fake = send_engine(monkeypatch)
    entry = client.post("/api/gof/send", json={"target": "blender", "name": "My Thing"}).json()["entry"]
    assert entry["file"] == "My_Thing_blender.glb"
    assert (entry["units"], entry["up"], entry["scale"], entry["returns"]) == ("m", "y", 1.0, False)
    assert "record" not in entry
    run = next(a for n, a in fake.calls if n == "export.run")
    assert run["options"] == {"format": "glb"}


def test_sending_again_replaces_the_entry_for_the_same_file(client, monkeypatch, data_dir):
    send_engine(monkeypatch)
    client.post("/api/gof/send", json={"target": "unity"})
    client.post("/api/gof/send", json={"target": "unity"})
    client.post("/api/gof/send", json={"target": "blender"})
    manifest = json.loads((data_dir / "GoF" / "gof.json").read_text())
    assert sorted(o["file"] for o in manifest["objects"]) == ["Hero_Rig_blender.glb", "Hero_Rig_unity.fbx"]


def test_send_reports_an_export_that_wrote_nothing(client, monkeypatch, data_dir):
    send_engine(monkeypatch, written=False)
    r = client.post("/api/gof/send", json={"target": "unity"})
    assert r.status_code == 422
    assert r.json()["detail"] == "blocked" and r.json()["findings"] == ["f"]
    assert not (data_dir / "GoF" / "gof.json").exists()


def test_return_routes_validate_the_method(client):
    assert client.post("/api/gof/return/apply", json={"manifest": "/x.frgreturn", "method": "magic"}).status_code == 422


def test_return_dismiss_route_refuses_a_relative_path(client):
    r = client.post("/api/gof/return/dismiss", json={"manifest": "x.frgreturn"})
    assert r.status_code == 422
