---
n: 212
title: 'Task 42: Server Connection Security'
status: done
sev: un
src: history
kind: Task 42 · completed
area: Task history
released: v0.9.0
created: '2026-08-04'
updated: '2026-08-15'
found: Reconstructed from the git history of doc-closeout-2 (c09c27c)
ref: plans/tasks/0042-server-connection-security.md @ 68252eb^
prs:
- number: 249
  title: 'docs(plans): record the task-42 plan review and the task-41 criteria walk'
  state: merged
  merged: '2026-08-15'
  planning: true
- number: 250
  title: 'feat(server): mint, persist, and compare a bearer token'
  state: merged
  merged: '2026-08-15'
- number: 251
  title: 'feat(client): pin a server certificate and carry a token on every RPC'
  state: merged
  merged: '2026-08-15'
- number: 252
  title: 'feat(gui): remember a server''s pin, token, and insecure choice host-side'
  state: merged
  merged: '2026-08-15'
---

Opened 2026-08-04.

Protect the production cannet server's endpoint per
[ADR 0041](../docs/adr/0041-remote-connection-security.md): TLS
(rustls via tonic's `tls` feature) with an auto-generated self-signed
server certificate, trust-on-first-use fingerprint pinning in the GUI,
and bearer-token client auth. Binding non-loopback without TLS + token
becomes a startup error unless `--insecure`.

Removed from the roadmap on 2026-08-14 (`ab8abe4`); the task file was deleted on 2026-08-14 (`68252eb`) and lives in git history.

Last version: `plans/tasks/0042-server-connection-security.md` at `68252eb^`
