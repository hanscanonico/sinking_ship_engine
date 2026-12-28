# Architecture decisions

A file each, `NNNN-its-name.md`. `python tools/adr.py find WORD...` prints those holding every
word, `python tools/adr.py list` them all: number, date, status, summary. Read the ones that touch
what you change, and the later ones that revised them.

A new ADR takes the number `python tools/adr.py next` gives (no branch or worktree here has it, and
it is held for yours till you write it: ask for a second only then) and starts so, each on one line however long:

```
# NNNN — Its title

Status: accepted (YYYY-MM-DD)

Summary: what was decided, in the words one would look for it by

Changes: revises 0114 (which part), extends 0303
```

`Changes:` is left out when it changes none. The ADR writes nothing anywhere else but in the status
line of every ADR it changes, after its date: `superseded in part by N` (its main decision
replaced), `revised by N` (a part of it changed), `amended DATE` (an amendment section added in
place). `find` and `list` tell what revised an ADR whose own line does not say. `python tools/adr.py renumber OLD` moves one whose number another branch took first (ADR
0119). There is no table of them here (ADR 0364): two branches adding a row to it could not be
merged on GitHub.

Two ADRs share the number 0055 (written in parallel on 2026-12-09).
