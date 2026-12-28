# 0587 — A player's file that does not read is put aside, and a photo not saved says so

Status: accepted (2026-12-28), extends ADR 0058, 0186

Summary: the settings, the keys and the logbook are read by one function (`shell::files::read_saved`), which renames a file that is there and does not read to `NAME.damaged` and warns in the log, so that the next save is not over the player's record; a photo is told as saved until its writing fails, then why it failed (`Flow::photo_lost`)

## Context

A search for errors thrown away found two that cost the player something.

- A logbook that did not read was an empty one, with nothing said, and the next match was saved over it: every match, win and honour
  gone for a comma. The settings and the keys were read alike.
- The photo mode said "Saved to …" as the picture was taken. It is packed and written a second later on a thread of its own, and a
  full disk or a folder it may not write to went to the log alone.

## Decision

- `read_saved` gives the JSON object kept in a file, or none. A file that is there and does not read is first renamed beside itself,
  over one put aside before. The player starts from the defaults, as before.
- `Photo::lost` gives a failed writing's reason once, and the flow puts it on the line that said where the picture went.

## Consequences

- A file another program holds shut may not be renamed either: the log then says so, and the next save may still be over it.
- A file of keys over its size limit is left where it is and not read, as before.
