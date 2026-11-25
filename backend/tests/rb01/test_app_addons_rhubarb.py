import json
import subprocess
import zipfile
from pathlib import Path

import pytest

from app.addons import rhubarb
from app.addons.registry import AddonError


def test_command_builds_the_argument_list():
    line = rhubarb.command(Path("/x/rhubarb"), Path("/a/in.wav"), None, "phonetic", "GX")
    assert line == ["/x/rhubarb", "-f", "json", "--machineReadable", "-r", "phonetic", "--extendedShapes", "GX", "/a/in.wav"]


def test_command_passes_the_dialog_before_the_audio():
    line = rhubarb.command(Path("/x/rhubarb"), Path("/a/in.wav"), Path("/t/d.txt"), "pocketSphinx", "")
    assert line[-3:] == ["-d", "/t/d.txt", "/a/in.wav"]
    assert line[line.index("--extendedShapes") + 1] == ""


@pytest.mark.parametrize("recognizer", ["", "PHONETIC", "sphinx", "phonetic; rm"])
def test_command_refuses_unknown_recognizers(recognizer):
    with pytest.raises(AddonError, match="recognizer"):
        rhubarb.command(Path("r"), Path("a"), None, recognizer, "GHX")


@pytest.mark.parametrize("extended", ["A", "ghx", "G H", "GHX\n", "--x"])
def test_command_refuses_extended_shapes_outside_g_h_x(extended):
    with pytest.raises(AddonError, match="extended"):
        rhubarb.command(Path("r"), Path("a"), None, "phonetic", extended)


def test_parse_cues_sorts_cues_and_reads_the_duration():
    text = json.dumps({"metadata": {"duration": 2.5}, "mouthCues": [{"start": 1.0, "end": 2.0, "value": "B"}, {"start": 0, "end": 1, "value": "X"}]})
    out = rhubarb.parse_cues(text)
    assert out["cues"] == [{"start": 0.0, "end": 1.0, "value": "X"}, {"start": 1.0, "end": 2.0, "value": "B"}]
    assert out["duration"] == 2.5


def test_parse_cues_falls_back_to_the_last_cue_end_for_duration():
    text = json.dumps({"metadata": {"duration": "long"}, "mouthCues": [{"start": "0.5", "end": "0.75", "value": "A"}]})
    assert rhubarb.parse_cues(text) == {"cues": [{"start": 0.5, "end": 0.75, "value": "A"}], "duration": 0.75}
    text = json.dumps({"mouthCues": [{"start": 0, "end": 0, "value": "H"}]})
    assert rhubarb.parse_cues(text)["duration"] == 0.0


@pytest.mark.parametrize("text", ["not json", "[]", "{}", '{"mouthCues": []}', '{"mouthCues": "A"}'])
def test_parse_cues_refuses_output_without_cues(text):
    with pytest.raises(AddonError):
        rhubarb.parse_cues(text)


@pytest.mark.parametrize(
    "cue",
    [
        {"start": 0, "end": 1},
        {"start": 0, "value": "A"},
        {"start": "soon", "end": 1, "value": "A"},
        {"start": None, "end": 1, "value": "A"},
        "A",
    ],
)
def test_parse_cues_refuses_malformed_cues(cue):
    with pytest.raises(AddonError, match="malformed"):
        rhubarb.parse_cues(json.dumps({"mouthCues": [cue]}))


@pytest.mark.parametrize(
    "cue",
    [
        {"start": 0, "end": 1, "value": "Z"},
        {"start": 0, "end": 1, "value": "AB"},
        {"start": 0, "end": 1, "value": ""},
        {"start": -0.1, "end": 1, "value": "A"},
        {"start": 2, "end": 1, "value": "A"},
        {"start": "nan", "end": 1, "value": "A"},
    ],
)
def test_parse_cues_refuses_cues_out_of_range(cue):
    with pytest.raises(AddonError, match="out of range"):
        rhubarb.parse_cues(json.dumps({"mouthCues": [cue]}))


def test_failure_reads_the_last_failure_event():
    stderr = "\n".join([json.dumps({"type": "progress", "value": 0.5}), "noise", json.dumps({"type": "failure", "reason": "first"}), json.dumps({"type": "failure", "reason": "bad audio"})])
    assert rhubarb._failure(stderr) == "bad audio"


def test_failure_falls_back_to_the_tail_of_the_error_text():
    assert rhubarb._failure("x" * 500 + "end") == ("x" * 500 + "end")[-300:]
    assert rhubarb._failure("   ") == "no error text"


def _zip(path, names):
    with zipfile.ZipFile(path, "w") as z:
        for name in names:
            z.writestr(name, "data")
    return path


def test_unpack_extracts_a_safe_archive(tmp_path):
    archive = _zip(tmp_path / "a.zip", ["rhubarb/rhubarb", "rhubarb/res/model.txt"])
    rhubarb._unpack(archive, tmp_path / "app")
    assert (tmp_path / "app" / "rhubarb" / "res" / "model.txt").read_text() == "data"


@pytest.mark.parametrize("name", ["../evil.txt", "ok/../../evil.txt", "/abs/evil.txt"])
def test_unpack_refuses_paths_outside_the_folder(tmp_path, name):
    archive = _zip(tmp_path / "a.zip", ["good.txt", name])
    with pytest.raises(AddonError, match="outside"):
        rhubarb._unpack(archive, tmp_path / "app")
    assert not (tmp_path / "app" / "good.txt").exists()
    assert not (tmp_path / "evil.txt").exists()


def test_find_exe_needs_the_res_folder_beside_the_program(tmp_path, monkeypatch):
    monkeypatch.setattr(rhubarb.os, "name", "posix")
    lone = tmp_path / "a" / "rhubarb"
    lone.parent.mkdir()
    lone.write_text("")
    with pytest.raises(AddonError, match="res folder"):
        rhubarb._find_exe(tmp_path)
    real = tmp_path / "b" / "rhubarb"
    (tmp_path / "b" / "res").mkdir(parents=True)
    real.write_text("")
    assert rhubarb._find_exe(tmp_path) == real


def _release(*names):
    return {"assets": [{"name": n, "browser_download_url": rhubarb.DOWNLOAD_PREFIX + "v1/" + n} for n in names]}


def test_pick_asset_chooses_the_archive_for_this_system(monkeypatch):
    monkeypatch.setattr(rhubarb.sys, "platform", "linux")
    monkeypatch.setattr(rhubarb.platform, "machine", lambda: "AMD64")
    release = _release("Rhubarb-1.0-macOS.zip", "Rhubarb-1.0-Linux.tar.gz", "Rhubarb-1.0-Linux.zip")
    assert rhubarb._pick_asset(release)["name"] == "Rhubarb-1.0-Linux.zip"


def test_pick_asset_refuses_downloads_from_other_hosts(monkeypatch):
    monkeypatch.setattr(rhubarb.sys, "platform", "darwin")
    release = {"assets": [{"name": "Rhubarb-1.0-macOS.zip", "browser_download_url": "https://evil.example/Rhubarb-1.0-macOS.zip"}]}
    with pytest.raises(AddonError, match="no macOS archive"):
        rhubarb._pick_asset(release)


def test_pick_asset_refuses_unsupported_systems_and_machines(monkeypatch):
    monkeypatch.setattr(rhubarb.sys, "platform", "freebsd")
    with pytest.raises(AddonError, match="operating system"):
        rhubarb._pick_asset(_release("Rhubarb-1.0-Linux.zip"))
    monkeypatch.setattr(rhubarb.sys, "platform", "win32")
    monkeypatch.setattr(rhubarb.platform, "machine", lambda: "ARM64")
    with pytest.raises(AddonError, match="x86-64"):
        rhubarb._pick_asset(_release("Rhubarb-1.0-Windows.zip"))


def test_pick_asset_allows_any_machine_on_macos(monkeypatch):
    monkeypatch.setattr(rhubarb.sys, "platform", "darwin")
    monkeypatch.setattr(rhubarb.platform, "machine", lambda: "arm64")
    assert rhubarb._pick_asset(_release("Rhubarb-1.0-macOS.zip"))["name"] == "Rhubarb-1.0-macOS.zip"


class _Done:
    def __init__(self, stdout="", stderr="", returncode=0):
        self.stdout, self.stderr, self.returncode = stdout, stderr, returncode


def test_version_of_reads_the_version_from_the_output(monkeypatch, tmp_path):
    monkeypatch.setattr(rhubarb.subprocess, "run", lambda *a, **k: _Done(stdout="Rhubarb Lip Sync version 1.13.0\n"))
    assert rhubarb._version_of(tmp_path / "rhubarb") == "1.13.0"
    monkeypatch.setattr(rhubarb.subprocess, "run", lambda *a, **k: _Done(stderr="boom", returncode=1))
    with pytest.raises(AddonError, match="boom"):
        rhubarb._version_of(tmp_path / "rhubarb")


def test_status_is_not_installed_without_a_marker(data_dir):
    status = rhubarb.status()
    assert status["installed"] is False and status["version"] is None and status["path"] is None
    assert rhubarb.executable() is None


def test_status_reports_the_installed_program(data_dir):
    folder = data_dir / "addons" / "rhubarb"
    (folder / "app").mkdir(parents=True)
    (folder / "app" / "rhubarb").write_text("")
    (folder / "installed.json").write_text(json.dumps({"version": "1.13.0", "exe": "app/rhubarb"}))
    status = rhubarb.status()
    assert status["installed"] is True and status["version"] == "1.13.0"
    assert status["path"] == str(folder / "app" / "rhubarb")


def test_status_ignores_a_marker_whose_program_is_gone(data_dir):
    folder = data_dir / "addons" / "rhubarb"
    folder.mkdir(parents=True)
    (folder / "installed.json").write_text(json.dumps({"version": "1.13.0", "exe": "app/rhubarb"}))
    assert rhubarb.status()["installed"] is False
    (folder / "installed.json").write_text("{broken")
    assert rhubarb.executable() is None


def test_analyze_refuses_when_not_installed(data_dir, tmp_path):
    with pytest.raises(AddonError, match="not installed"):
        rhubarb.analyze(tmp_path / "a.wav")


def test_analyze_runs_the_program_with_a_dialog_file_and_parses_cues(monkeypatch, tmp_path):
    exe = tmp_path / "rhubarb"
    monkeypatch.setattr(rhubarb, "executable", lambda: exe)
    seen = {}

    def run(line, **kwargs):
        dialog = Path(line[line.index("-d") + 1])
        seen["line"], seen["dialog"], seen["timeout"] = line, dialog.read_text(encoding="utf-8"), kwargs["timeout"]
        return _Done(stdout=json.dumps({"mouthCues": [{"start": 0, "end": 0.4, "value": "C"}]}))

    monkeypatch.setattr(rhubarb.subprocess, "run", run)
    out = rhubarb.analyze(tmp_path / "a.wav", dialog="hello there", recognizer="phonetic", extended="G")
    assert out == {"cues": [{"start": 0.0, "end": 0.4, "value": "C"}], "duration": 0.4}
    assert seen["dialog"] == "hello there"
    assert seen["line"][0] == str(exe) and seen["line"][-1] == str(tmp_path / "a.wav")
    assert seen["timeout"] > 0


def test_analyze_skips_a_blank_dialog(monkeypatch, tmp_path):
    monkeypatch.setattr(rhubarb, "executable", lambda: tmp_path / "rhubarb")
    lines = []
    monkeypatch.setattr(rhubarb.subprocess, "run", lambda line, **k: lines.append(line) or _Done(stdout=json.dumps({"mouthCues": [{"start": 0, "end": 1, "value": "X"}]})))
    rhubarb.analyze(tmp_path / "a.wav", dialog="   ")
    assert "-d" not in lines[0]


def test_analyze_refuses_bad_options_before_running(monkeypatch, tmp_path):
    monkeypatch.setattr(rhubarb, "executable", lambda: tmp_path / "rhubarb")
    calls = []
    monkeypatch.setattr(rhubarb.subprocess, "run", lambda *a, **k: calls.append(a))
    with pytest.raises(AddonError):
        rhubarb.analyze(tmp_path / "a.wav", extended="ABC")
    assert calls == []


def test_analyze_reports_the_failure_reason(monkeypatch, tmp_path):
    monkeypatch.setattr(rhubarb, "executable", lambda: tmp_path / "rhubarb")
    stderr = json.dumps({"type": "failure", "reason": "unsupported audio"})
    monkeypatch.setattr(rhubarb.subprocess, "run", lambda *a, **k: _Done(stderr=stderr, returncode=1))
    with pytest.raises(AddonError, match="unsupported audio"):
        rhubarb.analyze(tmp_path / "a.wav")


def test_analyze_reports_a_timeout(monkeypatch, tmp_path):
    monkeypatch.setattr(rhubarb, "executable", lambda: tmp_path / "rhubarb")

    def run(*a, **k):
        raise subprocess.TimeoutExpired("rhubarb", 900)

    monkeypatch.setattr(rhubarb.subprocess, "run", run)
    with pytest.raises(AddonError, match="longer"):
        rhubarb.analyze(tmp_path / "a.wav")
