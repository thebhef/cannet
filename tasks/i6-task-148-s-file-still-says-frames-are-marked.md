---
n: 6
title: Task 148's file still says frames are marked `undelivered`, which contradicts ADR 0061
status: open
sev: lo
kind: Plan vs code drift
area: plans, roadmap
created: '2026-09-20'
updated: '2026-12-10'
found: 10 Dec 2026, roadmap pass at a5511d7; rechecked on doc-closeout-2 (c09c27c)
---

### On doc-closeout-2 (`c09c27c`)
The roadmap half is resolved: task 148 is now in `plans/tasks/pending-closeout/`, as are its siblings 145, 146 and 147. The roadmap numbering now jumps from 11 to 13 instead.

Still open: `plans/tasks/pending-closeout/0148-connect-with-no-interface.md` still rules that transmit or RBS aimed at a `NoInterface` bus leaves frames "marked `undelivered`" (about lines 80 and 149). ADR 0061 amended ADR 0023 so that such frames leave **no row**, and `undelivered` appears nowhere in the Rust, TypeScript or Python sources. The code follows the ADR; the task file is stale.

The owner's latest word on 148 (6 Dec 2026 queue walk) is "I haven't seen this one work", so it is not accepted.

### Suggested fix
Correct the task file's ruling to match ADR 0061 before the hands-on check, so the owner checks for the right behaviour (no row), not an `undelivered` mark.
