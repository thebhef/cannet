---
n: 102
title: Phase 13 live / hardware sign-off (deferred from the Phase 13 exit criteria)
status: open
sev: un
src: backlog
kind: '[test]'
area: Host crates, wire, and sidecar
created: '2026-06-10'
updated: '2026-10-08'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

The virtual-bus + bridge surface is code-complete and
covered by unit / integration tests, but three exit criteria need a live
run and were deferred here for an ad-hoc verify-and-bugfix pass rather
than blocking the phase:
- **Bridge configs end-to-end** via
  [`servers/cannet-local-sidecar/SMOKE.md`](../servers/cannet-local-sidecar/SMOKE.md):
  passive monitor (physical Rx on allocated participants, allocated TX
  not forwarded), full bidirectional bridge against real hardware, and
  the cross-server / CAN-over-IP gateway (Server A bridges Server B's
  `virtual:bus0` factory).
- **Two GUIs, one virtual-bus server**: each subscribes, receives a
  distinct allocated id, and sees the other's transmissions as Rx.
- **Frame timing**: a 500 kbps bus measurably staggers sustained
  fan-out by the computed frame duration (back-to-back frames don't
  collapse to one timestamp).
Fold into the CI server-conformance suite above, or run as a focused
pass, once a rig is available.
- **Task 14 RBS test matrix, live legs.** The RBS exit criteria's
  send matrix (Tx rows with fields filled in over `local-virtual-bus`,
  hardware (sidecar) interfaces, and FD frames) is covered at the
  model layer by `rbs.rs` / `transmit_frames.rs` unit tests; the
  hardware-interface leg and an end-to-end FD-on-wire run need the
  same rig as the rest of this sign-off pass.
