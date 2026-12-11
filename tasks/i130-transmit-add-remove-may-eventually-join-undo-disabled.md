---
n: 130
title: Transmit add/remove may eventually join undo — disabled on re-add
status: open
sev: un
src: backlog
kind: '[gui]'
area: Task 51–53 carry-forwards (2026-08-06)
created: '2026-08-30'
updated: '2026-10-08'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

The transmit panel has no undo (ADR 0058: values never
ride a chord). The owner's noted future direction: row / element add
and remove probably do belong in undo, with a re-added transmit row
**disabled regardless of its state before removal** — restoring
structure must not resume sending. Needs its own design pass; not
part of the current boundary. (Owner, 2026-08-29.)
