"""H2.5 integration benchmark. Run from the Cargo workspace root."""
import argparse
import hashlib
import json
import os
import platform
import re
import statistics
import subprocess
import sys
import tempfile
import time
import uuid
from datetime import datetime, timezone
from pathlib import Path

sys.dont_write_bytecode = True
from h25_latency import benchmark
from h25_memory import measure

WIN = os.name == "nt"
HOSTS = {
    "docker": "npipe:////./pipe/dockerDesktopLinuxEngine" if WIN else "unix:///var/run/docker.sock",
    "kiri": "npipe:////./pipe/kiri" if WIN else "unix:///run/kiri/docker.sock",
}
LABEL = "io.nexusops.h25.run"
ARCHIVE = r"""i=1; while [ "$$i" -le 5000 ]; do printf 'h25-%05d\n' "$$i"; i=$$((i+1)); done"""
LIVE = 'i=0; while true; do echo "h25-live-$$i"; i=$$((i+1)); sleep 1; done'


def run(*cmd, cwd=None):
    p = subprocess.run(cmd, capture_output=True, encoding="utf-8", errors="replace",
                       cwd=cwd, timeout=90)
    if p.returncode:
        raise RuntimeError(re.sub(r"[a-f0-9]{64}", "<id>", p.stderr[-400:].strip()) or "command failed")
    return p.stdout.rstrip("\r\n")


def require(ok, message):
    if not ok:
        raise RuntimeError(message)


def exercise(binary, root, engine, image, args, result):
    host = HOSTS[engine]
    project = "h25" + uuid.uuid4().hex
    docker = ["docker", "--host", host]
    result["server_api"] = run(*docker, "version", "--format", "{{.Server.Version}}/{{.Server.APIVersion}}")
    result["image"] = image
    run(*docker, "image", "inspect", image, "--format", "{{.Id}}")
    run(binary, "workspace", "init", root, "H25")
    run(binary, "engine", "add", root, engine, host)
    run(binary, "engine", "select", root, engine)
    services = {
        name: dict(image=image, network_mode="none", entrypoint=["/bin/sh", "-c"],
                   command=[script], labels={LABEL: project}, restart="no")
        for name, script in (("archive", ARCHIVE), ("worker", LIVE))
    }
    config = Path(root) / "compose.json"
    config.write_text(json.dumps({"services": services}), encoding="utf-8")

    def owned():
        ids = run(*docker, "ps", "-aq", "--no-trunc", "--filter", f"label={LABEL}={project}")
        found = {}
        for cid in ids.splitlines():
            require(re.fullmatch("[a-f0-9]{64}", cid), "invalid ID")
            fmt = ('{{.Id}} {{index .Config.Labels "' + LABEL + '"}} '
                   '{{index .Config.Labels "com.docker.compose.project"}} '
                   '{{index .Config.Labels "com.docker.compose.service"}}')
            fields = run(*docker, "container", "inspect", "--format", fmt, cid).split()
            require(fields[:3] == [cid, project, project] and fields[3:] in (["archive"], ["worker"]),
                    "fixture ownership mismatch")
            found[cid] = fields[3]
        return found

    print(engine, result["server_api"], project, flush=True)
    try:
        run(*docker, "compose", "-f", config, "-p", project, "up", "-d", "--pull", "never",
            "--no-build", "--scale", "worker=2", cwd=root)
        expected = owned()
        require(sorted(expected.values()) == ["archive", "worker", "worker"], "unexpected Compose replicas")
        archive = next(k for k, v in expected.items() if v == "archive")
        worker = next(k for k, v in expected.items() if v == "worker")
        for _ in range(40):
            if run(*docker, "inspect", "--format", "{{.State.Status}} {{.State.ExitCode}}", archive) == "exited 0":
                break
            time.sleep(.25)
        else:
            raise RuntimeError("archive did not finish")
        rows = run(binary, "containers", "projects", root).splitlines()
        actual = [r.split("\t") for r in rows if r.startswith(project + "\t")]
        require(len(actual) == 3 and {r[2]: r[1] for r in actual} == expected, "projects mismatch")
        result["compose"] = "archive=1 worker=2"
        print("PASS Compose", flush=True)
        if args.setup_only:
            return
        result["latency"] = benchmark(binary, root, host, archive, args.runs)
        print(json.dumps(result["latency"]["summary"]), flush=True)
        result["follow"] = measure(binary, root, host, worker, args.seconds)
        for client, stats in result["follow"]["clients"].items():
            rss = [s["rss_mib"] for s in stats["rss_mib"]]
            require(rss and None not in rss, "missing RSS")
            stats["median_mib"] = statistics.median(rss)
            stats["max_mib"] = max(rss)
            print(client, "lines", stats["lines_received"], "median/max MiB", stats["median_mib"], stats["max_mib"])
            require(stats["alive_at_end"] and stats["continuous"] and stats["lines_received"] >= args.seconds - 2,
                    "follow interrupted or missing lines")
        streams = list(result["follow"]["clients"].values())
        overlap = min(c["sequence_end"] for c in streams) - max(c["sequence_start"] for c in streams) + 1
        result["follow"]["common_lines"] = overlap
        require(overlap >= args.seconds - 2, "insufficient matching stream data")
        require(not any("error" in r for r in result["latency"]["samples"]), "invalid latency samples")
    finally:
        for cid in owned():
            run(*docker, "rm", "-fv", cid)
        require(not owned(), "cleanup incomplete")
        result["cleanup"] = True
        print("PASS cleanup", engine, flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--engine", choices=HOSTS)
    parser.add_argument("--runs", type=int, default=10)
    parser.add_argument("--seconds", type=int, default=30)
    parser.add_argument("--setup-only", action="store_true")
    parser.add_argument("--docker-image", default="nginx:1.28-alpine" if WIN else "busybox:1.37")
    parser.add_argument("--kiri-image", default="node:22-alpine" if WIN else "busybox:1.37")
    args = parser.parse_args()
    require(args.runs >= 10 and args.seconds >= 5, "minimum 10 runs and 5 seconds")
    subprocess.run(["cargo", "build", "--release", "--locked", "-p", "nexus"], check=True)
    target = Path(json.loads(run("cargo", "metadata", "--locked", "--no-deps", "--format-version", "1"))["target_directory"])
    binary = str(target / "release" / ("nexus.exe" if WIN else "nexus"))
    now = datetime.now(timezone.utc)
    report = dict(utc=now.isoformat(), system=platform.system(), release=platform.release(),
                  arch=platform.machine(), cpus=os.cpu_count(), docker=run("docker", "--version"),
                  compose=run("docker", "compose", "version"), rust=run("rustc", "--version"),
                  binary_sha256=hashlib.sha256(Path(binary).read_bytes()).hexdigest(),
                  setup_only=args.setup_only, engines={})
    out = target / "benchmarks" / now.strftime("h25-%Y%m%dT%H%M%S%fZ.json")
    out.parent.mkdir(exist_ok=True)
    context = run("docker", "context", "show")
    failed = False
    for engine in ([args.engine] if args.engine else HOSTS):
        result = report["engines"][engine] = {}
        with tempfile.TemporaryDirectory(prefix="h25-") as root:
            try:
                exercise(binary, root, engine, getattr(args, engine + "_image"), args, result)
            except Exception as exc:
                result["error"] = type(exc).__name__
                print("FAIL", engine, str(exc) if isinstance(exc, RuntimeError) else type(exc).__name__)
                failed = True
            finally:
                out.write_text(json.dumps(report, indent=2), encoding="utf-8")
    print(out)
    require(run("docker", "context", "show") == context, "context changed")
    return int(failed)


if __name__ == "__main__":
    raise SystemExit(main())
