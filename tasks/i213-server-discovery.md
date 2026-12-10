---
n: 213
title: 'Task 43: Server Discovery'
status: done
sev: un
src: history
kind: Task 43 · completed
area: Task history
released: v0.9.0
created: '2026-08-04'
updated: '2026-08-15'
found: Reconstructed from the git history of doc-closeout-2 (c09c27c)
ref: plans/tasks/0043-server-discovery.md @ 68252eb^
prs:
- number: 253
  title: 'docs(task42): record the exit-criteria walk'
  state: merged
  merged: '2026-08-15'
  planning: true
- number: 254
  title: 'feat(server): register _cannet._tcp mDNS advertisement building blocks'
  state: merged
  merged: '2026-08-15'
- number: 255
  title: 'feat(gui): browse _cannet._tcp and hold the live server list host-side'
  state: merged
  merged: '2026-08-15'
---

Opened 2026-08-04.

Make cannet servers discoverable on the local network per
[ADR 0040](../docs/adr/0040-production-cannet-server.md): the
server advertises `_cannet._tcp` via mDNS/DNS-SD; the GUI browses and
offers a fuzzy-searchable server list beside the manual `host:port`
field, which remains the path to servers beyond the local subnet.

**Blocking prerequisite — cleared 2026-08-12.** The
evaluate-dependency pass picked **`mdns-sd` 0.21** for both register
and browse; `technology-inventory.md` carries the adoption and the
four rejections. The grooming note and status log below record what

…

Removed from the roadmap on 2026-08-14 (`ab8abe4`); the task file was deleted on 2026-08-14 (`68252eb`) and lives in git history.

Last version: `plans/tasks/0043-server-discovery.md` at `68252eb^`
