---
n: 72
title: Detect-and-focus when a project is already open
status: open
sev: un
src: backlog
kind: '[feat]'
area: GUI chrome and cross-cutting
created: '2026-08-04'
updated: '2026-10-08'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

Task 47
leaves re-opening an already-open project directory as undefined
behaviour, because doing it properly needs single-instance /
inter-window messaging the app does not have. `tauri-plugin-single-
instance` is the obvious candidate (the app already depends on
`tauri-plugin-dialog` and `tauri-plugin-window-state`, so it is not a
new *kind* of dependency), but it answers the per-*process* case — a
second app launch — and not the per-*project* case where one process
is asked to open a directory it already holds. Needs an
`evaluate-dependency` pass and a `technology-inventory.md` entry
before adoption. Picking this up removes an undefined behaviour, so
it is worth doing before the project-directory concept is load-bearing
for many users.
