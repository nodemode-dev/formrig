import json
import os
import queue
import sys
import threading
import time

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

_out = None

from app import __version__
from app.core import config
from app.services import engine

PROTOCOLS = ("2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05")
TEXT_LIMIT = 60000
SPILL_KEEP = 50

LONG = frozenset({"mesh_check", "mesh_fix", "skin_bind", "face_fit", "ai_apply"})

HINTS = {
    "bad_args": "Read the message, check the tool inputSchema and resend; file paths must be absolute.",
    "unknown_command": "Call tools/list for the exact tool names.",
    "empty": "No model is loaded; call file_import first.",
    "no_mesh": "The document has no mesh; call file_import first.",
    "no_skeleton": "Build the skeleton first: rig_template, rig_guess, rig_build.",
    "no_skin": "Bind skin weights first with skin_bind.",
    "no_controls": "Call control_build first.",
    "has_skin": "The mesh already has a skin; pass replace_skin true to rig_build, or keep the skin.",
    "no_template": "Call rig_template first.",
    "no_position": "A marker has no position; call rig_guess or rig_marker.",
    "bad_joint": "Joint indices come from doc_summary or rig_state.",
    "bad_index": "Indices come from the matching list tool (anim_list, corrective_list, ai_candidates).",
    "not_found": "A name or file was not found; check spelling or list the available names first.",
    "unknown_profile": "Profile ids come from export_profiles.",
    "internal": "The engine hit an internal fault; history_undo returns to the last good step. Report it.",
    "engine_unavailable": "The engine module is not built; run ./formrig install in the FormRig repository.",
}

SETUP = (
    "The FormRig engine is not built yet, so no rigging tools are available. Ask the person to run ./formrig install "
    "in the FormRig repository. The first run builds the engine and takes several minutes. Then restart this MCP server."
)

SETUP_TOOL = {
    "name": "formrig_setup",
    "title": "FormRig setup needed",
    "description": SETUP,
    "inputSchema": {"type": "object", "properties": {}, "additionalProperties": False},
    "annotations": {"title": "FormRig setup needed", "readOnlyHint": True, "destructiveHint": False, "idempotentHint": True, "openWorldHint": False},
}

GUIDE = """# Rigging a character with FormRig tools

1. file_import (absolute path), doc_summary, mesh_check.
2. mesh_fix for each issue mesh_check names (facing, origin, scale, up, merge, degenerate).
3. rig_template (kind humanoid, fingers 5, face true), rig_guess, rig_state to read marker confidence, rig_build.
4. skin_bind (voxel), skin_report, then weights tools only where the report points.
5. helpers_add, control_build, control_state.
6. face_build, face_landmarks, face_fit, face_shapes_generate, face_qa.
7. anim_retarget with a library clip (resource formrig://library/clips), anim_list.
8. export_check then export_run per profile, vrm_state before VRM.

Every change is one undoable step. A failed call changes nothing.
"""

INSTRUCTIONS = (
    "FormRig is a character rigging engine holding one document in this process. Tools are the engine command "
    "registry, one tool per command, named in snake case. All paths must be absolute. Results are in structuredContent "
    "as {ok, tool, elapsedMs, result} or {ok:false, error:{code, message, hint}}; a failed call changes nothing. "
    "Tools marked long in _meta (formrig/long) can take seconds to minutes; send _meta.progressToken to receive a "
    "started and a finished progress notification. A result above 60000 characters is saved to a file under the data "
    "folder and the result field names the path. Resources: formrig://catalogue, formrig://document/summary, "
    "formrig://library/clips and formrig://guide/rigging (the standard order of work). The engine is single threaded, "
    "so calls run one at a time in arrival order. Joint matrices are left out of document summaries; anim_pose gives "
    "world joint positions."
)

RESOURCES = [
    {"uri": "formrig://catalogue", "name": "catalogue", "title": "Tool catalogue", "description": "Every tool with group, hints, whether it is long and its required arguments.", "mimeType": "application/json"},
    {"uri": "formrig://document/summary", "name": "document-summary", "title": "Document summary", "description": "The live doc_summary of the open document.", "mimeType": "application/json"},
    {"uri": "formrig://library/clips", "name": "library-clips", "title": "Bundled motion clips", "description": "The motion library shipped with FormRig, with absolute paths for anim_retarget.", "mimeType": "application/json"},
    {"uri": "formrig://guide/rigging", "name": "rigging-guide", "title": "Rigging order of work", "description": "The standard sequence of tool calls to rig a character.", "mimeType": "text/markdown"},
]

_tools: list[dict] | None = None
_index: dict[str, dict] = {}


def log(message: str) -> None:
    print(f"[formrig mcp] {message}", file=sys.stderr, flush=True)


_send_lock = threading.Lock()
TICK_SECONDS = 2.0


def send(body: dict) -> None:
    line = json.dumps(body, separators=(",", ":")) + "\n"
    with _send_lock:
        _out.write(line)
        _out.flush()


def failure(req_id, code: int, message: str, data=None) -> dict:
    error = {"code": code, "message": message}
    if data is not None:
        error["data"] = data
    return {"jsonrpc": "2.0", "id": req_id, "error": error}


def success(req_id, result: dict) -> dict:
    return {"jsonrpc": "2.0", "id": req_id, "result": result}


def tool_defs() -> list[dict]:
    global _tools
    if _tools is None:
        built = []
        for c in engine.catalogue()["commands"]:
            long = c["name"] in LONG
            description = c["description"]
            if long:
                description += " Long operation: can take seconds to minutes."
            built.append({
                "name": c["name"],
                "title": c["label"],
                "description": description,
                "inputSchema": c["inputSchema"],
                "annotations": {"title": c["label"], **c["annotations"]},
                "_meta": {"formrig/id": c["id"], "formrig/group": c["group"], "formrig/long": long},
            })
        _tools = built
        for t in built:
            _index[t["name"]] = t
            _index[t["_meta"]["formrig/id"]] = t
    return _tools


def progress(token, value: int, message: str) -> None:
    send({"jsonrpc": "2.0", "method": "notifications/progress", "params": {"progressToken": token, "progress": value, "message": message}})


def tick(token, name: str, began: float, stop: threading.Event, count: list) -> None:
    while not stop.wait(TICK_SECONDS):
        count[0] += 1
        progress(token, count[0], f"{name} running, {int(time.monotonic() - began)} s")


def spill(name: str, envelope: dict) -> dict:
    folder = config.data_dir() / "mcp"
    folder.mkdir(parents=True, exist_ok=True)
    target = folder / f"{name}-{int(time.time() * 1000)}.json"
    target.write_text(json.dumps(envelope["result"], separators=(",", ":")), encoding="utf-8")
    old = sorted(folder.glob("*.json"), key=lambda p: p.stat().st_mtime)[:-SPILL_KEEP]
    for p in old:
        p.unlink(missing_ok=True)
    result = envelope["result"]
    envelope["result"] = {
        "saved_to": str(target),
        "bytes": target.stat().st_size,
        "keys": list(result.keys())[:60] if isinstance(result, dict) else None,
        "note": "The full result is too large for a message; read this file.",
    }
    return envelope


def slim(result):
    skeleton = result.get("skeleton") if isinstance(result, dict) else None
    if isinstance(skeleton, dict) and isinstance(skeleton.get("joints"), list):
        for joint in skeleton["joints"]:
            if isinstance(joint, dict):
                joint.pop("local", None)
                joint.pop("world", None)
        skeleton["matrices"] = "omitted; anim_pose gives world joint positions"
    return result


def tool_result(name: str, reply: dict, elapsed: int, long: bool) -> dict:
    if reply.get("ok"):
        envelope = {"ok": True, "tool": name, "elapsedMs": elapsed, "result": slim(reply.get("result"))}
        if long:
            envelope["long"] = True
        text = json.dumps(envelope, separators=(",", ":"))
        if len(text) > TEXT_LIMIT:
            envelope = spill(name, envelope)
            text = json.dumps(envelope, separators=(",", ":"))
        return {"content": [{"type": "text", "text": text}], "structuredContent": envelope, "isError": False}
    err = reply.get("error") or {}
    code = err.get("code", "internal")
    message = err.get("message", "")
    detail = {"code": code, "message": message}
    hint = HINTS.get(code)
    if hint:
        detail["hint"] = hint
    envelope = {"ok": False, "tool": name, "elapsedMs": elapsed, "error": detail}
    text = f"{name} failed with {code}: {message}" + (f" Next: {hint}" if hint else "")
    return {"content": [{"type": "text", "text": text}], "structuredContent": envelope, "isError": True}


def call_tool(req_id, params: dict) -> dict:
    if not engine.available():
        reply = {"ok": False, "error": {"code": "engine_unavailable", "message": SETUP}}
        return success(req_id, tool_result(str(params.get("name")), reply, 0, False))
    tool_defs()
    name = params.get("name")
    if not isinstance(name, str) or name not in _index:
        return failure(req_id, -32602, f"Unknown tool: {name}")
    args = params.get("arguments")
    if args is None:
        args = {}
    if isinstance(args, str):
        try:
            args = json.loads(args)
        except ValueError:
            return failure(req_id, -32602, "arguments must be a JSON object")
    if not isinstance(args, dict):
        return failure(req_id, -32602, "arguments must be a JSON object")
    meta = params.get("_meta")
    token = meta.get("progressToken") if isinstance(meta, dict) else None
    if isinstance(token, bool) or not isinstance(token, (str, int)):
        token = None
    tool = _index[name]
    long = tool["_meta"]["formrig/long"]
    if not engine.available():
        reply = {"ok": False, "error": {"code": "engine_unavailable", "message": engine.UNAVAILABLE}}
        return success(req_id, tool_result(tool["name"], reply, 0, long))
    if long and token is not None:
        progress(token, 0, f"{tool['name']} started")
    began = time.monotonic()
    stop = threading.Event()
    count = [0]
    ticker = None
    if long and token is not None:
        ticker = threading.Thread(target=tick, args=(token, tool["name"], began, stop, count), daemon=True)
        ticker.start()
    try:
        reply = engine.dispatch(tool["name"], args, notify=False)
    except Exception as exc:
        reply = {"ok": False, "error": {"code": "internal", "message": f"{type(exc).__name__}: {exc}"}}
    stop.set()
    if ticker is not None:
        ticker.join()
    elapsed = int((time.monotonic() - began) * 1000)
    if long and token is not None:
        progress(token, count[0] + 1, f"{tool['name']} finished in {elapsed} ms")
    return success(req_id, tool_result(tool["name"], reply, elapsed, long))


def read_resource(req_id, uri) -> dict:
    if uri == "formrig://catalogue" and not engine.available():
        return failure(req_id, -32603, SETUP)
    if uri == "formrig://catalogue":
        required = [{"name": t["name"], "group": t["_meta"]["formrig/group"], "title": t["title"], "readOnly": t["annotations"]["readOnlyHint"], "destructive": t["annotations"]["destructiveHint"], "idempotent": t["annotations"]["idempotentHint"], "long": t["_meta"]["formrig/long"], "required": t["inputSchema"].get("required", [])} for t in tool_defs()]
        body, mime = json.dumps({"engine": "formrig", "version": __version__, "tools": required}, separators=(",", ":")), "application/json"
    elif uri == "formrig://document/summary":
        if not engine.available():
            return failure(req_id, -32603, SETUP)
        reply = engine.dispatch("doc_summary", {}, notify=False)
        if not reply.get("ok"):
            return failure(req_id, -32603, reply.get("error", {}).get("message", "doc_summary failed"))
        body, mime = json.dumps(slim(reply["result"]), separators=(",", ":")), "application/json"
    elif uri == "formrig://library/clips":
        folder = config.REPO / "assets" / "clips"
        try:
            entries = json.loads((folder / "index.json").read_text(encoding="utf-8"))
        except (OSError, ValueError):
            entries = []
        for entry in entries:
            entry["path"] = str(folder / entry.get("file", ""))
        body, mime = json.dumps(entries, separators=(",", ":")), "application/json"
    elif uri == "formrig://guide/rigging":
        body, mime = GUIDE, "text/markdown"
    else:
        return failure(req_id, -32002, "Resource not found", {"uri": uri})
    return success(req_id, {"contents": [{"uri": uri, "mimeType": mime, "text": body}]})


def initialize(req_id, params: dict) -> dict:
    asked = params.get("protocolVersion")
    if not isinstance(asked, str):
        return failure(req_id, -32602, "protocolVersion is required", {"supported": list(PROTOCOLS)})
    return success(req_id, {
        "protocolVersion": asked if asked in PROTOCOLS else PROTOCOLS[0],
        "capabilities": {"tools": {"listChanged": False}, "resources": {"subscribe": False, "listChanged": False}},
        "serverInfo": {"name": "formrig", "title": "FormRig", "version": __version__, "description": "Character rigging engine of the Form family. Local only."},
        "instructions": INSTRUCTIONS,
    })


def handle(msg) -> dict | None:
    if not isinstance(msg, dict):
        return failure(None, -32600, "Invalid request")
    req_id = msg.get("id")
    method = msg.get("method")
    if not isinstance(method, str):
        if "result" in msg or "error" in msg:
            return None
        return failure(req_id, -32600, "Invalid request")
    if "id" not in msg:
        return None
    if isinstance(req_id, bool) or not isinstance(req_id, (str, int)):
        return failure(None, -32600, "Invalid request id")
    params = msg.get("params")
    if params is None:
        params = {}
    if not isinstance(params, dict):
        return failure(req_id, -32602, "params must be an object")
    if method == "initialize":
        return initialize(req_id, params)
    if method == "ping":
        return success(req_id, {})
    if method == "tools/list":
        if params.get("cursor") is not None:
            return failure(req_id, -32602, "Invalid cursor")
        if not engine.available():
            return success(req_id, {"tools": [SETUP_TOOL]})
        return success(req_id, {"tools": tool_defs()})
    if method == "tools/call":
        return call_tool(req_id, params)
    if method == "resources/list":
        return success(req_id, {"resources": RESOURCES})
    if method == "resources/templates/list":
        return success(req_id, {"resourceTemplates": []})
    if method == "resources/read":
        uri = params.get("uri")
        if not isinstance(uri, str):
            return failure(req_id, -32602, "uri is required")
        return read_resource(req_id, uri)
    return failure(req_id, -32601, f"Method not found: {method}")


def read_input(inbox: queue.Queue, cancelled: set) -> None:
    for line in sys.stdin:
        line = line.strip()
        if not line:
            continue
        try:
            msg = json.loads(line)
        except ValueError:
            inbox.put(failure(None, -32700, "Parse error"))
            continue
        if isinstance(msg, dict) and msg.get("method") == "notifications/cancelled":
            params = msg.get("params")
            if isinstance(params, dict) and isinstance(params.get("requestId"), (str, int)):
                cancelled.add(params["requestId"])
            continue
        inbox.put(msg)
    inbox.put(None)


def main() -> int:
    global _out
    if sys.stdin is None or sys.stdout is None:
        print("[formrig mcp] no standard input or output; run the console build of the engine.", file=sys.stderr if sys.stderr else None)
        return 2
    _out = sys.stdout
    sys.stdout = sys.stderr or open(os.devnull, "w")
    try:
        sys.stdin.reconfigure(encoding="utf-8")
        _out.reconfigure(encoding="utf-8", newline="\n")
    except (AttributeError, ValueError):
        pass
    if not engine.available():
        log(engine.UNAVAILABLE)
    inbox: queue.Queue = queue.Queue()
    cancelled: set = set()
    jobs: queue.Queue = queue.Queue()

    def answer(msg) -> None:
        try:
            out = handle(msg)
        except Exception as exc:
            log(f"{type(exc).__name__}: {exc}")
            out = failure(msg.get("id") if isinstance(msg, dict) else None, -32603, f"{type(exc).__name__}: {exc}")
        if out is not None:
            try:
                send(out)
            except BrokenPipeError:
                os._exit(0)

    def work() -> None:
        while True:
            job = jobs.get()
            if job is None:
                return
            if job["id"] in cancelled:
                cancelled.discard(job["id"])
                continue
            answer(job)

    worker = threading.Thread(target=work, daemon=True)
    worker.start()
    threading.Thread(target=read_input, args=(inbox, cancelled), daemon=True).start()
    while True:
        msg = inbox.get()
        if msg is None:
            jobs.put(None)
            worker.join()
            return 0
        if isinstance(msg, dict) and "error" in msg and msg.get("jsonrpc") == "2.0" and "method" not in msg and msg.get("id") is None:
            send(msg)
        elif isinstance(msg, dict) and msg.get("method") in ("tools/call", "resources/read") and isinstance(msg.get("id"), (str, int)) and not isinstance(msg.get("id"), bool):
            jobs.put(msg)
        else:
            answer(msg)


if __name__ == "__main__":
    sys.exit(main())
