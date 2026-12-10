---
n: 187
title: 'Task 9: Trace Capture Persistence'
status: done
sev: un
src: history
kind: Task 9 · Phase 9 of the original plan
area: Task history
released: v0.2.0
created: '2026-06-10'
updated: '2026-06-10'
found: Reconstructed from the git history of doc-closeout-2 (c09c27c)
ref: plans/phased-implementation.md @ 8015748^
prs:
- number: 11
  title: 'Phase 9: trace capture persistence'
  state: merged
  merged: '2026-06-10'
---

Make captures persistable to disk and re-loadable, with user-placed
notes round-tripping through native BLF event records so captures stay
a single self-contained file readable by other BLF tools.

Scope:

- **Save Capture (BLF writer).** A top-level toolbar / project-panel
  action writes the **entire session buffer** to a single `.blf` file
  via `blf_asc`'s writer. Every frame on every bus, full capture, no
  per-trace slicing. Each logical bus becomes a numbered BLF channel;
  on re-import the Phase-6 channel → bus mapping step binds them back.

…

Planned as Phase 9 in `plans/phased-implementation.md` (removed in `8015748`, 10 Jun 2026); phases 1–13 are tasks 1–13.

Landed in `a4fe530` on 2026-06-10.
