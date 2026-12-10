---
n: 284
title: The closing window says it is writing the capture on every exit
status: open
sev: md
src: page
kind: Defect
area: Shutdown
created: '2026-10-07'
updated: '2026-10-08'
found: Owner, captured by hand; moved from the owner review queue
review:
- date: '2026-10-07'
  kind: ruling
  state: open
  by: review queue
  text: Owner-ordered fixed on this stack (queue § 2). Not started.
---

**The closing window says it is writing the capture on every exit**,
even when the project was opened from its cache and nothing was
captured (owner, captured by hand). `closing.rs::run_shutdown` flushes
unconditionally unless *Clear scratch cache on exit* is on; no
"nothing changed since load" check exists. Not started.
