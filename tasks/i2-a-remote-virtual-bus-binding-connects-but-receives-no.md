---
n: 2
title: A `remote-virtual-bus` binding connects but receives no frames
status: done
sev: md
kind: Confirmed in code
area: GUI host connect path
released: Unreleased
created: '2026-12-10'
updated: '2026-12-10'
found: 10 Dec 2026, screenshot capture; fixed on doc-closeout-2 (c09c27c)
---

### Fixed on doc-closeout-2 (`c09c27c`)
`session.rs`'s `subscription_for` now builds the subscription with `Subscription::for_interface(interface, channel)`, which subscribes as a factory when the server lists the interface as one. A test near line 1584 covers the factory case. Nothing left to do here unless it fails in use.

### Original report (at `a5511d7`)
A project bus bound with `kind: "remote-virtual-bus"` to `cannet-server debug vbus` shows "Connected" but no frames arrive.

The binding kind was parsed but never read. `BindingKind::RemoteVirtualBus` is documented as "a factory subscription against a remote virtual-bus server" (`apps/gui/src-tauri/src/project.rs`, line 129), and README § project schema and ADR 0021 say the same. But the connect path built every subscription with `Subscription::new`, whatever the kind (`apps/gui/src-tauri/src/session.rs`, line 663 at `a5511d7`).

Related, already acknowledged in a comment: local virtual-bus bridges hard-code `allocates = false` (`apps/gui/src-tauri/src/local_buses.rs`), so a bridge to a factory id also needs a hand-edited project. Not rechecked.
