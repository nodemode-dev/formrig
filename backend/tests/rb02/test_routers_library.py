import base64
import json

import pytest

from app.addons.registry import AddonError
from app.routers import export, face, files, library
from rb02_helpers import install_engine


@pytest.fixture
def clips(tmp_path, monkeypatch):
    folder = tmp_path / "clips"
    folder.mkdir()
    monkeypatch.setenv("FORMRIG_CLIPS", str(folder))
    return folder


def index(folder, entries):
    (folder / "index.json").write_text(json.dumps(entries))


def test_clips_need_the_window_key(anon_client):
    assert anon_client.get("/api/library/clips").status_code == 403


def test_clips_list_bvh_files_and_paired_amc_files(client, clips):
    (clips / "walk.bvh").write_text("x")
    (clips / "run.amc").write_text("x")
    (clips / "run.asf").write_text("x")
    index(clips, [
        {"file": "walk.bvh", "name": "Walk", "licence": "CC0", "credit": "me"},
        {"file": "run.amc", "skeleton": "run.asf"},
    ])
    out = client.get("/api/library/clips").json()["clips"]
    assert out[0] == {"name": "Walk", "path": str((clips / "walk.bvh").resolve()), "licence": "CC0", "credit": "me"}
    assert out[1]["name"] == "run" and out[1]["skeleton"] == str((clips / "run.asf").resolve())


def test_clips_skip_unpaired_missing_and_escaping_entries(client, clips, tmp_path):
    (tmp_path / "outside.bvh").write_text("x")
    (clips / "lone.amc").write_text("x")
    (clips / "bad.amc").write_text("x")
    (tmp_path / "bad.asf").write_text("x")
    (clips / "notes.txt").write_text("x")
    index(clips, [
        {"file": "../outside.bvh"},
        {"file": "lone.amc"},
        {"file": "bad.amc", "skeleton": "../bad.asf"},
        {"file": "missing.bvh"},
        {"file": "notes.txt"},
    ])
    assert client.get("/api/library/clips").json() == {"clips": []}


@pytest.mark.parametrize("content", ["not json", '{"file": "a.bvh"}'])
def test_clips_survive_a_damaged_index(client, clips, content):
    (clips / "index.json").write_text(content)
    assert client.get("/api/library/clips").json() == {"clips": []}


def test_store_keeps_a_motion_file_under_a_safe_name(client, data_dir):
    r = client.post("/api/files/store", files={"file": ("..\\..\\evil walk.BVH", b"HIERARCHY")})
    out = r.json()
    assert r.status_code == 200
    assert out["kind"] == "motion" and out["bytes"] == 9
    assert out["path"] == str(data_dir / "imports" / out["name"])
    assert out["name"].endswith(".bvh") and "/" not in out["name"] and "\\" not in out["name"]
    assert (data_dir / "imports" / out["name"]).read_bytes() == b"HIERARCHY"


@pytest.mark.parametrize("name,kind", [("a.wav", "motion"), ("a.bvh", "audio"), ("a.fbx", "weights"), ("noext", "motion")])
def test_store_refuses_a_type_that_does_not_fit_the_kind(client, name, kind):
    r = client.post(f"/api/files/store?kind={kind}", files={"file": (name, b"x")})
    assert r.status_code == 415


def test_store_puts_audio_in_the_audio_folder_without_overwriting(client, data_dir):
    first = client.post("/api/files/store?kind=audio", files={"file": ("line.wav", b"1")}).json()
    second = client.post("/api/files/store?kind=audio", files={"file": ("line.wav", b"2")}).json()
    assert first["path"] != second["path"]
    assert (data_dir / "audio" / first["name"]).read_bytes() == b"1"
    assert (data_dir / "audio" / second["name"]).read_bytes() == b"2"


def test_store_refuses_an_oversized_upload_and_leaves_no_file(client, data_dir, monkeypatch):
    monkeypatch.setattr(files, "UPLOAD_LIMIT", 4)
    monkeypatch.setattr(files, "CHUNK", 2)
    r = client.post("/api/files/store", files={"file": ("big.bvh", b"0123456789")})
    assert r.status_code == 413
    assert not (data_dir / "imports" / "big.bvh").exists()


def test_store_refuses_a_caller_without_the_window_key(anon_client):
    assert anon_client.post("/api/files/store", files={"file": ("a.bvh", b"x")}).status_code == 403


@pytest.mark.parametrize("path,code", [("rel/a.usd", 422), ("/tmp/a.obj", 422), ("/no/such/dir/a.usda", 422)])
def test_usd_export_validates_the_target_path(client, path, code):
    r = client.post("/api/export/usd", json={"path": path})
    assert r.status_code == code


def test_usd_export_refuses_a_folder_named_like_a_usd_file(client, tmp_path):
    (tmp_path / "dir.usd").mkdir()
    r = client.post("/api/export/usd", json={"path": str(tmp_path / "dir.usd")})
    assert (r.status_code, r.json()["detail"]) == (422, "the path is not a file")


def test_usd_export_needs_the_engine_then_the_add_on(client, tmp_path, monkeypatch):
    target = str(tmp_path / "out.usdz")
    install_engine(monkeypatch, available=False)
    assert client.post("/api/export/usd", json={"path": target}).status_code == 503
    install_engine(monkeypatch)
    monkeypatch.setattr(export.usd, "status", lambda: {"installed": False})
    r = client.post("/api/export/usd", json={"path": target})
    assert r.status_code == 409 and r.json()["addon"] == "usd"


def test_usd_export_converts_the_engine_glb(client, tmp_path, monkeypatch):
    fake = install_engine(monkeypatch)
    monkeypatch.setattr(export.usd, "status", lambda: {"installed": True})
    seen = {}

    def convert(glb, target, name=None, version=""):
        seen.update(glb=glb, target=target, name=name)
        return {"bytes": 321}

    monkeypatch.setattr(export.usd, "convert", convert)
    target = tmp_path / "Hero.USDA"
    out = client.post("/api/export/usd", json={"path": str(target)}).json()
    assert out == {"path": str(target), "bytes": 321, "usd": {"bytes": 321}}
    assert fake.calls[0][0] == "file.export" and fake.calls[0][1]["format"] == "glb"
    assert seen["name"] == "Hero" and seen["glb"].name == "model.glb"


def test_usd_export_reports_engine_and_converter_failures(client, tmp_path, monkeypatch):
    monkeypatch.setattr(export.usd, "status", lambda: {"installed": True})
    install_engine(monkeypatch, {"file.export": {"ok": False, "error": {"message": "empty scene"}}})
    r = client.post("/api/export/usd", json={"path": str(tmp_path / "a.usd")})
    assert (r.status_code, r.json()["detail"]) == (422, "empty scene")
    install_engine(monkeypatch)

    def broken(*a, **k):
        raise AddonError("converter crashed")

    monkeypatch.setattr(export.usd, "convert", broken)
    r = client.post("/api/export/usd", json={"path": str(tmp_path / "a.usd")})
    assert (r.status_code, r.json()["detail"]) == (500, "converter crashed")


PNG = base64.b64encode(b"png").decode()


def views_reply(names=("front", "left", "right")):
    return {"ok": True, "result": {"views": [{"name": n, "png": PNG, "camera": {"view": [n], "proj": [1]}} for n in names]}}


def face_setup(monkeypatch, found, replies=None):
    fake = install_engine(monkeypatch, {"face.views": views_reply(), "face.landmarks.fuse": {"ok": True, "result": {"placed": 5}}, **(replies or {})})
    monkeypatch.setattr(face.mediapipe, "status", lambda: {"installed": True, "version": "0.1"})
    monkeypatch.setattr(face.mediapipe, "detect", lambda paths, confidence: [{"found": f, "points": [(0.5, 0.25)]} for f in found])
    return fake


@pytest.mark.parametrize("body", [{"count": 2}, {"count": 6}, {"size": 64}, {"confidence": 1.0}, {"forward": [0, 1]}])
def test_face_landmarks_validate_their_settings(client, body):
    assert client.post("/api/face/landmarks/ai", json=body).status_code == 422


def test_face_landmarks_need_the_add_on(client, monkeypatch):
    install_engine(monkeypatch)
    monkeypatch.setattr(face.mediapipe, "status", lambda: {"installed": False})
    r = client.post("/api/face/landmarks/ai", json={})
    assert r.status_code == 409 and r.json()["addon"] == "mediapipe"


def test_face_landmarks_fuse_only_views_with_a_face(client, monkeypatch):
    fake = face_setup(monkeypatch, [True, False, True])
    out = client.post("/api/face/landmarks/ai", json={"forward": [0, 0, 1], "dry_run": True}).json()
    assert out["placed"] == 5 and out["detector"] == "0.1"
    assert out["views"] == [{"view": "front", "found": True}, {"view": "left", "found": False}, {"view": "right", "found": True}]
    fuse = dict(fake.calls)["face.landmarks.fuse"]
    assert [v["camera"]["view"] for v in fuse["views"]] == [["front"], ["right"]]
    assert fuse["views"][0]["points"] == {"0": [0.5, 0.25]}
    assert fuse["forward"] == [0, 0, 1] and fuse["dry_run"] is True
    assert dict(fake.calls)["face.views"] == {"count": 3, "size": 512, "forward": [0, 0, 1]}


def test_face_landmarks_report_when_no_view_has_a_face(client, monkeypatch):
    fake = face_setup(monkeypatch, [False, False, False])
    r = client.post("/api/face/landmarks/ai", json={})
    assert r.status_code == 422 and len(r.json()["views"]) == 3
    assert "face.landmarks.fuse" not in fake.names()


def test_face_landmarks_refuse_when_the_document_changed_meanwhile(client, monkeypatch):
    fake = face_setup(monkeypatch, [True, True, True])

    def detect(paths, confidence):
        fake.epoch_value += 1
        return [{"found": True, "points": []} for _ in paths]

    monkeypatch.setattr(face.mediapipe, "detect", detect)
    assert client.post("/api/face/landmarks/ai", json={}).status_code == 409
    assert "face.landmarks.fuse" not in fake.names()


def test_face_landmarks_pass_on_engine_refusals(client, monkeypatch):
    face_setup(monkeypatch, [True], {"face.views": {"ok": False, "error": {"message": "no head"}}})
    r = client.post("/api/face/landmarks/ai", json={})
    assert (r.status_code, r.json()["detail"]) == (422, "no head")
