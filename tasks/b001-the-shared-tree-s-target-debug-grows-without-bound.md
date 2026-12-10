---
id: b001
n: 77
title: The shared tree's `target/debug` grows without bound
status: open
sev: un
src: backlog
kind: '[cleanup]'
area: CI / checks
updated: '2026-12-10'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

(43 GB on 2026-09-23, `incremental/` alone 18 GB, ~580 MB free before a
phase build). A periodic `cargo clean` or a CI-side cap, rather than
each phase rediscovering it. (0155 § Status log, 2026-09-23.)
