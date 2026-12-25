"""The game built for a tool that runs it many times (looks.py, flicker.py)."""

import ctypes
import glob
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


def aside(path):
    """A running game holds its file against cargo and a copy, yet lets it be renamed: moved out of
    their way, the game plays on. Its new name, or None where nothing holds it."""
    for left in glob.glob(glob.escape(path) + ".held-*"):
        try:
            os.remove(left)
        except OSError:
            continue  # its game still runs
    try:
        with open(path, "r+b"):
            return None
    except FileNotFoundError:
        return None
    except OSError:
        moved = f"{path}.held-{os.getpid()}"
        os.rename(path, moved)
        return moved


def fresh(tool):
    """The game built from this checkout as it stands, by the `play` profile (ADR 0360), and
    copied to target/TOOL: a build made while the tool runs neither fails on a file in use nor
    changes the game under it. None when it does not build."""
    build = [cargo(), "build", "--profile", "play", "-p", "last_one_dry"]
    played = os.path.join(ROOT, "target", "play", NAME)
    try:
        moved = aside(played)
        if subprocess.run(build, cwd=ROOT, check=False).returncode != 0:
            if moved and not os.path.exists(played):
                os.rename(moved, played)
            return None
    except OSError as why:
        print(f"no cargo: {why}", file=sys.stderr)
        return None
    folder = os.path.join(ROOT, "target", tool)
    os.makedirs(folder, exist_ok=True)
    copy = os.path.join(folder, NAME)
    aside(copy)
    shutil.copy2(played, copy)
    return copy
