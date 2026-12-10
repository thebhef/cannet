---
n: 68
title: '"Save current layout as my default" is a default *project*, not a default layout'
status: open
sev: un
src: backlog
kind: '[feat]'
area: GUI chrome and cross-cutting
created: '2026-08-04'
updated: '2026-10-08'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

Task 45 Stage 5 listed a seed
layout among the defaults with no way to change them.
`seedDefaultLayout` (`App.tsx`) is the hard-coded one — one trace
element, its panel, and the project panel — and it is genuinely not
adjustable. Storing a dockview blob does not fix it: every
content-bearing panel binds to an element by
`params.elementId`, and the elements are project content (a plot's
series, an RBS element's file, a filtered trace's predicate). Restore
a saved layout into an empty registry and `useElementPanel`'s
`ensure(elementId, kind)` creates each one *empty*, so the layout you
saved is not the layout you get — the failure is silent and looks
like data loss. Two shapes, and the second is the one worth having:
- **Layout-only, with elements synthesised per panel.** Cheapest to
  build and the one described above: panels return, their contents do
  not. Would need the seed to strip or re-key element-bound panels
  and a rule per panel kind for what an empty one means.
- **A default project template.** A `.cannet_prj` nominated as what
  **New project** starts from — one path-valued setting plus a "Save
  as template" action. The real work is the file-reference story:
  ADR 0030 makes a project's DBC / `.cannet_rbs` references relative
  to *its* directory, so a template instantiated into a different
  project directory has to decide what happens to each reference, and
  ADR 0042 §2 forbids writing into a directory the user did not name.
  Also needs a scope decision (user, surely) and an answer for buses
  and bindings a template names.

Either is a task with an ADR question in it, not a settings row.
