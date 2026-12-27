"""Read-only H1 integration check. Run from the Cargo workspace root."""
import os
import queue
import socket
import subprocess
import tempfile
import threading
import time
from pathlib import Path


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


def run(*args):
    return subprocess.check_output(args, text=True, timeout=30).strip()


def exercise(root, listener):
    windows = os.name == "nt"
    binary = Path(os.getenv("CARGO_TARGET_DIR", "target")) / "debug" / (
        "nexus.exe" if windows else "nexus"
    )
    endpoints = {
        "docker": "npipe:////./pipe/dockerDesktopLinuxEngine" if windows else "unix:///var/run/docker.sock",
        "kiri": "npipe:////./pipe/kiri" if windows else "unix:///run/kiri/docker.sock",
    }
    context = run("docker", "context", "show")
    run(binary, "workspace", "init", root, "H1")
    for name, endpoint in endpoints.items():
        version = run("docker", "--host", endpoint, "version", "--format", "{{.Server.Version}}")
        print(name, "server=" + version)
        run(binary, "engine", "add", root, name, endpoint)
    missing = ("npipe:////./pipe/" + root.name if windows else "unix://" + str(root / "missing.sock"))
    run(binary, "engine", "add", root, "offline", missing)
    if listener:
        path = str(root / "slow.sock")
        listener.bind(path)
        listener.listen()
        listener.settimeout(5)
        run(binary, "engine", "add", root, "slow", "unix://" + path)
    run(binary, "engine", "select", root, "docker")

    process = subprocess.Popen(
        [binary, "containers", "interactive", root],
        stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
    )
    chunks = queue.Queue()
    buffer = bytearray()

    def read():
        while True:
            data = os.read(process.stdout.fileno(), 8192)
            chunks.put(data)
            if not data:
                return

    def prompt():
        deadline = time.monotonic() + 25
        marker = b"nexus> "
        while marker not in buffer:
            chunk = chunks.get(timeout=max(0, deadline - time.monotonic()))
            require(chunk, "CLI exited before prompt")
            buffer.extend(chunk)
        pos = buffer.index(marker)
        output = buffer[:pos].decode()
        del buffer[:pos + len(marker)]
        return output

    def send(command):
        process.stdin.write((command + "\n").encode())
        process.stdin.flush()

    def select(name):
        send("use " + name)
        require(prompt().startswith("Selected " + name + ";"), "Unexpected selection output")

    def inventory(name):
        rows = prompt().strip().splitlines()
        endpoint = endpoints[name]
        require(len(rows) >= 2 and rows[0].startswith(
            f"workspace=H1 engine={name} endpoint={endpoint} "
        ) and rows[1].startswith("ID\t"), "Wrong inventory for " + name)
        ids = sorted(row.split("\t", 1)[0] for row in rows[2:])
        expected = run("docker", "--host", endpoint, "ps", "-aq", "--no-trunc")
        require(ids == sorted(expected.splitlines()), "ID mismatch for " + name)
        print(name, "containers=", len(ids), "ids_match=true")

    def offline():
        output = prompt().strip()
        require(output.startswith("nexus: container API failed:") and "workspace=" not in output,
                "Expected provider error without fallback")
        send("list")
        selected = [line for line in prompt().splitlines() if line.endswith(" *")]
        require(selected == ["offline\t" + missing + " *"], "Selection changed in memory")
        require(run(binary, "engine", "list", root).endswith("selected\toffline"),
                "Selection changed on disk")

    try:
        threading.Thread(target=read, daemon=True).start()
        prompt()
        inventory("docker")
        select("kiri")
        inventory("kiri")
        select("docker")
        inventory("docker")
        select("offline")
        offline()
        send("refresh")
        prompt()
        offline()
        print("offline + refresh: error, selection retained, no fallback")
        select("kiri")
        inventory("kiri")
        if listener:
            # Wait until Bollard has actually sent a request, then withhold the reply.
            select("slow")
            with listener.accept()[0] as client:
                client.settimeout(5)
                require(client.recv(4096), "Expected a request on the slow socket")
                select("docker")
                inventory("docker")
        send("quit")
        require(process.wait(timeout=5) == 0, "CLI exit failed")
        errors = process.stderr.read().decode().splitlines()
        cancellation = "Cancelled pending inventory request."
        require(errors == ([cancellation] if listener else []), "Unexpected cancellation or CLI error")
        if listener:
            print("slow socket: cancellation confirmed")
        require(run("docker", "context", "show") == context, "Docker context changed")
        print("PASS context unchanged")
    finally:
        if process.poll() is None:
            process.kill()
            process.wait()


if __name__ == "__main__":
    subprocess.run(["cargo", "build", "--locked", "-p", "nexus"], check=True)
    with tempfile.TemporaryDirectory(prefix="nexus-h1-") as directory:
        if os.name == "nt":
            exercise(Path(directory), None)
        else:
            with socket.socket(socket.AF_UNIX) as server:
                exercise(Path(directory), server)
