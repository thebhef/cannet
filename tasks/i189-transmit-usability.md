---
n: 189
title: 'Task 11: Transmit Usability'
status: done
sev: un
src: history
kind: Task 11 · Phase 11 of the original plan
area: Task history
released: v0.2.0
created: '2026-06-10'
updated: '2026-06-10'
found: Reconstructed from the git history of doc-closeout-2 (c09c27c)
ref: plans/phased-implementation.md @ 8015748^
prs:
- number: 20
  title: improve usability of TX panel
  state: merged
  merged: '2026-06-10'
---

Status: **shipped.** Made the transmit panel's signal editing
actually work and reshaped the panel around the real workflow
(interactive multi-frame poking) rather than a per-frame form. The
prior panel let the user type raw hex into `dataHex` and pick an
enum signal's raw value from a dropdown that copied a single byte
into the payload; numeric signals had no input at all. A frame with
a multi-byte signed signal or a big-endian message was unsendable
without computing bytes by hand. The form-shaped layout (one frame
in the sidebar, one tall form on the right, hex-string editor

…

Planned as Phase 11 in `plans/phased-implementation.md` (removed in `8015748`, 10 Jun 2026); phases 1–13 are tasks 1–13.

Landed with phases 10–13 before the plan moved to task files.
