"""Read-only H2 container API audit. Run from the NexusOps workspace root.

Uses temporary profiles for Docker and Kiri on Windows and Kubuntu.
Use --logs only when you explicitly want the CLI to fetch one log line per
container. Log contents are captured and discarded; they are never printed.
Mutating action checks are intentionally omitted from this audit.
"""
import argparse
import json
import os
import re
import tempfile
import subprocess
from pathlib import Path


HEADER = ["PROJECT", "SERVICE", "ID", "NAME", "STATE"]
FULL_ID = re.compile(r"(?i)(?:Container(?:\s+ID)?\s*:?\s*)([0-9a-f]{64})")
STATE = re.compile(r"(?im)^\s*State:\s*([^\r\n]+)\s*$")


def run(args, *, timeout=30, stdin=subprocess.DEVNULL):
    """Capture output without exposing command output or arguments on failure."""
    try:
        result = subprocess.run(
            [str(arg) for arg in args],
            stdin=stdin,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            encoding="utf-8", errors="replace",
            timeout=timeout,
            check=False,
        )
    except (OSError, subprocess.TimeoutExpired) as error:
        raise RuntimeError(f"command could not complete ({type(error).__name__})") from None
    if result.returncode:
        raise RuntimeError("a required CLI command failed; output was withheld")
    return result.stdout


def cli_binary():
    target = Path(os.getenv("CARGO_TARGET_DIR", "target"))
    return target / "debug" / ("nexus.exe" if os.name == "nt" else "nexus")


def inspect_cli(binary, workspace, full_id):
    output = run([binary, "containers", "inspect", workspace, full_id])
    id_match = FULL_ID.search(output)
    state_match = STATE.search(output)
    if not id_match or not state_match:
        raise RuntimeError("inspect output is missing its ID or state field")
    returned_id = id_match.group(1).lower()
    state = state_match.group(1).strip().lower()
    if returned_id != full_id.lower():
        raise RuntimeError("inspect returned a different container ID")
    return state


def project_rows(binary, workspace):
    output = run([binary, "containers", "projects", workspace])
    lines = output.splitlines()
    if not lines or lines[0].split("\t") != HEADER:
        raise RuntimeError("projects output has an unexpected TSV header")
    rows = []
    for line in lines[1:]:
        columns = line.split("\t")
        if len(columns) != len(HEADER):
            raise RuntimeError("projects output has a malformed TSV row")
        project, service, full_id, name, state = columns
        if len(full_id) != 64 or not all(c in "0123456789abcdefABCDEF" for c in full_id):
            raise RuntimeError("projects output contains a non-full container ID")
        rows.append((project, service, full_id, name, state.lower()))
    ids = [row[2].lower() for row in rows]
    if len(ids) != len(set(ids)):
        raise RuntimeError("projects output contains duplicate container IDs")
    return rows


def docker_inspect(docker, host, full_id):
    template = ('{{.Id}}\n{{.State.Status}}\n'
                '{{with .Config.Labels}}{{json (index . "com.docker.compose.project")}}{{else}}null{{end}}\n'
                '{{with .Config.Labels}}{{json (index . "com.docker.compose.service")}}{{else}}null{{end}}')
    output = run([docker, "--host", host, "container", "inspect", "--format", template, full_id])
    try:
        actual_id, state, project, service = output.splitlines()
        labels = {"com.docker.compose.project": json.loads(project) or "",
                  "com.docker.compose.service": json.loads(service) or ""}
    except ValueError:
        raise RuntimeError("Unexpected Docker inspect format") from None
    if actual_id != full_id.lower():
        raise RuntimeError("Docker inspect returned a different container ID")
    return labels, state.lower()


def audit(binary, workspace, docker, host, allow_logs):
    rows = project_rows(binary, workspace)
    docker_ids = run(
        [docker, "--host", host, "container", "ls", "--all", "--quiet", "--no-trunc"]
    ).splitlines()
    project_ids = sorted(row[2].lower() for row in rows)
    if project_ids != sorted(value.lower() for value in docker_ids):
        raise RuntimeError("projects and Docker CLI container ID sets differ")

    if not rows:
        print("PASS empty inventory, inspect and logs skipped")
        return
    for project, service, full_id, _name, listed_state in rows:
        inspected_state = inspect_cli(binary, workspace, full_id)
        labels, docker_state = docker_inspect(docker, host, full_id)
        if inspected_state != listed_state or inspected_state != docker_state:
            raise RuntimeError("projects, inspect, and Docker CLI states differ")
        if project != labels.get("com.docker.compose.project", ""):
            raise RuntimeError("Compose project label differs from projects output")
        if service != labels.get("com.docker.compose.service", ""):
            raise RuntimeError("Compose service label differs from projects output")

        if allow_logs:
            # Deliberately discard all bytes; log text may contain secrets.
            run([binary, "containers", "logs", workspace, full_id, "--tail", "1"], timeout=20)

    print(f"PASS projects/inspect/labels/state: containers={len(rows)} ids_match=true")
    if allow_logs:
        print(f"PASS logs: requests={len(rows)} contents=withheld")
    print("actions: skipped (mutating operations are outside this read-only audit)")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--docker", default="docker", help="Docker CLI executable")
    parser.add_argument(
        "--logs", action="store_true", help="opt in to one --tail 1 request per container; discard contents"
    )
    args = parser.parse_args()

    try:
        subprocess.run(["cargo", "build", "--locked", "-p", "nexus"], check=True,
                       stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        binary = cli_binary()
        if not binary.is_file():
            raise RuntimeError("built Nexus CLI binary was not found")
        endpoints = (["npipe:////./pipe/dockerDesktopLinuxEngine", "npipe:////./pipe/kiri"]
                     if os.name == "nt" else ["unix:///var/run/docker.sock", "unix:///run/kiri/docker.sock"])
        with tempfile.TemporaryDirectory(prefix="h2-") as root:
            run([binary, "workspace", "init", root, "H2"])
            for name, host in zip(("docker", "kiri"), endpoints):
                print("engine=" + name)
                run([binary, "engine", "add", root, name, host])
                run([binary, "engine", "select", root, name])
                audit(binary, root, args.docker, host, args.logs)
    except (RuntimeError, subprocess.CalledProcessError) as error:
        print(f"FAIL {error}")
        raise SystemExit(1)


if __name__ == "__main__":
    main()
