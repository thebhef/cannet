---
n: 97
title: '`cannet-server` (Phase 2+): multi-client support'
status: open
sev: un
src: backlog
kind: '[feat]'
area: Host crates, wire, and sidecar
created: '2026-06-10'
updated: '2026-10-08'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

Phase 2 is
single-client per server; a second connection is rejected with
`Error::BUSY`. Lift this when there's a real use case (e.g. a second
GUI session or a CI watcher tailing alongside a developer): server
fans out received frames to all connected clients, and arbitrates /
interleaves transmits on the same interface from multiple clients.
