"""The game built for a tool that runs it many times (looks.py, flicker.py)."""

import ctypes
import os
import shutil
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
NAME = "last_one_dry.exe" if os.name == "nt" else "last_one_dry"


def cargo():
    """cargo's path: a fresh Git Bash has not ~/.cargo/bin on its PATH."""
    return shutil.which("cargo") or os.path.join(os.path.expanduser("~"), ".cargo", "bin", "cargo")


def ends_its_games():
    """On Windows, whatever this process starts ends with it: a tool killed at a time limit left its
    game waiting for the GPU, then drawing for nobody, its file held against the next run."""
    if os.name != "nt":
        return
    kernel = ctypes.WinDLL("kernel32", use_last_error=True)
    kernel.CreateJobObjectW.restype = kernel.GetCurrentProcess.restype = ctypes.c_void_p
    job = ctypes.c_void_p(kernel.CreateJobObjectW(None, None))
    limits = (ctypes.c_uint32 * 36)()  # JOBOBJECT_EXTENDED_LIMIT_INFORMATION, 144 bytes
    limits[4] = 0x2000  # LimitFlags: JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
    size = ctypes.sizeof(limits)
    # The handle is never closed: Windows closes it with this process, however it ends.
    if not (
        kernel.SetInformationJobObject(job, 9, ctypes.byref(limits), size)
        and kernel.AssignProcessToJobObject(job, ctypes.c_void_p(kernel.GetCurrentProcess()))
    ):
        print(f"its games may outlive it: {ctypes.WinError(ctypes.get_last_error())}")


def fresh(tool):
    """The game built from this checkout as it stands, by the `play` profile (ADR 0360), and
    copied to target/TOOL: a build made while the tool runs neither fails on a file in use nor
    changes the game under it. None when it does not build."""
    build = [cargo(), "build", "--profile", "play", "-p", "last_one_dry"]
    try:
        if subprocess.run(build, cwd=ROOT, check=False).returncode != 0:
            return None
    except OSError as why:
        print(f"no cargo: {why}", file=sys.stderr)
        return None
    folder = os.path.join(ROOT, "target", tool)
    os.makedirs(folder, exist_ok=True)
    copy = os.path.join(folder, NAME)
    shutil.copy2(os.path.join(ROOT, "target", "play", NAME), copy)
    return copy
