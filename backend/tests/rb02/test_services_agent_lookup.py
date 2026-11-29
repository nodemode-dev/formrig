import os
import subprocess
from pathlib import Path
from types import SimpleNamespace

import pytest

from app.services import agent_lookup as al


@pytest.fixture(autouse=True)
def clean(monkeypatch):
    al.forget()
    monkeypatch.setattr(al, "system_folders", lambda platform=None: [])
    saved = dict(al.PROGRAMS)
    yield
    al.PROGRAMS.clear()
    al.PROGRAMS.update(saved)
    al.forget()


@pytest.fixture
def clock(monkeypatch):
    now = {"t": 1000.0}
    monkeypatch.setattr(al, "time", SimpleNamespace(monotonic=lambda: now["t"]))
    return now


def program(folder: Path, name: str, executable: bool = True) -> Path:
    folder.mkdir(parents=True, exist_ok=True)
    path = folder / name
    path.write_text("#!/bin/sh\n")
    path.chmod(0o755 if executable else 0o644)
    return path


def no_shell(monkeypatch, answer=None):
    calls = []

    def ask(shell, flags, env, timeout):
        calls.append(flags)
        return answer

    monkeypatch.setattr(al, "_ask_shell", ask)
    return calls


def test_short_replaces_the_home_prefix_with_a_tilde():
    assert al.short("/home/ann/bin/tool", "/home/ann") == "~/bin/tool"
    assert al.short("/home/ann", "/home/ann") == "~"


def test_short_leaves_paths_outside_home_and_lookalike_prefixes_alone():
    assert al.short("/home/annie/bin", "/home/ann") == "/home/annie/bin"
    assert al.short("/usr/bin", "/home/ann") == "/usr/bin"
    assert al.short("/usr/bin", "/") == "/usr/bin"


def test_windows_is_detected_from_the_platform_name():
    assert al.windows("win32") is True
    assert al.windows("linux") is False
    assert al.windows("darwin") is False


def test_install_prefers_the_windows_command_on_windows_and_falls_back_otherwise():
    assert "install.ps1" in al.install("claude", "win32")
    assert "install.sh" in al.install("claude", "linux")
    assert al.install("codex", "win32") == al.install("codex", "linux")


def test_register_adds_a_program_that_lookups_can_use(tmp_path):
    al.register("demo", "Demo Tool", ["demo-tool"], install="get demo")
    assert al.PROGRAMS["demo"]["names"] == ("demo-tool",)
    assert al.install("demo", "linux") == "get demo"
    found = al.find("demo", env={"PATH": str(program(tmp_path / "b", "demo-tool").parent)}, home=tmp_path, platform="linux")
    assert found.state == "found" and found.how == "path"


def test_runnable_needs_the_execute_bit_except_on_windows(tmp_path):
    plain = program(tmp_path, "tool", executable=False)
    assert al.runnable(plain, "linux") is False
    assert al.runnable(plain, "win32") is True
    assert al.runnable(tmp_path / "missing", "win32") is False
    assert al.runnable(tmp_path, "linux") is False


def test_quote_leaves_safe_words_and_quotes_the_rest():
    assert al._quote("claude", False) == "claude"
    assert al._quote("/a/b-c.d", False) == "/a/b-c.d"
    assert al._quote("two words", False) == "'two words'"
    assert al._quote("", False) == "''"
    assert al._quote("it's", False) == "'it'\"'\"'s'"
    assert al._quote("it's", True) == "'it\\'s'"
    assert al._quote("a\\b c", True) == "'a\\\\b c'"


def test_start_argv_runs_through_the_login_shell_with_exec():
    argv = al.start_argv(["/opt/x/claude", "--version"], {"SHELL": "/bin/bash"}, "linux")
    assert argv == ["/bin/bash", "-l", "-c", "exec /opt/x/claude --version"]


def test_start_argv_quotes_words_with_spaces_for_the_shell():
    argv = al.start_argv(["/my apps/claude", "-p", "hi there"], {"SHELL": "/usr/bin/zsh"}, "linux")
    assert argv[-1] == "exec '/my apps/claude' -p 'hi there'"


def test_start_argv_on_windows_wraps_only_cmd_and_bat_files():
    assert al.start_argv(["C:/x/claude.cmd", "--version"], {"COMSPEC": "C:/cmd.exe"}, "win32") == ["C:/cmd.exe", "/c", "C:/x/claude.cmd", "--version"]
    assert al.start_argv(["C:/x/RUN.BAT"], {}, "win32") == ["cmd.exe", "/c", "C:/x/RUN.BAT"]
    assert al.start_argv(["C:/x/claude.exe", "-v"], {}, "win32") == ["C:/x/claude.exe", "-v"]


NPM_SHIM = ('@ECHO off\r\nGOTO start\r\n:find_dp0\r\nSET dp0=%~dp0\r\nEXIT /b\r\n:start\r\nSETLOCAL\r\nCALL :find_dp0\r\n\r\n'
            'IF EXIST "%dp0%\\node.exe" (\r\n  SET "_prog=%dp0%\\node.exe"\r\n) ELSE (\r\n  SET "_prog=node"\r\n  SET PATHEXT=%PATHEXT:;.JS;=;%\r\n)\r\n\r\n'
            'endLocal & goto #_undefined_# 2>NUL || title %COMSPEC% & "%_prog%"  "%dp0%\\node_modules\\@anthropic-ai\\claude-code\\cli.js" %*\r\n')


def npm_install(folder: Path, node_beside: bool = True) -> tuple[Path, Path]:
    script = folder / "node_modules" / "@anthropic-ai" / "claude-code" / "cli.js"
    script.parent.mkdir(parents=True)
    script.write_text("")
    if node_beside:
        (folder / "node.exe").write_text("")
    shim = folder / "claude.cmd"
    shim.write_text(NPM_SHIM)
    return shim, script


def test_start_argv_on_windows_runs_an_npm_shim_through_node_without_the_command_interpreter(tmp_path):
    shim, script = npm_install(tmp_path)
    name = 'hero & sidekick (copy)'
    argv = al.start_argv([str(shim), "-p", f'rig it (FormRig window: character "{name}")'], {"COMSPEC": "C:/cmd.exe", "PATH": ""}, "win32")
    assert argv == [str(tmp_path / "node.exe"), str(script), "-p", f'rig it (FormRig window: character "{name}")']


def test_start_argv_on_windows_finds_node_on_path_for_an_npm_shim(tmp_path, monkeypatch):
    shim, script = npm_install(tmp_path / "npm", node_beside=False)
    node = str(tmp_path / "nodejs" / "node.exe")
    asked = []
    monkeypatch.setattr(al.shutil, "which", lambda name, path=None: asked.append((name, path)) or (node if name == "node" else None))
    argv = al.start_argv([str(shim), "--version"], {"PATH": "C:/nodejs;C:/other"}, "win32")
    assert argv == [node, str(script), "--version"]
    assert asked == [("node", "C:/nodejs;C:/other")]


def test_start_argv_on_windows_falls_back_to_the_checked_command_interpreter_without_node(tmp_path, monkeypatch):
    shim, _ = npm_install(tmp_path / "npm", node_beside=False)
    monkeypatch.setattr(al.shutil, "which", lambda name, path=None: None)
    env = {"PATH": ""}
    assert al.start_argv([str(shim), "--version"], env, "win32") == ["cmd.exe", "/c", str(shim), "--version"]
    with pytest.raises(al.CommandLineRefused):
        al.start_argv([str(shim), "-p", "a&b"], env, "win32")


PNPM_SHIM = ('@SETLOCAL\r\n@IF NOT DEFINED NODE_PATH (\r\n  @SET "NODE_PATH=C:\\pnpm\\global\\5\\node_modules"\r\n) ELSE (\r\n'
             '  @SET "NODE_PATH=%NODE_PATH%;C:\\pnpm\\global\\5\\node_modules"\r\n)\r\n@IF EXIST "%~dp0\\node.exe" (\r\n'
             '  "%~dp0\\node.exe"  "%~dp0\\global\\5\\node_modules\\@anthropic-ai\\claude-code\\cli.js" %*\r\n) ELSE (\r\n'
             '  @SET PATHEXT=%PATHEXT:;.JS;=;%\r\n  node  "%~dp0\\global\\5\\node_modules\\@anthropic-ai\\claude-code\\cli.js" %*\r\n)\r\n')


def test_start_argv_on_windows_runs_a_pnpm_shim_through_node(tmp_path):
    shim = tmp_path / "claude.CMD"
    shim.write_text(PNPM_SHIM)
    script = tmp_path / "global" / "5" / "node_modules" / "@anthropic-ai" / "claude-code" / "cli.js"
    script.parent.mkdir(parents=True)
    script.write_text("")
    (tmp_path / "node.exe").write_text("")
    argv = al.start_argv([str(shim), "-p", 'rig "hero" & go'], {"PATH": ""}, "win32")
    assert argv == [str(tmp_path / "node.exe"), str(script), "-p", 'rig "hero" & go']


def test_start_argv_on_windows_runs_a_bun_shim_through_bun(tmp_path):
    shim = tmp_path / "tool.cmd"
    shim.write_text('@"%~dp0\\bun.exe" "%~dp0\\install\\global\\node_modules\\tool\\cli.js" %*\r\n')
    script = tmp_path / "install" / "global" / "node_modules" / "tool" / "cli.js"
    script.parent.mkdir(parents=True)
    script.write_text("")
    (tmp_path / "bun.exe").write_text("")
    assert al.start_argv([str(shim), "a (b)"], {}, "win32") == [str(tmp_path / "bun.exe"), str(script), "a (b)"]


def test_a_shim_that_sets_its_own_variables_is_not_followed(tmp_path):
    (tmp_path / "App.exe").write_text("")
    shim = tmp_path / "bin" / "agy.cmd"
    shim.parent.mkdir()
    shim.write_text('@echo off\r\nset ELECTRON_RUN_AS_NODE=1\r\n"%~dp0..\\App.exe" %*\r\n')
    assert al.shim_target(str(shim), {}) is None


@pytest.mark.parametrize("ending", [".cmd.", ".CMD ", ".Bat", ".cmd::$DATA"])
def test_start_argv_on_windows_treats_any_spelling_of_a_script_ending_as_a_script(ending):
    assert al.batch_file(f"C:/x/claude{ending}")
    with pytest.raises(al.CommandLineRefused):
        al.start_argv([f"C:/x/claude{ending}", "-p", "a&b"], {}, "win32")


@pytest.mark.parametrize("name", ["claude.exe", "claude.cmd.exe", "cmd"])
def test_batch_file_is_false_for_other_programs(name):
    assert not al.batch_file(f"C:/x/{name}")


def test_start_argv_on_windows_runs_the_program_a_shim_names_directly(tmp_path):
    exe = tmp_path / "bin" / "agent.exe"
    exe.parent.mkdir()
    exe.write_text("")
    shim = tmp_path / "agent.cmd"
    shim.write_text('@ECHO off\r\n"%~dp0\\bin\\agent.exe"   %*\r\n')
    assert al.start_argv([str(shim), "a & b"], {}, "win32") == [str(exe), "a & b"]


@pytest.mark.parametrize("word", ["a&b", "x|y", "out>f", "in<f", "a^b", "(x)", "say!", "100%", "%PATH%", 'say "hi" & go', "line\nnext", "tab\tand\x07bell", "nul\x00", "del\x7f"])
def test_start_argv_on_windows_refuses_words_the_command_interpreter_would_read(word):
    with pytest.raises(al.CommandLineRefused):
        al.start_argv(["C:/x/claude.cmd", "-p", word], {}, "win32")


@pytest.mark.parametrize("word", ["rig a & b (now)", "a | b", "say ^ this", "keep 50 %", 'the "hero" rig', "wow !", "x < y"])
def test_start_argv_on_windows_refuses_special_characters_for_a_script_even_with_spaces(word):
    with pytest.raises(al.CommandLineRefused, match="standard input or a file"):
        al.start_argv(["C:/x/claude.cmd", "-p", word], {}, "win32")


@pytest.mark.parametrize("path", ["C:/a&b/claude.cmd", "C:/100%/claude.cmd", "C:/x!/claude.cmd"])
def test_start_argv_on_windows_refuses_special_characters_in_the_script_path(path):
    with pytest.raises(al.CommandLineRefused, match="path of this program"):
        al.start_argv([path, "--version"], {}, "win32")


def test_start_argv_on_windows_refuses_special_characters_when_an_npm_shim_has_no_node(tmp_path, monkeypatch):
    shim, _ = npm_install(tmp_path / "npm", node_beside=False)
    monkeypatch.setattr(al.shutil, "which", lambda name, path=None: None)
    env = {"COMSPEC": "C:/cmd.exe", "PATH": ""}
    assert al.start_argv([str(shim), "-p", "plain"], env, "win32") == ["C:/cmd.exe", "/c", str(shim), "-p", "plain"]
    with pytest.raises(al.CommandLineRefused):
        al.start_argv([str(shim), "-p", "a (b)"], env, "win32")


def test_start_argv_on_windows_refuses_a_quoted_script_path_with_more_quoted_words():
    for words in (["C:/my apps/claude.cmd", "-p", "two words"], ["C:/my apps/claude.cmd", ""], ["C:/Program Files (x86)/claude.cmd"], ["C:/a@b c/claude.cmd"]):
        with pytest.raises(al.CommandLineRefused):
            al.start_argv(words, {}, "win32")
    assert al.start_argv(["C:/my apps/claude.cmd", "--version"], {}, "win32") == ["cmd.exe", "/c", "C:/my apps/claude.cmd", "--version"]
    assert al.start_argv(["C:/x/claude.cmd", "two words", ""], {}, "win32")[-2:] == ["two words", ""]


def test_start_argv_on_windows_leaves_words_for_a_program_unchanged():
    words = ["C:/x/claude.exe", "-p", 'a & "b" %PATH%\nnext']
    assert al.start_argv(words, {}, "win32") == words


def test_the_refusal_is_an_os_error():
    assert issubclass(al.CommandLineRefused, OSError)


def test_check_reports_a_refused_script_as_broken(tmp_path, monkeypatch):
    def refuse(cmd, env, timeout=15.0, platform=None):
        raise al.CommandLineRefused("claude.cmd cannot be started safely")
    monkeypatch.setattr(al, "run", refuse)
    found = al.check(al.Found("claude", "Claude Code", path=str(tmp_path / "claude.cmd"), state="found"), env={}, fresh=True)
    assert found.state == "broken" and "safely" in found.error


def test_login_shell_uses_the_shell_variable_first():
    assert al.login_shell({"SHELL": "/usr/bin/fish"}, "linux") == "/usr/bin/fish"


def test_folders_put_the_npm_prefix_bin_first_on_unix_and_bare_on_windows(tmp_path):
    unix = al.folders("claude", tmp_path, {"NPM_CONFIG_PREFIX": "/pfx"}, "linux")
    assert unix[0] == Path("/pfx/bin")
    win = al.folders("claude", tmp_path, {"NPM_CONFIG_PREFIX": "C:/pfx"}, "win32")
    assert win[0] == Path("C:/pfx")


def test_folders_list_node_versions_newest_first_by_number(tmp_path):
    for v in ("v9.1.0", "v10.0.0", "v18.2.1"):
        (tmp_path / ".nvm" / "versions" / "node" / v).mkdir(parents=True)
    out = [p for p in al.folders("claude", tmp_path, {}, "linux") if ".nvm" in str(p)]
    assert [p.parent.name for p in out] == ["v18.2.1", "v10.0.0", "v9.1.0"]
    assert all(p.name == "bin" for p in out)


def test_folders_have_no_duplicates(tmp_path):
    out = al.folders("claude", tmp_path, {"PNPM_HOME": str(tmp_path / ".local" / "share" / "pnpm")}, "linux")
    assert len(out) == len(set(out))


def test_folders_expand_windows_roots_from_the_environment(tmp_path):
    out = al.folders("codex", tmp_path, {"LOCALAPPDATA": "C:/L", "APPDATA": "C:/R"}, "win32")
    assert Path("C:/L/Programs/OpenAI/Codex/bin") in out
    assert Path("C:/R/npm") in out


def test_candidates_try_every_windows_ending(tmp_path):
    out = al.candidates("codex", tmp_path, {"LOCALAPPDATA": str(tmp_path / "L")}, "win32")
    names = {p.name for p in out}
    assert {"codex.exe", "codex.cmd", "codex.bat"} <= names
    assert "codex" not in names


def test_candidates_search_local_app_data_for_named_folders_on_windows(tmp_path):
    local = tmp_path / "L"
    (local / "Google" / "Antigravity").mkdir(parents=True)
    (local / "agy-tools").mkdir()
    (local / "Other" / "thing").mkdir(parents=True)
    out = al.candidates("antigravity", tmp_path, {"LOCALAPPDATA": str(local)}, "win32")
    parents = {p.parent for p in out}
    assert local / "Google" / "Antigravity" in parents
    assert local / "agy-tools" in parents
    assert local / "Other" / "thing" not in parents


def test_candidates_include_application_bundle_files_on_mac(tmp_path):
    out = al.candidates("codex", tmp_path, {}, "darwin")
    assert Path("/Applications/Codex.app/Contents/Resources/codex") in out
    assert tmp_path / "Applications" / "Codex.app" / "Contents" / "Resources" / "codex" in out


def test_find_uses_a_runnable_setting_first(tmp_path, monkeypatch):
    tool = program(tmp_path / "mine", "claude")
    program(tmp_path / "onpath", "claude")
    found = al.find("claude", setting=f"  {tool}  ", env={"PATH": str(tmp_path / "onpath")}, home=tmp_path, platform="linux")
    assert (found.path, found.how, found.state) == (str(tool), "setting", "found")


def test_find_notes_a_bad_setting_and_carries_on_to_the_path(tmp_path):
    hit = program(tmp_path / "onpath", "claude")
    found = al.find("claude", setting=str(tmp_path / "nothing"), env={"PATH": str(hit.parent)}, home=tmp_path, platform="linux")
    assert found.how == "path" and found.path == str(hit)
    assert "which is not a program that can run" in found.looked[0]


def test_find_notes_an_empty_setting(tmp_path):
    hit = program(tmp_path / "onpath", "claude")
    found = al.find("claude", setting="", env={"PATH": str(hit.parent)}, home=tmp_path, platform="linux")
    assert found.looked == ["your setting (empty)"]


def test_find_uses_the_override_variable_before_the_path(tmp_path):
    over = program(tmp_path / "dev", "claude")
    other = program(tmp_path / "onpath", "claude")
    env = {"MY_BIN": str(over), "PATH": str(other.parent)}
    found = al.find("claude", override_vars=("MY_BIN",), env=env, home=tmp_path, platform="linux")
    assert found.how == "override" and found.path == str(over)


def test_find_falls_back_to_known_install_folders(tmp_path, monkeypatch):
    no_shell(monkeypatch)
    hit = program(tmp_path / ".local" / "bin", "claude")
    found = al.find("claude", env={"PATH": ""}, home=tmp_path, platform="linux")
    assert found.how == "folder" and found.path == str(hit)
    assert found.looked == ["PATH (empty)"]


def test_find_falls_back_to_the_shell_path_last(tmp_path, monkeypatch):
    hit = program(tmp_path / "shellonly", "codex")
    calls = no_shell(monkeypatch, [str(hit.parent)])
    found = al.find("codex", env={"PATH": str(tmp_path / "none"), "SHELL": "/bin/bash"}, home=tmp_path, platform="linux")
    assert found.how == "shell" and found.path == str(hit)
    assert calls == [["-l", "-i"]]


def test_find_reports_missing_with_every_place_looked(tmp_path, monkeypatch):
    no_shell(monkeypatch)
    found = al.find("codex", setting="", env={"PATH": "/nowhere", "SHELL": "/bin/bash"}, home=tmp_path, platform="linux")
    assert found.state == "missing" and found.path is None
    assert found.looked[0] == "your setting (empty)"
    assert found.looked[1] == "PATH (/nowhere)"
    assert "~/.local" in found.looked[2]
    assert "gave no PATH" in found.looked[3]


def test_find_skips_an_agent_named_program_that_is_not_cursor(tmp_path, monkeypatch):
    no_shell(monkeypatch)
    program(tmp_path / "onpath", "agent")
    found = al.find("cursor", env={"PATH": str(tmp_path / "onpath")}, home=tmp_path, platform="linux")
    assert found.state == "missing"


def test_find_accepts_an_agent_program_inside_a_cursor_folder(tmp_path, monkeypatch):
    no_shell(monkeypatch)
    hit = program(tmp_path / "cursor-agent", "agent")
    found = al.find("cursor", env={"PATH": str(hit.parent)}, home=tmp_path, platform="linux")
    assert found.path == str(hit)


def test_shell_path_is_asked_once_and_kept(monkeypatch, clock):
    calls = no_shell(monkeypatch, ["/a", "/b"])
    assert al.shell_path({"SHELL": "/bin/bash"}, platform="linux")[0] == ["/a", "/b"]
    path, note = al.shell_path({"SHELL": "/bin/bash"}, platform="linux")
    assert path == ["/a", "/b"] and "login and interactive" in note
    assert len(calls) == 1
    al.shell_path({"SHELL": "/bin/bash"}, fresh=True, platform="linux")
    assert len(calls) == 2


def test_shell_path_falls_back_to_a_login_only_start(monkeypatch, clock):
    answers = iter([None, ["/c"]])
    monkeypatch.setattr(al, "_ask_shell", lambda shell, flags, env, timeout: next(answers))
    path, note = al.shell_path({"SHELL": "/bin/zsh"}, timeout=3, platform="linux")
    assert path == ["/c"]
    assert "login only" in note and "zsh" in note and "3 s" in note


def test_an_empty_shell_answer_is_asked_again_after_a_minute(monkeypatch, clock):
    calls = no_shell(monkeypatch, None)
    al.shell_path({"SHELL": "/bin/bash"}, platform="linux")
    clock["t"] += al.RETRY_SECONDS - 1
    al.shell_path({"SHELL": "/bin/bash"}, platform="linux")
    assert len(calls) == 2
    clock["t"] += 2
    al.shell_path({"SHELL": "/bin/bash"}, platform="linux")
    assert len(calls) == 4


def test_ask_shell_reads_the_path_between_the_marks(monkeypatch):
    class Proc:
        def __init__(self, argv, **kw):
            self.argv = argv

        def communicate(self, timeout=None):
            return f"noise{al.MARK}/x{os.pathsep}{os.pathsep}/y{al.MARK}tail", None

    monkeypatch.setattr(al.subprocess, "Popen", Proc)
    assert al._ask_shell("/bin/bash", ["-l"], {}, 1) == ["/x", "/y"]


def test_ask_shell_gives_none_when_the_shell_cannot_start_or_hangs(monkeypatch):
    def boom(*a, **k):
        raise OSError("no shell")

    monkeypatch.setattr(al.subprocess, "Popen", boom)
    assert al._ask_shell("/bin/bash", ["-l"], {}, 1) is None

    stopped = []

    class Slow:
        pid = 0

        def __init__(self, *a, **k):
            pass

        def communicate(self, timeout=None):
            raise subprocess.TimeoutExpired("sh", timeout)

    monkeypatch.setattr(al.subprocess, "Popen", Slow)
    monkeypatch.setattr(al, "_stop", lambda proc: stopped.append(proc))
    assert al._ask_shell("/bin/bash", ["-l"], {}, 1) is None
    assert len(stopped) == 1


def test_child_env_drops_claude_variables_except_the_kept_ones(monkeypatch, tmp_path):
    no_shell(monkeypatch, [])
    base = {"PATH": "/usr/bin", "CLAUDECODE": "1", "CLAUDE_CONFIG_DIR": "/cfg", "HOME": str(tmp_path)}
    env = al.child_env(base=base, home=tmp_path, platform="linux")
    assert "CLAUDECODE" not in env
    assert env["CLAUDE_CONFIG_DIR"] == "/cfg"
    assert env["HOME"] == str(tmp_path)


def test_child_env_orders_path_and_removes_duplicates(monkeypatch, tmp_path):
    no_shell(monkeypatch, ["/shell", "/front"])
    env = al.child_env("/prog/dir/claude", base={"PATH": "/usr/bin:/shell", "SHELL": "/bin/bash"}, front=["/front"], home=tmp_path, platform="linux")
    parts = env["PATH"].split(os.pathsep)
    assert parts[:3] == ["/prog/dir", "/front", "/shell"]
    assert parts[-1] == "/usr/bin"
    assert len(parts) == len(set(parts))


def test_child_env_restores_the_original_library_path_and_applies_extra_last(monkeypatch, tmp_path):
    no_shell(monkeypatch, [])
    base = {"PATH": "", "LD_LIBRARY_PATH": "/bundle", "LD_LIBRARY_PATH_ORIG": "/system", "DYLD_LIBRARY_PATH": "/b2", "_MEIPASS2": "/m"}
    env = al.child_env(base=base, extra={"PATH": "/forced"}, home=tmp_path, platform="linux")
    assert env["LD_LIBRARY_PATH"] == "/system"
    assert "DYLD_LIBRARY_PATH" not in env
    assert env["PATH"] == "/forced"


def completed(code, out="", err=""):
    return subprocess.CompletedProcess([], code, out, err)


def test_check_reads_the_version_word_from_a_program_that_runs(monkeypatch, tmp_path):
    seen = []
    monkeypatch.setattr(al, "run", lambda cmd, env, timeout, platform: seen.append(cmd) or completed(0, "2.1.4 (Claude Code)\n"))
    found = al.check(al.Found("claude", "Claude Code", path=str(tmp_path / "claude"), state="found"), env={})
    assert (found.state, found.version, found.error) == ("runs", "2.1.4", "")
    assert seen == [[str(tmp_path / "claude"), "--version"]]


def test_check_keeps_a_runs_answer_until_the_file_changes(monkeypatch, tmp_path, clock):
    tool = program(tmp_path, "codex")
    calls = []
    monkeypatch.setattr(al, "run", lambda *a: calls.append(1) or completed(0, "codex-cli 0.5.0"))
    al.check(al.Found("codex", "Codex", path=str(tool)), env={})
    clock["t"] += 10 * al.RETRY_SECONDS
    found = al.check(al.Found("codex", "Codex", path=str(tool)), env={})
    assert found.version == "0.5.0" and len(calls) == 1
    tool.write_text("#!/bin/sh\necho changed\n")
    al.check(al.Found("codex", "Codex", path=str(tool)), env={})
    assert len(calls) == 2


def test_check_reports_the_last_error_line_and_retries_a_broken_answer_after_a_minute(monkeypatch, tmp_path, clock):
    calls = []
    out = completed(1, "", "warming up\nuse -[v]S to pass options\nmissing library libfoo\n\n")
    monkeypatch.setattr(al, "run", lambda *a: calls.append(1) or out)
    found = al.check(al.Found("codex", "Codex", path=str(tmp_path / "c")), env={})
    assert found.state == "broken" and found.error == "missing library libfoo"
    clock["t"] += al.RETRY_SECONDS - 1
    al.check(al.Found("codex", "Codex", path=str(tmp_path / "c")), env={})
    assert len(calls) == 1
    clock["t"] += 1
    al.check(al.Found("codex", "Codex", path=str(tmp_path / "c")), env={})
    assert len(calls) == 2


def test_check_names_the_exit_code_when_a_failing_program_prints_nothing(monkeypatch, tmp_path):
    monkeypatch.setattr(al, "run", lambda *a: completed(7))
    found = al.check(al.Found("codex", "Codex", path=str(tmp_path / "c")), env={})
    assert found.error == "it ended with code 7"


def test_check_turns_a_timeout_and_a_start_failure_into_broken(monkeypatch, tmp_path):
    def slow(*a):
        raise subprocess.TimeoutExpired("x", 4)

    monkeypatch.setattr(al, "run", slow)
    found = al.check(al.Found("codex", "Codex", path=str(tmp_path / "a")), env={}, timeout=4)
    assert found.state == "broken" and "4 seconds" in found.error

    def denied(*a):
        raise PermissionError(13, "Permission denied")

    monkeypatch.setattr(al, "run", denied)
    found = al.check(al.Found("codex", "Codex", path=str(tmp_path / "b")), env={})
    assert found.state == "broken" and found.error == "Permission denied"


def test_check_leaves_a_missing_program_untouched(monkeypatch):
    monkeypatch.setattr(al, "run", lambda *a: pytest.fail("must not run"))
    found = al.check(al.Found("codex", "Codex"))
    assert found.state == "missing"


def test_sentence_for_a_missing_program_lists_places_and_ways():
    found = al.Found("codex", "Codex", looked=["PATH (empty)", "~/.local/bin"])
    text = al.sentence(found, "npm i codex", "give its path in Preferences")
    assert text == "Codex was not found. Looked in: PATH (empty); ~/.local/bin. Install it with: npm i codex, or give its path in Preferences."
    assert al.sentence(found) == "Codex was not found. Looked in: PATH (empty); ~/.local/bin."


def test_sentence_for_found_and_broken_programs_names_the_place_and_how():
    ok = al.Found("codex", "Codex", path="/x/codex", how="folder", state="runs")
    assert al.sentence(ok) == "Codex is at /x/codex (a known install folder)."
    bad = al.Found("codex", "Codex", path="/x/codex", how="shell", state="broken", error="boom")
    assert al.sentence(bad, otherwise="pick another") == "Codex was found at /x/codex (your shell's PATH) but does not start: boom. To use another copy, pick another."


def test_answer_counts_a_program_as_installed_only_when_it_runs():
    runs = al.answer(al.Found("codex", "Codex", path="/x", how="path", state="runs", version="1.0"))
    broken = al.answer(al.Found("codex", "Codex", path="/x", how="path", state="broken", error="e"))
    missing = al.answer(al.Found("codex", "Codex", looked=["a"]))
    assert (runs["installed"], runs["finding"], runs["version"]) == (True, "runs", "1.0")
    assert (broken["installed"], broken["finding"]) == (False, "broken")
    assert (missing["installed"], missing["finding"], missing["looked"]) == (False, "missing", ["a"])


def test_version_and_last_line_helpers_handle_empty_text():
    assert al._version("") is None
    assert al._version("codex nightly") == "codex"
    assert al._last_line("") == ""
    assert len(al._last_line("x" * 900)) == 300
