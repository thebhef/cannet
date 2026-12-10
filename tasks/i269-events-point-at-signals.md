---
n: 269
title: 'Task 107: Events Point at Signals'
status: done
sev: un
src: history
kind: Task 107 · completed
area: Task history
released: v0.10.0
created: '2026-08-21'
updated: '2026-08-27'
found: Reconstructed from the git history of doc-closeout-2 (c09c27c)
ref: plans/tasks/0107-events-point-at-signals.md @ aaa1e77^
prs:
- number: 390
  title: Let an event say what it is about, and make a span a relationship
  state: merged
  merged: '2026-08-24'
- number: 392
  title: Carry an event's subjects in both capture formats, in one readable block
  state: merged
  merged: '2026-08-24'
- number: 393
  title: Say what an event is about, on the row, without letting the row grow
  state: merged
  merged: '2026-08-24'
- number: 394
  title: Let a gesture say what an event is about, without saying which gesture
  state: merged
  merged: '2026-08-24'
- number: 395
  title: Light up what an event is about, and record where phase 5 stopped
  state: merged
  merged: '2026-08-24'
  planning: true
---

Opened 2026-08-23.

Opened by owner instruction 2026-08-21, during task 19 grooming:
*"I'd like to look at having events be associated with signals.
Currently I don't have this concept. But if you imagine looking at
dozens of events in a trace, you probably want to know what each
points at."*

Today an event references only a *moment* (`timestampNs`, plus
label / color / kind). This task gives an event an optional
**subject**, so a trace full of events tells you what each one is
about. Entirely new scope — deliberately **not** part of task 102
(the event surface: kinds, filtering, own view), which is fixed.

Removed from the roadmap on 2026-08-27 (`aaa1e77`); the task file was deleted on 2026-08-27 (`aaa1e77`) and lives in git history.

Last version: `plans/tasks/0107-events-point-at-signals.md` at `aaa1e77^`
