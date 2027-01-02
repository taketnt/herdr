# Copyright (c) 2026-2027, taketnt (https://github.com/taketnt)
# SPDX-License-Identifier: BSD-3-Clause

"""Inspect or transfer input ownership on a trusted local Herdr socket."""
import argparse
import json
import socket
import sys


def request(path, owner, generation):
    with socket.socket(socket.AF_UNIX) as conn:
        conn.settimeout(5)
        conn.connect(path)
        return exchange(conn, owner, generation)


def exchange(conn, owner, generation):
    method = "control.status" if owner == "status" else "control.set"
    params = {} if owner == "status" else {"owner": owner, "generation": generation}
    packet = {"id": "input", "method": method, "params": params}
    conn.sendall(json.dumps(packet).encode() + b"\n")
    with conn.makefile("rb") as stream:
        reply = json.loads(stream.readline(4096))
    result = reply.get("result", {})
    if (reply.get("id") != "input" or "error" in reply
            or result.get("type") != "input_control"
            or result.get("owner") not in ("manual", "automation")
            or type(result.get("generation")) is not int
            or result["generation"] <= 0
            or (owner != "status" and result["owner"] != owner)):
        raise ValueError(reply.get("error", {}).get("code", "invalid response"))
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--socket-path", required=True)
    parser.add_argument("owner", choices=("status", "manual", "automation"))
    parser.add_argument("--generation", type=int, help="generation shown by status")
    args = parser.parse_args()
    if args.owner != "status" and not (args.generation and args.generation > 0):
        parser.error("changes require --generation from status")
    try:
        print(json.dumps(request(args.socket_path, args.owner, args.generation)))
    except (OSError, ValueError, AttributeError) as exc:
        sys.exit(f"{exc}. Check status before taking further action.")


if __name__ == "__main__":
    main()
