---
n: 109
title: Connect while already connected spins an error loop
status: open
sev: un
src: backlog
kind: '[cannet-gui]'
area: Packaging and naming
created: '2026-07-25'
updated: '2026-10-08'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

Clicking Connect (or `--connect-on-start` racing the
project's auto-connect) with a live session to the same address
produces a ~1/s retry cycle - `already connected` ERROR status,
`session ended`, reconnect - and each attempt pushes a ConfigureBus
the sidecar fails to apply (`reconfigure ... failed: open pcan ...`,
channel held by the live session). Traffic survives on the original
session but the status UI churns red and each successful re-connect
wipes the capture scratch. Observed repeatedly 2026-07-25 (19:24,
19:40, 00:47 UTC). Connect-when-connected should be a no-op (or a
clean reconnect), and the ConfigureBus push should not fire on a
rejected duplicate session.
