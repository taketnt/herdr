#!/bin/sh
# managed by herdr; reinstalling the integration replaces this file.
# HERDR_INTEGRATION_ID=kimi
# HERDR_INTEGRATION_VERSION=9

action="${1:-}"
case "$action" in
  session|working|blocked|idle) ;;
  *) exit 0 ;;
esac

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

action = sys.argv[1]
try:
    payload = json.load(sys.stdin)
except Exception:
    payload = {}

session_id = payload.get("session_id")
if not isinstance(session_id, str) or not session_id:
    session_id = None

seq = time.time_ns()
params = {
    "pane_id": os.environ["HERDR_PANE_ID"],
    "source": "herdr:kimi",
    "agent": "kimi",
    "seq": seq,
}
if action == "session":
    if session_id is None:
        raise SystemExit(0)
    method = "pane.report_agent_session"
    params["session_start_source"] = "startup"
else:
    method = "pane.report_agent"
    params["state"] = action
if session_id is not None:
    params["agent_session_id"] = session_id

request = json.dumps({"id": f"herdr:kimi:{seq}", "method": method, "params": params})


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
' "$action" 2>/dev/null || true
