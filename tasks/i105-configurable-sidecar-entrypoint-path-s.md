---
n: 105
title: Configurable sidecar entrypoint path(s)
status: open
sev: un
src: backlog
kind: '[sidecar]'
area: Packaging and naming
created: '2026-07-10'
updated: '2026-10-08'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

The host
resolves the sidecar *launcher* by fixed probe order (frozen binary
next to the GUI exe, then `uv`/`python3` dev paths) in
[`apps/gui/src-tauri/src/sidecar.rs`](../apps/gui/src-tauri/src/sidecar.rs).
The overrides that exist point at the sidecar *package* directory
(`CANNET_SIDECAR_DIR` / the `sidecar_dir` setting, env winning) and
at the driver module (`CANNET_DRIVER_MODULE` / `driver_module`) —
the launcher binary itself is still not overridable. Add an override
(env var and/or setting) that points cannet at a user-chosen
sidecar executable. Reinforces the LGPL §4 replace story (see
[`servers/cannet-local-sidecar/LICENSING.md`](../servers/cannet-local-sidecar/LICENSING.md)):
a user who swaps in a modified sidecar / `python-can` can point cannet
straight at it instead of editing files inside the frozen onedir.
