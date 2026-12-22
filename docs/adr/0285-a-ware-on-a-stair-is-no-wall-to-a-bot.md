# 0285 — What a body pushes aside is no wall to a bot when it lies on a stair

Status: accepted (2026-12-20)

Summary: What a body pushes aside is no wall to a bot when it lies on a stair: a prop that gives way, on a stair, is not stood in the bots' floors, so a ware pushed onto a stair no longer shuts it to every bot (the trawler's bots stuck 33 times against 17 before her wares); on a deck it stays a wall

Changes: builds on 0280

## Context

The bots' floors stand every solid prop as her cargo is stood: a top with sides, a wall to
whatever searches a way over the floor. That is right for a crate, which bowls a body over. It
was wrong for her wares and loose furniture (ADR 0255, 0280) once seats pushed them about: on
the trawler a ware ended on each of the two stairs down from her deckhouse roof, both stairs
were shut to every bot, and all eight stood on the roof walking at their targets into her
mast. Her bots stuck 33 times in 384 matches against 17 before her wares were solid. A body
walks down such a stair and pushes the ware before it.

Leaving every prop that gives way out of the bots' walls put her right (20) and the fleet
wrong (158 stuck against 140): a ware her wall backs holds a body (ADR 0280), and bots then
walked into those.

## Decision

A prop whose kind gives way, standing on a stair, is not stood in the bots' floors
(`BotFloors::honour`). On a deck it stays a wall to them, as her cargo is anywhere. The match's
own surfaces are as they were: this is what the bots take her for, not what holds a body.

## Consequences

- Over 1,920 bot matches 120 distinct bots stuck against 140: the trawler 17 against 33 (as
  before her wares), the barque 15 against 17, the steamer 72 against 74, the ferry 3 and the
  tug 13 as they were. Shoves landed +0.6%, bonuses taken +0.4%, seats out the same, eyes in
  her solids 119 against 134.
- A test stages a ware on a stair and on a deck and asks the bots' surfaces for it.
- The bots' own goldens did not move; the quick soak's digests that did are accepted.
- Tried on the same stuck bots and dropped: a bonus under a body's middle taken facing any way
  (206 stuck; with bots pressing for any bonus in reach 162, bonuses taken +22% and shoves
  landed -8.5%), and wares without a top to stand on (130, the trawler alone moving).
- A bot still takes a ware on a deck for a wall it must walk round, and still jumps none.
