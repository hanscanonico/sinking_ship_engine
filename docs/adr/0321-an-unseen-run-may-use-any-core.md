# 0321 — An unseen run may use any core

Status: accepted (2026-12-22); extends 0290; revised by 0349

Summary: An unseen run may use any core: Windows kept the process of a window not shown to the slow cores, where a soak held it at 2.4 s a tick; `gpu_lock::give_way` turns that throttling off, its priority still below normal; a film given up after 6 minutes takes 31 s

Changes: extends 0290

## Context

A run beside another goes unseen and gives way on the processor (ADR 0290). Beside a session's
soak such a run stalled for 2.4 s a tick: a film of 2 minutes of match was given up after 6 and a
half. It was put down to a busy machine, but the soak used 7 of its 20 threads and the film next
to none.

Windows keeps the process of a window not shown to the slow cores (power throttling). At a
priority below normal it waits there behind whatever else is kept to them, while the fast ones
stand idle.

## Decision

`gpu_lock::give_way` also turns the throttling of its execution speed off
(`SetProcessInformation`, `ProcessPowerThrottling`). Its priority stays below normal, so the
game played by hand still comes first on every core.

## Consequences

- Turned off in the stalled run itself, the film went on at once, from 0.002 of a core to over 2.
- The same film from the start: 31 s.
- An unseen run draws more power. Nothing else is asked of the owner's game.
