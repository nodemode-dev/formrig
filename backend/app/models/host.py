import json
import os
import queue
import subprocess
import threading
import time
from collections import deque
from pathlib import Path
from typing import Callable

from app.addons import registry
from app.models import device, installer
from app.models import manifest as mf

DESCRIBE_TIMEOUT = 60.0
PROBE_TIMEOUT = 120.0
KILL_GRACE = 5.0
PROBE_TTL = 30.0
_probe_cache: dict[str, tuple[float, dict]] = {}
_probe_lock = threading.Lock()


class HostError(Exception):
    pass


class Cancelled(Exception):
    pass


def _env(adapter: mf.Adapter) -> dict:
    env = {k: v for k, v in registry.child_env().items() if k not in ("FRG_WINDOW_TOKEN",)}
    root = installer.folder(adapter.id)
    env.update(
        {
            "FRG_MODEL_ID": adapter.id,
            "FRG_MODEL_DIR": str(root),
            "FRG_MODEL_CODE": str(installer.code_dir(adapter.id)),
            "FRG_MODEL_WEIGHTS": str(installer.weights_dir(adapter.id)),
            "PYTHONUNBUFFERED": "1",
            "PYTHONDONTWRITEBYTECODE": "1",
            "HF_HOME": str(root / "cache" / "hf"),
            "TORCH_HOME": str(root / "cache" / "torch"),
        }
    )
    if adapter.kind == "cloud":
        from app.services import cloud

        env.update(cloud.env_for(adapter.id))
    else:
        env["HF_HUB_OFFLINE"] = "1"
        env["TRANSFORMERS_OFFLINE"] = "1"
    return env


class Session:
    def __init__(self, adapter: mf.Adapter) -> None:
        python = installer.python_for(adapter)
        if python is None:
            raise HostError("the model is not installed" if adapter.manifest["requirements"] else registry.NO_PYTHON)
        self.adapter = adapter
        self.process = subprocess.Popen(
            [str(python), "-u", str(adapter.script)],
            cwd=str(adapter.folder),
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
            encoding="utf-8",
            errors="replace",
            bufsize=1,
            env=_env(adapter),
        )
        self.lines: queue.Queue = queue.Queue()
        self.log: deque[str] = deque(maxlen=200)
        threading.Thread(target=self._read_out, name=f"model-out-{adapter.id}", daemon=True).start()
        threading.Thread(target=self._read_err, name=f"model-err-{adapter.id}", daemon=True).start()
        if adapter.kind == "cloud":
            self._hand_key()

    def _hand_key(self) -> None:
        from app.services import cloud

        try:
            message = cloud.key_message(self.adapter.id)
        except cloud.CloudError as err:
            self.stop()
            raise HostError(err.message) from None
        if message is not None:
            self.send(message)

    @property
    def pid(self) -> int:
        return self.process.pid

    def _read_out(self) -> None:
        assert self.process.stdout is not None
        for line in self.process.stdout:
            text = line.strip()
            if not text:
                continue
            try:
                value = json.loads(text)
            except ValueError:
                self.log.append("stdout: " + text[:300])
                continue
            if isinstance(value, dict):
                self.lines.put(value)
            else:
                self.log.append("stdout: " + text[:300])
        self.lines.put(None)

    def _read_err(self) -> None:
        assert self.process.stderr is not None
        for line in self.process.stderr:
            self.log.append(line.rstrip()[:400])

    def send(self, message: dict) -> None:
        assert self.process.stdin is not None
        try:
            self.process.stdin.write(json.dumps(message) + "\n")
            self.process.stdin.flush()
        except (BrokenPipeError, OSError):
            pass

    def tail(self) -> str:
        return " | ".join(list(self.log)[-4:])

    def stop(self) -> None:
        process = self.process
        try:
            if process.stdin:
                process.stdin.close()
        except OSError:
            pass
        if process.poll() is None:
            process.terminate()
            try:
                process.wait(KILL_GRACE)
            except subprocess.TimeoutExpired:
                process.kill()
                process.wait()
        for stream in (process.stdout, process.stderr):
            try:
                if stream:
                    stream.close()
            except OSError:
                pass


def call(adapter: mf.Adapter, request: dict, timeout: float) -> dict:
    session = Session(adapter)
    try:
        session.send(request)
        end = time.monotonic() + timeout
        while True:
            left = end - time.monotonic()
            if left <= 0:
                raise HostError(f"the adapter did not answer {request['op']} in {timeout:g} seconds")
            try:
                message = session.lines.get(timeout=left)
            except queue.Empty:
                continue
            if message is None:
                raise HostError(f"the adapter exited without answering {request['op']}: {session.tail()}")
            if "error" in message and "progress" not in message:
                raise HostError(str(message["error"])[:400])
            if "progress" in message:
                continue
            return message
    finally:
        session.stop()


def hardware(adapter: mf.Adapter) -> dict:
    if adapter.kind == "cloud":
        return {"ok": True, "device": None, "vram_gb": None, "reasons": [], "codes": [], "host": device.host()}
    return device.check(adapter.manifest["device"])


def facts(adapter: mf.Adapter) -> dict:
    m = adapter.manifest
    installed = installer.status(adapter)
    return {
        "id": m["id"],
        "name": m["name"],
        "kind": m["kind"],
        "task": m["task"],
        "categories": m["categories"],
        "description": m["description"],
        "builtin": adapter.builtin,
        "code": m["code"],
        "weights": [{"name": w["name"], "size_mb": w["size_mb"], "licence_spdx": w["licence_spdx"], "licence_url": w["licence_url"]} for w in m["weights"]],
        "python": m["python"],
        "requirements": m["requirements"],
        "source_builds": m["source_builds"],
        "device": m["device"],
        "licence_notes": m["licence_notes"],
        "cites": m["cites"],
        "installed": installed["installed"],
        "needs_install": installed["needs_install"],
        "needs_consent": mf.needs_consent(m),
    }


def describe(adapter: mf.Adapter) -> dict:
    out = facts(adapter)
    out["options"] = adapter.manifest["options"] or {"type": "object", "properties": {}}
    if installer.python_for(adapter) is None:
        return out
    answer = call(adapter, {"op": "describe"}, DESCRIBE_TIMEOUT)
    if isinstance(answer.get("options"), dict):
        out["options"] = answer["options"]
    for key in ("note", "version"):
        if isinstance(answer.get(key), str):
            out[key] = answer[key]
    return out


def probe(adapter: mf.Adapter, fresh: bool = False) -> dict:
    stamp = installer.status(adapter)["installed"]
    key = f"{adapter.id}:{stamp}"
    with _probe_lock:
        hit = _probe_cache.get(key)
        if hit is not None and not fresh and time.monotonic() - hit[0] < PROBE_TTL:
            return hit[1]
    check = hardware(adapter)
    reasons = list(check["reasons"])
    codes = list(check["codes"])
    installed = stamp
    if not installed:
        reasons.append("the model is not installed yet" if check["ok"] else "not installed")
        codes.append("not_installed")
    chosen, vram = check["device"], check["vram_gb"]
    if check["ok"] and installed:
        try:
            answer = call(adapter, {"op": "probe"}, PROBE_TIMEOUT)
        except HostError as e:
            reasons.append(f"the adapter's own check failed: {e}")
            codes.append("adapter_failed")
            check = {**check, "ok": False}
        else:
            if answer.get("available") is False:
                check = {**check, "ok": False}
                codes.append("adapter_unavailable")
            for r in answer.get("reasons") or []:
                if isinstance(r, str):
                    reasons.append(r)
            if isinstance(answer.get("device"), str):
                chosen = answer["device"]
            if isinstance(answer.get("vram_gb"), (int, float)):
                vram = answer["vram_gb"]
    available = bool(check["ok"] and installed)
    result = {
        "id": adapter.id,
        "available": available,
        "device": chosen if available else None,
        "reasons": reasons,
        "codes": codes,
        "vram_gb": vram,
        "installed": installed,
        "hardware_ok": bool(check["ok"]),
        "alternatives": [] if available else ["cloud", "geometric"],
        "host": check["host"],
    }
    with _probe_lock:
        _probe_cache[key] = (time.monotonic(), result)
    return result


def run(adapter: mf.Adapter, request: dict, on_progress: Callable[[float, str], None], cancel: threading.Event, on_start: Callable[[int], None], limit: float, log_to: Path | None = None) -> dict:
    session = Session(adapter)
    on_start(session.pid)
    cancelled_at: float | None = None
    started = time.monotonic()
    try:
        session.send({"op": "run", **request})
        while True:
            if cancel.is_set() and cancelled_at is None:
                cancelled_at = time.monotonic()
                session.send({"op": "cancel"})
            if cancelled_at is not None and time.monotonic() - cancelled_at > KILL_GRACE:
                raise Cancelled()
            if time.monotonic() - started > limit:
                raise HostError(f"the run took longer than {limit:g} seconds and was stopped")
            try:
                message = session.lines.get(timeout=0.2)
            except queue.Empty:
                continue
            if message is None:
                if cancelled_at is not None:
                    raise Cancelled()
                code = session.process.poll()
                raise HostError(f"the adapter exited ({code}) without a result: {session.tail()}")
            if "progress" in message:
                try:
                    fraction = max(0.0, min(1.0, float(message["progress"])))
                except (TypeError, ValueError):
                    continue
                on_progress(fraction, str(message.get("stage") or "")[:120])
            elif message.get("cancelled"):
                raise Cancelled()
            elif "error" in message:
                raise HostError(str(message["error"])[:600])
            elif "result" in message:
                if not isinstance(message["result"], dict):
                    raise HostError("the adapter's result is not an object")
                return message["result"]
    finally:
        session.stop()
        if log_to is not None:
            try:
                log_to.write_text("\n".join(session.log), encoding="utf-8")
            except OSError:
                pass
