"""Latency comparison for H2.5 inspect and stopped-container log tails."""

import math
import re
import statistics
import subprocess
import time


def _command(args, timeout=60):
    start = time.perf_counter_ns()
    try:
        result = subprocess.run(args, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                                timeout=timeout, check=False)
    except subprocess.TimeoutExpired:
        return None, (time.perf_counter_ns() - start) / 1e6, "timeout"
    elapsed = (time.perf_counter_ns() - start) / 1e6
    if result.returncode:
        return None, elapsed, "exit_" + str(result.returncode)
    return result.stdout, elapsed, None


def _valid_inspect(client, output, cid):
    try:
        text = output.decode("utf-8", "strict")
    except UnicodeDecodeError:
        return False
    if client == "docker":
        fields = text.strip().split("\t")
        return len(fields) == 2 and fields[0] == cid and fields[1] == "exited"
    id_match = re.search(r"(?im)^Container\s+([0-9a-f]{64})\s*$", text)
    state_match = re.search(r"(?im)^\s*State:\s*(\S+)\s*$", text)
    return bool(id_match and id_match.group(1) == cid and state_match and
                state_match.group(1).lower() == "exited")


def _valid_logs(output, tail):
    try:
        lines = output.decode("utf-8", "strict").splitlines()
    except UnicodeDecodeError:
        return False
    expected = ["h25-%05d" % i for i in range(5001 - tail, 5001)]
    return lines == expected


def _percentile(values, percentile):
    if not values:
        return None
    ordered = sorted(values)
    return round(ordered[math.ceil(percentile * len(ordered)) - 1], 3)


def benchmark(binary, root, host, cid, runs):
    """Compare Nexus and Docker CLI latency; return JSON-serializable data.

    The caller supplies a selected workspace and a stopped fixture containing
    exactly the 5,000 specified stdout lines. No fixture or workspace is changed.
    """
    if runs < 1:
        raise ValueError("runs must be positive")
    docker = ["docker", "--host", host]
    nexus = [binary, "containers"]
    cases = {"inspect": None, "logs_100": 100, "logs_1000": 1000,
             "logs_5000": 5000}
    commands = {}
    for case, tail in cases.items():
        if tail is None:
            commands[case] = {
                "nexus": [*nexus, "inspect", root, cid],
                "docker": [*docker, "container", "inspect", "--format",
                           "{{.Id}}\t{{.State.Status}}", cid],
            }
        else:
            commands[case] = {
                "nexus": [*nexus, "logs", root, cid, "--tail", str(tail)],
                "docker": [*docker, "logs", "--tail", str(tail), cid],
            }

    def valid(case, client, output):
        if case == "inspect":
            return _valid_inspect(client, output, cid)
        return _valid_logs(output, cases[case])

    samples = []
    for phase, count in (("warmup", 3), ("measure", runs)):
        for iteration in range(1, count + 1):
            for case, clients in commands.items():
                order = ("nexus", "docker") if iteration % 2 else ("docker", "nexus")
                for client in order:
                    output, elapsed, error = _command(clients[client])
                    if error is None and not valid(case, client, output):
                        error = "validation_failed"
                    row = {"phase": phase, "iteration": iteration,
                           "case": case, "client": client, "ms": round(elapsed, 3)}
                    if error is not None:
                        row["error"] = error
                    samples.append(row)

    summary = {}
    for case in cases:
        summary[case] = {}
        for client in ("nexus", "docker"):
            rows = [s for s in samples if s["case"] == case and s["client"] == client
                    and s["phase"] == "measure"]
            valid_ms = [s["ms"] for s in rows if "error" not in s]
            summary[case][client] = {
                "failures": sum("error" in s for s in rows),
                "median_ms": round(statistics.median(valid_ms), 3) if valid_ms else None,
                "p95_ms": _percentile(valid_ms, 0.95),
            }
    return {"runs": runs, "warmups": 3, "summary": summary, "samples": samples}
