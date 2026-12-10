---
n: 98
title: '`cannet-wire` `Subscribe`: per-interface bus speed / FD config (`bitrate_bps`, `data_bitrate_bps`, `fd`, `listen_only`) travelling with the subscription'
status: open
sev: un
src: backlog
kind: '[wire]'
area: Host crates, wire, and sidecar
created: '2026-06-10'
updated: '2026-10-08'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

Phase 8 ships the sidecar adapter
with a typed `open(bitrate, fd)` slot but the wire `Subscribe`
envelope still carries only `interface_id` — the host applies a
per-interface configuration locally before subscribing. Promote
these to the wire so a transmit on a listen-only interface can
surface `TX_REJECTED` from the sidecar without a round-trip
config call, and so the BLF replay server can advertise the
bitrate the BLF was captured at. Additive proto change.
