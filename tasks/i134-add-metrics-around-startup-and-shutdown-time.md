---
n: 134
title: add metrics around startup and shutdown time;
status: open
sev: hi
created: '2026-12-09'
updated: '2026-12-09'
found: 9 Dec 2026
---

### What happens

it takes a long time to load cached signals
the ui still isn't super responsive sometimes during load
it takes a long time to import a full BLF and signals don't _render_ quickly

### Suggested fix

- add automatable performance tests around startup/shutdown; these worked for the steady-state perf improvements
- render signal _then_ generate cache? fill in pyramids after providing the series needed right now (might be possible to do this on startup too and display quickly, only paying to fill out pyramids when the user zooms)
