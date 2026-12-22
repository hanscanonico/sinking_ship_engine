"""The game built for a tool that runs it many times (looks.py, flicker.py)."""

import os
import shutil
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
NAME = "last_one_dry.exe" if os.name == "nt" else "last_one_dry"


def cargo():
    """cargo's path: a fresh Git Bash has not ~/.cargo/bin on its PATH."""
    return shutil.which("cargo") or os.path.join(os.path.expanduser("~"), ".cargo", "bin", "cargo")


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
