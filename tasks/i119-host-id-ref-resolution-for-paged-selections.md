---
n: 119
title: Host id↔ref resolution for paged selections
status: open
sev: un
src: backlog
kind: '[feat]'
area: Task 51–53 carry-forwards (2026-08-06)
created: '2026-08-06'
updated: '2026-10-08'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

Ctrl+A
and multi-row drag in the paged views (chrono/by-ID/signal) cover
only the loaded page; a cursor scrolled out of a paged window
restarts at row 0. Both want a host command resolving row ids
beyond the page.
