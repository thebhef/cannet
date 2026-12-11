---
n: 112
title: Frames may be stored out of timestamp order, and `frame_index_at_ns` assumes they aren't
status: open
sev: un
src: backlog
kind: '[cannet-gui / cannet-spill]'
area: Packaging and naming
created: '2026-07-30'
updated: '2026-10-08'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

Established
2026-07-30 from a 23-hour two-bus PCAN capture: the health log's
`buffer_s` deltas over 39 samples were `+1.1 x21`, `-1.1 x9`,
`+3.3 x5`, `+3.4 x2`, `+3.2 x2` — a +-1.1 s wobble (occasionally
2.2 s) on a quantity that can only be monotonic if its endpoints are.
The buses' deliveries interleave, so the last-appended frame is
routinely not the newest.

The *reporting* half is fixed: the store keeps a running max
(`RawStore::max_ts`), `first_last_ts` and `sample_signals` use it, so
`buffer_seconds`, the status line and the plot's follow-live edge are
monotonic again.

What is left is whether the underlying frame order is really
interleaved or the dip was only an artefact of reading index
`len - 1`. It matters because `frame_index_at_ns` binary-searches
`[first_index, len)` assuming ascending timestamps (ADR 0024's
time-index mapping): if frames genuinely are out of order, goto-time
and the truncation marker are subtly wrong too, and so is the
per-signal cache's `t_seconds` binary search on the legacy
`bus_id: None` "any bus" path. Settle it by instrumenting the pump for
a non-monotonic append; if real, the fix is ordering the multi-bus
merge, not patching the searches.

**The bus-scoped path is *not* safe against a disordered import**
(probed 2026-08-27, prompted by `examples/time-origins/`
`wall-clock-out-of-order.blf` showing its last-read frames earliest):
`partition_by_t`'s "one bus's frames arrive in order" precondition
holds live but not for a BLF whose objects are out of timestamp order
*within one channel* — the level-0 series then dips, and the
experiment (out-of-order appends t=5 s, 1.2 s, 3 s through
`SignalCacheStore::slice`) showed a `[4.5, 10)` window **dropping the
t=5 s sample it should contain** and every window serving
non-ascending `t_seconds`, which uPlot renders as a line doubling
back.

**Owner ruling 2026-08-27 (final, superseding a same-day sort-on-
import direction): out-of-order imports are accepted as-is.** A
disordered BLF imports in file order, must not choke anything, and
gets no special handling — no ingest sort, no reorder buffer, no
rank permutation, no pyramid insertion. The known consequences for
such a file (a plot window can drop an in-range sample, goto-time
lands approximately, the trace shows file order) are accepted:
disordered files are rare outside doctored fixtures, and "fix your
weird BLF" is the answer. Origin selection stays exact regardless
(the earliest timestamp anchors the session — ADR 0024, verified on
the fixture). What this item still owes is only its original live
half above: whether a *live multi-bus* capture genuinely appends
non-monotonically, which would put the same searches subtly wrong on
real captures nobody doctored.
