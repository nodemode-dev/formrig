import importlib.util
import json
import re
from pathlib import Path

REPO = Path(__file__).resolve().parents[3]


def load_agents():
    spec = importlib.util.spec_from_file_location("rb05_agents", REPO / "setup" / "agents.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def offered_by_adapter() -> list[str]:
    source = (REPO / "frontend" / "src" / "dock-adapter.ts").read_text(encoding="utf-8")
    found = re.search(r"const OFFERED[^=]*= \[([^\]]*)\]", source)
    assert found is not None
    return ["terminal" if k == "shell" else k for k in re.findall(r"'([a-z]+)'", found.group(1))]


def test_the_manifest_dock_lists_the_tabs_the_adapter_offers():
    agents = load_agents()
    assert agents.DOCK["tabs"] == offered_by_adapter()
    assert "chat" not in agents.DOCK["tabs"]


def test_the_written_manifest_carries_the_same_dock():
    data = json.loads((REPO / "agents" / "manifest.json").read_text(encoding="utf-8"))
    assert data["dock"] == load_agents().DOCK


def test_the_dock_offers_the_right_side_only_when_the_adapter_can_dock_right():
    source = (REPO / "frontend" / "src" / "dock-adapter.ts").read_text(encoding="utf-8")
    assert ("canDockRight" in source) == ("right" in load_agents().DOCK["positions"])


def test_the_harness_skills_say_tests_exist_and_how_to_run_them():
    for root in (".claude", ".agents"):
        text = (REPO / root / "skills" / "formrig-harness" / "SKILL.md").read_text(encoding="utf-8")
        assert "No tests" not in text
        assert "./formrig test" in text
    mirror = (REPO / ".agents" / "skills" / "formrig-harness" / "SKILL.md").read_bytes()
    assert mirror == (REPO / ".claude" / "skills" / "formrig-harness" / "SKILL.md").read_bytes()


def test_claude_md_names_no_version_in_the_version_sites_law():
    text = (REPO / "CLAUDE.md").read_text(encoding="utf-8")
    law = next(line for line in text.splitlines() if line.startswith("6. "))
    assert "version lives at several sites" in law
    assert re.search(r"\d+\.\d+\.\d+", law) is None
