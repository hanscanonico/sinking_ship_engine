# 0581 — A number told in Rust and in a shader is held to be one

Status: accepted (2026-12-27)

Summary: a compute step's group size is read from its shader and never written in Rust; any other number told in both, or in two crates that may not depend on each other, is held equal by `game/client/tests/shader_numbers.rs`, which also finds the ones nobody listed

## Context

Some numbers must be the same in Rust and in a shader: which bit says that a lamp's shadow holds people, how deep her water is told, how
large the sky's tables are. Many were held by a test, each in its own way. Others were held by a comment, or by nothing. Change one side
of such a pair and everything compiles, every test passes, and the picture is wrong.

A compute step had a worse one. Its shader says how many texels a group works on, and Rust divided by that number again, by hand, at each
of some 25 places. Too large a divisor there, and part of a picture is never worked out.

## Decision

- **A group's size is told once, in the shader.** `compute::Step` reads it from the source as its pipeline is made, and is told what to
  cover: `Covers::Texels`, or `Covers::Groups` for a step whose threads are not texels (a row's transform, the directions seen from one
  texel). A test holds every step's to what naga reads.
- **Any other pair is a line in `SAME`** (`game/client/tests/shader_numbers.rs`): two places, by file and name. It reads both sources as
  text, so it reaches a private constant, a shader and any crate alike.
- The same test fails on a shader's number that another file tells under the same name, unless `SAME` lists the two, a test beside them
  writes `const NAME`, or `APART` says it is chance or nature's. A pair under two names is not found: list it as it is made.
- Tests that already hold a pair stay as they are.

## Consequences

- Putting Rust's numbers into the shaders as they are composed would leave no pair at all, but not for the numbers of `drawing`, which the
  engine may not know, and a shader would no longer read by itself.
- The film's five constants for gravity are `drawing::maths::GRAVITY`.
