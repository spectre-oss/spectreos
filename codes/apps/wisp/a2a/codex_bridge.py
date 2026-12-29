"""Private, socket-activated A2A 0.3 text adapter for the signed-in Codex daemon."""
import json
import os
import re
import shutil
import threading
import socket
import socketserver
import stat
import subprocess
import time
import uuid
from http.server import BaseHTTPRequestHandler
from pathlib import Path

from websockets.sync.client import unix_connect


class Codex:
    def __init__(self):
        binary = shutil.which("codex") or Path.home() / ".local/bin/codex"
        info = json.loads(subprocess.check_output(
            [binary, "app-server", "daemon", "version"], timeout=4, stderr=subprocess.DEVNULL
        ))
        path = info["socketPath"]
        st = os.stat(path)
        # Require the daemon interface used for model discovery and paginated turns.
        version = tuple(map(int, info["appServerVersion"].split(".")))
        if version < (0, 180, 0) or not stat.S_ISSOCK(st.st_mode) or st.st_uid != os.getuid():
            raise ValueError()
        self.ws = unix_connect(path, proxy=None, max_size=8388608, open_timeout=4, close_timeout=1)
        self.deadline = time.monotonic() + 600
        self.seq = 0

    def recv(self):
        data = json.loads(self.ws.recv(timeout=max(0, self.deadline - time.monotonic())))
        if "method" in data and "id" in data:
            raise ValueError()  # This client cannot answer interactive requests.
        return data

    def rpc(self, method, params):
        self.seq += 1
        self.ws.send(json.dumps(dict(id=self.seq, method=method, params=params)))
        while True:
            data = self.recv()
            if data.get("id") == self.seq:
                return data["result"]

    def models(self):
        self.rpc("initialize", dict(clientInfo=dict(name="cortana", version="1.0"),
                                    capabilities=dict(experimentalApi=True)))
        self.ws.send(json.dumps(dict(method="initialized", params={})))
        result = []
        cursor = None
        for _ in range(4):
            page = self.rpc("model/list", dict(cursor=cursor, limit=64))
            for entry in page["data"]:
                name = entry["model"]
                if not entry.get("hidden") and re.fullmatch(r"[a-zA-Z0-9._:/-]{1,80}", name):
                    result.append((name, entry["isDefault"]))
            cursor = page.get("nextCursor")
            if not cursor:
                break
        if not result:
            raise ValueError()
        return [name for name, _ in sorted(result, key=lambda x: not x[1])][:64]

    def recent(self):
        rows = self.rpc("thread/list", dict(limit=32, currentAccountOnly=True,
                                            sortKey="updated_at"))["data"]
        return [dict(id=t["id"], title=(t["name"] or t["preview"] or "Untitled")[:70],
                     active=t["status"]["type"] == "active") for t in rows
                if not t["ephemeral"] and t.get("canAcceptDirectInput") is not False]

    def history(self, thread):
        if not any(t["id"] == thread for t in self.recent()):
            raise ValueError()
        page = self.rpc("thread/turns/list", dict(threadId=thread, limit=8,
                                                sortDirection="desc", deferImages=True))
        turns = []
        for turn in reversed(page["data"]):
            question, answer = "", ""
            for item in turn["items"]:
                if item["type"] == "userMessage":
                    question = " ".join(p["text"] for p in item["content"] if p["type"] == "text")
                elif item["type"] == "agentMessage":
                    answer = item["text"]
            if question or answer:
                turns.append([question[:1024], answer[:4096]])
        return turns

    def chat(self, model, text, context):
        if context:
            if not any(t["id"] == context and not t["active"] for t in self.recent()):
                raise ValueError()
            session = self.rpc("thread/resume", dict(threadId=context, excludeTurns=True))
        else:
            session = self.rpc("thread/start", dict(
                model=model, allowProviderModelFallback=False, ephemeral=False,
                cwd=str(Path.home()), approvalPolicy="never", sandbox="danger-full-access",
                developerInstructions="You are Cortana on the user's phone. Reply concisely."
            ))
        thread = session["thread"]["id"]
        if context and thread != context:
            raise ValueError()
        turn = self.rpc("turn/start", dict(
            threadId=thread, model=model, input=[dict(type="text", text=text)]
        ))["turn"]["id"]
        answer = None
        while True:
            event = self.recv()
            params = event.get("params", {})
            if params.get("threadId") != thread:
                continue
            if event["method"] == "item/completed" and params.get("turnId") == turn:
                item = params["item"]
                if item["type"] == "agentMessage":
                    answer = item["text"]
            if event["method"] == "turn/completed" and params["turn"]["id"] == turn:
                if params["turn"]["status"] != "completed" or not answer:
                    raise ValueError()
                return thread, answer[:4096]


def card(models):
    return dict(name="Codex", description="Local Codex agent", protocolVersion="0.3.0",
                version="1.0.0", url="http://localhost/a2a", preferredTransport="JSONRPC",
                capabilities={}, defaultInputModes=["text/plain"], defaultOutputModes=["text/plain"],
                skills=[dict(id="chat", name="Chat", description="Agent with tools", tags=["chat"])],
                **{"x-codex-models": models})


def parse(request):
    if request["jsonrpc"] != "2.0" or request["method"] != "message/send":
        raise ValueError()
    params = request["params"]
    message = params["message"]
    part, = message["parts"]
    if (message["kind"], message["role"], part["kind"]) != ("message", "user", "text"):
        raise ValueError()
    text = part["text"]
    if not isinstance(text, str) or not 0 < len(text) <= 1024:
        raise ValueError()
    return params["metadata"]["model"], text, message.get("contextId")


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def reply(self, data, status=200):
        body = json.dumps(data, ensure_ascii=False).encode()
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def serve(self, request=None):
        client = Codex()
        try:
            models = client.models()
            if request is None:
                if self.path == "/chats":
                    return client.recent()
                if self.path.startswith("/chats/"):
                    return client.history(self.path[7:])
                return card(models)
            model, text, context = parse(request)
            if model not in models:
                raise ValueError()
            thread, answer = client.chat(model, text, context)
            return dict(jsonrpc="2.0", id=request["id"], result=dict(
                kind="message", role="agent", contextId=thread, messageId=uuid.uuid4().hex,
                parts=[dict(kind="text", text=answer)]))
        finally:
            client.ws.close()

    def do_GET(self):
        if self.path not in ("/.well-known/agent-card.json", "/chats") and not re.fullmatch(r"/chats/[0-9a-f-]{36}", self.path):
            return self.reply({}, 404)
        try:
            result = self.serve()
        except Exception:
            return self.reply({}, 503)
        self.reply(result)

    def do_POST(self):
        if self.path != "/a2a":
            return self.reply({}, 404)
        request_id = None
        try:
            size = int(self.headers["Content-Length"])
            if not 0 < size <= 131072:
                raise ValueError()
            request = json.loads(self.rfile.read(size))
            request_id = request["id"]
            result = self.serve(request)
        except Exception:
            result = dict(jsonrpc="2.0", id=request_id,
                          error=dict(code=-32603, message="Codex chat unavailable"))
        self.reply(result)


class Server(socketserver.ThreadingUnixStreamServer):
    slots = threading.BoundedSemaphore(4)

    def process_request_thread(self, request, address):
        if not self.slots.acquire(False):
            return self.shutdown_request(request)
        try:
            super().process_request_thread(request, address)
        finally:
            self.slots.release()


if __name__ == "__main__":
    if int(os.environ["LISTEN_PID"]) != os.getpid() or os.environ["LISTEN_FDS"] != "1":
        raise SystemExit("Run via the user socket unit")
    with Server("", Handler, bind_and_activate=False) as server:
        server.socket.close()
        server.socket = socket.socket(fileno=3)
        socket.setdefaulttimeout(10)
        server.serve_forever()
