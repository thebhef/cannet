---
id: b066
n: 143
title: The loopback sidecar link is unauthenticated for any local user
status: open
sev: un
src: backlog
kind: '[security]'
area: Host crates, wire, and sidecar
updated: '2026-12-10'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

The GUI's (and production server's) supervised sidecar
listens on loopback plaintext with no token, so any local user on
the machine can drive the CAN hardware through it. Pre-existing,
explicitly outside ADR 0041's scope (its boundary is the server's
public endpoint), but it is the same actuation risk that ADR's
threat model names — flagged by the Task 42 plan review (N22).
Options when picked up: pass a one-shot token via the sidecar's
stdin/env at spawn, or a Unix-socket/named-pipe transport.
