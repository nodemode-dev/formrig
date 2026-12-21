import sys

import pytest

from rb04_helpers import REPO, load

sys.path.insert(0, str(REPO / "setup"))
notices = load("rb04_notices", "setup/notices.py")
crates = load("rb04_notices_crates", "setup/notices_crates.py")


def sections_without(kind, name):
    return [s for s in notices._previous() if not (s.kind == kind and s.name == name)]


@pytest.fixture
def copy_out(tmp_path, monkeypatch):
    def write(sections):
        path = tmp_path / "THIRD-PARTY-NOTICES.txt"
        path.write_text(notices.render(sections), encoding="utf-8")
        monkeypatch.setattr(notices, "OUT", str(path))
        return path
    return write


def test_the_shipped_notices_cover_everything_that_ships():
    assert notices.check() == []


def test_the_shipped_notices_hold_full_texts_for_the_window_and_the_engine():
    text = (REPO / "THIRD-PARTY-NOTICES.txt").read_text(encoding="utf-8")
    listed = {(s.kind, s.name): s for s in notices.parse(text)}
    assert "Permission is hereby granted" in listed[("npm", "three")].files[0][1]
    assert any("SIL OPEN FONT LICENSE" in body.upper() for _name, body in listed[("npm", "@fontsource/inter")].files)
    assert listed[("python", "fastapi")].files and listed[("crate", "pyo3")].files
    assert "GNU LESSER GENERAL PUBLIC LICENSE" in listed[("system", "webkitgtk-gtk-libsoup")].files[0][1]
    assert listed[("runtime", "pyinstaller-bootloader")].files
    assert "—" not in text


def test_render_and_parse_round_trip_with_shared_texts():
    shared = "MIT text\n"
    sections = [notices.Section("npm", "a", "1.0.0", "MIT", "https://a", [("LICENSE", shared)]),
                notices.Section("npm", "b", "2.0.0", "MIT", "https://b", [("LICENSE", shared), ("NOTICE", "dash — here\n")], "a note")]
    back = {s.name: s for s in notices.parse(notices.render(sections))}
    assert back["a"].files == [("LICENSE", shared)]
    assert back["b"].files == [("LICENSE", shared), ("NOTICE", "dash -- here\n")]
    assert back["b"].note == "a note" and back["b"].version == "2.0.0"


def test_check_names_a_window_package_without_a_notice(copy_out):
    copy_out(sections_without("npm", "three"))
    assert "npm three 0.187.0 ships but has no notice" in notices.check()


def test_check_names_a_crate_without_a_notice(copy_out):
    copy_out(sections_without("crate", "pyo3"))
    assert any(p.startswith("crate pyo3 ") and p.endswith("ships but has no notice") for p in notices.check())


def test_check_names_a_pinned_package_whose_version_moved(copy_out):
    sections = notices._previous()
    for section in sections:
        if section.kind == "python" and section.name == "fastapi":
            section.version = "0.0.1"
    copy_out(sections)
    pinned = notices._pins("backend/requirements.txt")["fastapi"]
    assert f"python fastapi {pinned} is pinned but the notices list 0.0.1" in notices.check()


def test_check_names_a_missing_bootloader_and_a_missing_file(copy_out, tmp_path, monkeypatch):
    copy_out(sections_without("runtime", "pyinstaller-bootloader"))
    assert "the PyInstaller 6.22.3 bootloader has no notice" in notices.check()
    monkeypatch.setattr(notices, "OUT", str(tmp_path / "absent.txt"))
    problems = notices.check()
    assert len(problems) == 1 and problems[0].endswith("absent.txt is missing")


def test_check_names_a_section_with_neither_text_nor_reason(copy_out):
    sections = notices._previous()
    for section in sections:
        if section.kind == "npm" and section.name == "three":
            section.files, section.note = [], ""
    copy_out(sections)
    assert "npm three 0.187.0 has no licence text and no note saying why" in notices.check()


def test_build_only_requirements_are_not_listed_as_shipping():
    roots = notices.requirement_roots()
    assert "maturin" not in roots and "pyinstaller" not in roots
    # the versions requirements.txt pins, read from it, so a dependency update does not have to edit this test
    pinned = notices._pins("backend/requirements.txt")
    assert roots["fastapi"] == pinned["fastapi"] and roots["uvicorn"] == pinned["uvicorn"]


def test_extra_requirements_keep_their_platform_marker():
    class Dist:
        requires = ["httptools>=0.8.0; extra == 'standard'",
                    "uvloop>=0.15.1; (sys_platform != 'win32' and (sys_platform != 'cygwin' and platform_python_implementation != 'PyPy')) and extra == 'standard'",
                    "never; extra == 'other'"]
    assert notices._extra_deps(Dist(), {"standard"}) == ["httptools", "uvloop"]


def test_locked_crates_follow_only_the_root_crate(tmp_path):
    (tmp_path / "Cargo.lock").write_text(
        'version = 4\n\n'
        '[[package]]\nname = "app"\nversion = "1.0.0"\ndependencies = ["dep", "shared 2.0.0"]\n\n'
        '[[package]]\nname = "dep"\nversion = "0.1.0"\nsource = "registry+https://github.com/rust-lang/crates.io-index"\n\n'
        '[[package]]\nname = "shared"\nversion = "2.0.0"\nsource = "registry+https://github.com/rust-lang/crates.io-index"\n\n'
        '[[package]]\nname = "shared"\nversion = "1.0.0"\nsource = "registry+https://github.com/rust-lang/crates.io-index"\n\n'
        '[[package]]\nname = "other"\nversion = "1.0.0"\ndependencies = ["shared 1.0.0"]\n', encoding="utf-8")
    assert crates.locked_crates(str(tmp_path), "app") == [("dep", "0.1.0"), ("shared", "2.0.0")]


def test_addons_are_listed_with_the_versions_the_app_installs():
    found = {s.name: s for s in notices.addon_sections()}
    assert found["mediapipe"].version == "0.10.32"
    assert found["usd"].version == "26.11"
    assert found["rhubarb"].version == "latest-release"
    assert all("Not bundled" in s.note and (not s.files or s.name == "motion") for s in found.values())


def test_a_crate_without_licence_files_takes_the_vendored_text(tmp_path):
    published = tmp_path / "registry" / "bare-1.0.0"
    published.mkdir(parents=True)
    (published / "Cargo.toml").write_text('[package]\nname = "bare"\nversion = "1.0.0"\nlicense = "MIT"\n', encoding="utf-8")
    vendored = tmp_path / "vendored" / "bare-1.0.0"
    vendored.mkdir(parents=True)
    (vendored / "LICENSE").write_text("MIT text\n", encoding="utf-8")
    (vendored / "SOURCE.txt").write_text(
        "Upstream licence files for this package, fetched from its source repository.\nRef: abc\nFiles:\n"
        "  LICENSE: https://github.com/o/bare/blob/abc/LICENSE\n", encoding="utf-8")
    metadata = {("bare", "1.0.0"): {"license": "MIT", "manifest_path": str(published / "Cargo.toml")}}
    info = crates.describe(("bare", "1.0.0"), metadata, str(tmp_path / "vendored"))
    assert info["state"] == "vendored" and info["files"] == [("LICENSE", "MIT text\n")]
    assert info["origin"] == "Upstream licence files: LICENSE from https://github.com/o/bare/blob/abc/LICENSE"
    assert crates.describe(("bare", "1.0.0"), metadata, str(tmp_path / "none"))["state"] == "no-files"


def test_a_reconstructed_text_says_so():
    origin = crates._origin("reconstructed from SPDX MIT, holders from authors in the crate's Cargo.toml\n\n"
                            "  LICENSE: https://github.com/spdx/license-list-data/blob/v3.29.0/text/MIT.txt\n")
    assert origin.startswith("No licence file exists upstream; the text is reconstructed from SPDX MIT")


def test_every_crate_in_the_shipped_notices_carries_a_licence_text():
    listed = notices.parse((REPO / "THIRD-PARTY-NOTICES.txt").read_text(encoding="utf-8"))
    bare = [s.name for s in listed if s.kind == "crate" and not s.files]
    assert bare == []
    selectors = next(s for s in listed if s.kind == "crate" and s.name == "selectors")
    assert "licenses/crates/selectors-0.41.0" in selectors.note and "reconstructed" in selectors.note
