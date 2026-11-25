import json
import re
from pathlib import Path

REPO = Path(__file__).resolve().parents[3]


def licences() -> str:
    return (REPO / "LICENSES.md").read_text(encoding="utf-8")


def notice() -> str:
    return (REPO / "NOTICE").read_text(encoding="utf-8")


def package() -> dict:
    return json.loads((REPO / "frontend" / "package.json").read_text(encoding="utf-8"))


def python_pins() -> dict[str, str]:
    pins = {}
    for line in (REPO / "backend" / "requirements.txt").read_text(encoding="utf-8").splitlines():
        found = re.match(r"([A-Za-z0-9_.\-]+)(?:\[[^\]]*\])?==([^;\s]+)", line.strip())
        if found:
            pins[found.group(1).lower()] = found.group(2)
    return pins


def test_every_shipped_window_package_is_listed_in_licenses():
    text = licences()
    for name in package()["dependencies"]:
        assert f"| {name}" in text, name


def test_every_test_and_build_package_of_the_window_is_named_in_licenses():
    text = licences()
    for name in package()["devDependencies"]:
        assert name in text, name


def test_the_terminal_packages_carry_their_pinned_version_and_licence():
    text = licences()
    deps = package()["dependencies"]
    for name in ("@xterm/xterm", "@xterm/addon-fit"):
        assert re.search(rf"\| {re.escape(name)}[^|]*\| {re.escape(deps[name])} \| MIT \|", text), name
    pins = python_pins()
    assert re.search(rf"\| ptyprocess[^|]*\| {re.escape(pins['ptyprocess'])} \| ISC \|", text)
    assert re.search(rf"\| pywinpty[^|]*\| {re.escape(pins['pywinpty'])} \| MIT \|", text)


def test_every_engine_package_is_named_in_licenses_and_notice_names_the_terminal_parts():
    text = licences()
    for name in python_pins():
        assert name in text.lower(), name
    said = notice()
    for name in ("ptyprocess", "pywinpty", "@xterm/xterm", "@xterm/addon-fit"):
        assert name in said, name


def test_the_window_package_count_matches_the_lock():
    lock = json.loads((REPO / "frontend" / "package-lock.json").read_text(encoding="utf-8"))
    count = sum(1 for key in lock["packages"] if key)
    assert f"holds {count} packages" in licences()
