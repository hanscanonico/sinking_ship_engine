# 0249 — A bug report shows its frame

Status: accepted (2026-12-19)

Summary: A bug report shows its frame: `report.md` puts `shot.png` as an image right under the words, links each of its files, and says "(no frame was kept)" where there is none

Changes: revises 0205 item 5 (the frame only named in the files)

## Context

ADR 0205's `report.md` named `shot.png` only in its list of files, as plain text. Whoever
opens the report (the owner, a session, a pull request or issue it is pasted into) read the
words without the frame they describe, and had to open the picture apart.

## Decision

1. **The frame stands under the words**: `report.md` puts `![The frame as it was seen](shot.png)`
   right after what was typed, before where the game stood, so a Markdown viewer shows the
   words and the frame together.
2. **Its files are links**: each line of the list links its file, `[`shot.png`](shot.png)`.
3. **A report with no frame says so**: where no `shot.png` was kept (Enter pressed before the
   frame was read back, or the write failed), the report says "(no frame was kept)" in its
   place.

## Consequences

- A session reading a report sees the frame with it at once, and a report copied into an issue
  carries its picture with it (uploaded beside it, the link kept).
- The link is relative: the report and its frame stay together in its folder.
