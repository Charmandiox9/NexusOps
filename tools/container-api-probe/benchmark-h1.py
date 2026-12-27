"""Benchmark both CLI clients against the same local engines from the Cargo root."""
import argparse
import ctypes
import hashlib
import json
import os
import platform
import re
import shutil
import statistics
import subprocess
import tempfile
import time
from datetime import datetime, timezone
from pathlib import Path

WINDOWS = os.name == "nt"
ENDPOINTS = {
    "docker": "npipe:////./pipe/dockerDesktopLinuxEngine" if WINDOWS else "unix:///var/run/docker.sock",
    "kiri": "npipe:////./pipe/kiri" if WINDOWS else "unix:///run/kiri/docker.sock",
}
FORMAT = ('{{.ID}}\t{{.Names}}\t{{.Image}}\t{{.State}}\t{{.Status}}\t'
          '{{.Label "com.docker.compose.project"}}\t{{.Label "com.docker.compose.service"}}')


def run(*args):
    return subprocess.check_output(args, text=True, timeout=60).strip()


def windows_peak(process):
    class Counters(ctypes.Structure):
        _fields_ = [("size", ctypes.c_uint), ("faults", ctypes.c_uint),
                    ("peak", ctypes.c_size_t), ("rest", ctypes.c_size_t * 7)]

    counters = Counters()
    handle = ctypes.c_void_p(int(process._handle))
    if not ctypes.windll.psapi.GetProcessMemoryInfo(handle, ctypes.byref(counters), ctypes.sizeof(counters)):
        raise OSError("GetProcessMemoryInfo")
    return counters.peak / 1048576


def sample(command, client, name, expected, memory_file):
    if memory_file and not WINDOWS:
        command = ["/usr/bin/time", "-f", "%M", "-o", memory_file, *command]
    start = time.perf_counter_ns()
    with subprocess.Popen(command, stdout=subprocess.PIPE, stderr=subprocess.PIPE) as process:
        try:
            output, _ = process.communicate(timeout=30)
        except subprocess.TimeoutExpired:
            process.kill()
            process.communicate()
            return {"error": "timeout"}
        elapsed = time.perf_counter_ns() - start
        if process.returncode:
            return {"error": f"exit_{process.returncode}"}
        if memory_file:
            peak = windows_peak(process) if WINDOWS else int(memory_file.read_text().strip()) / 1024
            if peak <= 0:
                return {"error": "missing_peak"}
    rows = output.splitlines()
    if client == "nexus":
        prefix = f"workspace=H1 engine={name} endpoint={ENDPOINTS[name]} ".encode()
        if len(rows) < 2 or not rows[0].startswith(prefix) or not rows[1].startswith(b"ID\t"):
            return {"error": "unexpected_header"}
        rows = rows[2:]
    if sorted(row.split(b"\t", 1)[0] for row in rows) != expected:
        return {"error": "inventory_changed_or_mismatched"}
    return {"peak_mib": round(peak, 3)} if memory_file else {"ms": elapsed / 1e6}


def benchmark(root, binary, docker, name, runs):
    host = [docker, "--host", ENDPOINTS[name]]
    version = run(*host, "version", "--format", "{{.Server.Version}}/{{.Server.APIVersion}}")
    expected = sorted(run(*host, "ps", "-aq", "--no-trunc").encode().splitlines())
    if any(not re.fullmatch(b"[a-f0-9]{64}", item) for item in expected):
        raise ValueError("Unexpected reference ID format")
    run(binary, "engine", "select", root, name)
    commands = {
        "nexus": [binary, "containers", "list", root],
        "docker": [*host, "ps", "-a", "--no-trunc", "--format", FORMAT],
    }
    samples = []
    for phase, count in [("warmup", 3), ("latency", runs), ("memory", runs)]:
        memory = root / "peak" if phase == "memory" else None
        for index in range(count):
            for client in (reversed(commands) if index % 2 else commands):
                try:
                    data = sample(commands[client], client, name, expected, memory)
                except (OSError, ValueError) as error:
                    data = {"error": type(error).__name__}
                samples.append(dict(phase=phase, iteration=index + 1, client=client, **data))
    summary = {}
    for client in commands:
        rows = [s for s in samples if s["client"] == client]
        ms = sorted(s["ms"] for s in rows if s["phase"] == "latency" and "ms" in s)
        peaks = [s["peak_mib"] for s in rows if "peak_mib" in s]
        summary[client] = dict(
            failures=sum("error" in s for s in rows),
            median_ms=round(statistics.median(ms), 3) if ms else None,
            p95_ms=round(ms[(95 * len(ms) - 1) // 100], 3) if ms else None,
            median_peak_mib=round(statistics.median(peaks), 3) if peaks else None,
        )
    return dict(server_api=version, containers=len(expected), summary=summary, samples=samples)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--runs", type=int, default=10)
    args = parser.parse_args()
    if args.runs < 10:
        parser.error("--runs must be at least 10")
    if not WINDOWS and not os.access("/usr/bin/time", os.X_OK):
        parser.error("GNU time required on Kubuntu (sudo apt install time)")
    docker = shutil.which("docker")
    if not docker:
        parser.error("Docker CLI not found")
    subprocess.run(["cargo", "build", "--locked", "--release", "-p", "nexus"], check=True)
    target = json.loads(run("cargo", "metadata", "--locked", "--no-deps", "--format-version", "1"))["target_directory"]
    binary = Path(target) / "release" / ("nexus.exe" if WINDOWS else "nexus")
    now = datetime.now(timezone.utc)
    report = dict(utc=now.isoformat(), os=platform.system(), kernel=platform.release(),
                  arch=platform.machine(), logical_cpus=os.cpu_count(), python=platform.python_version(),
                  rust=run("rustc", "--version"), docker_cli=run(docker, "--version"),
                  binary_sha256=hashlib.sha256(binary.read_bytes()).hexdigest(),
                  lock_sha256=hashlib.sha256(Path("Cargo.lock").read_bytes()).hexdigest(),
                  runs=args.runs, warmups=3, engines={})
    failed = False
    with tempfile.TemporaryDirectory(prefix="h1-bench-") as directory:
        root = Path(directory)
        run(binary, "workspace", "init", root, "H1")
        for name, endpoint in ENDPOINTS.items():
            run(binary, "engine", "add", root, name, endpoint)
            try:
                result = benchmark(root, binary, docker, name, args.runs)
                failed |= any(row["failures"] for row in result["summary"].values())
                print(name, result["server_api"], result["containers"], result["summary"])
            except (subprocess.SubprocessError, OSError, ValueError) as error:
                failed = True
                result = {"setup_error": type(error).__name__}
                print(name, result)
            report["engines"][name] = result
    path = Path("target") / "benchmarks" / now.strftime("h1-%Y%m%dT%H%M%S%fZ.json")
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(path)
    return int(failed)


if __name__ == "__main__":
    raise SystemExit(main())
