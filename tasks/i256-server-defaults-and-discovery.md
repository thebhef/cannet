---
n: 256
title: 'Task 94: Server Defaults and Discovery Reachability'
status: done
sev: un
src: history
kind: Task 94 · completed
area: Task history
released: v0.10.0
created: '2026-08-20'
updated: '2026-08-27'
found: Reconstructed from the git history of doc-closeout-2 (c09c27c)
ref: plans/tasks/0094-server-defaults-and-discovery.md @ aaa1e77^
prs:
- number: 367
  title: A server advertises only the addresses its bind actually serves
  state: merged
  merged: '2026-08-24'
---

Opened 2026-08-23.

> **Status 2026-08-23 — code-complete, awaiting acceptance.** Landed
> 2026-08-21 on the chain (nothing has merged). The four exit criteria are
> walked in the status log, all met. Findings still owed a verdict:
> owner-review-queue 1.8 (the `--no-tls` blast radius) and 1.9 (the second
> firewall prompt, FYI).

Opened by owner instruction 2026-08-20, from 0.9.0 usage feedback.
Three observations, one theme: **getting a server reachable is harder
than it should be, and discovery lies about it.**

> - manage servers should be accessible from project view; button to

…

Removed from the roadmap on 2026-08-23 (`265c397`); the task file was deleted on 2026-08-27 (`aaa1e77`) and lives in git history.

Last version: `plans/tasks/0094-server-defaults-and-discovery.md` at `aaa1e77^`
