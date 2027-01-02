# Copyright (c) 2026-2027, taketnt (https://github.com/taketnt)
# SPDX-License-Identifier: BSD-3-Clause

"""Run against a built binary with HERDR_TEST_BIN or target/debug/herdr."""
import json
import os
from pathlib import Path
import secrets
import select
import socket
import subprocess
import tempfile
import time
import unittest


@unittest.skipUnless(os.name == "posix", "uses a private POSIX shell")
class LoopbackTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.binary = Path(os.environ.get("HERDR_TEST_BIN", "target/debug/herdr")).resolve()
        self.token = secrets.token_hex(32).encode() + b"\n"

    def launch(self, token, *options):
        proc = subprocess.Popen(
            [self.binary, "--session", "work", "tcp-server", *options],
            cwd=self.root,
            env=dict(HOME=str(self.root), PATH="/usr/bin:/bin", SHELL="/bin/sh",
                     XDG_CONFIG_HOME=str(self.root), XDG_RUNTIME_DIR=str(self.root),
                     TERM="xterm-256color"),
            stdin=subprocess.PIPE, stdout=subprocess.PIPE,
        )
        self.addCleanup(self.stop, proc)
        proc.stdin.write(token)
        proc.stdin.close()
        return proc

    @staticmethod
    def stop(proc):
        if proc.poll() is None:
            proc.kill()
        proc.wait(timeout=5)
        proc.stdout.close()

    def start(self, *options):
        proc = self.launch(self.token, *options)
        self.assertTrue(select.select([proc.stdout], [], [], 10)[0])
        address = json.loads(proc.stdout.readline())
        self.assertEqual(address["host"], "127.0.0.1")
        self.address = address["host"], address["port"]
        return proc

    def connect(self, method, token=None, **params):
        data = json.dumps(dict(id="test", method=method, params=params)).encode()
        with socket.create_connection(self.address, timeout=5) as sock:
            sock.sendall((self.token if token is None else token) + data + b"\n")
            return sock.makefile("rb")

    def call(self, method, **params):
        with self.connect(method, **params) as stream:
            reply = json.loads(stream.readline())
            self.assertEqual(reply["id"], "test")
            self.assertIn("result", reply)
            return reply["result"]

    def test_explicit_listener_reports_actual_address_and_rejects_conflict(self):
        with socket.socket() as selected:
            selected.bind(("127.0.0.1", 0))
            port = selected.getsockname()[1]
        endpoint = f"127.0.0.1:{port}"
        proc = self.launch(self.token, "--listen", endpoint)
        self.assertTrue(select.select([proc.stdout], [], [], 10)[0])
        self.assertEqual(json.loads(proc.stdout.readline()), {"host": "127.0.0.1", "port": port})
        self.address = ("127.0.0.1", port)
        self.assertEqual(self.call("ping")["type"], "pong")
        self.call("server.stop")
        self.assertEqual(proc.wait(timeout=10), 0)
        with socket.socket() as busy:
            busy.bind(("127.0.0.1", 0))
            busy.listen()
            conflict = self.launch(self.token, "--listen", f"127.0.0.1:{busy.getsockname()[1]}")
            self.assertNotEqual(conflict.wait(timeout=5), 0)
            self.assertEqual(conflict.stdout.read(), b"")

    def test_shared_local_writes_tcp_observes_same_terminal(self):
        proc = self.start("--with-local")
        control, = self.root.rglob("herdr.sock")
        render = control.with_name("herdr-client.sock")
        self.assertTrue(render.is_socket())

        def local(method, expected_error=None, **params):
            with socket.socket(socket.AF_UNIX) as sock:
                sock.settimeout(5)
                sock.connect(str(control))
                data = json.dumps(dict(id="local", method=method, params=params))
                sock.sendall(data.encode() + b"\n")
                with sock.makefile("rb") as stream:
                    reply = json.loads(stream.readline())
                    if expected_error:
                        self.assertEqual(reply["error"]["code"], expected_error)
                        return None
                    return reply["result"]

        pane = local("workspace.create", cwd=str(self.root))["root_pane"]
        snapshot = self.call("session.snapshot")["snapshot"]
        self.assertIn(pane["terminal_id"], [p["terminal_id"] for p in snapshot["panes"]])
        with self.connect("pane.send_input", pane_id=pane["pane_id"], text="blocked") as stream:
            self.assertEqual(json.loads(stream.readline())["error"]["code"], "local_control")
        self.assertEqual(self.call("ping")["type"], "pong")
        manual = local("control.status")
        self.assertEqual(manual["owner"], "manual")
        self.assertEqual(manual, self.call("ping")["input_control"])
        old = manual["generation"]
        with self.connect("control.set", generation=old, owner="automation") as stream:
            self.assertEqual(json.loads(stream.readline())["error"]["code"], "local_only")
        auto = local("control.set", generation=old, owner="automation")
        self.assertEqual(auto["generation"], old + 1)
        self.assertEqual(auto, self.call("control.status"))
        # Local observation remains available while the supervisor holds input.
        local("workspace.list")
        local("pane.read", pane_id=pane["pane_id"], source="recent")
        with self.connect("pane.read", pane_id=pane["pane_id"], source="recent") as stream:
            self.assertEqual(json.loads(stream.readline())["error"]["code"], "local_control")
        self.assertEqual(local("control.status"), auto)
        local("pane.send_input", "local_control", pane_id=pane["pane_id"], text="blocked")
        local("control.set", "stale_control", generation=old, owner="manual")
        # Agents keep reporting while the supervisor holds input. TCP cannot.
        report = dict(pane_id=pane["pane_id"], source="custom:probe", agent="probe")
        for state in ("working", "idle"):
            local("pane.report_agent", state=state, **report)
            self.assertEqual(self.call("agent.list")["agents"][0]["agent_status"], state)
        local("pane.report_agent_session", pane_id=pane["pane_id"], source="herdr:claude",
              agent="claude", agent_session_id="probe-1")
        with self.connect("pane.report_agent", state="working", **report) as stream:
            self.assertEqual(json.loads(stream.readline())["error"]["code"], "local_control")
        local("pane.release_agent", **report)
        with self.connect("control.prompt", generation=old, target=pane["pane_id"], text="blocked") as stream:
            self.assertEqual(json.loads(stream.readline())["error"]["code"], "local_control")
        returned = local("control.set", generation=old + 1, owner="manual")
        self.assertEqual(returned["generation"], old + 2)
        self.assertEqual(returned["owner"], "manual")
        self.assertIn(pane["terminal_id"], [p["terminal_id"] for p in self.call("session.snapshot")["snapshot"]["panes"]])
        local("server.stop")
        self.assertEqual(proc.wait(timeout=10), 0)

    def test_invalid_listen_does_not_fall_back(self):
        for args in [("--listen",), ("--listen", "localhost:9000"), ("--listen", "127.0.0.1:65536"),
                     ("--listen", "127.0.0.1:0", "--listen", "127.0.0.1:0")]:
            proc = self.launch(self.token, *args)
            self.assertNotEqual(proc.wait(timeout=5), 0)
            self.assertEqual(proc.stdout.read(), b"")

    def test_invalid_startup_secret(self):
        for bad in [b"", b"z" * 64 + b"\n", b"a" * 64 + b" "]:
            proc = self.launch(bad)
            self.assertNotEqual(proc.wait(timeout=5), 0)
            self.assertEqual(proc.stdout.read(), b"")

    def test_auth_and_duplicate_session(self):
        proc = self.start()
        self.assertNotEqual(self.launch(self.token).wait(timeout=5), 0)
        for token in [b"0" * 64 + b"\n", b"!" * 65]:
            with self.connect("server.stop", token) as stream:
                try:
                    self.assertEqual(stream.readline(), b"")
                except ConnectionResetError:
                    pass
        pong = self.call("ping")
        self.assertFalse(pong["capabilities"]["live_handoff"])
        self.assertFalse(pong["capabilities"]["ssh_agent_registration"])
        self.assertFalse(any(p.is_socket() for p in self.root.rglob("*")))
        self.call("server.stop")
        self.assertEqual(proc.wait(timeout=10), 0)

    def test_incomplete_auth_and_no_handoff(self):
        proc = self.start()
        with socket.create_connection(self.address, timeout=6) as stalled:
            stalled.sendall(self.token[:8])
            self.assertEqual(self.call("ping")["type"], "pong")
            self.assertEqual(stalled.recv(1), b"")
        with self.connect("server.live_handoff") as stream:
            reply = json.loads(stream.readline())
            self.assertEqual(reply["error"]["code"], "handoff_failed")
        self.call("server.stop")
        self.assertEqual(proc.wait(timeout=10), 0)

    def test_subscribe_reconnect_and_operate(self):
        proc = self.start()
        with self.connect("events.subscribe", subscriptions=[{"type": "workspace.created"}]) as events:
            self.assertEqual(json.loads(events.readline())["result"]["type"], "subscription_started")
            created = self.call("workspace.create", cwd=str(self.root))
            event = json.loads(events.readline())
            self.assertEqual(event["event"], "workspace_created")
            self.assertEqual(event["data"]["workspace"]["workspace_id"], created["workspace"]["workspace_id"])
        pane = created["root_pane"]
        target = pane["pane_id"]
        snapshot = self.call("session.snapshot")["snapshot"]
        self.assertIn(pane["terminal_id"], [p["terminal_id"] for p in snapshot["panes"]])
        self.assertEqual(self.call("agent.list")["agents"], [])
        self.assertEqual(self.call("pane.list")["panes"][0]["terminal_id"], pane["terminal_id"])
        info = self.call("pane.process_info", pane_id=target)["process_info"]
        self.assertEqual(info["pane_id"], target)
        self.assertGreater(info["shell_pid"], 0)
        self.call("pane.send_input", pane_id=target, text="echo $((117 * 91))", keys=["Enter"])
        deadline = time.monotonic() + 5
        while time.monotonic() < deadline:
            read = self.call("pane.read", pane_id=target, source="recent")["read"]
            if "10647" in read["text"]:
                break
            time.sleep(0.05)
        else:
            self.fail("PTY result never appeared")
        current = self.call("pane.process_info", pane_id=target)["process_info"]
        self.assertEqual(current["shell_pid"], info["shell_pid"])
        self.call("server.stop")
        self.assertEqual(proc.wait(timeout=10), 0)


if __name__ == "__main__":
    unittest.main()
