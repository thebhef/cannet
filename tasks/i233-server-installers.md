---
n: 233
title: 'Task 64: Server Installers, and the Server in the GUI Install'
status: done
sev: un
src: history
kind: Task 64 · completed
area: Task history
released: v0.9.0
created: '2026-08-11'
updated: '2026-08-15'
found: Reconstructed from the git history of doc-closeout-2 (c09c27c)
ref: plans/tasks/0064-server-installers.md @ 68252eb^
prs:
- number: 267
  title: 'docs(task64): phase 1 — evaluate cargo-packager for the server installers'
  state: merged
  merged: '2026-08-15'
  planning: true
- number: 269
  title: 'feat(server): add --sidecar-dir, env still winning'
  state: merged
  merged: '2026-08-15'
- number: 270
  title: 'feat(gui): ship cannet-server inside every GUI bundle'
  state: merged
  merged: '2026-08-15'
- number: 271
  title: 'docs(task65): record the token-passphrase feedback'
  state: merged
  merged: '2026-08-15'
  planning: true
---

Opened 2026-08-11.

Give `cannet-server` the same class of installers the GUI has, and
make every GUI install a potential server host.

Today (Task 41) the server ships as bare per-OS archives
(`tar.gz`/`zip`: binary + frozen sidecar onedir) beside the GUI's
real installers (`.dmg` macOS, `.msi`/NSIS `.exe` Windows). This task
closes that gap.

Removed from the roadmap on 2026-08-14 (`68252eb`); the task file was deleted on 2026-08-14 (`68252eb`) and lives in git history.

Last version: `plans/tasks/0064-server-installers.md` at `68252eb^`
