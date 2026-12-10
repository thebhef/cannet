---
n: 5
title: 'Roadmap #1, task 121, looks already settled by ADR 0061'
status: done
sev: md
kind: Plan vs code drift
area: plans, roadmap
released: Unreleased
created: '2026-12-10'
updated: '2026-12-10'
found: 10 Dec 2026, roadmap pass at a5511d7; resolved on doc-closeout-2 (c09c27c)
---

### Resolved on doc-closeout-2 (`c09c27c`)
Task 121 is off the roadmap. It moved to `plans/tasks/pending-closeout/`, its remaining work was folded into task 160's audit (the task named for ADR 0061, "Only the Wire Writes Data"), and the owner **accepted** it in the 6 Dec 2026 queue walk. The bridge dropping `Tx` frames pulled from the far side stays open as task 160 phase 2. See the imported items for tasks 121 and 160.

### Original report (at `a5511d7`)
The first item on the 0.10.x roadmap was task 121, "The Trace Tells the Truth About the Wire", reopened 30 Aug 2026 because `Tx` rows kept flowing after the CAN cable was pulled. The task file said it "needs grooming" and offered three shapes. `docs/adr/0061-only-the-wire-writes-data.md`, accepted 7 Oct 2026, had already picked a fourth: no row from any intent. Neither the roadmap entry nor the task file mentioned ADR 0061.
