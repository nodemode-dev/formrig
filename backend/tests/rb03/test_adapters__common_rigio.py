import io
import json
import os
import signal
import subprocess
import sys
import tarfile
import threading
import types
from pathlib import Path

import pytest

from rb03_helpers import capture, feed, glb_bytes, lines, load_rigio, popen_factory


@pytest.fixture
def rigio(monkeypatch):
    return load_rigio(monkeypatch)


def test_the_rotation_table_holds_the_twenty_four_proper_axis_rotations(rigio):
    assert len(rigio.ROTATIONS) == 24
    keys = {tuple(tuple(r) for r in m.rows) for m in rigio.ROTATIONS}
    assert len(keys) == 24


def test_emit_writes_one_compact_json_line_and_refuses_nan(rigio, monkeypatch):
    out = capture(monkeypatch)
    rigio.emit({"a": 1, "b": [1, 2]})
    assert out.getvalue() == '{"a":1,"b":[1,2]}\n'
    with pytest.raises(ValueError):
        rigio.emit({"x": float("nan")})


def test_model_paths_follow_the_environment_and_default_below_the_model_folder(rigio, monkeypatch, tmp_path):
    monkeypatch.setenv("FRG_MODEL_DIR", str(tmp_path))
    monkeypatch.delenv("FRG_MODEL_CODE", raising=False)
    monkeypatch.delenv("FRG_MODEL_WEIGHTS", raising=False)
    p = rigio.model_paths()
    assert p == {"dir": tmp_path, "code": tmp_path / "code", "weights": tmp_path / "weights"}
    monkeypatch.setenv("FRG_MODEL_WEIGHTS", str(tmp_path / "elsewhere"))
    assert rigio.model_paths()["weights"] == tmp_path / "elsewhere"


def test_job_progress_clamps_and_rounds_the_fraction(rigio, monkeypatch, tmp_path):
    out = capture(monkeypatch)
    job = rigio.Job(tmp_path / "out")
    assert (tmp_path / "out").is_dir()
    job.progress(-3, "a")
    job.progress(7, "b")
    job.progress(0.123456789, "c")
    assert lines(out) == [{"progress": 0.0, "stage": "a"}, {"progress": 1.0, "stage": "b"}, {"progress": 0.1235, "stage": "c"}]


def test_a_cancelled_job_refuses_progress_and_checks(rigio, monkeypatch, tmp_path):
    out = capture(monkeypatch)
    job = rigio.Job(tmp_path)
    job.cancel()
    with pytest.raises(rigio.Cancelled):
        job.check()
    with pytest.raises(rigio.Cancelled):
        job.progress(0.5, "late")
    assert out.getvalue() == ""


def test_job_run_returns_the_output_tail_and_passes_a_merged_environment(rigio, monkeypatch, tmp_path):
    capture(monkeypatch)
    calls = []
    long_line = "x" * 400
    monkeypatch.setattr(rigio.subprocess, "Popen", popen_factory(calls, ["one", "two  ", long_line]))
    monkeypatch.setenv("RB03_MARK", "kept")
    job = rigio.Job(tmp_path)
    tail = job.run(["tool", Path("arg")], tmp_path, "Tool", env={"EXTRA": "1"})
    assert tail == ["one", "two", "x" * 300]
    proc = calls[0]
    assert proc.args == ["tool", "arg"]
    env = proc.kwargs["env"]
    assert env["EXTRA"] == "1" and env["RB03_MARK"] == "kept" and env["PYTHONUNBUFFERED"] == "1"
    assert proc.kwargs["cwd"] == str(tmp_path)
    assert job._procs == []


def test_job_run_raises_with_the_last_three_lines_on_a_failed_exit(rigio, monkeypatch, tmp_path):
    capture(monkeypatch)
    monkeypatch.setattr(rigio.subprocess, "Popen", popen_factory([], ["a", "b", "c", "d"], code=3))
    with pytest.raises(rigio.AdapterError) as err:
        rigio.Job(tmp_path).run(["tool"], tmp_path, "Stage")
    assert str(err.value) == "Stage failed with exit code 3: b | c | d"


def test_job_run_raises_cancelled_when_the_job_is_cancelled_during_the_run(rigio, monkeypatch, tmp_path):
    capture(monkeypatch)
    job = rigio.Job(tmp_path)
    monkeypatch.setattr(rigio.subprocess, "Popen", popen_factory([], ["a"], code=1, on_start=lambda a, k: job.cancelled.set()))
    with pytest.raises(rigio.Cancelled):
        job.run(["tool"], tmp_path, "Stage")


def test_job_run_refuses_to_start_once_cancelled(rigio, monkeypatch, tmp_path):
    calls = []
    monkeypatch.setattr(rigio.subprocess, "Popen", popen_factory(calls))
    job = rigio.Job(tmp_path)
    job.cancel()
    with pytest.raises(rigio.Cancelled):
        job.run(["tool"], tmp_path, "Stage")
    assert calls == []


class Running:
    def __init__(self, stubborn=False):
        self.pid = 99
        self.stubborn = stubborn
        self.waits = 0

    def poll(self):
        return None

    def wait(self, timeout=None):
        self.waits += 1
        if self.stubborn:
            raise subprocess.TimeoutExpired("x", timeout)
        return 0


@pytest.mark.skipif(os.name == "nt", reason="process groups are posix")
def test_kill_tree_terminates_the_group_and_escalates_when_it_does_not_exit(rigio, monkeypatch):
    sent = []
    monkeypatch.setattr(rigio.os, "killpg", lambda pid, sig: sent.append((pid, sig)))
    rigio.kill_tree(Running())
    assert sent == [(99, signal.SIGTERM)]
    sent.clear()
    rigio.kill_tree(Running(stubborn=True), grace=0)
    assert sent == [(99, signal.SIGTERM), (99, signal.SIGKILL)]


def test_kill_tree_leaves_a_finished_process_alone(rigio, monkeypatch):
    sent = []
    monkeypatch.setattr(rigio.os, "killpg", lambda pid, sig: sent.append(sig))
    done = types.SimpleNamespace(poll=lambda: 0, pid=1)
    rigio.kill_tree(done)
    assert sent == []


def serve_with(rigio, monkeypatch, messages, describe=None, probe=None, run=None):
    out = capture(monkeypatch)
    feed(monkeypatch, messages)
    rigio.serve(describe or (lambda: {"id": "x"}), probe or (lambda: {"available": True}), run or (lambda job, req: {"ok": True}))
    return lines(out)


def test_serve_answers_describe_probe_and_refuses_bad_requests(rigio, monkeypatch):
    answers = serve_with(rigio, monkeypatch, [{"op": "describe"}, "", "not json", [1, 2], {"op": "probe"}, {"op": "fly"}, {"op": "cancel"}])
    assert answers == [
        {"id": "x"},
        {"error": "request is not JSON"},
        {"error": "unknown op None"},
        {"available": True},
        {"error": "unknown op fly"},
    ]


def test_serve_reports_an_exception_from_describe_as_an_error(rigio, monkeypatch):
    def broken():
        raise KeyError("id")

    answers = serve_with(rigio, monkeypatch, [{"op": "describe"}], describe=broken)
    assert answers == [{"error": "KeyError: 'id'"}]


def test_serve_needs_mesh_and_out_dir_for_a_run(rigio, monkeypatch, tmp_path):
    answers = serve_with(rigio, monkeypatch, [{"op": "run", "mesh_glb": 3, "out_dir": str(tmp_path)}, {"op": "run", "mesh_glb": "m.glb"}])
    assert answers == [{"error": "run needs mesh_glb and out_dir"}] * 2


def test_serve_runs_a_job_and_emits_its_result(rigio, monkeypatch, tmp_path):
    seen = {}

    def run(job, request):
        seen["dir"] = job.out_dir
        return {"joints": [], "mesh": request["mesh_glb"]}

    answers = serve_with(rigio, monkeypatch, [{"op": "run", "mesh_glb": "m.glb", "out_dir": str(tmp_path / "o")}], run=run)
    assert answers == [{"result": {"joints": [], "mesh": "m.glb"}}]
    assert seen["dir"] == tmp_path / "o"


@pytest.mark.parametrize(
    "error, expected",
    [
        ("adapter", {"error": "the model broke"}),
        ("other", {"error": "ZeroDivisionError: boom"}),
    ],
)
def test_serve_turns_run_failures_into_error_messages(rigio, monkeypatch, tmp_path, error, expected):
    def run(job, request):
        if error == "adapter":
            raise rigio.AdapterError("the model broke")
        raise ZeroDivisionError("boom")

    answers = serve_with(rigio, monkeypatch, [{"op": "run", "mesh_glb": "m", "out_dir": str(tmp_path)}], run=run)
    assert answers == [expected]


def test_serve_refuses_a_second_run_and_cancels_the_active_one_at_end_of_input(rigio, monkeypatch, tmp_path):
    def run(job, request):
        job.cancelled.wait(5)
        job.check()
        return {"never": True}

    message = {"op": "run", "mesh_glb": "m", "out_dir": str(tmp_path)}
    answers = serve_with(rigio, monkeypatch, [message, message], run=run)
    assert answers == [{"error": "a run is already active"}, {"cancelled": True}]


def test_serve_reports_an_output_folder_that_cannot_be_created(rigio, monkeypatch, tmp_path):
    blocker = tmp_path / "file"
    blocker.write_text("x")
    answers = serve_with(rigio, monkeypatch, [{"op": "run", "mesh_glb": "m", "out_dir": str(blocker / "sub")}])
    assert len(answers) == 1 and answers[0]["error"].startswith("cannot create the output folder")


def test_describe_from_manifest_keeps_the_public_keys_and_adds_options(rigio, tmp_path):
    (tmp_path / "manifest.json").write_text(json.dumps({"id": "m", "name": "M", "task": "skin", "secret": 1, "requirements": ["x"]}))
    out = rigio.describe_from_manifest(tmp_path, {"type": "object"}, "a note")
    assert out["id"] == "m" and out["task"] == "skin" and out["kind"] is None
    assert "secret" not in out and "requirements" not in out
    assert out["options"] == {"type": "object"}
    assert out["version"] == str(rigio.PROTOCOL)
    assert out["note"] == "a note"
    assert "note" not in rigio.describe_from_manifest(tmp_path, {})


def smi(monkeypatch, rigio, stdout, code=0, found=True):
    monkeypatch.setattr(rigio.shutil, "which", lambda name: "/bin/nvidia-smi" if found else None)
    monkeypatch.setattr(rigio.subprocess, "run", lambda *a, **k: types.SimpleNamespace(returncode=code, stdout=stdout))


def test_nvidia_smi_picks_the_largest_gpu_and_skips_unreadable_lines(rigio, monkeypatch):
    smi(monkeypatch, rigio, "Small, Card, 4096\nBig Card, 24576\nBroken, n/a\n")
    assert rigio._nvidia_smi() == ("Big Card", 24.0)


def test_nvidia_smi_reports_nothing_without_the_tool_or_on_failure(rigio, monkeypatch):
    smi(monkeypatch, rigio, "X, 1024", found=False)
    assert rigio._nvidia_smi() == (None, None)
    smi(monkeypatch, rigio, "X, 1024", code=9)
    assert rigio._nvidia_smi() == (None, None)
    smi(monkeypatch, rigio, "   ")
    assert rigio._nvidia_smi() == (None, None)


def fake_torch(cuda=True, gb=10.0, mps=False):
    props = types.SimpleNamespace(name="GPU", total_memory=gb * 1024**3)
    cuda_ns = types.SimpleNamespace(is_available=lambda: cuda, get_device_properties=lambda i: props)
    backends = types.SimpleNamespace(mps=types.SimpleNamespace(is_available=lambda: mps))
    module = types.ModuleType("torch")
    module.cuda = cuda_ns
    module.backends = backends
    return module


def test_probe_device_accepts_a_cuda_device_with_enough_memory(rigio, monkeypatch):
    monkeypatch.setitem(sys.modules, "torch", fake_torch(gb=10.0))
    out = rigio.probe_device(8.0, "needs cuda")
    assert out["available"] is True and out["device"] == "cuda" and out["vram_gb"] == 10.0
    assert "needs cuda" not in out["reasons"]


def test_probe_device_refuses_a_small_gpu_and_names_the_reason(rigio, monkeypatch):
    monkeypatch.setitem(sys.modules, "torch", fake_torch(gb=4.0, mps=True))
    smi(monkeypatch, rigio, "", found=False)
    out = rigio.probe_device(8.0, "needs cuda")
    assert out["available"] is False and out["device"] is None and out["vram_gb"] == 4.0
    assert out["reasons"][-1] == "needs cuda"
    assert any("MPS" in r for r in out["reasons"])
    assert any("4 GB" in r and "8 GB" in r for r in out["reasons"])


def test_probe_device_without_torch_falls_back_to_nvidia_smi_for_the_memory(rigio, monkeypatch):
    monkeypatch.setitem(sys.modules, "torch", None)
    smi(monkeypatch, rigio, "Card, 12288")
    out = rigio.probe_device(8.0, "needs cuda")
    assert out["available"] is False
    assert out["vram_gb"] == 12.0
    assert any("torch cannot be imported" in r for r in out["reasons"])


def test_probe_device_uses_the_cpu_only_when_allowed_and_asked_for(rigio, monkeypatch):
    monkeypatch.setitem(sys.modules, "torch", fake_torch(cuda=False))
    smi(monkeypatch, rigio, "", found=False)
    monkeypatch.setenv("FORMRIG_ALLOW_CPU", "1")
    assert rigio.probe_device(8.0, "r")["available"] is False
    out = rigio.probe_device(8.0, "r", allow_cpu=True)
    assert out["available"] is True and out["device"] == "cpu"
    monkeypatch.delenv("FORMRIG_ALLOW_CPU")
    assert rigio.probe_device(8.0, "r", allow_cpu=True)["device"] is None


def test_missing_files_lists_only_the_absent_paths_in_order(rigio, tmp_path):
    (tmp_path / "a").write_text("1")
    (tmp_path / "d").mkdir()
    (tmp_path / "d" / "b").write_text("1")
    assert rigio.missing_files(tmp_path, ["z", "a", "d/b", "y/x"]) == ["z", "y/x"]


def test_place_links_the_source_and_keeps_a_target_of_the_same_size(rigio, tmp_path):
    source = tmp_path / "w.bin"
    source.write_bytes(b"12345")
    target = tmp_path / "deep" / "t.bin"
    rigio.place(source, target)
    assert target.read_bytes() == b"12345"
    target.unlink()
    target.write_bytes(b"abcde")
    rigio.place(source, target)
    assert target.read_bytes() == b"abcde"


def test_place_replaces_a_target_of_a_different_size(rigio, tmp_path):
    source = tmp_path / "w.bin"
    source.write_bytes(b"new content")
    target = tmp_path / "t.bin"
    target.write_bytes(b"old")
    rigio.place(source, target)
    assert target.read_bytes() == b"new content"


def test_place_copies_when_links_are_not_possible(rigio, monkeypatch, tmp_path):
    source = tmp_path / "w.bin"
    source.write_bytes(b"data")
    target = tmp_path / "t.bin"

    def refuse(*a, **k):
        raise OSError("no links")

    monkeypatch.setattr(rigio.os, "symlink", refuse)
    monkeypatch.setattr(rigio.os, "link", refuse)
    rigio.place(source, target)
    assert target.read_bytes() == b"data" and not target.is_symlink()


def make_tar(path, entries):
    with tarfile.open(path, "w:gz") as tar:
        for name, data, kind in entries:
            info = tarfile.TarInfo(name)
            if kind == "sym":
                info.type = tarfile.SYMTYPE
                info.linkname = data
                tar.addfile(info)
            else:
                info.size = len(data)
                tar.addfile(info, io.BytesIO(data))


def test_extract_tarball_strips_the_top_folder_and_drops_escapes_and_links(rigio, tmp_path):
    archive = tmp_path / "code.tar.gz"
    make_tar(
        archive,
        [
            ("top/a.py", b"a", "file"),
            ("top/sub/b.py", b"b", "file"),
            ("top/../../escape.txt", b"bad", "file"),
            ("top/link", "/etc/passwd", "sym"),
            ("lonely", b"x", "file"),
        ],
    )
    target = tmp_path / "out"
    rigio.extract_tarball(archive, target)
    assert (target / "a.py").read_bytes() == b"a"
    assert (target / "sub" / "b.py").read_bytes() == b"b"
    assert not (target / "link").exists() and not (target / "link").is_symlink()
    assert not (tmp_path / "escape.txt").exists()
    assert not (target / "lonely").exists()
    assert (target / ".frg_unpacked").is_file()


def test_extract_tarball_does_nothing_once_the_marker_exists(rigio, tmp_path):
    archive = tmp_path / "code.tar.gz"
    make_tar(archive, [("top/a.py", b"a", "file")])
    target = tmp_path / "out"
    target.mkdir()
    (target / ".frg_unpacked").write_text("ok")
    rigio.extract_tarball(archive, target)
    assert not (target / "a.py").exists()


def test_load_glb_reads_the_json_and_first_binary_chunk(rigio, tmp_path):
    extra = b"\x04\x00\x00\x00BIN\x00ZZZZ"
    path = tmp_path / "m.glb"
    path.write_bytes(glb_bytes({"asset": {"version": "2.0"}}, b"abcd", extra))
    gltf, blob = rigio.load_glb(path)
    assert gltf == {"asset": {"version": "2.0"}}
    assert blob == b"abcd"


@pytest.mark.parametrize("data, message", [(b"glTF", "not a binary glTF"), (b"PK\x03\x04" + b"\0" * 30, "not a binary glTF")])
def test_load_glb_refuses_a_file_that_is_not_binary_gltf(rigio, tmp_path, data, message):
    path = tmp_path / "m.glb"
    path.write_bytes(data)
    with pytest.raises(rigio.AdapterError, match=message):
        rigio.load_glb(path)


def test_load_glb_refuses_a_file_without_a_json_chunk(rigio, tmp_path):
    path = tmp_path / "m.glb"
    path.write_bytes(b"glTF" + b"\x02\x00\x00\x00\x18\x00\x00\x00" + b"\x04\x00\x00\x00BIN\x00abcd")
    with pytest.raises(rigio.AdapterError, match="no JSON chunk"):
        rigio.load_glb(path)


def test_unique_names_replaces_spaces_fills_blanks_and_numbers_repeats(rigio):
    assert rigio.unique_names(["Left Arm", "  ", "Left Arm", "hip", None, "Left Arm"]) == ["Left_Arm", "joint_1", "Left_Arm_2", "hip", "None", "Left_Arm_3"]


@pytest.mark.parametrize("names", [["a", "a", "a_2"], ["a_2", "a", "a"], ["a", "a_2", "a", "a", "a_3"]])
def test_unique_names_never_repeats_a_name_already_given(rigio, names):
    out = rigio.unique_names(names)
    assert len(set(out)) == len(out) == len(names)
    assert out[0] == names[0]


def test_joint_list_resolves_parents_by_clean_name_and_drops_bad_parents(rigio):
    joints = rigio.joint_list(["root", "a b", "c", "d"], [None, 0, 9, 3], [[0, 0, 0], [1, 2, 3, 1], [4, 5, 6], [7, 8, 9]])
    assert joints == [
        {"name": "root", "parent": None, "position": [0.0, 0.0, 0.0]},
        {"name": "a_b", "parent": "root", "position": [1.0, 2.0, 3.0]},
        {"name": "c", "parent": None, "position": [4.0, 5.0, 6.0]},
        {"name": "d", "parent": None, "position": [7.0, 8.0, 9.0]},
    ]


RIG_TXT = """
joints joint0 0 0 0
joints joint1 0 1 0
joints joint2 1 1 0
joints joint3 2 2 2
root joint0
hier joint0 joint1
hier joint1 joint2
hier ghost joint3
hier joint2 joint0
skin 0 joint0 0.75 joint1 0.25
skin 1 joint2 1.0
"""


def test_parse_rig_txt_reads_joints_root_hierarchy_and_skin(rigio, tmp_path):
    path = tmp_path / "rig.txt"
    path.write_text(RIG_TXT)
    rig = rigio.parse_rig_txt(path)
    assert rig["root"] == "joint0"
    assert rig["positions"]["joint2"] == [1.0, 1.0, 0.0]
    assert rig["parent_of"]["joint2"] == "joint1"
    assert rig["skin"] == [(0, [("joint0", 0.75), ("joint1", 0.25)]), (1, [("joint2", 1.0)])]


@pytest.mark.parametrize("text", ["", "joints a 0 0 0\n", "joints a 0 0 0\nroot b\n", "root a\n"])
def test_parse_rig_txt_refuses_a_file_without_joints_or_a_valid_root(rigio, tmp_path, text):
    path = tmp_path / "rig.txt"
    path.write_text(text)
    with pytest.raises(rigio.AdapterError):
        rigio.parse_rig_txt(path)


def test_rig_txt_joints_gives_the_root_no_parent_and_hangs_orphans_on_the_root(rigio, tmp_path):
    path = tmp_path / "rig.txt"
    path.write_text(RIG_TXT)
    joints = rigio.rig_txt_joints(rigio.parse_rig_txt(path))
    parents = {j["name"]: j["parent"] for j in joints}
    assert parents == {"joint0": None, "joint1": "joint0", "joint2": "joint1", "joint3": "joint0"}
    assert [j["name"] for j in joints] == ["joint0", "joint1", "joint2", "joint3"]


def test_rows_from_skin_lines_filters_keeps_the_strongest_and_normalises(rigio):
    skin = [
        (0, [("a", 0.5), ("b", 0.3), ("c", 0.1), ("d", 0.05), ("e", 0.05), ("ghost", 0.9)]),
        (1, [("a", 0.0005), ("ghost", 1.0)]),
        (2, [("b", 2.0)]),
    ]
    rows = rigio.rows_from_skin_lines(skin, {"a", "b", "c", "d", "e"})
    first = [r for r in rows if r[0] == 0]
    assert [r[1] for r in first] == ["a", "b", "c", "d"]
    assert abs(sum(r[2] for r in first) - 1.0) < 1e-4
    assert [r for r in rows if r[0] == 1] == []
    assert [r for r in rows if r[0] == 2] == [[2, "b", 1.0]]


def test_write_weights_keeps_the_first_mesh_rows_relative_to_its_start(rigio, tmp_path):
    rows = [[1, "a", 1.0], [4, "b", 0.5], [5, "a", 1.0], [9, "c", 1.0]]
    out = rigio.write_weights(tmp_path, [(4, 6), (6, 10)], rows)
    assert out == {"format": "json_rows", "path": str(tmp_path / "weights.json")}
    data = json.loads((tmp_path / "weights.json").read_text())
    assert data == {"mesh": 0, "vertices": 2, "rows": [[0, "b", 0.5], [1, "a", 1.0]]}


def test_finish_leaves_out_weights_when_there_are_none(rigio, tmp_path):
    assert rigio.finish(None, [{"name": "a"}], None, ["n"]) == {"joints": [{"name": "a"}], "notes": ["n"]}
    assert rigio.finish(None, [], {"path": "w"}, [])["weights"] == {"path": "w"}


def test_write_obj_writes_vertices_and_one_based_faces(rigio, tmp_path):
    path = tmp_path / "m.obj"
    rigio.write_obj(path, [[0, 0, 0], [1.5, 0, 0], [0, 2, 0]], [(0, 1, 2)])
    assert path.read_text().splitlines() == ["v 0 0 0", "v 1.5 0 0", "v 0 2 0", "f 1 2 3"]


def test_missing_modules_names_absent_and_invalid_modules(rigio):
    assert rigio.missing_modules(["json", "rb03_no_such_module_xyz", ""]) == ["rb03_no_such_module_xyz", ""]


def test_link_dir_links_a_folder_and_keeps_an_existing_target(rigio, tmp_path):
    source = tmp_path / "src"
    source.mkdir()
    (source / "f").write_text("1")
    target = tmp_path / "a" / "b"
    rigio.link_dir(source, target)
    assert (target / "f").read_text() == "1"
    other = tmp_path / "other"
    other.mkdir()
    rigio.link_dir(source, other)
    assert not (other / "f").exists()


@pytest.mark.skipif(os.name == "nt", reason="reads a proc folder")
def test_stop_stray_signals_only_the_matching_script_in_the_code_folder(rigio, monkeypatch, tmp_path):
    proc = tmp_path / "proc"
    code = tmp_path / "code"
    elsewhere = tmp_path / "elsewhere"
    code.mkdir()
    elsewhere.mkdir()
    for pid, cmd, cwd in ((101, b"python\0bpy_server.py\0", code), (102, b"python\0bpy_server.py\0", elsewhere), (103, b"python\0other.py\0", code)):
        entry = proc / str(pid)
        entry.mkdir(parents=True)
        (entry / "cmdline").write_bytes(cmd)
        os.symlink(cwd, entry / "cwd")
    (proc / "self").mkdir()
    real_path = rigio.Path
    monkeypatch.setattr(rigio, "Path", lambda p: real_path(proc) if str(p) == "/proc" else real_path(p))
    killed = []
    monkeypatch.setattr(rigio.os, "kill", lambda pid, sig: killed.append((pid, sig)))
    rigio.stop_stray(code, "bpy_server.py")
    assert killed == [(101, signal.SIGTERM)]
