import glob
import json
import os
import subprocess
import re
import tomllib
from typing import Dict, List, Optional, Tuple

LICENCE_PREFIXES = ("LICENSE", "LICENCE", "COPYING", "NOTICE", "COPYRIGHT", "UNLICENSE", "AUTHORS")
Crate = Tuple[str, str]
SOURCE_FILE = "SOURCE.txt"
SOURCE_URL = re.compile(r"^  (\S+): (https://\S+)$")


def locked_crates(workspace: str, root_crate: str) -> List[Crate]:
    with open(os.path.join(workspace, "Cargo.lock"), "rb") as handle:
        packages = tomllib.load(handle)["package"]
    versions: Dict[str, List[str]] = {}
    for package in packages:
        versions.setdefault(package["name"], []).append(package["version"])
    by_key = {(p["name"], p["version"]): p for p in packages}
    root = next(p for p in packages if p["name"] == root_crate)
    seen, queue = set(), [(root["name"], root["version"])]
    while queue:
        key = queue.pop()
        for spec in by_key[key].get("dependencies", []):
            dep = _dependency(spec, versions)
            if dep not in seen:
                seen.add(dep)
                queue.append(dep)
    return sorted(crate for crate in seen if "source" in by_key[crate])


def _dependency(spec: str, versions: Dict[str, List[str]]) -> Crate:
    parts = spec.split(" ")
    if len(parts) >= 2:
        return parts[0], parts[1]
    return parts[0], versions[parts[0]][0]


def cargo_metadata(workspace: str, offline: bool) -> Dict[Crate, dict]:
    cargo = os.environ.get("CARGO", "cargo")
    command = [cargo, "metadata", "--format-version", "1", "--locked"] + (["--offline"] if offline else [])
    try:
        done = subprocess.run(command, cwd=workspace, capture_output=True, text=True, check=True, timeout=900)
    except (OSError, subprocess.SubprocessError):
        return {}
    return {(p["name"], p["version"]): p for p in json.loads(done.stdout)["packages"]}


def _registry_manifest(crate: Crate) -> Optional[str]:
    home = os.environ.get("CARGO_HOME", os.path.join(os.path.expanduser("~"), ".cargo"))
    found = glob.glob(os.path.join(home, "registry", "src", "*", f"{crate[0]}-{crate[1]}", "Cargo.toml"))
    return found[0] if found else None


def _from_manifest(path: str) -> dict:
    with open(path, "rb") as handle:
        package = tomllib.load(handle).get("package", {})
    return {"license": package.get("license"), "license_file": package.get("license-file"),
            "repository": package.get("repository"), "manifest_path": path}


def describe(crate: Crate, metadata: Dict[Crate, dict], vendored_root: Optional[str] = None) -> dict:
    meta = metadata.get(crate)
    if meta is None:
        manifest = _registry_manifest(crate)
        meta = _from_manifest(manifest) if manifest else {}
    folder = os.path.dirname(meta["manifest_path"]) if meta.get("manifest_path") else None
    files = _licence_files(folder, meta.get("license_file")) if folder and os.path.isdir(folder) else []
    state = "files" if files else ("no-files" if folder and os.path.isdir(folder) else "missing")
    found = vendored(crate, vendored_root) if state == "no-files" and vendored_root else None
    return {
        "licence": meta.get("license") or ("see licence file" if meta.get("license_file") else "unknown here"),
        "source": meta.get("repository") or f"https://crates.io/crates/{crate[0]}/{crate[1]}",
        "files": found["files"] if found else files,
        "state": "vendored" if found else state,
        "origin": found["origin"] if found else "",
    }


def vendored(crate: Crate, root: str) -> Optional[dict]:
    """Licence texts kept in the repo for a crate whose published package carries none.

    The folder is <root>/<name>-<version>/ with the licence files and a SOURCE.txt
    that names the upstream file and ref, or the SPDX text it was reconstructed from.
    """
    folder = os.path.join(root, f"{crate[0]}-{crate[1]}")
    source_path = os.path.join(folder, SOURCE_FILE)
    if not os.path.isfile(source_path):
        return None
    with open(source_path, "r", encoding="utf-8") as handle:
        source = handle.read()
    names = sorted(name for name in os.listdir(folder) if name != SOURCE_FILE and os.path.isfile(os.path.join(folder, name)))
    if not names:
        return None
    files = []
    for name in names:
        with open(os.path.join(folder, name), "r", encoding="utf-8", errors="replace") as handle:
            files.append((name, handle.read()))
    return {"files": files, "origin": _origin(source)}


def _origin(source: str) -> str:
    lines = source.split("\n")
    urls = [f"{m.group(1)} from {m.group(2)}" for m in (SOURCE_URL.match(line) for line in lines) if m]
    if lines and lines[0].startswith("reconstructed"):
        return f"No licence file exists upstream; the text is {lines[0]} ({'; '.join(urls)})"
    return f"Upstream licence files: {'; '.join(urls)}"


def _licence_files(folder: str, named: Optional[str]) -> List[Tuple[str, str]]:
    names = sorted(name for name in os.listdir(folder) if name.upper().startswith(LICENCE_PREFIXES)
                   and os.path.isfile(os.path.join(folder, name)))
    if named and named not in names and os.path.isfile(os.path.join(folder, named)):
        names.append(named)
    files = []
    for name in names:
        with open(os.path.join(folder, name), "r", encoding="utf-8", errors="replace") as handle:
            files.append((name, handle.read()))
    return files
