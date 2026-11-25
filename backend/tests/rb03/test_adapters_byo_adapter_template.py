import json
import threading

import pytest

from rb03_helpers import capture, feed, lines, load, popen_factory


@pytest.fixture
def template(monkeypatch, tmp_path):
    module = load("rb03_byo_template", "byo/adapter.template.py")
    monkeypatch.setattr(module, "HERE", tmp_path)
    return module


def write_manifest(folder, **fields):
    base = {"id": "mine", "name": "Mine", "kind": "byo", "task": "skeleton+skin", "categories": ["any"], "command": ["tool", "--in", "{mesh}", "--out", "{out_dir}/rig.glb", "{options_json}"], "output": "glb", "secret": "x"}
    base.update(fields)
    (folder / "manifest.json").write_text(json.dumps(base))


def test_describe_publishes_the_manifest_fields_and_a_default_options_schema(template, tmp_path):
    write_manifest(tmp_path, licence_notes=[{"severity": "info", "text": "t"}])
    out = template.describe()
    assert out["id"] == "mine" and out["task"] == "skeleton+skin" and out["version"] == "1"
    assert out["options"] == {"type": "object", "properties": {}}
    assert out["licence_notes"] == [{"severity": "info", "text": "t"}]
    assert "secret" not in out and "command" not in out
    write_manifest(tmp_path, options={"type": "object", "properties": {"seed": {"type": "integer"}}})
    assert template.describe()["options"]["properties"] == {"seed": {"type": "integer"}}


def test_probe_reports_a_manifest_without_a_command(template, tmp_path):
    write_manifest(tmp_path, command=[])
    out = template.probe()
    assert out == {"available": False, "device": None, "reasons": ["manifest.json has no command"], "vram_gb": None}


def test_probe_reports_a_command_that_cannot_be_found(template, monkeypatch, tmp_path):
    write_manifest(tmp_path, command=["rb03-missing-tool"])
    monkeypatch.setattr(template.shutil, "which", lambda name: None)
    out = template.probe()
    assert out["available"] is False and out["reasons"] == ["the command rb03-missing-tool was not found"]


def test_probe_accepts_a_tool_given_as_a_file_path_on_the_cpu(template, monkeypatch, tmp_path):
    tool = tmp_path / "tool.sh"
    tool.write_text("")
    write_manifest(tmp_path, command=[str(tool)])
    monkeypatch.setattr(template.shutil, "which", lambda name: None)
    assert template.probe() == {"available": True, "device": "cpu", "reasons": [], "vram_gb": None}


def test_probe_needs_an_nvidia_gpu_when_the_tool_requires_cuda(template, monkeypatch, tmp_path):
    write_manifest(tmp_path, requires_cuda=True)
    monkeypatch.setattr(template.shutil, "which", lambda name: None if name == "nvidia-smi" else "/bin/" + name)
    out = template.probe()
    assert out["available"] is False and out["device"] is None
    assert out["reasons"] == ["this tool needs an NVIDIA GPU and nvidia-smi found none"]
    monkeypatch.setattr(template.shutil, "which", lambda name: "/bin/" + name)
    assert template.probe()["device"] == "cuda"


def test_fill_replaces_every_known_placeholder_and_leaves_others(template):
    values = {"mesh": "/m.glb", "out_dir": "/o"}
    assert template.fill("{mesh}:{out_dir}/{mesh}:{other}", values) == "/m.glb:/o//m.glb:{other}"


def run_tool(template, monkeypatch, tmp_path, output=(), code=0, writes=None, options=None, cancel=None):
    out = capture(monkeypatch)
    calls = []

    def on_start(args, kwargs):
        for name, text in (writes or {}).items():
            (tmp_path / "out" / name).write_text(text)

    monkeypatch.setattr(template.subprocess, "Popen", popen_factory(calls, output, code, on_start))
    request = {"mesh_glb": str(tmp_path / "in.glb"), "out_dir": str(tmp_path / "out")}
    if options is not None:
        request["options"] = options
    result = template.run(request, cancel or threading.Event())
    return result, calls, lines(out)


def test_run_fills_the_command_and_returns_the_rig_glb(template, monkeypatch, tmp_path):
    write_manifest(tmp_path)
    result, calls, _ = run_tool(template, monkeypatch, tmp_path, writes={"rig.glb": "g"}, options={"seed": 3})
    out_dir = str(tmp_path / "out")
    assert calls[0].args == ["tool", "--in", str(tmp_path / "in.glb"), "--out", out_dir + "/rig.glb", '{"seed": 3}']
    assert calls[0].kwargs["cwd"] == str(tmp_path)
    assert result["skeleton"] == str(tmp_path / "out" / "rig.glb")


def test_run_passes_empty_options_when_the_request_options_are_not_an_object(template, monkeypatch, tmp_path):
    write_manifest(tmp_path, cwd=str(tmp_path / "work"))
    _, calls, _ = run_tool(template, monkeypatch, tmp_path, writes={"rig.glb": "g"}, options=[1, 2])
    assert calls[0].args[-1] == "{}"
    assert calls[0].kwargs["cwd"] == str(tmp_path / "work")


def test_run_turns_progress_lines_into_clamped_progress_messages(template, monkeypatch, tmp_path):
    write_manifest(tmp_path)
    output = ["PROGRESS 0.5 halfway there", "PROGRESS 2 over", "PROGRESS -1", "PROGRESS abc bad", "plain log"]
    _, _, messages = run_tool(template, monkeypatch, tmp_path, output=output, writes={"rig.glb": "g"})
    assert messages == [
        {"progress": 0.02, "stage": "starting the tool"},
        {"progress": 0.5, "stage": "halfway there"},
        {"progress": 0.95, "stage": "over"},
        {"progress": 0.0, "stage": ""},
    ]


def test_run_reports_a_failed_tool_with_its_last_lines(template, monkeypatch, tmp_path):
    write_manifest(tmp_path)
    with pytest.raises(RuntimeError, match=r"exited with code 2: b \| c \| d"):
        run_tool(template, monkeypatch, tmp_path, output=["a", "b", "c", "d"], code=2)


def test_run_needs_the_tool_to_write_rig_glb(template, monkeypatch, tmp_path):
    write_manifest(tmp_path)
    with pytest.raises(RuntimeError, match="no rig.glb"):
        run_tool(template, monkeypatch, tmp_path)


def test_run_reads_result_json_for_json_output(template, monkeypatch, tmp_path):
    write_manifest(tmp_path, output="json")
    payload = {"joints": [{"name": "root", "parent": None, "position": [0, 0, 0]}], "notes": ["n"]}
    result, _, _ = run_tool(template, monkeypatch, tmp_path, writes={"result.json": json.dumps(payload)})
    assert result == payload


@pytest.mark.parametrize("writes, fragment", [({}, "no result.json"), ({"result.json": '{"joints": {}}'}, "no joints list")])
def test_run_refuses_a_missing_or_malformed_result_json(template, monkeypatch, tmp_path, writes, fragment):
    write_manifest(tmp_path, output="json")
    with pytest.raises(RuntimeError, match=fragment):
        run_tool(template, monkeypatch, tmp_path, writes=writes)


def test_run_reports_cancel_instead_of_the_exit_code(template, monkeypatch, tmp_path):
    write_manifest(tmp_path)
    cancel = threading.Event()
    cancel.set()
    with pytest.raises(template.Cancel):
        run_tool(template, monkeypatch, tmp_path, code=-15, cancel=cancel)


def test_main_answers_describe_and_probe_and_refuses_bad_requests(template, monkeypatch, tmp_path):
    write_manifest(tmp_path, command=[])
    out = capture(monkeypatch)
    feed(monkeypatch, [{"op": "describe"}, "{bad", "", {"op": "probe"}, {"op": "dance"}, "7"])
    template.main()
    answers = lines(out)
    assert answers[0]["id"] == "mine"
    assert answers[1] == {"error": "request is not JSON"}
    assert answers[2]["available"] is False
    assert answers[3] == {"error": "unknown op dance"}
    assert answers[4] == {"error": "unknown op None"}


def test_main_reports_a_broken_manifest_as_an_error_answer(template, monkeypatch, tmp_path):
    (tmp_path / "manifest.json").write_text("{not json")
    out = capture(monkeypatch)
    feed(monkeypatch, [{"op": "describe"}])
    template.main()
    answers = lines(out)
    assert len(answers) == 1 and answers[0]["error"].startswith("JSONDecodeError")

