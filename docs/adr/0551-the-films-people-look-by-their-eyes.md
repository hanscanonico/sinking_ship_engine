# 0551 — The film's people look by their eyes, and move no faster than people do

Status: accepted (2026-12-25)

Summary: intro film's people in motion: a head turned to somebody is aimed by its eyes and no longer by its neck's joint, 8.5 cm under them (`aimed` in `extras.rs`); it goes by the angle it has to turn, its eyes first (`Regard`), and past what is right behind it not at all; two moves half a turn apart are mixed by the way their rest lies (`mixed`); a reach stops at an arm's length, what is held glides from hand to hand, a collarbone keeps its joint; a report lists whoever goes faster than people do (`the_films_people_too_fast`)

Changes: revises 0369 (how one looks), 0431 (how a hand gets where it is told), 0501 (two that look at each other)

## Context

The two of them hold each other in five shots and in none of them did their eyes meet: each looked over the other's
brow. I had put it down to where the seated eyes stand, and moved those. It was the aim: a head was turned until its
neck's joint pointed at the other's eyes, and from a hand's breadth off that is twenty degrees too high.
Reviewers also wrote "puppets" of moments that no still shows. Measured frame by frame, a head went by its own ear in
a thirtieth of a second, and a hand crossed two metres in one frame.

## Decision

- **What is aimed is the line of the eyes**, not the joint they turn on. From four metres off there is no difference.
- **A look takes the time its angle asks**, and a quarter of a second lies between two people who hear one thing.
- **Nothing is told by the point between two looks.** That point may lie inside a head; it is the head's turn on its neck
  that goes from the one to the other, and what lies right behind is lost on one side before it is found on the other.
- **Limits are those of a body**: heads 9 rad/s, hands 5 m/s about the breast, feet no faster than one and a half times
  their gait's own pace. The report prints what goes over; what a wave throws may.

## Consequences

- A still hides all of it. Run the report (`cargo test --profile play -p last_one_dry --lib -- --ignored --nocapture
  too_fast`) after moving anybody.
