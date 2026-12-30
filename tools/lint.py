#!/usr/bin/env python3
"""What is not Rust, linted: `python tools/lint.py [--strict] [NAME...]` (ADR 0075).

A line a linter, its output under a failed one; exit 1 if any failed. A linter whose program is
not installed is skipped, or fails with --strict (CI). The programs: tools/requirements-lint.txt
(pip), PSScriptAnalyzer (pwsh), lychee and cargo-machete (cargo install).

  ruff      tools/*.py: `ruff check` and `ruff format --check` (ruff.toml)
  typos     spelling in code, comments and docs (typos.toml)
  actions   .github/workflows, by actionlint
  shell     the sh scripts, by shellcheck
  pwsh      the PowerShell scripts, by PSScriptAnalyzer (PSScriptAnalyzerSettings.psd1)
  links     the Markdown's links to files here, by lychee (offline)
  layers    no engine crate (shoal/*) depends on a game crate (game/*)
  unused    no dependency a crate does not use, by cargo-machete
  features  every library with the same features whichever crates are built (tools/feature_sets.py)
  circles   no modules of a crate that need each other in a circle (tools/module_circles.py)
  adrs      the ADRs' numbers: each once, each with its status and summary, each one cited there (tools/adr.py)
"""

import json
import os
import shutil
import subprocess
import sys
import sysconfig

ROOT = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
SHELL = ["play", "tools/hooks/pre-commit"]


class Missing(Exception):
    """A linter's program is not installed."""


def program(name):
    """A program's path: on PATH, among this Python's scripts, the user's, or cargo's."""
    places = [sysconfig.get_path("scripts"), os.path.expanduser("~/.cargo/bin")]
    places.append(sysconfig.get_path("scripts", os.name + "_user"))
    found = shutil.which(name) or shutil.which(name, path=os.pathsep.join(places))
    if not found:
        raise Missing(name)
    return found


def run(command, told=None):
    """A command's exit code and what it said, `told` given to it on its standard input."""
    done = subprocess.run(
        command,
        input=told,
        cwd=ROOT,
        check=False,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
        encoding="utf-8",
        errors="replace",
    )
    return done.returncode, done.stdout


def tracked(*patterns):
    """The files git tracks that match, the vendored ones left out."""
    code, said = run(["git", "ls-files", "--", *patterns])
    if code != 0:
        raise RuntimeError(said)
    return [f for f in said.splitlines() if not f.startswith("vendor/")]


def ruff():
    code, said = run([program("ruff"), "check", "tools"])
    more, also = run([program("ruff"), "format", "--check", "tools"])
    return code or more, said + also


def typos():
    return run([program("typos")])


def actions():
    return run([program("actionlint")])


def shell():
    return run([program("shellcheck"), *tracked("*.sh"), *SHELL])


def pwsh():
    files = ", ".join("'%s'" % f for f in tracked("*.ps1"))
    script = (
        "if (-not (Get-Module -ListAvailable PSScriptAnalyzer)) { exit 127 }; "
        "$found = @(@(" + files + ") | ForEach-Object { Invoke-ScriptAnalyzer -Path $_ "
        "-Settings ./PSScriptAnalyzerSettings.psd1 }); "
        "$found | ForEach-Object { '{0}:{1}: {2}: {3}' -f "
        "$_.ScriptName, $_.Line, $_.RuleName, $_.Message }; "
        "exit [Math]::Min($found.Count, 1)"
    )
    code, said = run([program("pwsh"), "-NoProfile", "-Command", script])
    if code == 127:
        raise Missing("PSScriptAnalyzer")
    return code, said


def links():
    # Not as arguments: the ADRs' names alone fill the 32,767 characters Windows has for them.
    command = [program("lychee"), "--offline", "--no-progress", "--files-from", "-"]
    return run(command, "\n".join(tracked("*.md")))


def layers():
    """An engine crate's dependency whose path is under game/ breaks CLAUDE.md's rule."""
    code, said = run([program("cargo"), "metadata", "--no-deps", "--format-version", "1"])
    if code != 0:
        return code, said
    game = os.path.join(ROOT, "game") + os.sep
    engine = os.path.join(ROOT, "shoal") + os.sep
    wrong = []
    for package in json.loads(said)["packages"]:
        if not os.path.normpath(package["manifest_path"]).startswith(engine):
            continue
        for dependency in package["dependencies"]:
            if os.path.normpath(dependency.get("path") or "").startswith(game):
                wrong.append("%s depends on %s (game/)" % (package["name"], dependency["name"]))
    return (1 if wrong else 0), "\n".join(wrong)


def unused():
    return run([program("cargo-machete")])


def features():
    program("cargo")
    return run([sys.executable, os.path.join(ROOT, "tools", "feature_sets.py")])


def circles():
    return run([sys.executable, os.path.join(ROOT, "tools", "module_circles.py")])


def adrs():
    return run([sys.executable, os.path.join(ROOT, "tools", "adr.py"), "check"])


LINTERS = {
    "ruff": ruff,
    "typos": typos,
    "actions": actions,
    "shell": shell,
    "pwsh": pwsh,
    "links": links,
    "layers": layers,
    "unused": unused,
    "features": features,
    "circles": circles,
    "adrs": adrs,
}


def main(arguments):
    sys.stdout.reconfigure(errors="replace")
    strict = "--strict" in arguments
    names = [a for a in arguments if not a.startswith("--")] or list(LINTERS)
    unknown = [n for n in names if n not in LINTERS]
    if unknown:
        print("lint: no linter named %s (there are: %s)" % (", ".join(unknown), ", ".join(LINTERS)))
        return 2
    failed = []
    for name in names:
        try:
            code, said = LINTERS[name]()
        except Missing as missing:
            code, said = (1 if strict else 0), ""
            print(
                "%-8s %s (%s is not installed)" % (name, "FAILED" if strict else "skipped", missing)
            )
        else:
            print("%-8s %s" % (name, "ok" if code == 0 else "FAILED"))
        if code != 0:
            failed.append(name)
            for line in said.rstrip().splitlines():
                print("    " + line)
    print("lint: FAILED " + ", ".join(failed) if failed else "lint: OK")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
