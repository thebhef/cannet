---
n: 4
title: No example produces moving signals without hardware
status: open
sev: lo
kind: Gap, not a defect
area: examples, docs
created: '2026-12-10'
updated: '2026-12-10'
found: 10 Dec 2026, screenshot capture; still holds at doc-closeout-2 (c09c27c)
---

`examples/ev-demo` is bound to PEAK hardware, and its RBS file sends fixed values, so it shows flat lines on a virtual bus. The website screenshots needed a scratch drive-cycle generator (about 120 lines of Python over the ev-demo DBCs) replayed through `debug replay`, which in turn needed the item 1 workaround.

That's not a defect, but a hardware-free "live" demo would help docs, screenshots and first-time users.

On doc-closeout-2 (`c09c27c`) the new `examples/ev-zonal` is a large-DBC fixture, also bound to PCAN, so the gap remains.

### Options
- Commit the generator and a demo BLF under `examples/` once item 1 is fixed.
- Use the planned RBS external value source (task 28; see item 7).
