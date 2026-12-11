---
n: 211
title: 'Task 41: Production Cannet Server'
status: done
sev: un
src: history
kind: Task 41 · completed
area: Task history
released: v0.9.0
created: '2026-07-27'
updated: '2026-08-15'
found: Reconstructed from the git history of doc-closeout-2 (c09c27c)
ref: plans/tasks/0041-production-cannet-server.md @ 68252eb^
prs:
- number: 119
  title: virtualize dbc view to resolve performance issues
  state: merged
  merged: '2026-07-28'
- number: 124
  title: 'plot: use actual signal values for enum lane text'
  state: merged
  merged: '2026-07-31'
- number: 244
  title: 'docs(task41): pin the proxy-overhead perf criterion'
  state: merged
  merged: '2026-08-15'
  planning: true
- number: 245
  title: 'feat(server): move replay and vbus behind a debug subcommand'
  state: merged
  merged: '2026-08-15'
- number: 246
  title: 'feat(server): relay every RPC to an upstream, verbatim'
  state: merged
  merged: '2026-08-15'
- number: 247
  title: 'feat(server): pack a server archive per release leg, add Linux-only leg'
  state: merged
  merged: '2026-08-15'
- number: 248
  title: 'feat(perf): measure the hardware path through the production proxy'
  state: merged
  merged: '2026-08-15'
---

Opened 2026-07-27.

Make `cannet-server` the production cannet server
([ADR 0040](../docs/adr/0040-production-cannet-server.md)): a
headless CLI an operator launches on a server host to make that host's
CAN hardware reachable over the network. The server supervises the
frozen python-can sidecar ([ADR 0036](../docs/adr/0036-frozen-python-can-sidecar.md))
on loopback and **proxies its interfaces under their real identities**
at one network endpoint — hardware-server semantics
([ADR 0022](../docs/adr/0022-hardware-server-model.md)) pass
through unchanged. The GUI's contract stays "connect to an address";

…

Removed from the roadmap on 2026-08-14 (`ab8abe4`); the task file was deleted on 2026-08-14 (`68252eb`) and lives in git history.

Last version: `plans/tasks/0041-production-cannet-server.md` at `68252eb^`
