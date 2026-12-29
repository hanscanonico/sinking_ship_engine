#!/bin/sh
# sh scripts/setup.sh [--no-bake]: readies a fresh clone on Linux or a Mac, as scripts/setup.ps1
# does on Windows: the art (Git LFS), the pre-commit hook, the pinned Rust toolchain, Pillow, the bake.
set -e
cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$PATH"
mac=$([ "$(uname)" = Darwin ] && echo yes || true)
# Homebrew keeps rustup out of the PATH.
[ -z "$mac" ] || export PATH="$PATH:/opt/homebrew/opt/rustup/bin"

echo "== the art (Git LFS, ~220 MB)"
git lfs version >/dev/null 2>&1 || { echo "setup: install Git LFS first: https://git-lfs.com (on a Mac: brew install git-lfs)" >&2; exit 1; }
git lfs install --local
git lfs pull

echo "== the pre-commit hook (rustfmt on staged Rust files)"
sh tools/hooks/install.sh

echo "== the Rust toolchain (rust-toolchain.toml)"
command -v rustup >/dev/null || { echo "setup: install rustup first: https://rustup.rs" >&2; exit 1; }
rustup toolchain install

echo "== Claude Code's Rust code intelligence (rust-analyzer and its plugin)"
rustup component add rust-analyzer
if command -v claude >/dev/null; then
    claude plugin install rust-analyzer-lsp@claude-plugins-official --scope project ||
        echo "setup: the rust-analyzer-lsp plugin did not install: /plugin in Claude Code" >&2
fi

# The audio backend (cpal) links ALSA on Linux.
[ -n "$mac" ] || pkg-config --exists alsa 2>/dev/null ||
    echo "setup: ALSA's headers are missing: sudo apt-get install libasound2-dev (or your distribution's)" >&2
# The pads (gilrs) link udev there.
[ -n "$mac" ] || pkg-config --exists libudev 2>/dev/null ||
    echo "setup: udev's headers are missing: sudo apt-get install libudev-dev (or your distribution's)" >&2

echo "== the Python tools' packages (tools/requirements.txt)"
python3 -m pip install --user --quiet -r tools/requirements.txt ||
    echo "setup: pip refused: install Pillow with your distribution's packages (python3-pil)" >&2

echo "== the linters (tools/lint.py: ruff, typos, actionlint, shellcheck, lychee, cargo-machete)"
python3 -m pip install --user --quiet -r tools/requirements-lint.txt ||
    echo "setup: pip refused: tools/lint.py skips what is not installed" >&2
cargo install --locked --quiet lychee cargo-machete ||
    echo "setup: lychee or cargo-machete did not install: tools/lint.py skips them" >&2

if [ "$1" != "--no-bake" ]; then
    echo "== the asset cache (cargo run --release -p last_one_dry -- --bake)"
    cargo run --release -p last_one_dry -- --bake
fi
if [ -n "$mac" ]; then
    echo "setup: done. ./play to play, or sh scripts/mac_app.sh for an app to open."
else
    echo "setup: done. cargo run --release -p last_one_dry to play."
fi
