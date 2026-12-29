# 0605 — Sold as stilldry, and nothing shipped names the owner

Status: accepted (2026-12-29)

Summary: the game goes out under the name `stilldry` (itch.io address, credits, `LICENSE`, videos); the download names neither the owner nor a folder of the PC that built it: `SHOAL_SHIPPED` and `--remap-path-prefix` in `scripts/package.ps1`, which refuses an executable that does

Changes: revises 0014 (a build to ship looks beside its executable only)

## Context

The owner does not want their first and last name on the game's page, and the itch.io account's
name is the page's address. Nothing had been posted. The download held the name in the credits,
`LICENSE`, the README's links and the registers of the art and sounds, and the executable held the
Windows folder of the PC that built it some 850 times: rustc writes it into every panic message,
and `env!("CARGO_MANIFEST_DIR")` into the paths to the checkout.

## Decision

- **`stilldry` signs the game**: the credits, `LICENSE`'s copyright line, the videos' last card and
  the posts. A GitHub address stays only where a command needs it (`deploy/README.md`), which no
  download holds.
- **A build to ship leaves the checkout out.** `scripts/package.ps1` builds with `SHOAL_SHIPPED`
  set; `shoal_paths::checkout!` is then empty, and `find` and `made` name the place beside the
  executable even of a file that is missing. Any path to the checkout in code that ships goes
  through `checkout!`.
- **rustc's own paths are remapped**: the home folder to `home`, the checkout to `shoal`.
- **The packaging stops** at an executable that still names either folder.

## Consequences

- A missing file is told by the place a player can look in, not by a path on the builder's PC.
- The name stays in the git history and in GitHub's address, seen by nobody once the repo is
  private (ADR 0602).
