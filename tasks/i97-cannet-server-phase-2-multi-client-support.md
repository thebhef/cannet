---
n: 97
title: '`cannet-server` (Phase 2+): multi-client support'
status: doing
sev: un
src: backlog
kind: '[feat]'
area: Host crates, wire, and sidecar
created: '2026-06-10'
updated: '2026-12-10'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

Phase 2 is
single-client per server; a second connection is rejected with
`Error::BUSY`. Lift this when there's a real use case (e.g. a second
GUI session or a CI watcher tailing alongside a developer): server
fans out received frames to all connected clients, and arbitrates /
interleaves transmits on the same interface from multiple clients.

## Status log

- 2026-12-10 — status audit: in progress — virtual-bus mode is multi-client with fan-out (ADR 0021). Left: BLF replay still single-client; the owner may prefer to close this as superseded by ADR 0021.
