---
n: 96
title: '`cannet-local-sidecar` server: **TX hot path re-resolves the interface through the registry per frame**'
status: open
sev: un
src: backlog
kind: '[perf]'
area: Host crates, wire, and sidecar
created: '2026-09-18'
updated: '2026-10-08'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

(`server/service.py`'s
per-frame `self._registry.transmit(...)` → a locked dict lookup in
`server/shared_interface.py`, then the interface lock again inside
`_SharedInterface.transmit`) even though the session already knows
which interfaces it holds — two lock acquisitions plus a dict lookup
per frame on the highest-rate path. Cache the handle on the session.
(The pump around it has since changed — TX enqueues to a bounded
per-interface queue drained by a `_tx_pump` thread — but the
per-frame resolution is unchanged.) (2026-07-02 audit.)
