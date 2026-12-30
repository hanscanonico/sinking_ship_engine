#!/usr/bin/env python3
"""The game on a web page (ADR 0604): `python tools/web.py [build|serve|zip|check]...`, the first two
by default. docs/tools/web.md tells how it is tried.

build   target/web/site/: the page (game/web/page), the game as WebAssembly, its files packed.
        --no-pack keeps the files packed before; --most N holds a texture to N texels a side.
serve   that folder at http://localhost:8390/ (--port N), with the two headers a page needs for
        its workers to share memory. Whoever hosts it elsewhere sends them too. --open also opens it
        in a Chrome or Edge window of its own, on the strong GPU of a machine with two (./play web).
zip     dist/LastOneDry-web.zip of it, for itch.io ("SharedArrayBuffer support" ticked there);
        needs cargo-about, as scripts/package.ps1.
check   clippy on what a browser runs, as CI does: nothing else builds it.

Needs, once: `rustup component add rust-src` and
`cargo install wasm-bindgen-cli --locked --version` that of wasm-bindgen in Cargo.lock.
"""

import argparse
import http.server
import os
import re
import shutil
import subprocess
import sys
import zipfile
from functools import partial
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TARGET = ROOT / "target" / "web"
SITE = TARGET / "site"
NAME = "last_one_dry_web"
WASM = "wasm32-unknown-unknown"
# Threads share one memory, of 4 GB at most: all that 32 bits reach.
FLAGS = [
    "-Ctarget-feature=+atomics,+bulk-memory,+mutable-globals,+simd128",
    "-Clink-arg=--shared-memory",
    "-Clink-arg=--import-memory",
    "-Clink-arg=--max-memory=4294967296",
    "-Clink-arg=--export=__wasm_init_tls",
    "-Clink-arg=--export=__tls_size",
    "-Clink-arg=--export=__tls_align",
    "-Clink-arg=--export=__tls_base",
    f"--remap-path-prefix={Path.home()}=home",
    f"--remap-path-prefix={ROOT}=shoal",
]
# itch.io's limits for a game played on its page.
MOST_FILES, MOST_BYTES, MOST_A_FILE = 1000, 500_000_000, 200_000_000


def run(*command, **more):
    print("+", " ".join(map(str, command)), flush=True)
    done = subprocess.run([str(part) for part in command], cwd=ROOT, check=False, **more)
    if done.returncode != 0:
        sys.exit(done.returncode)


def bindgen_wanted():
    lock = (ROOT / "Cargo.lock").read_text(encoding="utf-8")
    return re.search(r'name = "wasm-bindgen"\nversion = "([^"]+)"', lock).group(1)


def check_tools():
    wanted = bindgen_wanted()
    try:
        said = subprocess.run(
            ["wasm-bindgen", "--version"], capture_output=True, text=True, check=False
        )
        found = said.stdout.split()[-1]
    except (OSError, IndexError):
        found = "none"
    if found != wanted:
        sys.exit(
            f"wasm-bindgen {wanted} is needed, found {found}: "
            f"cargo install wasm-bindgen-cli --locked --version {wanted}"
        )


def cargo(what, profile, *after):
    env = os.environ | {
        # std is built again for threads, which a stable toolchain does only when told so.
        "RUSTC_BOOTSTRAP": "1",
        "CARGO_ENCODED_RUSTFLAGS": "\x1f".join(FLAGS),
        "CARGO_TARGET_DIR": str(TARGET),
        # No path of the maker's in what others are given (shoal_paths).
        "SHOAL_SHIPPED": "1",
        # What of std a browser has not, refused there by name.
        "CLIPPY_CONF_DIR": str(ROOT / "game" / "web" / "lint"),
    }
    run(
        "cargo",
        what,
        "--profile",
        profile,
        "-p",
        NAME,
        "--lib",
        "--target",
        WASM,
        "-Z",
        "build-std=std,panic_abort",
        *after,
        env=env,
    )


def build(pack, most):
    check_tools()
    SITE.mkdir(parents=True, exist_ok=True)
    cargo("build", "web")
    run(
        "wasm-bindgen",
        "--target",
        "web",
        "--no-typescript",
        "--out-dir",
        SITE / "pkg",
        TARGET / WASM / "web" / f"{NAME}.wasm",
    )
    if pack or not (SITE / "files.txt").exists():
        run(
            "cargo",
            "run",
            "--profile",
            "play",
            "-p",
            NAME,
            "--bin",
            "pack",
            "--",
            SITE,
            "--most",
            most,
        )
    for file in (ROOT / "game" / "web" / "page").iterdir():
        shutil.copy2(file, SITE)
    (SITE / "fonts").mkdir(exist_ok=True)
    shutil.copy2(ROOT / "assets" / "fonts" / "playfair_display.ttf", SITE / "fonts")
    shutil.copy2(ROOT / "assets" / "fonts" / "OFL.txt", SITE / "fonts")
    shutil.copy2(ROOT / "LICENSE", SITE)
    files = [file for file in SITE.rglob("*") if file.is_file()]
    size = sum(file.stat().st_size for file in files)
    wasm = (SITE / "pkg" / f"{NAME}_bg.wasm").stat().st_size
    print(
        f"{SITE}: {len(files)} files, {size / 1e6:.0f} MB ({wasm / 1e6:.1f} MB of it the program)"
    )


def check():
    """Every crate of ours under the page's: only here is its browser's half compiled."""
    tree = subprocess.run(
        [
            "cargo",
            "tree",
            "-p",
            NAME,
            "--target",
            WASM,
            "-e",
            "normal",
            "--prefix",
            "none",
            "-f",
            "{p}",
        ],
        cwd=ROOT,
        capture_output=True,
        text=True,
        check=True,
    ).stdout
    ours = sorted({line.split()[0] for line in tree.splitlines() if str(ROOT) in line} - {NAME})
    # Without `dev`, as the page has it.
    wanted = [word for crate in ours for word in ("-p", crate)] + ["--no-default-features"]
    cargo("clippy", "dev", *wanted, "--", "-D", "warnings")


class Page(http.server.SimpleHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def end_headers(self):
        self.send_header("Cross-Origin-Opener-Policy", "same-origin")
        self.send_header("Cross-Origin-Embedder-Policy", "require-corp")
        # What is packed is named by what it holds.
        kept = "/files/" in self.path
        self.send_header("Cache-Control", "max-age=31536000, immutable" if kept else "no-cache")
        super().end_headers()

    def log_message(self, *_):
        pass


class Server(http.server.ThreadingHTTPServer):
    # The game reads on every core at once: five waiting, the default, had the rest refused.
    request_queue_size = 256
    daemon_threads = True
    # On Windows it would let two servers share a port, and either answer.
    allow_reuse_address = os.name != "nt"


def browser():
    folders = [
        os.environ.get(name) for name in ("PROGRAMFILES", "PROGRAMFILES(X86)", "LOCALAPPDATA")
    ]
    programs = ["Google/Chrome/Application/chrome.exe", "Microsoft/Edge/Application/msedge.exe"]
    places = [Path(folder) / program for program in programs for folder in folders if folder]
    places += [
        Path(f"/Applications/{name}.app/Contents/MacOS/{name}")
        for name in ("Google Chrome", "Microsoft Edge")
    ]
    names = ("google-chrome", "chromium", "microsoft-edge")
    on_path = (shutil.which(name) for name in names)
    return next((place for place in places if place.exists()), None) or next(
        filter(None, on_path), None
    )


def open_window(port):
    found = browser()
    if not found:
        print("no Chrome or Edge found: open the address in one", flush=True)
        return
    # The GPU is chosen as a browser starts: one already running takes no flag, a profile apart does.
    subprocess.Popen(
        [
            str(found),
            f"--user-data-dir={TARGET / 'browser'}",
            "--force_high_performance_gpu",
            "--no-first-run",
            "--no-default-browser-check",
            "--start-maximized",
            f"--app=http://localhost:{port}/",
        ],
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )


def bound(port):
    try:
        return Server(("127.0.0.1", port), partial(Page, directory=str(SITE)))
    except OSError as why:
        sys.exit(
            f"port {port} is taken, by a page served already perhaps (--port N for another): {why}"
        )


def serve(server, opened):
    if not (SITE / "index.html").exists():
        sys.exit("nothing built yet: python tools/web.py build")
    Page.extensions_map |= {".wasm": "application/wasm", ".js": "text/javascript"}
    port = server.server_port
    print(f"http://localhost:{port}/  (Ctrl+C ends it)", flush=True)
    if opened:
        open_window(port)
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        pass


def zipped():
    # A page is given to others with the notices of the crates in it, as the desktop's zip is.
    run(
        *["cargo", "about", "generate", "--workspace", "--fail", "--target", WASM],
        *["-o", SITE / "THIRD-PARTY-NOTICES.txt", "about.hbs"],
    )
    files = sorted(file for file in SITE.rglob("*") if file.is_file())
    sizes = [file.stat().st_size for file in files]
    if len(files) > MOST_FILES or sum(sizes) > MOST_BYTES or max(sizes) > MOST_A_FILE:
        sys.exit(
            f"itch.io takes {MOST_FILES} files, {MOST_BYTES / 1e6:.0f} MB in all and "
            f"{MOST_A_FILE / 1e6:.0f} MB in one: {len(files)}, {sum(sizes) / 1e6:.0f}, "
            f"{max(sizes) / 1e6:.0f}"
        )
    out = ROOT / "dist" / "LastOneDry-web.zip"
    out.parent.mkdir(exist_ok=True)
    with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED, compresslevel=6) as into:
        for file in files:
            into.write(file, file.relative_to(SITE).as_posix())
    print(f"{out}: {out.stat().st_size / 1e6:.0f} MB")


def asked(words):
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    parser.add_argument("what", nargs="*", choices=["build", "serve", "zip", "check"])
    parser.add_argument("--no-pack", action="store_true")
    parser.add_argument("--most", type=int, default=1024)
    parser.add_argument("--port", type=int, default=8390)
    parser.add_argument("--open", action="store_true")
    args = parser.parse_args(words)
    # Not argparse's `default`: a list there is itself held to `choices`, and refused.
    args.what = args.what or ["build", "serve"]
    return args


def main():
    args = asked(sys.argv[1:])
    # Before the build: a port taken is said at once, and a page opened early waits for the game.
    server = bound(args.port) if "serve" in args.what else None
    if "check" in args.what:
        check()
    if "build" in args.what:
        build(not args.no_pack, args.most)
    if "zip" in args.what:
        zipped()
    if server:
        serve(server, args.open)


if __name__ == "__main__":
    main()
