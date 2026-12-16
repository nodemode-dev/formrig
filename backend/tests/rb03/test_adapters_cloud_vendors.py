import io
import json
import types
import urllib.error

import pytest

from rb03_helpers import capture, lines, load

KEY = "sk-rb03+secret/key"
GLB = b"glTF\x02\x00\x00\x00rigged"


LOADED = []


def vendor(monkeypatch, name, relative):
    module = load(name, relative)
    monkeypatch.setattr(module.cancel, "wait", lambda timeout=None: False)
    LOADED[:] = [m for m in LOADED if m.__name__ != module.__name__] + [module]
    return module


def given_key(monkeypatch, module, value):
    monkeypatch.setitem(module.given, "key", value.strip())


@pytest.fixture
def tripo(monkeypatch):
    return vendor(monkeypatch, "rb03_tripo", "tripo/adapter.py")


@pytest.fixture
def meshy(monkeypatch):
    return vendor(monkeypatch, "rb03_meshy", "meshy/adapter.py")


@pytest.fixture
def anything(monkeypatch):
    return vendor(monkeypatch, "rb03_anything_world", "anything_world/adapter.py")


def online(monkeypatch):
    monkeypatch.setenv("FORMRIG_LOCAL_ONLY", "0")
    for module in LOADED:
        given_key(monkeypatch, module, KEY)


class Server:
    def __init__(self, routes):
        self.routes = {k: list(v) if isinstance(v, list) else [v] for k, v in routes.items()}
        self.calls = []

    def __call__(self, method, url, headers=None, body=None, timeout=120):
        self.calls.append({"method": method, "url": url, "headers": headers or {}, "body": body})
        for (m, fragment), answers in self.routes.items():
            if m == method and fragment in url:
                answer = answers.pop(0) if len(answers) > 1 else answers[0]
                if callable(answer):
                    answer = answer()
                status, payload = answer
                return status, payload if isinstance(payload, bytes) else json.dumps(payload).encode()
        raise AssertionError(f"unexpected {method} {url}")


def serve(monkeypatch, module, routes):
    server = Server(routes)
    monkeypatch.setattr(module, "http", server)
    return server


def mesh(tmp_path, data=GLB):
    path = tmp_path / "in.glb"
    path.write_bytes(data)
    return path


def go(module, monkeypatch, tmp_path, options=None, mesh_path=None):
    out = capture(monkeypatch)
    module.run({"mesh_glb": str(mesh_path or mesh(tmp_path)), "out_dir": str(tmp_path / "out"), "options": options or {}})
    return lines(out)


@pytest.mark.parametrize("fixture", ["tripo", "meshy", "anything"])
def test_a_cloud_vendor_is_unavailable_while_local_only_is_on_or_without_a_key(fixture, request, monkeypatch):
    module = request.getfixturevalue(fixture)
    monkeypatch.delenv("FORMRIG_LOCAL_ONLY", raising=False)
    given_key(monkeypatch, module, "")
    out = module.probe()
    assert out["available"] is False and len(out["reasons"]) == 2 and out["device"] is None
    monkeypatch.setenv("FORMRIG_LOCAL_ONLY", "0")
    given_key(monkeypatch, module, "  ")
    assert len(module.probe()["reasons"]) == 1
    online(monkeypatch)
    assert module.probe() == {"available": True, "device": None, "reasons": [], "vram_gb": None}
    assert module.describe()["kind"] == "cloud"


@pytest.mark.parametrize("fixture", ["tripo", "meshy", "anything"])
def test_a_run_never_contacts_the_vendor_while_local_only_is_on(fixture, request, monkeypatch, tmp_path):
    module = request.getfixturevalue(fixture)
    given_key(monkeypatch, module, KEY)
    monkeypatch.delenv("FORMRIG_LOCAL_ONLY", raising=False)
    server = serve(monkeypatch, module, {})
    answers = go(module, monkeypatch, tmp_path)
    assert answers[-1]["error"].startswith("Local only is on") and answers[-1]["cancelled"] is False
    monkeypatch.setenv("FORMRIG_LOCAL_ONLY", "0")
    given_key(monkeypatch, module, "")
    answers = go(module, monkeypatch, tmp_path)
    assert "API key" in answers[-1]["error"]
    assert server.calls == []


@pytest.mark.parametrize("fixture", ["tripo", "meshy", "anything"])
def test_a_run_needs_an_existing_mesh_and_an_output_folder(fixture, request, monkeypatch, tmp_path):
    module = request.getfixturevalue(fixture)
    online(monkeypatch)
    server = serve(monkeypatch, module, {})
    answers = go(module, monkeypatch, tmp_path, mesh_path=tmp_path / "missing.glb")
    assert answers == [{"error": "mesh_glb and out_dir are required", "cancelled": False}]
    assert server.calls == []


@pytest.mark.parametrize("fixture", ["tripo", "meshy", "anything"])
def test_scrub_hides_the_key_in_messages(fixture, request, monkeypatch):
    module = request.getfixturevalue(fixture)
    given_key(monkeypatch, module, KEY)
    assert module.scrub(f"bad key {KEY} here") == "bad key [key] here"
    given_key(monkeypatch, module, "")
    assert module.scrub("plain") == "plain"


@pytest.mark.parametrize("fixture, value, expected", [("tripo", "bad", 2.0), ("meshy", "bad", 3.0), ("anything", "bad", 5.0), ("tripo", "0", 0.05), ("meshy", "1.5", 1.5)])
def test_the_poll_interval_falls_back_on_bad_values_and_has_a_floor(fixture, value, expected, request, monkeypatch):
    module = request.getfixturevalue(fixture)
    monkeypatch.setenv("FORMRIG_CLOUD_POLL", value)
    assert module.interval() == expected


@pytest.mark.parametrize("fixture, env", [("tripo", "FORMRIG_CLOUD_BASE_TRIPO"), ("meshy", "FORMRIG_CLOUD_BASE_MESHY"), ("anything", "FORMRIG_CLOUD_BASE_ANYTHING_WORLD")])
def test_the_base_address_can_be_overridden_and_loses_its_trailing_slash(fixture, env, request, monkeypatch):
    module = request.getfixturevalue(fixture)
    assert module.base() == module.DEFAULT_BASE
    monkeypatch.setenv(env, "http://127.0.0.1:9/api/")
    assert module.base() == "http://127.0.0.1:9/api"


@pytest.mark.parametrize("fixture, word", [("tripo", "Tripo"), ("meshy", "Meshy"), ("anything", "Anything World")])
def test_http_maps_status_errors_to_answers_and_network_errors_to_failures(fixture, word, request, monkeypatch):
    module = request.getfixturevalue(fixture)

    def refuse(req, timeout=None):
        raise urllib.error.HTTPError(req.full_url, 418, "teapot", {}, io.BytesIO(b"short and stout"))

    monkeypatch.setattr(module.urllib.request, "urlopen", refuse)
    assert module.http("GET", "https://example.invalid/x") == (418, b"short and stout")

    def unreachable(req, timeout=None):
        raise urllib.error.URLError("down")

    monkeypatch.setattr(module.urllib.request, "urlopen", unreachable)
    with pytest.raises(module.Failure, match=f"could not reach {word}: URLError"):
        module.http("GET", "https://example.invalid/x")


@pytest.mark.parametrize("fixture", ["tripo", "meshy", "anything"])
def test_download_refuses_plain_http_and_files_that_are_not_gltf(fixture, request, monkeypatch, tmp_path):
    module = request.getfixturevalue(fixture)
    server = serve(monkeypatch, module, {("GET", "/good"): (200, GLB), ("GET", "/zip"): (200, b"PK\x03\x04"), ("GET", "/gone"): (404, b"")})
    target = tmp_path / "r.glb"
    with pytest.raises(module.Failure, match="not https"):
        module.download("http://cdn.example.invalid/good", str(target))
    assert server.calls == []
    with pytest.raises(module.Failure, match="HTTP 200"):
        module.download("https://cdn.example.invalid/zip", str(target))
    with pytest.raises(module.Failure, match="HTTP 404"):
        module.download("https://cdn.example.invalid/gone", str(target))
    assert not target.exists()
    module.download("https://cdn.example.invalid/good", str(target))
    assert target.read_bytes() == GLB


def tripo_ok(data):
    return (200, {"code": 0, "data": data})


def tripo_routes(check_output=None, rig_task=None):
    return {
        ("POST", "/v3/files"): tripo_ok({"file_token": "tok"}),
        ("POST", "/v3/animations/rig-check"): tripo_ok({"task_id": "check1"}),
        ("POST", "/v3/animations/rig"): tripo_ok({"task_id": "rig1"}),
        ("GET", "/v3/tasks/check1"): tripo_ok({"status": "success", "progress": 100, "output": check_output or {"riggable": True, "rig_type": "quadruped"}}),
        ("GET", "/v3/tasks/rig1"): [
            tripo_ok({"status": "running", "progress": 40}),
            tripo_ok(rig_task or {"status": "success", "progress": 100, "output": {"model_url": "https://cdn.example.invalid/r.glb"}, "credits_consumed": 25}),
        ],
        ("GET", "cdn.example.invalid"): (200, GLB),
    }


def test_tripo_rigs_a_mesh_end_to_end_with_the_rig_type_from_the_check(tripo, monkeypatch, tmp_path):
    online(monkeypatch)
    server = serve(monkeypatch, tripo, tripo_routes())
    answers = go(tripo, monkeypatch, tmp_path)
    result = answers[-1]["result"]
    assert result["skeleton"] == str(tmp_path / "out" / "tripo_rigged.glb")
    assert (tmp_path / "out" / "tripo_rigged.glb").read_bytes() == GLB
    assert "rig_type quadruped" in result["notes"] and "credits 25" in result["notes"] and "spec" not in result["notes"]
    rig = next(c for c in server.calls if c["url"].endswith("/v3/animations/rig"))
    payload = json.loads(rig["body"])
    assert payload == {"input": "tok", "model": tripo.OPTIONS["model"]["default"], "rig_type": "quadruped", "out_format": "glb"}
    assert all(c["headers"].get("Authorization") == f"Bearer {KEY}" for c in server.calls if "/v3/" in c["url"])
    upload = server.calls[0]
    assert upload["headers"]["Content-Type"].startswith("multipart/form-data; boundary=") and GLB in upload["body"]
    progress = [a["progress"] for a in answers if "progress" in a]
    assert progress == sorted(progress) and progress[-1] == 1.0


def test_tripo_adds_the_spec_for_a_biped_and_honours_a_chosen_rig_type(tripo, monkeypatch, tmp_path):
    online(monkeypatch)
    server = serve(monkeypatch, tripo, tripo_routes(check_output={"riggable": True, "rig_type": "avian"}))
    answers = go(tripo, monkeypatch, tmp_path, options={"rig_type": "biped", "spec": "mixamo"})
    payload = json.loads(next(c for c in server.calls if c["url"].endswith("/v3/animations/rig"))["body"])
    assert payload["rig_type"] == "biped" and payload["spec"] == "mixamo"
    assert "spec mixamo" in answers[-1]["result"]["notes"]


def test_tripo_stops_when_the_mesh_cannot_be_rigged(tripo, monkeypatch, tmp_path):
    online(monkeypatch)
    server = serve(monkeypatch, tripo, tripo_routes(check_output={"riggable": False}))
    answers = go(tripo, monkeypatch, tmp_path)
    assert answers[-1]["error"] == "Tripo says this mesh cannot be rigged"
    assert not any(c["url"].endswith("/v3/animations/rig") for c in server.calls)


def test_tripo_refuses_an_unknown_rig_type(tripo, monkeypatch, tmp_path):
    online(monkeypatch)
    serve(monkeypatch, tripo, tripo_routes())
    assert go(tripo, monkeypatch, tmp_path, options={"rig_type": "dragon"})[-1]["error"] == "unsupported rig_type"


def test_tripo_reports_a_failed_task_with_its_detail_and_code(tripo, monkeypatch, tmp_path):
    online(monkeypatch)
    serve(monkeypatch, tripo, tripo_routes(rig_task={"status": "banned", "error_message": "policy", "error_code": 2010}))
    assert go(tripo, monkeypatch, tmp_path)[-1]["error"] == "Tripo task banned: policy (error 2010)"


def test_tripo_reports_a_refusal_with_the_vendor_message_and_hides_the_key(tripo, monkeypatch, tmp_path):
    online(monkeypatch)
    serve(monkeypatch, tripo, {("POST", "/v3/files"): (401, {"code": 1002, "message": f"bad key {KEY}", "suggestion": "Check the key"})})
    error = go(tripo, monkeypatch, tmp_path)[-1]["error"]
    assert error == "Tripo refused the request (HTTP 401, code 1002): bad key [key]. Check the key"


def test_tripo_treats_a_success_status_without_code_zero_as_a_refusal(tripo, monkeypatch, tmp_path):
    online(monkeypatch)
    serve(monkeypatch, tripo, {("POST", "/v3/files"): (200, b"<html>")})
    assert go(tripo, monkeypatch, tmp_path)[-1]["error"].startswith("Tripo refused the request (HTTP 200, code None)")


def test_tripo_reports_a_finished_task_without_a_model_address(tripo, monkeypatch, tmp_path):
    online(monkeypatch)
    serve(monkeypatch, tripo, tripo_routes(rig_task={"status": "success", "output": {}}))
    assert go(tripo, monkeypatch, tmp_path)[-1]["error"] == "Tripo finished without a model_url"


def test_tripo_cancel_during_polling_is_reported_as_cancelled(tripo, monkeypatch, tmp_path):
    online(monkeypatch)
    routes = tripo_routes()

    def running():
        tripo.cancel.set()
        return tripo_ok({"status": "running", "progress": 10})

    routes[("GET", "/v3/tasks/rig1")] = running
    serve(monkeypatch, tripo, routes)
    assert go(tripo, monkeypatch, tmp_path)[-1] == {"error": "cancelled", "cancelled": True}


def test_tripo_gives_up_when_the_task_outlives_the_time_limit(tripo, monkeypatch, tmp_path):
    online(monkeypatch)
    routes = tripo_routes()
    routes[("GET", "/v3/tasks/rig1")] = tripo_ok({"status": "queued"})
    serve(monkeypatch, tripo, routes)
    clock = iter(range(0, 10000, 100))
    monkeypatch.setattr(tripo, "time", types.SimpleNamespace(time=lambda: next(clock)))
    assert go(tripo, monkeypatch, tmp_path, options={"timeout_s": 150})[-1]["error"] == "Tripo did not finish in time"


def test_tripo_uploads_large_files_through_a_presigned_address_and_refuses_huge_ones(tripo, monkeypatch, tmp_path):
    online(monkeypatch)
    path = mesh(tmp_path)
    server = serve(monkeypatch, tripo, {("POST", "/v3/files/presign"): tripo_ok({"presigned_url": "https://store.example.invalid/put", "file_token": "big"}), ("PUT", "store.example.invalid"): (200, b"")})
    monkeypatch.setattr(tripo.os.path, "getsize", lambda p: tripo.MULTIPART_LIMIT + 1)
    assert tripo.upload(str(path)) == "big"
    assert server.calls[-1]["method"] == "PUT" and server.calls[-1]["body"] == GLB
    monkeypatch.setattr(tripo.os.path, "getsize", lambda p: tripo.FILE_LIMIT + 1)
    with pytest.raises(tripo.Failure, match="150 MB"):
        tripo.upload(str(path))


def test_tripo_reports_storage_refusing_a_presigned_upload(tripo, monkeypatch, tmp_path):
    online(monkeypatch)
    path = mesh(tmp_path)
    serve(monkeypatch, tripo, {("POST", "/v3/files/presign"): tripo_ok({"presigned_url": "https://store.example.invalid/put", "file_token": "big"}), ("PUT", "store.example.invalid"): (403, b"")})
    monkeypatch.setattr(tripo.os.path, "getsize", lambda p: tripo.MULTIPART_LIMIT + 1)
    with pytest.raises(tripo.Failure, match="HTTP 403"):
        tripo.upload(str(path))


def test_an_unexpected_error_is_reported_without_its_detail(tripo, monkeypatch, tmp_path):
    online(monkeypatch)

    def boom(*a, **k):
        raise KeyError(KEY)

    monkeypatch.setattr(tripo, "http", boom)
    answers = go(tripo, monkeypatch, tmp_path)
    assert answers[-1] == {"error": "unexpected failure: KeyError"}


def meshy_routes(task=None):
    return {
        ("POST", "/openapi/v1/rigging"): (202, {"result": "t1"}),
        ("GET", "/openapi/v1/rigging/t1"): [
            (200, {"status": "PENDING", "progress": 0}),
            (200, task or {"status": "SUCCEEDED", "progress": 100, "result": {"rigged_character_glb_url": "https://cdn.example.invalid/r.glb"}, "consumed_credits": 5}),
        ],
        ("GET", "cdn.example.invalid"): (200, GLB),
    }


def test_meshy_sends_the_mesh_inline_and_downloads_the_rig(meshy, monkeypatch, tmp_path):
    online(monkeypatch)
    server = serve(monkeypatch, meshy, meshy_routes())
    answers = go(meshy, monkeypatch, tmp_path, options={"height_meters": 1.2})
    result = answers[-1]["result"]
    assert (tmp_path / "out" / "meshy_rigged.glb").read_bytes() == GLB
    assert result["notes"] == "Meshy auto-rig, height_meters 1.2, credits 5"
    sent = json.loads(server.calls[0]["body"])
    assert sent["height_meters"] == 1.2
    assert sent["model_url"].startswith("data:application/octet-stream;base64,")
    stages = [a["stage"] for a in answers if "stage" in a]
    assert "waiting in the Meshy queue" in stages and "rigging on Meshy" in stages


def test_meshy_refuses_a_negative_height_and_a_file_that_is_not_glb(meshy, monkeypatch, tmp_path):
    online(monkeypatch)
    server = serve(monkeypatch, meshy, meshy_routes())
    assert go(meshy, monkeypatch, tmp_path, options={"height_meters": -1})[-1]["error"] == "height_meters cannot be negative"
    obj = mesh(tmp_path, b"v 0 0 0\n")
    assert go(meshy, monkeypatch, tmp_path, mesh_path=obj)[-1]["error"] == "Meshy rigging takes a binary .glb file"
    assert server.calls == []


@pytest.mark.parametrize("status, fragment", [(402, "no credits"), (422, "pose estimation failed"), (500, "unexpected answer")])
def test_meshy_explains_each_refusal_status(meshy, monkeypatch, tmp_path, status, fragment):
    online(monkeypatch)
    serve(monkeypatch, meshy, {("POST", "/openapi/v1/rigging"): (status, {"message": "detail"})})
    error = go(meshy, monkeypatch, tmp_path)[-1]["error"]
    assert error.startswith(f"Meshy refused the request (HTTP {status}): ") and fragment in error and error.endswith("(detail)")


def test_meshy_reports_a_failed_task_and_a_missing_task_id(meshy, monkeypatch, tmp_path):
    online(monkeypatch)
    serve(monkeypatch, meshy, meshy_routes(task={"status": "FAILED", "task_error": {"message": "not humanoid"}}))
    assert go(meshy, monkeypatch, tmp_path)[-1]["error"] == "Meshy task failed: not humanoid"
    serve(monkeypatch, meshy, {("POST", "/openapi/v1/rigging"): (200, {"result": ""})})
    assert go(meshy, monkeypatch, tmp_path)[-1]["error"] == "Meshy answered without a task id"


def test_meshy_refuses_an_inline_upload_over_the_limit(meshy, monkeypatch, tmp_path):
    monkeypatch.setattr(meshy, "DATA_URI_LIMIT", 40)
    with pytest.raises(meshy.Failure, match="at most 100 MB"):
        meshy.data_uri(str(mesh(tmp_path, GLB * 4)))


def anything_routes(entry=None, created=None):
    return {
        ("POST", "/rig"): (200, created or {"model_id": "m1"}),
        ("GET", "/user-processed-model"): [
            (403, {"code": "Still processing"}),
            (200, entry or {"model": {"rig": {"Glb": "https://cdn.example.invalid/r.glb", "fbx": "x"}}}),
        ],
        ("GET", "cdn.example.invalid"): (200, GLB),
    }


def form_fields(body):
    text = body.decode("latin-1")
    out = {}
    for part in text.split("Content-Disposition: form-data; name=\"")[1:]:
        name, _, rest = part.partition('"')
        if name != "files":
            out[name] = rest.split("\r\n\r\n", 1)[1].split("\r\n", 1)[0]
    return out


def test_anything_world_rigs_with_auto_classify_and_keeps_the_key_out_of_errors(anything, monkeypatch, tmp_path):
    online(monkeypatch)
    server = serve(monkeypatch, anything, anything_routes())
    answers = go(anything, monkeypatch, tmp_path, options={"symmetry": False})
    assert answers[-1]["result"]["notes"] == "Anything World /rig, auto_classify"
    assert (tmp_path / "out" / "anything_world_rigged.glb").read_bytes() == GLB
    fields = form_fields(server.calls[0]["body"])
    assert fields["auto_classify"] == "true" and "model_type" not in fields
    assert fields["symmetry"] == "false" and fields["auto_rotate"] == "false"
    assert fields["can_use_for_internal_improvements"] == "false"
    assert fields["key"] == KEY
    poll = server.calls[1]["url"]
    assert "id=m1" in poll


def test_anything_world_sends_a_given_model_type_instead_of_auto_classify(anything, monkeypatch, tmp_path):
    online(monkeypatch)
    server = serve(monkeypatch, anything, anything_routes())
    answers = go(anything, monkeypatch, tmp_path, options={"model_type": " cat "})
    fields = form_fields(server.calls[0]["body"])
    assert fields["model_type"] == "cat" and "auto_classify" not in fields
    assert answers[-1]["result"]["notes"] == "Anything World /rig, model_type cat"


def test_anything_world_reports_a_result_without_a_glb_rig(anything, monkeypatch, tmp_path):
    online(monkeypatch)
    serve(monkeypatch, anything, anything_routes(entry={"model": {"rig": {"fbx": "x", "glb": ""}}}))
    assert "without a GLB rig" in go(anything, monkeypatch, tmp_path)[-1]["error"]


def test_anything_world_rig_glb_finds_the_address_whatever_its_case(anything):
    assert anything.rig_glb({"model": {"rig": {"GLB": "u"}}}) == "u"
    assert anything.rig_glb({"model": {"rig": "u"}}) is None
    assert anything.rig_glb({"model": None}) is None


@pytest.mark.parametrize("status, payload, fragment", [(429, {"code": "x"}, "no credits are left"), (413, {}, "too large"), (500, {"error": "oops"}, "oops"), (200, {"nothing": 1}, "unexpected answer")])
def test_anything_world_explains_a_refused_upload(anything, monkeypatch, tmp_path, status, payload, fragment):
    online(monkeypatch)
    serve(monkeypatch, anything, {("POST", "/rig"): (status, payload)})
    error = go(anything, monkeypatch, tmp_path)[-1]["error"]
    assert error.startswith(f"Anything World refused the request (HTTP {status}") and fragment in error


def test_anything_world_scrub_also_hides_the_url_encoded_key(anything, monkeypatch):
    given_key(monkeypatch, anything, KEY)
    encoded = anything.urllib.parse.quote(KEY)
    assert encoded != KEY
    assert anything.scrub(f"GET /x?key={encoded}") == "GET /x?key=[key]"


def test_anything_world_stops_polling_on_a_refusal(anything, monkeypatch, tmp_path):
    online(monkeypatch)
    routes = anything_routes()
    routes[("GET", "/user-processed-model")] = (404, {"code": "missing"})
    serve(monkeypatch, anything, routes)
    error = go(anything, monkeypatch, tmp_path)[-1]["error"]
    assert error == "Anything World refused the request (HTTP 404, missing): not found"
