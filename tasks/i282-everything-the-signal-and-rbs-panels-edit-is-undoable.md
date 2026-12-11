---
n: 282
title: 'Task 129: Everything the Signal and RBS Panels Edit Is Undoable'
status: done
sev: un
src: history
kind: Task 129 · completed, no task file
area: Task history
released: v0.10.0
created: '2026-08-30'
updated: '2026-08-31'
found: Reconstructed from the git history of doc-closeout-2 (c09c27c)
ref: commit 24e76fb
prs:
- number: 450
  title: Everything the Signal and RBS panels edit is undoable
  state: merged
  merged: '2026-08-31'
---

Roadmap-only task, no task file. A fourth undo stack carries the Signal and RBS panels' host-owned document edits as step/inverse pairs; ADR 0058 amends ADR 0050 so the undo boundary is document edits vs runtime actions.

Landed in `24e76fb` on 2026-08-30.
