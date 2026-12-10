---
n: 71
title: The project schema version is declared twice
status: open
sev: un
src: backlog
kind: '[cleanup]'
area: GUI chrome and cross-cutting
created: '2026-08-04'
updated: '2026-10-08'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

`PROJECT_SCHEMA_VERSION` is `7` in
[`project.rs`](../apps/gui/src-tauri/src/project.rs) and `7` in
[`types.ts`](../apps/gui/src/types.ts); `gatherProject` stamps the TS
copy into the struct it hands to `save_project`. The host is the side
that owns the version — `parse_versioned` is its check — so it could
stamp the field on write and the frontend could drop the constant.
Task 45's duplicates list carried this as item 6 and closed without
collapsing it: it is on the project-file write path, not in the
settings store, so folding it into a settings task would have been
scope creep. The change is small; the churn is in `Project`'s TS
shape (`schema_version` becomes optional on the way in) and the
fixtures that name it.
