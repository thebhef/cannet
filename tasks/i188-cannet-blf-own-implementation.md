---
n: 188
title: 'Task 10: `cannet-blf` Own Implementation'
status: done
sev: un
src: history
kind: Task 10 · Phase 10 of the original plan
area: Task history
released: v0.2.0
created: '2026-06-10'
updated: '2026-06-10'
found: Reconstructed from the git history of doc-closeout-2 (c09c27c)
ref: plans/phased-implementation.md @ 8015748^
prs:
- number: 17
  title: implement blf crate
  state: merged
  merged: '2026-06-10'
---

Status: **shipped.** Replaced `cannet-blf`'s `blf_asc` wrapper with
our own focused BLF reader / writer per
[ADR 0009](../docs/adr/0009-dbc-blf-readers.md). Retired the third-
party Rust BLF crate from the dep tree, unlocked `GLOBAL_MARKER`
write so notes live inside the BLF per
[ADR 0010](../docs/adr/0010-no-sidecar-files.md), and gave us the
typed-write surface for the rest of the desired BLF object catalogue
([feature support matrix](../docs/blf-feature-support.md)).

What shipped (five steps, each landed as its own working slice):


…

Planned as Phase 10 in `plans/phased-implementation.md` (removed in `8015748`, 10 Jun 2026); phases 1–13 are tasks 1–13.

Landed with phases 10–13 before the plan moved to task files.
