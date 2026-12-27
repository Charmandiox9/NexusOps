"""Only operate on fresh, uniquely labelled H2 fixtures. Run from Cargo root."""
import argparse
import os
import queue
import re
import subprocess as sp
import sys
import tempfile
import threading
import time
import uuid
from pathlib import Path

WIN = os.name == "nt"
if WIN:
    sys.path.append(str(Path("target/h2-python").resolve()))
    from winpty import PtyProcess
else:
    from ptyprocess import PtyProcessUnicode as PtyProcess

NEXUS = str(Path("target/debug/nexus.exe" if WIN else "target/debug/nexus").resolve())
HOSTS = {
    "docker": "npipe:////./pipe/dockerDesktopLinuxEngine" if WIN else "unix:///var/run/docker.sock",
    "kiri": "npipe:////./pipe/kiri" if WIN else "unix:///run/kiri/docker.sock",
}
LABEL = "io.nexusops.h2.fixture"
SCRIPT = """trap 'exit 0' TERM
i=0
while true; do
  echo "h2-line-$i"
  i=$((i+1))
  sleep 1
done"""


def require(ok, message):
    if not ok:
        raise RuntimeError(message)


def run(*args):
    result = sp.run(args, capture_output=True, encoding="utf-8", errors="replace", timeout=35)
    if result.returncode:
        raise RuntimeError(result.stderr.strip()[:300] or "command failed")
    return result.stdout.strip()


def terminal(args, challenge=None, reject=False):
    if WIN and not challenge:
        # Restore normal Ctrl+C handling for the test console before spawning
        # Nexus. Some automation hosts pass an inherited ignore flag to ConPTY.
        launcher = """import ctypes, signal, subprocess, sys
if not ctypes.windll.kernel32.SetConsoleCtrlHandler(None, False):
    sys.exit(1)
signal.signal(signal.SIGINT, lambda *args: None)
sys.exit(subprocess.call(sys.argv[1:]))"""
        args = [sys.executable, "-c", launcher, *args]
    child = PtyProcess.spawn(args, dimensions=(32, 240))
    chunks = queue.Queue()

    def read():
        try:
            while data := child.read(4096):
                chunks.put(data)
        except (EOFError, OSError):
            pass
        finally:
            chunks.put(None)

    threading.Thread(target=read, daemon=True).start()
    output = ""
    sent = False
    deadline = time.monotonic() + 25
    try:
        while True:
            try:
                data = chunks.get(timeout=max(0, deadline - time.monotonic()))
            except queue.Empty:
                raise RuntimeError("terminal timeout: " + repr(output[-160:])) from None
            if data is None:
                break
            output += re.sub(r"\x1b\[[0-9;?]*[A-Za-z]", "", data)
            if not sent:
                if challenge and challenge in output:
                    child.write(("wrong" if reject else challenge) + "\r")
                    sent = True
                elif not challenge and len(set(re.findall(r"h2-line-\d+", output))) >= 2:
                    child.write("\x03")
                    sent = True
                    deadline = time.monotonic() + 5
        require(sent, "terminal exited before input: " + repr(output[-160:]))
        status = child.wait()
        if reject:
            require(status != 0 and "cancelled" in output, "wrong confirmation accepted")
        else:
            require(status == 0, "terminal operation failed: " + repr(output[-160:]))
    finally:
        child.close(force=True)


def exercise(root, engine, image, tty):
    host = HOSTS[engine]
    def docker(*args):
        return run("docker", "--host", host, *args)

    key = uuid.uuid4().hex
    name = "nexus-h2-" + key
    run(NEXUS, "workspace", "init", root, "H2")
    run(NEXUS, "engine", "add", root, engine, host)
    run(NEXUS, "engine", "select", root, engine)
    print(engine, "server=" + docker("version", "--format", "{{.Server.Version}}"), "tty=", tty, flush=True)
    docker("image", "inspect", image, "--format", "{{.Id}}")
    cid = docker("create", "--pull=never", "--network=none", "--name", name,
                 "--label", LABEL + "=" + key, "--entrypoint", "/bin/sh",
                 *(["-t"] if tty else []), image, "-c", SCRIPT)
    require(re.fullmatch("[0-9a-f]{64}", cid), "unexpected create response")

    def owned():
        actual = docker("container", "inspect", "--format",
                        '{{.Id}} {{index .Config.Labels "' + LABEL + '"}}', cid)
        require(actual == cid + " " + key, "fixture identity changed")

    def cmd(action):
        return [NEXUS, "containers", action, root, cid]

    def action(verb, reject=False):
        owned()
        terminal(cmd(verb), f"NEXUSOPS {engine} {host} {verb} {cid}", reject)

    def state():
        status = docker("container", "inspect", "--format", "{{.State.Status}}", cid)
        require("State: " + status in run(*cmd("inspect")), "state mismatch: " + status)
        return status

    def started():
        return docker("container", "inspect", "--format", "{{.State.StartedAt}}", cid)

    try:
        initial = state()
        require(initial in ("created", "exited"), "unexpected initial state")
        action("start", reject=True)
        require(state() == initial, "rejected start changed state")
        print("PASS rejection", flush=True)
        action("start")
        require(state() == "running", "start failed")
        before = started()
        print("PASS start", flush=True)
        terminal(cmd("logs") + ["--tail", "0", "--follow"])
        require(state() == "running", "Ctrl+C stopped fixture")
        print("PASS follow + Ctrl+C", flush=True)
        action("restart")
        require(state() == "running" and started() != before, "restart not confirmed")
        print("PASS restart", flush=True)
        time.sleep(3)
        action("stop")
        require(state() == "exited", "stop failed")
        print("PASS stop", flush=True)
        lines = run(*cmd("logs"), "--tail", "2").splitlines()
        require(len(lines) == 2 and all(re.fullmatch(r"h2-line-\d+", s) for s in lines),
                "unexpected stopped tail: " + repr(lines[-3:]))
        require(int(lines[1][8:]) == int(lines[0][8:]) + 1, "tail sequence mismatch")
        print("PASS stopped logs", flush=True)
    finally:
        owned()
        docker("rm", "-f", "-v", cid)
        require(cid not in docker("ps", "-aq", "--no-trunc").splitlines(), "cleanup failed")
        print("PASS cleanup", engine, flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--docker-image", default="nginx:1.28-alpine")
    parser.add_argument("--kiri-image", default="node:22-alpine")
    parser.add_argument("--engine", choices=HOSTS)
    parser.add_argument("--tty", action="store_true")
    args = parser.parse_args()
    sp.run(["cargo", "build", "--locked", "-p", "nexus"], check=True)
    context = run("docker", "context", "show")
    failed = False
    for engine in ([args.engine] if args.engine else HOSTS):
        with tempfile.TemporaryDirectory(prefix="h2-") as root:
            try:
                exercise(root, engine, getattr(args, engine + "_image"), args.tty)
            except Exception as error:
                print("FAIL", engine, type(error).__name__, re.sub("[0-9a-f]{64}", "<id>", str(error)))
                failed = True
    require(run("docker", "context", "show") == context, "Docker context changed")
    sys.exit(int(failed))
