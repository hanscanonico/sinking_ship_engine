# 0579 — Private unless another file names it

Status: accepted (2026-12-27)

Summary: a function, type or constant named in one file only is private, so that the compiler says when nothing uses it; what only a test uses stands in that test's module; items used across a crate stay `pub`

## Context

The compiler warns of unused code, but never of a `pub` item of a library: something outside might use it. 620 items over
the workspace were `pub` and named only in their own file. Made private, fifteen of them turned out to be used by nothing but their own
file's tests, and shipped: the ocean's transform written again in Rust, an arm's bones, a count of evictions.

## Decision

- An item no other file names has no `pub`. A type that a `pub` signature shows stays `pub`, as the compiler asks.
- A helper only the tests call stands in the tests' module, as an `impl` there if it is a method. What was there only to be tested goes,
  with its test.
- Items named in several files of one crate stay `pub`. Narrowed to `pub(crate)` as a trial they gave two more finds, at the price of some
  830 lines in 287 files that every open branch would meet. The trial is worth repeating now and then; its edits are not worth keeping.

## Consequences

- An interface shows what is used from outside its file, and a use removed leaves a warning where the code can go.
- `drawing_reached.txt` still tells of `drawing`'s functions that only tests in other files reach.
