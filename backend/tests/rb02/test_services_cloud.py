import io
import json
import stat
import urllib.error

import pytest

from app.core import outbound, prefs
from app.services import cloud, secrets


class Store:
    priority = 1

    def __init__(self, broken=False, lossy=False):
        self.data = {}
        self.broken = broken
        self.lossy = lossy

    def get_password(self, service, name):
        return self.data.get((service, name))

    def set_password(self, service, name, value):
        if self.broken:
            raise RuntimeError("locked")
        if not self.lossy:
            self.data[(service, name)] = value

    def delete_password(self, service, name):
        if self.broken:
            raise RuntimeError("locked")
        self.data.pop((service, name), None)


def use_store(monkeypatch, store):
    monkeypatch.setattr(secrets, "_store", lambda: store)
    return store


class Box:
    def __init__(self, value=None):
        self.value = value

    def read(self):
        return self.value

    def write(self, value):
        self.value = value

    def clear(self):
        self.value = None


def online():
    prefs.update({"local_only": False})


class Reply(io.BytesIO):
    def __init__(self, status, body):
        super().__init__(body)
        self.status = status


def test_without_a_password_store_keys_live_in_the_file(data_dir):
    assert secrets.where()["store"] == "file"
    box = Box()
    assert secrets.put("tripo", "k1", box.write, box.clear) == "file"
    assert secrets.get("tripo", box.read, box.clear) == "k1"


def test_a_working_store_takes_the_key_and_clears_the_file(monkeypatch):
    store = use_store(monkeypatch, Store())
    box = Box("old")
    assert secrets.put("meshy", "new", box.write, box.clear) == "system"
    assert box.value is None
    assert secrets.get("meshy", box.read, box.clear) == "new"
    assert secrets.where()["store"] == "system"
    assert store.data[(secrets.SERVICE, "meshy")] == "new"


def test_a_failing_store_keeps_the_key_in_the_file(monkeypatch):
    use_store(monkeypatch, Store(broken=True))
    box = Box()
    assert secrets.put("meshy", "v", box.write, box.clear) == "file"
    assert box.value == "v"


def test_a_store_that_does_not_keep_the_value_falls_back_to_the_file(monkeypatch):
    use_store(monkeypatch, Store(lossy=True))
    box = Box()
    assert secrets.put("meshy", "v", box.write, box.clear) == "file"
    assert secrets.get("meshy", box.read, box.clear) == "v"
    assert box.value == "v"


def test_a_file_key_moves_into_the_store_on_first_read(monkeypatch):
    store = use_store(monkeypatch, Store())
    box = Box("legacy")
    assert secrets.get("tripo", box.read, box.clear) == "legacy"
    assert box.value is None
    assert store.data[(secrets.SERVICE, "tripo")] == "legacy"


def test_delete_clears_both_places_even_when_the_store_fails(monkeypatch):
    use_store(monkeypatch, Store(broken=True))
    box = Box("x")
    secrets.delete("tripo", box.clear)
    assert box.value is None


def test_unknown_providers_are_refused_with_404(data_dir):
    with pytest.raises(cloud.CloudError) as e:
        cloud.key_of("acme")
    assert e.value.status == 404


@pytest.mark.parametrize("key", ["short", "x" * 513, "has space inside", "tab\tkey12345"])
def test_save_key_refuses_text_that_is_not_a_key(data_dir, key):
    with pytest.raises(cloud.CloudError) as e:
        cloud.save_key("tripo", key)
    assert e.value.status == 400


def test_save_key_trims_and_stores_a_private_file(data_dir):
    out = cloud.save_key("meshy", "  abcdefgh12  ")
    path = data_dir / "keys" / "meshy.key"
    assert path.read_text() == "abcdefgh12"
    assert stat.S_IMODE(path.stat().st_mode) == 0o600
    assert stat.S_IMODE(path.parent.stat().st_mode) == 0o700
    assert cloud.key_of("meshy") == "abcdefgh12"
    configured = {p["id"]: p["configured"] for p in out["providers"]}
    assert configured == {"tripo": False, "meshy": True, "anything_world": False}
    assert out["keys"]["store"] == "file"


def test_forget_key_removes_it(data_dir):
    cloud.save_key("tripo", "abcdefgh12")
    cloud.forget_key("tripo")
    assert cloud.key_of("tripo") is None
    cloud.forget_key("tripo")


def test_base_url_honours_an_override_without_trailing_slash(monkeypatch):
    assert cloud.base_url("meshy") == "https://api.meshy.ai"
    monkeypatch.setenv("FORMRIG_CLOUD_BASE_MESHY", " http://local:9/ ")
    assert cloud.base_url("meshy") == "http://local:9"


def test_env_for_says_local_only_and_hands_out_no_key(data_dir):
    cloud.save_key("tripo", "abcdefgh12")
    assert cloud.env_for("tripo") == {"FORMRIG_LOCAL_ONLY": "1"}


def test_env_for_passes_the_key_and_override_when_online(data_dir, monkeypatch):
    online()
    cloud.save_key("tripo", "abcdefgh12")
    monkeypatch.setenv("FORMRIG_CLOUD_BASE_TRIPO", "http://stub")
    assert cloud.env_for("tripo") == {"FORMRIG_LOCAL_ONLY": "0", "FORMRIG_CLOUD_KEY": "abcdefgh12", "FORMRIG_CLOUD_BASE_TRIPO": "http://stub"}


def test_launch_env_refuses_when_local_only_or_without_a_key(data_dir):
    with pytest.raises(outbound.LocalOnlyError):
        cloud.launch_env("meshy")
    online()
    with pytest.raises(cloud.CloudError) as e:
        cloud.launch_env("meshy")
    assert e.value.status == 409
    cloud.save_key("meshy", "abcdefgh12")
    assert cloud.launch_env("meshy")["FORMRIG_CLOUD_KEY"] == "abcdefgh12"


def test_probe_requests_carry_the_key_the_way_each_provider_wants():
    tripo = cloud._probe("tripo", "K")
    assert tripo.full_url.endswith("/v3/account/balance") and tripo.get_header("Authorization") == "Bearer K"
    anything = cloud._probe("anything_world", "a b&c")
    assert anything.full_url.endswith("key=a%20b%26c")
    assert anything.get_header("Authorization") is None


def test_connection_test_refuses_while_local_only(data_dir, monkeypatch):
    cloud.save_key("meshy", "abcdefgh12")
    monkeypatch.setattr(outbound.urllib.request, "urlopen", lambda *a, **k: pytest.fail("network"))
    with pytest.raises(outbound.LocalOnlyError):
        cloud.test("meshy")


def test_connection_test_needs_a_saved_key(data_dir):
    online()
    with pytest.raises(cloud.CloudError) as e:
        cloud.test("meshy")
    assert e.value.status == 409


def test_connection_test_reads_the_tripo_balance(data_dir, monkeypatch):
    online()
    cloud.save_key("tripo", "abcdefgh12")
    body = json.dumps({"code": 0, "data": {"balance": 12, "frozen": 1}}).encode()
    monkeypatch.setattr(cloud.outbound, "urlopen", lambda req, purpose, timeout: Reply(200, body))
    assert cloud.test("tripo") == {"ok": True, "http": 200, "message": "Tripo accepted the key.", "detail": {"balance": 12, "frozen": 1}}


def test_a_tripo_error_code_counts_as_a_refusal_even_with_http_200(data_dir, monkeypatch):
    online()
    cloud.save_key("tripo", "abcdefgh12")
    monkeypatch.setattr(cloud.outbound, "urlopen", lambda *a: Reply(200, b'{"code": 1001}'))
    out = cloud.test("tripo")
    assert out["ok"] is False and out["http"] == 200


@pytest.mark.parametrize("code,word", [(401, "refused"), (403, "refused"), (402, "credits"), (429, "rate limiting"), (500, "HTTP 500")])
def test_http_errors_become_readable_refusals(data_dir, monkeypatch, code, word):
    online()
    cloud.save_key("meshy", "abcdefgh12")

    def fail(*a):
        raise urllib.error.HTTPError("u", code, "x", {}, io.BytesIO(b"not json"))

    monkeypatch.setattr(cloud.outbound, "urlopen", fail)
    out = cloud.test("meshy")
    assert out["ok"] is False and out["http"] == code and word in out["message"]


def test_an_unreachable_service_is_reported_without_a_status(data_dir, monkeypatch):
    online()
    cloud.save_key("anything_world", "abcdefgh12")

    def fail(*a):
        raise urllib.error.URLError("down")

    monkeypatch.setattr(cloud.outbound, "urlopen", fail)
    out = cloud.test("anything_world")
    assert out["ok"] is False and out["http"] is None and "URLError" in out["message"]
