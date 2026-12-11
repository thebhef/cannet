---
n: 180
title: 'Task 2: Client / Server Implementation'
status: done
sev: un
src: history
kind: Task 2 · Phase 2 of the original plan
area: Task history
released: v0.2.0
created: '2026-05-08'
updated: '2026-06-10'
found: Reconstructed from the git history of doc-closeout-2 (c09c27c)
ref: plans/phased-implementation.md @ 8015748^
prs:
- number: 4
  title: 'Phase 2: Implement gRPC wire protocol and remote server client'
  state: merged
  merged: '2026-06-10'
---

Split the data source from the GUI so the analyzer can run against a remote
bus, and establish the wire protocol that all later driver work will plug
into.

Scope:

- **Wire protocol in a new `crates/cannet-wire`.** Decisions
  (transport, encoding, service surface, envelope variants):
  see [`../docs/adr/0004-grpc-wire-protocol.md`](../docs/adr/0004-grpc-wire-protocol.md).
- **`crates/cannet-server`** — Phase 2's only supported input is BLF:
  the server loads a file at startup and streams it on a loop while
  clients are subscribed to its interfaces. Looping is a server-CLI

…

Planned as Phase 2 in `plans/phased-implementation.md` (removed in `8015748`, 10 Jun 2026); phases 1–13 are tasks 1–13.

Landed in `cdd53fa` on 2026-06-10.
