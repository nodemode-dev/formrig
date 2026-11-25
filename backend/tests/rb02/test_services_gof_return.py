import json
import os

import pytest
from fastapi import HTTPException

from app.services import gof_return
from rb02_helpers import install_engine, write_return


@pytest.fixture
def published(monkeypatch):
    seen = []
    monkeypatch.setattr(gof_return.events, "publish", lambda kind, **payload: seen.append((kind, payload)))
    return seen


@pytest.fixture(autouse=True)
def fresh_cache(monkeypatch):
    monkeypatch.setattr(gof_return, "_cache", {})


def status_of(path):
    return json.loads((gof_return._state_path()).read_text())[str(path)]["status"]


def test_folders_live_under_the_data_folder(data_dir):
    assert gof_return.send_folder() == data_dir / "GoF"
    assert gof_return.return_folder() == data_dir / "GoF" / "Return"
    assert gof_return.records_folder() == data_dir / "GoF" / ".sends"


@pytest.mark.parametrize(
    "fields",
    [
        {"frgreturn": 2, "file": "a.fbx"},
        {"frgreturn": 1, "file": "../a.fbx"},
        {"frgreturn": 1, "file": "a.obj"},
        {"frgreturn": 1},
        {"frgreturn": 1, "file": 5},
    ],
)
def test_read_manifest_refuses_anything_but_a_return_naming_a_model_beside_it(data_dir, fields):
    path = data_dir / "x.frgreturn"
    (data_dir / "a.fbx").write_bytes(b"m")
    path.write_text(json.dumps(fields))
    with pytest.raises(HTTPException) as e:
        gof_return.read_manifest(path)
    assert e.value.status_code == 422


def test_read_manifest_reports_a_listed_file_that_is_not_there(data_dir):
    path = data_dir / "x.frgreturn"
    path.write_text(json.dumps({"frgreturn": 1, "file": "gone.GLB"}))
    with pytest.raises(HTTPException) as e:
        gof_return.read_manifest(path)
    assert e.value.status_code == 404


def test_read_manifest_accepts_a_glb_name_in_any_case(data_dir):
    path = write_return(data_dir, file="Hero.GLB")
    assert gof_return.read_manifest(path)["file"] == "Hero.GLB"


def test_manifest_paths_must_be_absolute_existing_return_files(data_dir):
    for raw, code in (("rel/x.frgreturn", 422), (str(data_dir / "x.json"), 422), (str(data_dir / "none.frgreturn"), 404)):
        with pytest.raises(HTTPException) as e:
            gof_return.dismiss(raw)
        assert e.value.status_code == code


def test_register_marks_a_new_return_and_announces_it(data_dir, published):
    path = write_return(gof_return.return_folder(), app="unity", send=4, doc="d1", sent=99)
    item = gof_return.register(str(path))
    assert item == {"manifest": str(path), "file": "hero.fbx", "app": "unity", "send": 4, "doc": "d1", "sent": 99, "status": "new"}
    assert published == [("gof.return", {"manifest": str(path), "file": "hero.fbx", "app": "unity", "status": "new"})]


def test_register_reopens_a_dismissed_return_only_when_announcing(data_dir, published):
    path = write_return(data_dir / "elsewhere")
    gof_return.register(str(path), announce=False)
    gof_return.dismiss(str(path))
    assert gof_return.register(str(path), announce=False)["status"] == "dismissed"
    assert published == []
    assert gof_return.register(str(path))["status"] == "new"
    assert len(published) == 1


def test_an_unknown_app_is_listed_as_other(data_dir, published):
    path = write_return(gof_return.return_folder(), app="maya")
    assert gof_return.register(str(path), announce=False)["app"] == "other"


def test_listing_skips_broken_manifests_and_orders_newest_first(data_dir, published):
    folder = gof_return.return_folder()
    write_return(folder, "Old", "old.glb", sent=10)
    write_return(folder, "New", "new.glb", sent=30)
    (folder / "Bad.frgreturn").write_text("not json")
    outside = write_return(data_dir / "outside", "Mid", "mid.gltf", sent=20)
    gof_return.register(str(outside), announce=False)
    assert [i["file"] for i in gof_return.listing()] == ["new.glb", "mid.gltf", "old.glb"]
    assert [i["status"] for i in gof_return.listing()] == ["new", "new", "new"]


def test_listing_drops_a_registered_return_whose_file_was_removed(data_dir, published):
    path = write_return(data_dir / "outside")
    gof_return.register(str(path), announce=False)
    path.unlink()
    assert gof_return.listing() == []


def test_inspect_needs_the_engine(data_dir, monkeypatch):
    install_engine(monkeypatch, available=False)
    path = write_return(data_dir)
    with pytest.raises(HTTPException) as e:
        gof_return.inspect(str(path))
    assert e.value.status_code == 503


def test_inspect_sends_the_model_and_send_record_and_keeps_a_summary(data_dir, monkeypatch):
    report = {"lined_up": True, "rows": {"edited": 3}, "joints": {"added": ["a", "b"], "renamed": ["c"]}, "shapes": {"changed": []}}
    fake = install_engine(monkeypatch, {"roundtrip.inspect": {"ok": True, "result": report}})
    gof_return.write_record({"id": 7, "name": "Hero", "sent": 5, "target": "unreal", "file": "hero.fbx"}, {"doc": "abc", "joints": ["root"]})
    path = write_return(data_dir / "r", app="unreal", send=7)
    out = gof_return.inspect(str(path))
    assert out == {"manifest": str(path), "report": report}
    name, args = fake.calls[0]
    assert name == "roundtrip.inspect"
    assert args["path"] == str((path.parent / "hero.fbx").resolve())
    assert args["engine"] == "unreal"
    assert args["record"]["joint_names"] == ["root"] and args["record"]["doc"] == "abc"
    kept = json.loads(gof_return._state_path().read_text())[str(path)]
    assert kept["status"] == "inspected"
    assert kept["summary"] == {"lined_up": True, "rows_edited": 3, "joints_added": 2, "joints_renamed": 1, "shapes_changed": 0}


def test_inspect_leaves_out_the_record_when_no_send_matches(data_dir, monkeypatch):
    fake = install_engine(monkeypatch)
    path = write_return(data_dir, send="not-a-number")
    gof_return.inspect(str(path))
    assert "record" not in fake.calls[0][1]
    assert fake.calls[0][1]["engine"] == "other"


@pytest.mark.parametrize("code,status", [("not_lined_up", 409), ("bad_file", 422)])
def test_engine_refusals_map_to_http_codes(data_dir, monkeypatch, code, status):
    install_engine(monkeypatch, {"roundtrip.inspect": {"ok": False, "error": {"code": code, "message": "nope"}}})
    path = write_return(data_dir)
    with pytest.raises(HTTPException) as e:
        gof_return.inspect(str(path))
    assert (e.value.status_code, e.value.detail) == (status, "nope")


def test_apply_passes_options_and_marks_the_return_applied(data_dir, monkeypatch):
    fake = install_engine(monkeypatch, {"roundtrip.apply": {"ok": True, "result": {"roundtrip": {"rows": {"edited": 1}}, "applied": ["rows"]}}})
    path = write_return(data_dir)
    out = gof_return.apply(str(path), shapes=True, method="transfer")
    assert out["applied"] == ["rows"]
    assert fake.calls[0][1]["shapes"] is True and fake.calls[0][1]["method"] == "transfer"
    assert status_of(path) == "applied"


def test_inspect_after_apply_keeps_the_applied_status(data_dir, monkeypatch):
    install_engine(monkeypatch)
    path = write_return(data_dir)
    gof_return.apply(str(path))
    gof_return.inspect(str(path))
    assert status_of(path) == "applied"


def test_write_record_and_record_for_round_trip(data_dir):
    rel = gof_return.write_record({"id": "12", "name": "N", "sent": 1, "target": "unity", "file": "n.fbx"}, {"doc": "D", "joints": ["a"], "extra": 1})
    assert rel == ".sends/12.json"
    record = gof_return.record_for(12)
    assert record["joint_names"] == ["a"] and "joints" not in record
    assert record["extra"] == 1 and record["target"] == "unity"
    assert gof_return.record_for("12") == record
    assert gof_return.record_for(None) is None
    assert gof_return.record_for(13) is None


def test_scan_registers_a_return_only_once_it_has_settled(data_dir, published):
    path = write_return(gof_return.return_folder())
    gof_return._scan()
    assert published == []
    gof_return._scan()
    assert [p[1]["manifest"] for p in published] == [str(path)]
    gof_return._scan()
    assert len(published) == 1


def test_scan_waits_again_when_the_file_changes_between_looks(data_dir, published):
    path = write_return(gof_return.return_folder())
    gof_return._scan()
    path.write_text(path.read_text() + " ")
    os.utime(path, (1, 1))
    gof_return._scan()
    assert published == []


def test_publish_and_retract_engine_file(data_dir, monkeypatch):
    monkeypatch.setenv("FORMRIG_PORT", "9123")
    gof_return.publish_engine()
    data = json.loads((data_dir / "engine.json").read_text())
    assert data["port"] == 9123 and data["pid"] == os.getpid()
    assert data["return"] == str(gof_return.return_folder())
    gof_return.retract_engine()
    assert not (data_dir / "engine.json").exists()


def test_retract_engine_leaves_another_process_file(data_dir):
    (data_dir / "engine.json").write_text(json.dumps({"pid": os.getpid() + 1}))
    gof_return.retract_engine()
    assert (data_dir / "engine.json").exists()
