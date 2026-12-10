---
n: 185
title: 'Task 7: System Messages'
status: done
sev: un
src: history
kind: Task 7 · Phase 7 of the original plan
area: Task history
released: v0.2.0
created: '2026-06-10'
updated: '2026-06-10'
found: Reconstructed from the git history of doc-closeout-2 (c09c27c)
ref: plans/phased-implementation.md @ 8015748^
prs:
- number: 9
  title: 'Phase 7: system messages'
  state: merged
  merged: '2026-06-10'
---

Plumb a structured log bus and a panel that surfaces it, before later
phases add sources (vendor sidecars, capture writer, perf events) that
all want a uniform place to talk to the user. Small, focused, and
exactly the kind of plumbing every phase from 8 onward leans on.

The architectural shape of the bus — bounded, session-scoped,
flood-protected, tee'd to `tracing`, plus the sidecar wire `Log`
envelope distinct from `Error` — is recorded in
[ADR 0014](../docs/adr/0014-host-system-log.md). Phase 7's scope
is the panel, the initial-source conversion, the unread indicator,

…

Planned as Phase 7 in `plans/phased-implementation.md` (removed in `8015748`, 10 Jun 2026); phases 1–13 are tasks 1–13.

Landed in `e683a41` on 2026-06-10.
