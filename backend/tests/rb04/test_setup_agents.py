import hashlib
import json
import os
import subprocess
import sys

import pytest

from rb04_helpers import REPO, load


@pytest.fixture
def agents(tmp_path, monkeypatch):
    module = load("rb04_agents", "setup/agents.py")
    root = tmp_path / "repo"
    root.mkdir()
    home = tmp_path / "home"
    home.mkdir()
    monkeypatch.setenv("HOME", str(home))
    monkeypatch.delenv("FORMRIG_CALLER_DIR", raising=False)
    monkeypatch.setattr(module, "ROOT", root)
    monkeypatch.setattr(module, "MANIFEST", root / "agents" / "manifest.json")
    monkeypatch.setattr(module, "SERVER", root / "backend" / "app" / "mcp_stdio.py")
    monkeypatch.setattr(module, "DOCK_MODULE", root / "frontend" / "src" / "dock")
    monkeypatch.setattr(module, "LOOKUP", root / "backend" / "app" / "services" / "agent_lookup.py")
    return module


def write_server(agents, resources=("formrig://a", "formrig://b"), long=("zeta", "alpha"), protocols=("2025-11-25", "2024-11-05")):
    path = agents.SERVER
    path.parent.mkdir(parents=True, exist_ok=True)
    for rel in ("src-tauri/tauri.conf.json", "backend/formrig_engine.py"):
        (agents.ROOT / rel).parent.mkdir(parents=True, exist_ok=True)
        (agents.ROOT / rel).write_text((REPO / rel).read_text(encoding="utf-8"), encoding="utf-8")
    rows = ", ".join(f'{{"uri": "{u}"}}' for u in resources)
    path.write_text(f"RESOURCES = [{rows}]\nLONG = frozenset({set(long)!r})\nPROTOCOLS = {tuple(protocols)!r}\n", encoding="utf-8")
    agents.catalogue = lambda: [{"name": n, "annotations": {"readOnlyHint": n == "alpha"}} for n in long]


def make_skill(agents, name, files):
    base = agents.ROOT / ".claude" / "skills" / name
    for rel, text in files.items():
        target = base / rel
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(text, encoding="utf-8")
    return base


def test_home_prefers_the_home_variable(agents, tmp_path):
    assert agents.home() == tmp_path / "home"


def test_caller_defaults_to_root_and_follows_the_variable(agents, tmp_path, monkeypatch):
    assert agents.caller() == agents.ROOT
    other = tmp_path / "elsewhere"
    other.mkdir()
    monkeypatch.setenv("FORMRIG_CALLER_DIR", str(other))
    assert agents.caller() == other.resolve()


def test_portable_server_uses_the_project_relative_launcher(agents):
    assert agents.server(True) == ("${CLAUDE_PROJECT_DIR:-.}/formrig", ["mcp"])
    assert agents.server(True, "${workspaceFolder}") == ("${workspaceFolder}/formrig", ["mcp"])


def test_absolute_server_points_into_the_checkout(agents):
    command, args = agents.server(False)
    assert command == str(agents.ROOT / "formrig")
    assert args == ["mcp"]


def test_entries_cover_the_four_agents(agents):
    got = agents.entries(True)
    assert set(got) == {"claude", "codex", "cursor", "antigravity", "opencode"}
    assert got["opencode"]["formrig"]["type"] == "local"
    assert got["claude"]["formrig"]["type"] == "stdio"
    assert got["cursor"]["formrig"]["command"] == "${workspaceFolder}/formrig"
    assert got["antigravity"]["formrig"]["command"] == str(agents.ROOT / "formrig")


def test_portable_codex_block_resolves_the_checkout_at_run_time(agents):
    block = agents.entries(True)["codex"]
    assert block.startswith("[mcp_servers.formrig]\n")
    assert "git rev-parse --show-toplevel" in block
    assert "startup_timeout_sec = 90" in block


def test_absolute_codex_block_embeds_the_json_quoted_command(agents):
    block = agents.entries(False)["codex"]
    assert f"command = {json.dumps(str(agents.ROOT / 'formrig'))}" in block
    assert 'args = ["mcp"]' in block


def test_merge_json_creates_the_file(agents, tmp_path):
    path = tmp_path / "x" / ".mcp.json"
    said = []
    agents.merge_json(path, {"formrig": {"command": "a"}}, False, said)
    assert json.loads(path.read_text(encoding="utf-8")) == {"mcpServers": {"formrig": {"command": "a"}}}
    assert any("write" in line for line in said)


def test_merge_json_dry_run_writes_nothing(agents, tmp_path):
    path = tmp_path / "x" / ".mcp.json"
    said = []
    agents.merge_json(path, {"formrig": {"command": "a"}}, True, said)
    assert not path.exists()
    assert not path.parent.exists()
    assert any("write" in line for line in said)


def test_merge_json_keeps_other_servers_and_other_keys(agents, tmp_path):
    path = tmp_path / "c.json"
    path.write_text(json.dumps({"theme": "dark", "mcpServers": {"other": {"command": "o"}}}), encoding="utf-8")
    agents.merge_json(path, {"formrig": {"command": "a"}}, False, [])
    data = json.loads(path.read_text(encoding="utf-8"))
    assert data["theme"] == "dark"
    assert data["mcpServers"] == {"other": {"command": "o"}, "formrig": {"command": "a"}}


def test_merge_json_backs_up_before_changing_an_existing_file(agents, tmp_path):
    path = tmp_path / "c.json"
    original = json.dumps({"mcpServers": {"formrig": {"command": "old"}}})
    path.write_text(original, encoding="utf-8")
    agents.merge_json(path, {"formrig": {"command": "new"}}, False, [])
    backups = list(tmp_path.glob("c.json.bak-*"))
    assert len(backups) == 1
    assert backups[0].read_text(encoding="utf-8") == original
    assert json.loads(path.read_text(encoding="utf-8"))["mcpServers"]["formrig"]["command"] == "new"


def test_merge_json_is_idempotent(agents, tmp_path):
    path = tmp_path / "c.json"
    agents.merge_json(path, {"formrig": {"command": "a"}}, False, [])
    before = path.read_text(encoding="utf-8")
    said = []
    agents.merge_json(path, {"formrig": {"command": "a"}}, False, said)
    assert path.read_text(encoding="utf-8") == before
    assert list(tmp_path.glob("c.json.bak-*")) == []
    assert "already set" in said[0]


def test_merge_json_leaves_invalid_json_alone(agents, tmp_path):
    path = tmp_path / "c.json"
    path.write_text("{not json", encoding="utf-8")
    said = []
    agents.merge_json(path, {"formrig": {"command": "a"}}, False, said)
    assert path.read_text(encoding="utf-8") == "{not json"
    assert "not valid JSON" in said[0]
    assert '"formrig"' in said[0]


def test_merge_json_leaves_a_non_object_alone(agents, tmp_path):
    path = tmp_path / "c.json"
    path.write_text("[1, 2]", encoding="utf-8")
    said = []
    agents.merge_json(path, {"formrig": {"command": "a"}}, False, said)
    assert path.read_text(encoding="utf-8") == "[1, 2]"
    assert "not a JSON object" in said[0]


def test_merge_json_treats_a_blank_file_as_empty(agents, tmp_path):
    path = tmp_path / "c.json"
    path.write_text("  \n", encoding="utf-8")
    agents.merge_json(path, {"formrig": {"command": "a"}}, False, [])
    assert json.loads(path.read_text(encoding="utf-8"))["mcpServers"]["formrig"] == {"command": "a"}


def test_merge_json_replaces_a_non_object_server_table(agents, tmp_path):
    path = tmp_path / "c.json"
    path.write_text(json.dumps({"mcpServers": ["x"]}), encoding="utf-8")
    agents.merge_json(path, {"formrig": {"command": "a"}}, False, [])
    assert json.loads(path.read_text(encoding="utf-8"))["mcpServers"] == {"formrig": {"command": "a"}}


BLOCK = '[mcp_servers.formrig]\ncommand = "new"\nargs = ["mcp"]\n'


def test_merge_toml_creates_the_file_with_the_block(agents, tmp_path):
    path = tmp_path / ".codex" / "config.toml"
    agents.merge_toml(path, BLOCK, False, [])
    assert path.read_text(encoding="utf-8") == BLOCK


def test_merge_toml_appends_after_existing_tables(agents, tmp_path):
    path = tmp_path / "config.toml"
    path.write_text('model = "x"\n', encoding="utf-8")
    agents.merge_toml(path, BLOCK, False, [])
    assert path.read_text(encoding="utf-8") == 'model = "x"\n\n' + BLOCK


def test_merge_toml_replaces_only_the_formrig_block(agents, tmp_path):
    path = tmp_path / "config.toml"
    path.write_text('[a]\nx = 1\n\n[mcp_servers.formrig]\ncommand = "old"\n\n[b]\ny = 2\n', encoding="utf-8")
    agents.merge_toml(path, BLOCK, False, [])
    text = path.read_text(encoding="utf-8")
    assert 'command = "old"' not in text
    assert text.count("[mcp_servers.formrig]") == 1
    assert "[a]\nx = 1" in text
    assert text.index(BLOCK) < text.index("[b]")
    assert text.endswith("[b]\ny = 2\n")


def test_merge_toml_is_idempotent(agents, tmp_path):
    path = tmp_path / "config.toml"
    path.write_text("[a]\nx = 1\n", encoding="utf-8")
    agents.merge_toml(path, BLOCK, False, [])
    first = path.read_text(encoding="utf-8")
    said = []
    agents.merge_toml(path, BLOCK, False, said)
    assert path.read_text(encoding="utf-8") == first
    assert "already set" in said[0]


def test_merge_toml_replaces_a_trailing_block(agents, tmp_path):
    path = tmp_path / "config.toml"
    path.write_text('[mcp_servers.formrig]\ncommand = "old"\n', encoding="utf-8")
    agents.merge_toml(path, BLOCK, False, [])
    assert path.read_text(encoding="utf-8") == BLOCK


def test_configure_writes_the_three_project_files(agents, tmp_path):
    folder = tmp_path / "proj"
    agents.configure(folder, True, False, [])
    assert (folder / ".mcp.json").is_file()
    assert (folder / ".codex" / "config.toml").is_file()
    assert (folder / ".cursor" / "mcp.json").is_file()
    cursor = json.loads((folder / ".cursor" / "mcp.json").read_text(encoding="utf-8"))
    assert cursor["mcpServers"]["formrig"]["command"] == "${workspaceFolder}/formrig"


def test_antigravity_mentions_but_keeps_the_older_file(agents):
    old = agents.home() / ".gemini" / "antigravity-cli" / "mcp_config.json"
    old.parent.mkdir(parents=True)
    old.write_text("{}", encoding="utf-8")
    said = []
    agents.antigravity(False, said)
    assert old.read_text(encoding="utf-8") == "{}"
    assert any("older Antigravity file" in line for line in said)
    assert (agents.home() / ".gemini" / "config" / "mcp_config.json").is_file()


def test_antigravity_stays_quiet_about_the_older_file_when_the_new_one_exists(agents):
    base = agents.home() / ".gemini"
    for sub in ("antigravity-cli", "config"):
        (base / sub).mkdir(parents=True)
        (base / sub / "mcp_config.json").write_text("{}", encoding="utf-8")
    said = []
    agents.antigravity(False, said)
    assert not any("older Antigravity file" in line for line in said)


def test_copy_skill_copies_and_then_reports_current(agents, tmp_path):
    src = make_skill(agents, "formrig-harness", {"SKILL.md": "a", "sub/b.md": "b"})
    to = tmp_path / "out" / "formrig-harness"
    assert agents.copy_skill(src, to, False, []) is True
    assert (to / "sub" / "b.md").read_text(encoding="utf-8") == "b"
    said = []
    assert agents.copy_skill(src, to, False, said) is False
    assert "already current" in said[0]


def test_copy_skill_removes_files_the_source_no_longer_has(agents, tmp_path):
    src = make_skill(agents, "formrig-harness", {"SKILL.md": "a"})
    to = tmp_path / "out" / "formrig-harness"
    to.mkdir(parents=True)
    (to / "SKILL.md").write_text("old", encoding="utf-8")
    (to / "stale.md").write_text("x", encoding="utf-8")
    assert agents.copy_skill(src, to, False, []) is True
    assert not (to / "stale.md").exists()
    assert (to / "SKILL.md").read_text(encoding="utf-8") == "a"


def test_copy_skill_dry_run_reports_but_does_not_touch(agents, tmp_path):
    src = make_skill(agents, "formrig-harness", {"SKILL.md": "a"})
    to = tmp_path / "out" / "formrig-harness"
    said = []
    assert agents.copy_skill(src, to, True, said) is True
    assert not to.exists()
    assert "not current" in said[0]


def test_copy_skill_refuses_to_copy_onto_itself(agents):
    src = make_skill(agents, "formrig-harness", {"SKILL.md": "a"})
    assert agents.copy_skill(src, src, False, []) is False
    assert (src / "SKILL.md").read_text(encoding="utf-8") == "a"


def test_skills_skips_names_without_a_skill_file(agents, tmp_path):
    make_skill(agents, "formrig-harness", {"SKILL.md": "a"})
    said = []
    changed = agents.skills([tmp_path / "t1", tmp_path / "t2"], False, said)
    assert changed == 2
    assert (tmp_path / "t1" / "formrig-harness" / "SKILL.md").is_file()
    assert not (tmp_path / "t1" / "formrig-rigging").exists()
    assert any("formrig-rigging is not in" in line for line in said)


def test_manifest_data_reads_the_server_module_without_importing_it(agents):
    write_server(agents)
    make_skill(agents, "formrig-harness", {"SKILL.md": "a", "sub-skills/zz/SKILL.md": "z", "sub-skills/aa/SKILL.md": "z"})
    (agents.ROOT / ".claude" / "skills" / "no-skill-file").mkdir()
    data = agents.manifest_data()
    assert data["format"] == "form-agent-manifest"
    assert data["mcp"] == {"tools": ["alpha", "zeta"], "read_only": ["alpha"], "approval_gated": [], "transports": ["stdio"],
                           "launch": {"binary": "formrig-engine", "args": ["run", "mcp"]}}
    assert data["skills"] == [{"name": "formrig-harness", "sub_skills": ["aa", "zz"]}]
    assert data["dock"] == agents.DOCK
    assert data["extensions"] is None


def test_manifest_data_without_skills_folder_lists_none(agents):
    write_server(agents)
    assert agents.manifest_data()["skills"] == []


def test_manifest_writes_then_reports_current(agents):
    write_server(agents)
    said = []
    assert agents.manifest(False, said) == 1
    written = json.loads(agents.MANIFEST.read_text(encoding="utf-8"))
    assert written["app"] == "formrig"
    said = []
    assert agents.manifest(False, said) == 0
    assert "already current" in said[0]


def test_manifest_check_reports_drift_without_writing(agents):
    write_server(agents)
    said = []
    assert agents.manifest(True, said) == 1
    assert not agents.MANIFEST.exists()
    assert "is not what sync would write" in said[0]


def test_manifest_check_detects_a_stale_file(agents):
    write_server(agents)
    agents.manifest(False, [])
    write_server(agents, long=("only",))
    assert agents.manifest(True, []) == 1
    assert json.loads(agents.MANIFEST.read_text(encoding="utf-8"))["mcp"]["tools"] == ["alpha", "zeta"]


def dock_folder(agents, files, listed=None):
    folder = agents.DOCK_MODULE
    folder.mkdir(parents=True, exist_ok=True)
    for name, text in files.items():
        (folder / name).write_text(text, encoding="utf-8")
    hashes = {n: hashlib.sha256(t.encode("utf-8")).hexdigest() for n, t in files.items()}
    (folder / "MANIFEST.json").write_text(json.dumps({"files": listed if listed is not None else hashes}), encoding="utf-8")
    return folder


def test_dock_module_absent_means_nothing_to_check(agents):
    said = []
    assert agents.dock_module(said, agents.DOCK_MODULE) == 0
    assert "nothing to check" in said[0]


def test_dock_module_accepts_matching_files(agents):
    folder = dock_folder(agents, {"a.ts": "import { x } from './b'\nimport '@xterm/xterm'\n", "b.ts": "export const x = 1\n"})
    said = []
    assert agents.dock_module(said, folder) == 0
    assert "matches its MANIFEST.json (2 files)" in said[0]


def test_dock_module_flags_a_changed_file(agents):
    files = {"a.ts": "export const a = 1\n"}
    folder = dock_folder(agents, files, {"a.ts": "0" * 64})
    said = []
    assert agents.dock_module(said, folder) == 1
    assert "a.ts is not the family's file" in said[0]


def test_dock_module_flags_missing_and_unlisted_files(agents):
    text = "export const a = 1\n"
    digest = hashlib.sha256(text.encode("utf-8")).hexdigest()
    folder = dock_folder(agents, {"extra.ts": text}, {"gone.ts": digest})
    said = []
    assert agents.dock_module(said, folder) == 2
    joined = "\n".join(said)
    assert "gone.ts is missing" in joined
    assert "extra.ts is not in MANIFEST.json" in joined


def test_dock_module_flags_imports_from_outside_the_folder(agents):
    text = "import { y } from '../engine/client'\nconst z = await import('lodash')\nimport { ok } from './fine'\n"
    folder = dock_folder(agents, {"a.ts": text})
    said = []
    assert agents.dock_module(said, folder) == 2
    joined = "\n".join(said)
    assert "imports ../engine/client from outside the folder" in joined
    assert "imports lodash from outside the folder" in joined
    assert "./fine" not in joined


def test_dock_module_does_not_scan_non_typescript_files_for_imports(agents):
    text = "import x from '../outside'\n"
    folder = dock_folder(agents, {"notes.md": text})
    assert agents.dock_module([], folder) == 0


def write_lookup(agents, version, text=None):
    agents.LOOKUP.parent.mkdir(parents=True, exist_ok=True)
    raw = (text or f'VERSION = "{version}"\nbody = 1\n').encode("utf-8")
    agents.LOOKUP.write_bytes(raw)
    return hashlib.sha256(raw).hexdigest()


def test_lookup_problems_is_empty_when_the_file_is_absent(agents):
    assert agents.lookup_problems() == []


def test_lookup_problems_accepts_the_recorded_hash(agents, monkeypatch):
    digest = write_lookup(agents, "9.9.9")
    monkeypatch.setattr(agents, "LOOKUP_HASHES", {"9.9.9": digest})
    assert agents.lookup_problems() == []


def test_lookup_problems_rejects_an_edited_file(agents, monkeypatch):
    write_lookup(agents, "9.9.9")
    monkeypatch.setattr(agents, "LOOKUP_HASHES", {"9.9.9": "0" * 64})
    problems = agents.lookup_problems()
    assert len(problems) == 1
    assert "version 9.9.9" in problems[0]
    assert problems[0].startswith("backend/app/services/agent_lookup.py")


def test_lookup_problems_reports_unknown_when_no_version_line_exists(agents):
    write_lookup(agents, "", "body = 1\n")
    assert "version unknown" in agents.lookup_problems()[0]


def test_lookup_problems_accepts_crlf_line_endings(agents, monkeypatch):
    raw = b'VERSION = "3.1.4"\r\nbody = 1\r\n'
    agents.LOOKUP.parent.mkdir(parents=True, exist_ok=True)
    agents.LOOKUP.write_bytes(raw)
    monkeypatch.setattr(agents, "LOOKUP_HASHES", {"3.1.4": hashlib.sha256(raw).hexdigest()})
    assert agents.lookup_problems() == []


def test_the_shipped_finder_is_the_family_file_1_2_0():
    module = load("rb04_agents_real", "setup/agents.py")
    raw = module.LOOKUP.read_bytes()
    assert b'\nVERSION = "1.2.0"\n' in raw
    assert hashlib.sha256(raw).hexdigest() == module.LOOKUP_HASHES["1.2.0"] == "83cce4f6826747d70ade7f0340e69602187ca27b8e386e0f913ac06b5bfd911b"
    assert module.LOOKUP_HASHES["1.1.0"] == "313fcd40541199c920314516026a0b225aeb4915e9a5dc26bf51d1ba05f1da8e"
    assert module.lookup_problems() == []


def test_install_dry_run_changes_nothing_on_disk(agents, capsys):
    make_skill(agents, "formrig-harness", {"SKILL.md": "a"})
    assert agents.install(True) == 0
    out = capsys.readouterr().out
    assert out.startswith("Would do (dry run):")
    assert "Next:" not in out
    assert not (agents.ROOT / ".mcp.json").exists()
    assert not (agents.home() / ".claude").exists()
    assert not (agents.home() / ".gemini").exists()


def test_install_writes_project_home_and_caller_configuration(agents, tmp_path, monkeypatch, capsys):
    make_skill(agents, "formrig-harness", {"SKILL.md": "a"})
    caller = tmp_path / "work"
    caller.mkdir()
    monkeypatch.setenv("FORMRIG_CALLER_DIR", str(caller))
    assert agents.install(False) == 0
    out = capsys.readouterr().out
    assert "Next:" in out
    root_mcp = json.loads((agents.ROOT / ".mcp.json").read_text(encoding="utf-8"))
    assert root_mcp["mcpServers"]["formrig"]["command"] == "${CLAUDE_PROJECT_DIR:-.}/formrig"
    caller_mcp = json.loads((caller / ".mcp.json").read_text(encoding="utf-8"))
    assert caller_mcp["mcpServers"]["formrig"]["command"] == str(agents.ROOT / "formrig")
    assert (agents.home() / ".claude" / "skills" / "formrig-harness" / "SKILL.md").is_file()
    assert (agents.home() / ".agents" / "skills" / "formrig-harness" / "SKILL.md").is_file()
    assert (agents.ROOT / ".agents" / "skills" / "formrig-harness" / "SKILL.md").is_file()
    assert (caller / ".claude" / "skills" / "formrig-harness" / "SKILL.md").is_file()
    assert (agents.home() / ".gemini" / "config" / "mcp_config.json").is_file()


def test_install_twice_reports_everything_already_set(agents, capsys):
    make_skill(agents, "formrig-harness", {"SKILL.md": "a"})
    agents.install(False)
    capsys.readouterr()
    agents.install(False)
    out = capsys.readouterr().out
    assert "update " not in out
    assert "write " not in out
    assert "already set" in out
    assert "already current" in out


def prepare_in_step(agents):
    write_server(agents)
    make_skill(agents, "formrig-harness", {"SKILL.md": "a"})
    assert agents.sync(False) == 0


def test_sync_writes_the_skill_mirror_and_manifest(agents, capsys):
    write_server(agents)
    make_skill(agents, "formrig-harness", {"SKILL.md": "a"})
    assert agents.sync(False) == 0
    out = capsys.readouterr().out
    assert "agents: 1 skill copy updated, manifest written" in out
    assert (agents.ROOT / ".agents" / "skills" / "formrig-harness" / "SKILL.md").is_file()
    assert agents.MANIFEST.is_file()


def test_sync_check_passes_after_a_sync(agents, capsys):
    prepare_in_step(agents)
    capsys.readouterr()
    assert agents.sync(True) == 0
    assert "agents: in step" in capsys.readouterr().out


def test_sync_check_fails_and_changes_nothing_when_a_skill_drifted(agents, capsys):
    prepare_in_step(agents)
    (agents.ROOT / ".claude" / "skills" / "formrig-harness" / "SKILL.md").write_text("changed", encoding="utf-8")
    capsys.readouterr()
    assert agents.sync(True) == 1
    out = capsys.readouterr().out
    assert "drifted" in out
    mirror = agents.ROOT / ".agents" / "skills" / "formrig-harness" / "SKILL.md"
    assert mirror.read_text(encoding="utf-8") == "a"


def test_sync_fails_when_the_agent_finder_was_edited(agents, monkeypatch, capsys):
    prepare_in_step(agents)
    write_lookup(agents, "1.0.0")
    monkeypatch.setattr(agents, "LOOKUP_HASHES", {"1.0.0": "0" * 64})
    capsys.readouterr()
    assert agents.sync(False) == 1
    assert "does not match the hash" in capsys.readouterr().out


def test_sync_pluralises_the_copy_count(agents, capsys):
    write_server(agents)
    make_skill(agents, "formrig-harness", {"SKILL.md": "a"})
    make_skill(agents, "formrig-rigging", {"SKILL.md": "b"})
    agents.sync(False)
    assert "2 skill copies updated" in capsys.readouterr().out


def test_main_without_arguments_prints_usage_and_succeeds(agents, capsys):
    assert agents.main([]) == 0
    assert "usage: ./formrig agents install" in capsys.readouterr().out


def test_main_rejects_an_unknown_command(agents, capsys):
    assert agents.main(["frobnicate"]) == 2
    assert "usage:" in capsys.readouterr().out


def test_main_help_flags_succeed(agents):
    assert agents.main(["--help"]) == 0
    assert agents.main(["-h"]) == 0


def test_main_install_honours_dry_run(agents, capsys):
    assert agents.main(["install", "--dry-run"]) == 0
    assert capsys.readouterr().out.startswith("Would do (dry run):")
    assert not (agents.ROOT / ".mcp.json").exists()


def test_the_default_port_follows_the_environment(monkeypatch):
    monkeypatch.setenv("FORMRIG_PORT", "9123")
    assert load("rb04_agents_port", "setup/agents.py").PORT == 9123
    monkeypatch.delenv("FORMRIG_PORT")
    assert load("rb04_agents_port2", "setup/agents.py").PORT == 8370


def test_the_real_script_runs_from_the_command_line_without_touching_anything(tmp_path):
    env = {"PATH": os.environ.get("PATH", ""), "HOME": str(tmp_path)}
    done = subprocess.run([sys.executable, "-I", str(REPO / "setup" / "agents.py"), "help"], capture_output=True, text=True, env=env, cwd=tmp_path)
    assert done.returncode == 0
    assert "usage:" in done.stdout
