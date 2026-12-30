#!/bin/sh
# managed by herdr; reinstalling the integration replaces this file.
# HERDR_INTEGRATION_ID=cursor
# HERDR_INTEGRATION_VERSION=3

[ "${1:-}" = "session" ] || exit 0
[ "${HERDR_ENV:-}" = "1" ] || exit 0
[ -n "${HERDR_SOCKET_PATH:-}" ] || exit 0
[ -n "${HERDR_PANE_ID:-}" ] || exit 0
command -v python3 >/dev/null 2>&1 || exit 0

python3 -c '
import json
import os
import socket
import sys
import time

try:
    payload = json.load(sys.stdin)
except Exception:
    raise SystemExit(0)

def first_text(*names):
    for name in names:
        value = payload.get(name)
        if isinstance(value, str) and value:
            return value
    return None

event = first_text("hook_event_name", "hookEventName")
if event not in (None, "sessionStart"):
    raise SystemExit(0)

session_id = first_text("session_id", "sessionId", "conversation_id", "conversationId")
if session_id is None:
    raise SystemExit(0)

seq = time.time_ns()
request = json.dumps({
    "id": f"herdr:cursor:{seq}",
    "method": "pane.report_agent_session",
    "params": {
        "pane_id": os.environ["HERDR_PANE_ID"],
        "source": "herdr:cursor",
        "agent": "cursor",
        "seq": seq,
        "agent_session_id": session_id,
    },
})


def herdr_connect(path):
    # herdr may publish a loopback TCP endpoint file in place of the socket.
    if os.path.isfile(path):
        with open(path, "rb") as handle:
            owner = os.fstat(handle.fileno()).st_uid
            fields = handle.read(128).split()
        if (
            owner == os.getuid()
            and len(fields) == 3
            and fields[0] == b"herdr-tcp"
            and fields[1].startswith(b"127.0.0.1:")
        ):
            client = socket.create_connection(("127.0.0.1", int(fields[1][10:])), 0.5)
            client.sendall(fields[2] + b"\n")
            return client
    client = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
    client.settimeout(0.5)
    client.connect(path)
    return client


try:
    with herdr_connect(os.environ["HERDR_SOCKET_PATH"]) as client:
        client.sendall((request + "\n").encode())
        client.recv(4096)
except Exception:
    pass
' 2>/dev/null || true
