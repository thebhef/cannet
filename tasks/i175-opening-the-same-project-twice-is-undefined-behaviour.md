---
n: 175
title: Opening the same project twice is undefined behaviour
status: open
sev: un
src: backlog
kind: '[defect]'
area: Host crates, wire, and sidecar
created: '2026-10-08'
updated: '2026-10-08'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

A launch refused its project cache (held by another cannet) boots in
the unsaved project directory with an in-RAM store rather than
staying rooted in the held one. Owner, 2026-10-07: accepted for now;
define the behaviour when it matters. Detail: 0156 § Status log,
2026-09-23 phase 2.
