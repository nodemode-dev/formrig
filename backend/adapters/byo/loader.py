import argparse
import json
import os
import re
import shutil
import subprocess
import sys
import threading
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
ID_PATTERN = re.compile(r"^[a-z][a-z0-9_]{0,31}$")
PACKAGE_NAME = re.compile(r"^[A-Za-z0-9][A-Za-z0-9._-]*$")
RESERVED = ("byo", "jobs")
TASKS = ("skeleton", "skin", "skeleton+skin")
CATEGORIES = ("humanoid", "quadruped", "any")
SEVERITIES = ("info", "warn", "conflict")
OUTPUTS = ("glb", "json")
ROUND_TRIP_SECONDS = 60
RECIPES = HERE / "recipes"
COMMON = HERE.parent / "_common"
RECIPE_MARK = "recipe.json"


def data_dir() -> Path:
    return Path(os.environ.get("FORMRIG_DATA_DIR") or Path.home() / "Formrig")


def byo_root(base: Path | None = None) -> Path:
    return (base or data_dir()) / "models" / "byo"


def validate(manifest: object, folder_name: str, recipe: bool = False) -> list[str]:
    if not isinstance(manifest, dict):
        return ["manifest.json must hold an object"]
    errors = []
    adapter_id = manifest.get("id")
    if not isinstance(adapter_id, str) or not ID_PATTERN.match(adapter_id) or adapter_id in RESERVED:
        errors.append("id must match [a-z][a-z0-9_]{0,31} and not be byo or jobs")
    elif adapter_id != folder_name:
        errors.append(f"id {adapter_id} must equal its folder name {folder_name}")
    if manifest.get("task") not in TASKS:
        errors.append("task must be skeleton, skin or skeleton+skin")
    categories = manifest.get("categories")
    if not isinstance(categories, list) or not any(c in CATEGORIES for c in categories):
        errors.append("categories must list humanoid, quadruped or any")
    command = manifest.get("command")
    if not recipe and (not isinstance(command, list) or not command or not all(isinstance(a, str) for a in command)):
        errors.append("command must be a non-empty list of strings")
    if manifest.get("output", "glb") not in OUTPUTS:
        errors.append("output must be glb or json")
    notes = manifest.get("licence_notes") or []
    for note in notes if isinstance(notes, list) else [None]:
        if not isinstance(note, dict) or note.get("severity") not in SEVERITIES or not isinstance(note.get("text"), str):
            errors.append("each licence note needs a severity (info, warn, conflict) and a text")
            break
    built = manifest.get("source_builds")
    if built is not None and (not isinstance(built, list) or not all(isinstance(n, str) and PACKAGE_NAME.match(n) for n in built)):
        errors.append("source_builds must be a list of exact package names")
    code = manifest.get("code") if isinstance(manifest.get("code"), dict) else {}
    if not recipe and (code.get("repo") or manifest.get("weights") or manifest.get("requirements")):
        errors.append("a byo adapter must not ask FormRig to download code, weights or packages; install the tool yourself")
    return errors


def round_trip(folder: Path) -> dict:
    process = subprocess.Popen(
        [sys.executable, "-u", str(folder / "adapter.py")],
        cwd=str(folder),
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
        encoding="utf-8",
        errors="replace",
    )
    answers: dict = {}
    problems: list[str] = []

    def talk() -> None:
        assert process.stdin is not None and process.stdout is not None
        for op in ("describe", "probe"):
            process.stdin.write(json.dumps({"op": op}) + "\n")
            process.stdin.flush()
            line = process.stdout.readline()
            if not line:
                problems.append(f"the adapter closed its output before answering {op}")
                return
            try:
                value = json.loads(line)
            except ValueError:
                problems.append(f"the adapter's {op} answer is not JSON: {line.strip()[:80]}")
                return
            if not isinstance(value, dict) or "error" in value:
                problems.append(f"the adapter's {op} answer is an error: {str(value)[:160]}")
                return
            answers[op] = value

    thread = threading.Thread(target=talk, daemon=True)
    thread.start()
    thread.join(ROUND_TRIP_SECONDS)
    if thread.is_alive():
        problems.append(f"the adapter did not answer within {ROUND_TRIP_SECONDS} seconds")
    try:
        if process.stdin:
            process.stdin.close()
        process.wait(5)
    except (OSError, subprocess.TimeoutExpired):
        process.kill()
    probe = answers.get("probe")
    if probe is not None and (not isinstance(probe.get("available"), bool) or not isinstance(probe.get("reasons"), list)):
        problems.append("the probe answer needs a boolean available and a list reasons")
    return {"describe": answers.get("describe"), "probe": probe, "problems": problems}


def check(folder: Path) -> dict:
    folder = folder.resolve()
    path = folder / "manifest.json"
    if not path.is_file() or not (folder / "adapter.py").is_file():
        return {"folder": str(folder), "ok": False, "problems": ["manifest.json and adapter.py must both exist"]}
    try:
        manifest = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError) as e:
        return {"folder": str(folder), "ok": False, "problems": [f"manifest.json cannot be read: {e}"]}
    recipe = (folder / RECIPE_MARK).is_file()
    problems = validate(manifest, folder.name, recipe)
    probe = None
    if not problems and not recipe:
        trip = round_trip(folder)
        problems.extend(trip["problems"])
        probe = trip["probe"]
    return {"folder": str(folder), "ok": not problems, "problems": problems, "probe": probe}


def init(adapter_id: str, command: list[str], task: str, output: str, name: str | None, base: Path | None = None) -> Path:
    if not ID_PATTERN.match(adapter_id) or adapter_id in RESERVED:
        raise ValueError("id must match [a-z][a-z0-9_]{0,31} and not be byo or jobs")
    if task not in TASKS:
        raise ValueError("task must be skeleton, skin or skeleton+skin")
    if output not in OUTPUTS:
        raise ValueError("output must be glb or json")
    target = byo_root(base) / adapter_id
    if target.exists():
        raise ValueError(f"{target} already exists")
    manifest = json.loads((HERE / "manifest.template.json").read_text(encoding="utf-8"))
    manifest["id"] = adapter_id
    manifest["name"] = name or adapter_id
    manifest["task"] = task
    manifest["output"] = output
    if command:
        manifest["command"] = command
    target.mkdir(parents=True)
    shutil.copyfile(HERE / "adapter.template.py", target / "adapter.py")
    (target / "manifest.json").write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
    return target


def listing(base: Path | None = None) -> list[dict]:
    root = byo_root(base)
    if not root.is_dir():
        return []
    return [check(folder) for folder in sorted(root.iterdir()) if folder.is_dir() and not folder.name.startswith((".", "_"))]


def recipes() -> list[dict]:
    out = []
    if not RECIPES.is_dir():
        return out
    for folder in sorted(RECIPES.iterdir()):
        path = folder / "manifest.json"
        if not folder.is_dir() or not path.is_file() or not (folder / "adapter.py").is_file():
            continue
        try:
            m = json.loads(path.read_text(encoding="utf-8"))
        except (OSError, ValueError):
            continue
        if not isinstance(m, dict):
            continue
        notes = m.get("licence_notes") or []
        notes = [n for n in notes if isinstance(n, dict) and isinstance(n.get("text"), str)] if isinstance(notes, list) else []
        out.append({"id": folder.name, "name": m.get("name"), "task": m.get("task"), "conflicts": [n["text"] for n in notes if n.get("severity") == "conflict"], "source_builds": m.get("source_builds") or [], "notes": notes})
    return out


def install_recipe(recipe_id: str, accept_license: bool, accept_conflicts: bool, force: bool = False, base: Path | None = None) -> Path:
    found = next((r for r in recipes() if r["id"] == recipe_id), None)
    if found is None:
        raise ValueError(f"no recipe named {recipe_id}; known: {', '.join(r['id'] for r in recipes())}")
    if not accept_license:
        raise PermissionError("read the licence notes above, then repeat with --accept-license")
    if found["conflicts"] and not accept_conflicts:
        raise PermissionError("this recipe has licence conflicts; repeat with --accept-conflicts once you have read them")
    target = byo_root(base) / recipe_id
    if target.exists() and not force:
        raise ValueError(f"{target} already exists; add --force to replace the recipe files (downloaded code and weights are kept)")
    source = RECIPES / recipe_id
    target.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(source / "adapter.py", target / "adapter.py")
    shutil.copyfile(source / "manifest.json", target / "manifest.json")
    common = byo_root(base) / "_common"
    common.mkdir(exist_ok=True)
    shutil.copyfile(COMMON / "rigio.py", common / "rigio.py")
    mark = {"id": recipe_id, "accepted_license": True, "accepted_conflicts": found["conflicts"] if accept_conflicts else [], "installed_at": time.strftime("%Y-%m-%dT%H:%M:%S%z")}
    (target / RECIPE_MARK).write_text(json.dumps(mark, indent=2) + "\n", encoding="utf-8")
    return target


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Create and check bring-your-own rigging adapters.")
    parser.add_argument("--data-dir", help="FormRig data folder (default: FORMRIG_DATA_DIR or ~/Formrig)")
    sub = parser.add_subparsers(dest="verb", required=True)
    sub.add_parser("list", help="check every adapter in <data dir>/models/byo")
    make = sub.add_parser("init", help="create an adapter folder from the template")
    make.add_argument("id")
    make.add_argument("--task", default="skeleton+skin", choices=TASKS)
    make.add_argument("--output", default="glb", choices=OUTPUTS)
    make.add_argument("--name")
    make.add_argument("--command", nargs=argparse.REMAINDER, default=[], help="the tool and its arguments; use {mesh} and {out_dir}")
    sub.add_parser("recipes", help="list the documented recipes (Michelangelo-based models) with their licence notes")
    put = sub.add_parser("install", help="install a recipe into <data dir>/models/byo/<id>")
    put.add_argument("id")
    put.add_argument("--accept-license", action="store_true", help="you have read the licences of the code and weights")
    put.add_argument("--accept-conflicts", action="store_true", help="you have read every licence conflict and accept it")
    put.add_argument("--force", action="store_true", help="replace the recipe files of an earlier install")
    verify = sub.add_parser("check", help="validate one adapter folder and run a describe and probe round trip")
    verify.add_argument("target", help="an adapter id or a folder path")
    args = parser.parse_args(argv)
    base = Path(args.data_dir) if args.data_dir else None
    if args.verb == "list":
        results = listing(base)
        print(json.dumps(results, indent=2))
        return 0 if all(r["ok"] for r in results) else 1
    if args.verb == "recipes":
        print(json.dumps(recipes(), indent=2))
        return 0
    if args.verb == "install":
        found = next((r for r in recipes() if r["id"] == args.id), None)
        for note in found["notes"] if found else []:
            print(f"[{note.get('severity')}] {note.get('text')} ({note.get('source', '')})")
        try:
            target = install_recipe(args.id, args.accept_license, args.accept_conflicts, args.force, base)
        except PermissionError as e:
            print(f"not installed: {e}", file=sys.stderr)
            return 3
        except ValueError as e:
            print(f"error: {e}", file=sys.stderr)
            return 2
        print(f"installed {target}")
        print("Open the Models panel and press Install on this model to fetch its code and weights, or POST /api/models/<id>/install.")
        return 0
    if args.verb == "init":
        try:
            target = init(args.id, args.command, args.task, args.output, args.name, base)
        except ValueError as e:
            print(f"error: {e}", file=sys.stderr)
            return 2
        print(target)
        return 0
    candidate = Path(args.target)
    folder = candidate if candidate.is_dir() else byo_root(base) / args.target
    result = check(folder)
    print(json.dumps(result, indent=2))
    return 0 if result["ok"] else 1


if __name__ == "__main__":
    sys.exit(main())
