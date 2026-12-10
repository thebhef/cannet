---
n: 210
title: 'Task 38: MDF (MF4) Import and Export'
status: done
sev: un
src: history
kind: Task 38 · completed
area: Task history
released: v0.9.0
created: '2026-07-25'
updated: '2026-08-15'
found: Reconstructed from the git history of doc-closeout-2 (c09c27c)
ref: plans/tasks/0038-mdf-import.md @ 68252eb^
prs:
- number: 256
  title: 'docs(task43): record the exit-criteria walk'
  state: merged
  merged: '2026-08-15'
  planning: true
- number: 257
  title: 'build: bump the pinned Rust toolchain to 1.97.1'
  state: merged
  merged: '2026-08-15'
- number: 258
  title: 'feat(gui): add scan_mdf_channels + import_mdf host commands'
  state: merged
  merged: '2026-08-15'
- number: 259
  title: 'feat(gui): file-backed provenance in the signal cache'
  state: merged
  merged: '2026-08-15'
- number: 260
  title: 'feat(mdf): write captures back out as sorted, finalized MDF 4.10'
  state: merged
  merged: '2026-08-15'
- number: 261
  title: 'docs(plans): open task 64 — server installers'
  state: merged
  merged: '2026-08-15'
  planning: true
---

Opened 2026-07-25.

Read **and write** ASAM MDF 4.x bus-logging files, so MDF
**round-trips**: a capture read in can be written back out.

Import: target the logger-file shape (raw `CAN_DataFrame` bus events,
as written by CSS Electronics CANedge, Vector loggers, python-can):
frames in, decoded with the project DBCs — exactly the BLF import
flow. The existing `CanFrameSource` seam absorbs this without model
changes.

Export: write a capture back out as MDF 4.x. Why MDF as the export
format: vendor-neutral and read by every major toolchain, and better
equipped than BLF for

…

Removed from the roadmap on 2026-08-14 (`ab8abe4`); the task file was deleted on 2026-08-14 (`68252eb`) and lives in git history.

Last version: `plans/tasks/0038-mdf-import.md` at `68252eb^`
