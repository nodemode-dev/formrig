import argparse
import hashlib
import json
import os
import shutil
import sys
import tarfile
import tempfile
import urllib.request

sys.dont_write_bytecode = True

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
RECORD = os.path.join(REPO, "native", "form3d-motion.json")
ENV = "FORM3D_MOTION_ARCHIVE"
ENV_DATA = "FORMRIG_DATA_DIR"
MARKER = "installed.json"
CHUNK = 1 << 20


def say(text: str) -> None:
    print(f"[formrig] motion: {text}", flush=True)


def refuse(text: str) -> int:
    print(f"[formrig] motion: refused, {text}", file=sys.stderr, flush=True)
    return 1


def data_dir() -> str:
    given = os.environ.get(ENV_DATA, "").strip()
    return os.path.expanduser(given) if given else os.path.join(os.path.expanduser("~"), "Formrig")


def load_record() -> dict:
    with open(RECORD, encoding="utf-8") as handle:
        record = json.load(handle)
    for key in ("version", "asset", "url", "sha256", "bytes"):
        if key not in record:
            raise ValueError(f"native/form3d-motion.json has no {key}")
    return record


def digest(path: str) -> tuple:
    hasher, size = hashlib.sha256(), 0
    with open(path, "rb") as handle:
        while True:
            block = handle.read(CHUNK)
            if not block:
                break
            hasher.update(block)
            size += len(block)
    return hasher.hexdigest(), size


def download(url: str, into: str) -> str:
    target = os.path.join(into, "download.tar")
    say(f"downloading {url}")
    request = urllib.request.Request(url, headers={"User-Agent": "formrig-setup"})
    with urllib.request.urlopen(request, timeout=120) as response, open(target, "wb") as out:
        shutil.copyfileobj(response, out, CHUNK)
    return target


def unpack(archive: str, top: str, into: str) -> str:
    with tarfile.open(archive, "r:") as tar:
        members = tar.getmembers()
        for member in members:
            name = member.name.rstrip("/")
            if name != top and not name.startswith(top + "/"):
                raise ValueError(f"the archive holds {member.name}, outside {top}/")
            if not (member.isdir() or member.isfile()):
                raise ValueError(f"the archive holds {member.name}, which is not a file or a folder")
        tar.extractall(into, members=members, filter="data")
    return os.path.join(into, top)


def installed(dest: str, top: str, sha: str) -> bool:
    try:
        with open(os.path.join(dest, MARKER), encoding="utf-8") as handle:
            marker = json.load(handle)
    except (OSError, ValueError):
        return False
    return marker.get("sha256") == sha and os.path.isfile(os.path.join(dest, top, "index.f3midx"))


def main() -> int:
    parser = argparse.ArgumentParser(description="Download, check and unpack the form3d-motion library into the data folder")
    parser.add_argument("--force", action="store_true", help="unpack again even when the pinned version is in place")
    args = parser.parse_args()
    try:
        record = load_record()
    except (OSError, ValueError) as error:
        return refuse(str(error))
    version, sha = record["version"], record["sha256"].lower()
    top = f"form3d-motion-{version}"
    dest = os.path.join(data_dir(), "addons", "motion")
    if not args.force and installed(dest, top, sha):
        say(f"{top} is in place in {dest}")
        return 0
    os.makedirs(dest, exist_ok=True)
    work = tempfile.mkdtemp(prefix=".motion-", dir=dest)
    try:
        local = os.environ.get(ENV, "").strip()
        if local:
            say(f"using {ENV}={local}")
            archive = local
        else:
            try:
                archive = download(record["url"], work)
            except OSError as error:
                return refuse(f"could not download {record['url']}: {error}; set {ENV} to a local copy of {record['asset']}")
        try:
            found, size = digest(archive)
        except OSError as error:
            return refuse(f"could not read {archive}: {error}")
        if found != sha or size != record["bytes"]:
            return refuse(f"{archive} has SHA-256 {found} and {size} bytes, native/form3d-motion.json pins {sha} and "
                          f"{record['bytes']} bytes; nothing was installed")
        try:
            unpacked = unpack(archive, top, os.path.join(work, "out"))
        except (OSError, ValueError, tarfile.TarError) as error:
            return refuse(f"could not unpack {archive}: {error}; nothing was installed")
        target = os.path.join(dest, top)
        if os.path.isdir(target):
            shutil.rmtree(target)
        os.replace(unpacked, target)
        with open(os.path.join(dest, MARKER), "w", encoding="utf-8", newline="\n") as handle:
            json.dump({"version": version, "sha256": sha, "folder": top}, handle)
        say(f"{top} checked ({sha}) and unpacked to {target}")
        return 0
    finally:
        shutil.rmtree(work, ignore_errors=True)


if __name__ == "__main__":
    sys.exit(main())
