---
n: 173
title: File-backed series keyed per source file
status: open
sev: un
src: backlog
kind: '[model]'
area: GUI chrome and cross-cutting
created: '2026-10-08'
updated: '2026-10-08'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

`SignalKey::file`
is `(group number, signal)` and `fill_file_backed` fills a series
"once, completely", so two files' groups collide and a second file
cannot be added. Owner, 2026-10-06: *"ideally architecture wouldn't
force us to decide"* — namespace the key (and the pyramid manifest
row, and the plot picker) by source file so adding an MDF needs no
special case.
