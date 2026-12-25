# 0504 — Bots wade the shallows

Status: accepted (2026-12-25)

Summary: Water no deeper than 0.3 m (`WalkGraph::SHALLOW`) closes no way to a bot and is no danger to it, as to a player who walks through it; a bot already deeper than that still wades water no deeper by `BotFooting::DEEPER`

Changes: amends 0228 (its rule now holds only past the shallows)

## Context

Bots that climbed aboard the tug from the sea stood pressed in the half metre between a stair's
side and the rail, 20 s and more at a time (seed 76, seat 2). A person walks out of there in 0.6 s. They
looked wedged, and a way out of the gap was written for them; followed tick by tick, they had one
and would not take it. The deck inboard was awash, any water was a danger to a bot with dry feet,
and each think pushed it back to the rail. The same rule closed every doorway and stair whose end
was wet at all.

## Decision

- **A depth, not a film**: a way's ends and the floor ahead are asked for water 0.3 m up, below the
  knee. A bot heads through what a player would.
- **No creeping deeper**: ADR 0228 lets a bot with wet feet go on where it deepens by less than
  0.1 m. On a gentle slope that led one in the shallows out to sea a step at a time, so it holds
  only for a bot already past them.
- **The way out of the gap is dropped**: with this rule alone the tug has as few stuck bots.

## Consequences

- 3,840 matches before and after: stuck 50 to 34 (the tug's 22 to 1), shoves landed 1.965 to 1.973
  million, bonuses taken 486,747 to 489,315, seats out the same. Falls 74,891 to 77,041.
- The trawler's stuck bots went from 13 to 20: most are at one stair's head by (10, 0, -1.8), where
  they stuck before; that is not mended here.
- Six tests held a bot to turning from any water: they now ask it of water past the shallows.
- The bots' own goldens and all 20 of the soak's digests move.
