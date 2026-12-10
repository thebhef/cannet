---
n: 50
title: '`goto.traceRow` — go to an absolute row by index'
status: open
sev: un
src: backlog
kind: '[idea]'
area: Trace view
created: '2026-08-23'
updated: '2026-10-08'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

Dropped from task 19 at grooming (owner ruling 2026-08-21): with the
event-merged chronological view, a raw row number is a shaky target
(display row ≠ frame index once events interleave) and no use case
named it. If it comes back, the pieces exist: the prompt
infrastructure from task 19 and `TraceView`'s `scrollTarget`
mechanism, routed per-panel.
