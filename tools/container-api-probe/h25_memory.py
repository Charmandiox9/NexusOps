"""Compare memory use while Nexus and Docker stream the same container logs."""

import os
import re
import subprocess
import threading
import time
from queue import Empty, Queue


_LINE = re.compile(r"^h25-live-(\d+)\s*$")
_MIB = 1024 * 1024


def _rss_mib(pid):
    if os.name == "nt":
        import ctypes
        from ctypes import wintypes

        class PROCESS_MEMORY_COUNTERS(ctypes.Structure):
            _fields_ = [
                ("cb", wintypes.DWORD),
                ("PageFaultCount", wintypes.DWORD),
                ("PeakWorkingSetSize", ctypes.c_size_t),
                ("WorkingSetSize", ctypes.c_size_t),
                ("QuotaPeakPagedPoolUsage", ctypes.c_size_t),
                ("QuotaPagedPoolUsage", ctypes.c_size_t),
                ("QuotaPeakNonPagedPoolUsage", ctypes.c_size_t),
                ("QuotaNonPagedPoolUsage", ctypes.c_size_t),
                ("PagefileUsage", ctypes.c_size_t),
                ("PeakPagefileUsage", ctypes.c_size_t),
            ]

        kernel32 = ctypes.WinDLL("kernel32", use_last_error=True)
        psapi = ctypes.WinDLL("psapi", use_last_error=True)
        kernel32.OpenProcess.restype = wintypes.HANDLE
        kernel32.OpenProcess.argtypes = [wintypes.DWORD, wintypes.BOOL, wintypes.DWORD]
        kernel32.CloseHandle.argtypes = [wintypes.HANDLE]
        psapi.GetProcessMemoryInfo.argtypes = [wintypes.HANDLE, ctypes.POINTER(PROCESS_MEMORY_COUNTERS), wintypes.DWORD]
        handle = kernel32.OpenProcess(0x1000, False, pid)  # QUERY_LIMITED_INFORMATION
        if not handle:
            return None
        try:
            counters = PROCESS_MEMORY_COUNTERS()
            counters.cb = ctypes.sizeof(counters)
            if not psapi.GetProcessMemoryInfo(handle, ctypes.byref(counters), counters.cb):
                return None
            return round(counters.WorkingSetSize / _MIB, 3)
        finally:
            kernel32.CloseHandle(handle)

    try:
        with open(f"/proc/{pid}/status", encoding="ascii") as status:
            for row in status:
                if row.startswith("VmRSS:"):
                    return round(int(row.split()[1]) / 1024, 3)
    except (OSError, ValueError):
        pass
    return None


def _reader(proc, name, events):
    try:
        for line in proc.stdout:
            match = _LINE.fullmatch(line.rstrip("\r\n"))
            if match:
                events.put((name, int(match.group(1))))
    except (OSError, UnicodeError):
        pass
    finally:
        events.put((name, None))


def _stop(proc):
    if proc.poll() is not None:
        return
    proc.terminate()
    try:
        proc.wait(timeout=3)
    except subprocess.TimeoutExpired:
        proc.kill()
        proc.wait(timeout=3)


def measure(binary, root, host, cid, seconds):
    """Run both follow clients for seconds and return a JSON-ready comparison."""
    if not isinstance(seconds, int) or isinstance(seconds, bool) or seconds < 1:
        raise ValueError("seconds must be a positive integer")

    commands = {
        "nexus": [str(binary), "containers", "logs", str(root), str(cid), "--tail", "0", "--follow"],
        "docker": ["docker", "--host", str(host), "logs", "--tail", "0", "--follow", str(cid)],
    }
    events = Queue()
    clients = {}
    samples = {name: [] for name in commands}
    lines = {name: [] for name in commands}
    ended = set()
    errors = {}
    alive_at_end = {name: False for name in commands}
    start = time.monotonic()
    try:
        for name, command in commands.items():
            try:
                clients[name] = subprocess.Popen(
                    command,
                    cwd=str(root) if name == "nexus" else None,
                    stdin=subprocess.DEVNULL,
                    stdout=subprocess.PIPE,
                    stderr=subprocess.DEVNULL,
                    text=True,
                    encoding="utf-8",
                    errors="replace",
                    bufsize=1,
                )
                threading.Thread(target=_reader, args=(clients[name], name, events), daemon=True).start()
            except OSError as exc:
                errors[name] = type(exc).__name__
                ended.add(name)

        deadline = start + seconds
        next_sample = start
        while time.monotonic() < deadline:
            now = time.monotonic()
            if now >= next_sample:
                elapsed = round(now - start, 3)
                for name, proc in clients.items():
                    samples[name].append({"t": elapsed, "rss_mib": _rss_mib(proc.pid), "alive": proc.poll() is None})
                next_sample = now + 0.25
            try:
                name, number = events.get(timeout=min(0.05, max(0, deadline - time.monotonic())))
                if number is None:
                    ended.add(name)
                else:
                    lines[name].append(number)
            except Empty:
                pass
            for name, proc in clients.items():
                if proc.poll() is not None:
                    ended.add(name)
        for name, proc in clients.items():
            if proc.poll() is None:
                samples[name].append({"t": round(time.monotonic() - start, 3), "rss_mib": _rss_mib(proc.pid), "alive": True})
                alive_at_end[name] = True
            elif name not in ended:
                ended.add(name)
    finally:
        for proc in clients.values():
            _stop(proc)
            if proc.stdout:
                proc.stdout.close()

    def continuity(numbers):
        return bool(numbers) and all(b == a + 1 for a, b in zip(numbers, numbers[1:]))

    return {
        "duration_seconds": seconds,
        "clients": {
            name: {
                "lines_received": len(lines[name]),
                "continuous": continuity(lines[name]),
                "sequence_start": lines[name][0] if lines[name] else None,
                "sequence_end": lines[name][-1] if lines[name] else None,
                "alive_at_end": alive_at_end[name],
                "rss_mib": samples[name],
                "error": errors.get(name),
            }
            for name in commands
        },
        "same_stream": bool(lines["nexus"]) and lines["nexus"] == lines["docker"],
    }
