---
n: 1
title: Replaying a recorded BLF with `debug replay` shows nothing in the GUI
status: open
sev: hi
kind: Reproduced in the GUI
area: cannet-server replay, GUI trace store
created: '2026-12-10'
updated: '2026-12-10'
found: 10 Dec 2026, screenshot capture; still holds at doc-closeout-2 (c09c27c)
---

### What happens
Connect the GUI to `cannet-server debug replay <file.blf>` and every frame is dropped. System Messages says "dropping frames stamped before the session start". This includes the repo's own `examples/cannet-demo.blf`, which the README's "Phase-2 client / server demo" section tells you to replay.

### Cause
Not the generated BLF. Two correct-looking pieces don't fit together:

- The replay pump emits each frame with its **recorded** timestamp, only shifted by whole laps (`crates/cannet-server/src/server.rs`, the pump loop, about line 367). Pacing uses wall time, but the stamps stay on the BLF's own clock.
- A live session's origin is the wall-clock time of connect, and `TraceStore::append` drops every frame stamped before it (`apps/gui/src-tauri/src/trace_store/mod.rs`, about line 519). That drop exists on purpose, to discard in-flight frames after a Clear; task 155 only made it loud.

So any BLF recorded before the moment you connect is discarded whole. `cannet-demo.blf` starts at the Unix epoch (1 Jan 1970), so it can never show. The screenshot run only worked because its generated BLF was stamped a few seconds in the future.

### Reproduce
```
cargo run -p cannet-server -- debug replay examples/cannet-demo.blf --bind 127.0.0.1:50055 --rate 1.0
# then open any project whose bus is bound {kind: remote, server: 127.0.0.1:50055, interface: blf:0}
# and connect: the trace stays empty and System Messages shows the drop warning
```

**Confirmed in the GUI** on `doc-closeout-2` (`e098d9e`), 10 Dec 2026: the toolbar reads "Connected 1/1 · 0 frames" and the log has `WARN session: dropping frames stamped before the session start — first on bus pt at 0 ns, 499133.2 h before the origin`.

### Suggested fix
Have `debug replay` rebase timestamps onto the wall clock: stamp each frame with `now_at_lap_start + (t[i] − t[0]) / rate`. That keeps the recording's spacing, matches what real hardware produces, and makes the README demo work again. Add a test that a replayed frame is stamped at or after the subscribe time. Alternative if recorded stamps must be kept for some test: a `--keep-timestamps` flag, off by default.

### Rechecked on doc-closeout-2 (`c09c27c`)
Still holds. The replay pump in `crates/cannet-server/src/server.rs` still shifts recorded stamps by whole laps only, and the drop warning is now emitted from `apps/gui/src-tauri/src/emitters.rs` (about line 195).
