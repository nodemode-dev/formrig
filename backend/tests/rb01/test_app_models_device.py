import subprocess

import pytest

from app.models import device


@pytest.fixture
def fake_host(monkeypatch):
    state = {"gpu": None, "vram": None, "system": "Linux", "machine": "x86_64", "calls": 0}

    def nvidia():
        state["calls"] += 1
        return state["gpu"], state["vram"]

    monkeypatch.setattr(device, "_nvidia", nvidia)
    monkeypatch.setattr(device.platform, "system", lambda: state["system"])
    monkeypatch.setattr(device.platform, "machine", lambda: state["machine"])
    monkeypatch.setattr(device, "_cache", None)
    return state


def test_check_picks_cuda_when_the_gpu_is_big_enough(fake_host):
    fake_host.update(gpu="Card", vram=12.0)
    result = device.check({"cuda_min_vram_gb": 8, "cpu": True})
    assert result["ok"] and result["device"] == "cuda"
    assert result["reasons"] == [] and result["codes"] == []
    assert result["vram_gb"] == 12.0


def test_check_falls_back_to_cpu_when_the_gpu_is_too_small(fake_host):
    fake_host.update(gpu="Card", vram=4.0)
    assert device.check({"cuda_min_vram_gb": 8, "cpu": True})["device"] == "cpu"


def test_check_reports_low_vram_when_nothing_else_is_allowed(fake_host):
    fake_host.update(gpu="Card", vram=4.0)
    result = device.check({"cuda_min_vram_gb": 8})
    assert not result["ok"] and result["device"] is None
    assert result["codes"] == ["low_vram"]
    assert "4.0" in result["reasons"][0] and "8" in result["reasons"][0]


def test_check_reports_no_cuda_and_no_mps(fake_host):
    result = device.check({"cuda_min_vram_gb": 6.5, "mps": True})
    assert not result["ok"]
    assert result["codes"] == ["no_cuda"]
    assert len(result["reasons"]) == 2
    assert "6.5" in result["reasons"][0]


def test_check_reports_no_device_for_a_model_with_no_targets(fake_host):
    fake_host.update(gpu="Card", vram=24.0)
    result = device.check({})
    assert result["codes"] == ["no_device"]
    assert not result["ok"]


def test_check_uses_mps_on_apple_silicon(fake_host):
    fake_host.update(system="Darwin", machine="arm64")
    result = device.check({"cuda_min_vram_gb": 8, "mps": True, "cpu": True})
    assert result["device"] == "mps"
    assert result["host"]["mps"] is True


def test_check_does_not_use_mps_on_intel_macs(fake_host):
    fake_host.update(system="Darwin", machine="x86_64")
    assert device.check({"mps": True, "cpu": True})["device"] == "cpu"


def test_check_ignores_cuda_for_cpu_only_models(fake_host):
    fake_host.update(gpu="Card", vram=24.0)
    assert device.check({"cuda_min_vram_gb": 0, "cpu": True})["device"] == "cpu"


def test_check_accepts_none_for_numbers(fake_host):
    assert device.check({"cuda_min_vram_gb": None, "cpu": True})["device"] == "cpu"


def test_host_caches_the_probe_until_the_ttl_passes(fake_host, monkeypatch):
    now = [1000.0]
    monkeypatch.setattr(device.time, "monotonic", lambda: now[0])
    first = device.host()
    device.host()
    assert fake_host["calls"] == 1
    now[0] += device.TTL - 0.1
    device.host()
    assert fake_host["calls"] == 1
    now[0] += 0.2
    device.host()
    assert fake_host["calls"] == 2
    first["cuda"] = "tampered"
    assert device.host()["cuda"] is False


def test_host_describes_the_machine(fake_host):
    fake_host.update(gpu="Card", vram=8.0)
    info = device.host()
    assert info == {"cuda": True, "gpu": "Card", "vram_gb": 8.0, "mps": False, "cpu": True, "system": "Linux", "machine": "x86_64"}


class _Done:
    def __init__(self, stdout, returncode=0):
        self.stdout = stdout
        self.returncode = returncode


def _smi(monkeypatch, result=None, raises=None, exe="/usr/bin/nvidia-smi"):
    calls = []
    monkeypatch.setattr(device.shutil, "which", lambda name: exe)

    def run(args, **kwargs):
        calls.append(args)
        if raises is not None:
            raise raises
        return result

    monkeypatch.setattr(device.subprocess, "run", run)
    return calls


def test_nvidia_absent_means_no_gpu(monkeypatch):
    calls = _smi(monkeypatch, exe=None)
    assert device._nvidia() == (None, None)
    assert calls == []


def test_nvidia_picks_the_card_with_most_memory(monkeypatch):
    _smi(monkeypatch, _Done("Small, Card, 4096\nBig Card, 24576\nbroken line, n/a\n"))
    assert device._nvidia() == ("Big Card", 24.0)


def test_nvidia_rounds_memory_to_one_decimal(monkeypatch):
    _smi(monkeypatch, _Done("Card, 11019\n"))
    assert device._nvidia() == ("Card", 10.8)


@pytest.mark.parametrize("result", [_Done("Card, 8192", returncode=1), _Done("   "), _Done("garbage\n")])
def test_nvidia_failures_mean_no_gpu(monkeypatch, result):
    _smi(monkeypatch, result)
    assert device._nvidia() == (None, None)


@pytest.mark.parametrize("error", [OSError("gone"), subprocess.TimeoutExpired("nvidia-smi", 10)])
def test_nvidia_errors_mean_no_gpu(monkeypatch, error):
    _smi(monkeypatch, raises=error)
    assert device._nvidia() == (None, None)
