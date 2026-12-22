#!/usr/bin/env python3
"""Stormo Pi entrypoint wrapper.

Applies the per-agent Landlock/seccomp sandbox (see stormo-sandbox) before
running the real Pi binary, and records the child's exit status/signal so Roost
can report why the agent stopped and feed that context into recovery prompts.
"""
import json
import os
import signal
import subprocess
import sys
import time


def exit_file_path() -> str:
    configured = os.environ.get("STORMO_AGENT_EXIT_FILE", "").strip()
    if configured:
        return configured
    base = os.environ.get("PI_CODING_AGENT_DIR", "/tmp").strip() or "/tmp"
    return os.path.join(base, "pi-exit.json")


def read_oom_kills() -> int:
    for path in (
        "/sys/fs/cgroup/memory.events",
        "/sys/fs/cgroup/memory/memory.oom_control",
    ):
        try:
            with open(path, "r", encoding="utf-8") as fh:
                for line in fh:
                    parts = line.split()
                    if len(parts) >= 2 and parts[0] in ("oom_kill", "oom_kill_process"):
                        return int(parts[1])
        except (OSError, ValueError):
            continue
    return 0


def write_exit_report(path: str, status: int, signal_num, oom_kill: bool, unexpected: bool) -> None:
    payload = {
        "status": status,
        "signal": signal_num,
        "oom_kill": oom_kill,
        "unexpected": unexpected,
        "ended_at_ms": int(time.time() * 1000),
    }
    try:
        directory = os.path.dirname(path) or "."
        os.makedirs(directory, exist_ok=True)
        tmp = f"{path}.{os.getpid()}.tmp"
        with open(tmp, "w", encoding="utf-8") as fh:
            json.dump(payload, fh)
            fh.flush()
            os.fsync(fh.fileno())
        os.chmod(tmp, 0o644)
        os.replace(tmp, path)
    except OSError:
        pass


def main() -> int:
    path = exit_file_path()
    try:
        os.unlink(path)
    except OSError:
        pass

    sandboxed = os.environ.get("STORMO_SANDBOX", "1") != "0"
    argv = (
        ["/usr/local/bin/pi-real"]
        if not sandboxed
        else ["/usr/local/bin/stormo-sandbox", "/usr/local/bin/pi-real"]
    ) + sys.argv[1:]

    oom_before = read_oom_kills()

    # The terminal sends SIGINT to the whole foreground process group. Catch it
    # in the wrapper (without ignoring it, so Pi keeps its default handler) and
    # keep waiting for Pi to handle the interrupt.
    def on_terminal_signal(_signum, _frame):
        pass

    for sig in (signal.SIGINT, signal.SIGQUIT):
        try:
            signal.signal(sig, on_terminal_signal)
        except (ValueError, OSError):
            pass

    try:
        child = subprocess.Popen(argv)
    except OSError as exc:
        sys.stderr.write(f"[stormo-pi] failed to start Pi: {exc}\n")
        write_exit_report(path, 127, None, False, True)
        return 127

    rc = None
    while rc is None:
        try:
            rc = child.wait()
        except KeyboardInterrupt:
            continue

    oom_after = read_oom_kills()
    oom_kill = oom_after > oom_before
    if rc < 0:
        signal_num = -rc
        status = 128 + signal_num
        unexpected = True
    else:
        signal_num = None
        status = rc
        unexpected = rc != 0

    write_exit_report(path, status, signal_num, oom_kill, unexpected)
    return status


if __name__ == "__main__":
    sys.exit(main())
