# ADR 0024 — Trace timing: one origin, elapsed time, how time renders

Status: accepted (2026-06-01); amended (2026-06-30) — replaced the
per-trace re-zero display model with a single application-level origin
rendered as elapsed time; amended (2026-08-19) — where an *imported*
capture's origin comes from: the file states the timeline, and the
session origin is the earliest timestamp the import brings in; amended
(2026-10-07) — rule 4's calendar-time reading now renders through the
user's `date_time_pattern` setting (ADR 0062) rather than a fixed
`toLocaleString`; amended (2026-10-14) — rule 2: every renderer shows
the same instant, read as elapsed time or — under the app-wide
`time_display = calendar` setting — as calendar time. The history
below describes the current decision;
the superseded per-trace-offset rendering is recorded under "Rejected
alternatives."

## Decision

cannet has one **session buffer** and any number of **traces**
rendered over it. A trace is a window into the session buffer. The
trace view (the row-table panel) and the plot panel are two renderers
of a trace; they share one timing model, and that model has a single
origin for the whole application.

1. **The session buffer has a start time** — the one origin. It is
   set when the session buffer starts and when it is cleared, stored
   as wall-clock seconds (Unix epoch). A buffer that has never been
   started has no start time.

2. **Every renderer displays the same instant, as elapsed time since
   the origin or — under `time_display = calendar` — as calendar time
   through the date/time pattern; one app-wide choice, never per
   view.** A row, a plot x-axis tick, an event marker — each reads
   `frame.timestamp − session_start` as elapsed time, or names the
   instant `frame.timestamp` through the user's `date_time_pattern`
   (ADR 0062). That is the only formula, there is exactly one
   `session_start` for the application, and no trace, panel, or
   renderer has its own zero or its own reading. A relative timeline
   (no wall-clock anchor — rule 4, `hasWallClockAnchor`) names no
   instant, so it reads elapsed under either setting. In calendar
   mode a table time cell shows the whole pattern plus the fraction
   digits the elapsed column would show (`format.ts::formatCalendarCell`);
   a plot's ticks read time of day with the leading fields the window
   shares dropped, and its x-axis title names the window's date(s)
   (`format.ts::calendarWindow`). Once the window touches more than
   one local day, the first tick and each tick on a later day than
   the tick before it lead with a short date — the fewest of the
   user's date fields that tell the window's days apart: the day
   inside one month, month and day inside one year, the year too
   across years. The free cursor's reading beside that title always
   carries that short date and always keeps its hour. Durations (Δt, a period) stay
   durations in both readings.

3. **Elapsed time renders as `[d:][hh:][mm:]ss.ffff`** — only the
   segments needed to span the magnitude, with a fractional digit
   count that follows the zoom: four digits at a 1 s span, one fewer
   per decade zoomed out (to 0, whole seconds, at an hour) and one
   more per decade zoomed in (to 9, nanoseconds). The x-axis ticks,
   the hover time, and the A/B cursor chips all share that one digit
   count; the Δt chip shares it too but never drops below three
   (milliseconds) — a span is what the cursors were placed to measure.
   A cursor outside the visible window pins its chip to the window's
   edge on its side, so the span stays readable, and clicking it pans
   the view to that cursor at the same span; with both cursors out of
   view no chips draw. The leading segment is unpadded (`5.8710`,
   `1:05.0000`); lower segments are two-digit zero-padded once a
   higher one is present (`2:00:03.5000`, `1:01:01:01.5000`).

Because the origin is shared, the same instant reads identically in
every panel: the trace table, the plot, and any event marker all show
the same elapsed value for a given frame.

## Where an imported capture's origin comes from

Live capture has an obvious origin — the wall clock at Connect or
Clear. An import does not: the timeline belongs to the file. Two rules
settle it, and they are the same rules on every import path.

4. **The file states the timeline; an unstated one is zero.** When the
   file names a start time — BLF's `measurement_start_time`, MDF's
   `hd_start_time_ns` — every timestamp the capture carries is that
   start plus the file's own offset, so the capture keeps absolute
   wall-clock time and the trace view can name the instant a frame
   happened. When the file states none (BLF's all-zero "unset"
   `SYSTEMTIME`; no start time to add at all) the capture is anchored at
   zero and reads as relative: elapsed time from the file's own
   beginning, naming no instant. It is one arithmetic either way — an
   unstated start supplies zero — not a special case, and
   `format.ts::hasWallClockAnchor` is how a renderer asks which kind of
   timeline it is looking at. On a wall-clock timeline, hovering a
   trace row's time cell names its instant as calendar time
   (`format.ts::formatCalendarTime`), rendered through the user's
   `date_time_pattern` setting (ADR 0062) rather than a fixed format —
   the plot's A/B cursor chips and x-axis tick labels read the same way
   on hover, through the same formatter, at the panel's x origin plus
   their x value. On a relative timeline none of them shows anything.

5. **The session origin is the earliest timestamp the import brings
   in.** Over *everything* on the capture's timeline: frames,
   file-backed signal samples, and events. Not the first timestamp read
   — no format promises that the earliest one comes first. BLF makes no
   ordering guarantee between objects at all; an MDF's earliest content
   is routinely a message-independent signal sample rather than a frame;
   and either format can carry an annotation ahead of its first frame.
   The import range (ADR 0046) bounds it: content outside the selected
   range is not part of the capture, so it neither renders nor moves the
   origin.

Rule 5 is what keeps rule 2's "rendered time is never negative"
true for imports, and it is not optional politeness — the buffer-side
guard in `TraceStore::append` *drops* a frame stamped before the
origin, so an origin above the file's earliest frame loses data
silently rather than rendering it negative.

## Why

A user looking at the same event in three places — a row in the trace
table, a vertical marker on the plot, a line in the events view — must
see one number. The cost of getting this wrong is concrete: a panel
showing `5.8710` for the frame the next panel labels `0.0000` destroys
the shared reference and is read as a bug.

The earlier model allowed each renderer to pick its own zero: a trace
could re-zero its time column on Clear / Stop+Start (a per-trace
offset), and the plot anchored its x-axis at the first frame in its
own window. The same event then showed up to three different times.
The single shared origin removes that whole class of confusion; the
absolute timestamp is still what filtering and the host work in, so
nothing of value is lost by not re-zeroing the display.

## Mechanics

Host-side (`cannet-gui::trace_store`):

- `TraceStore` holds `session_start_ns: u64` and exposes
  `start_session(session_start_ns)` and a `session_start_ns()`
  reader. `start_session` is called by `clear_trace_store` (Connect /
  Open / toolbar Clear all go through it) and by the replay pump on
  its first frame.
- `TraceStore::lower_session_start` moves the origin *down* without
  emptying the buffer — the correction rule 5 needs, since an import
  learns its earliest timestamp as it goes and the frames already
  appended have to survive. It never raises the anchor. The replay pump
  (`session::anchor_replay_session`) folds every frame into it, and
  `capture::settle_import_origin` folds in the file's events and
  file-backed signals before the signal fill.
- `TraceStore::append` drops any frame stamped strictly before
  `session_start_ns` — the buffer-side guard, so frames in-flight at
  the moment of Clear can't land in the new session with a pre-Clear
  timestamp.
- The `trace-grew` event carries `session_start_seconds` as an
  `Option<f64>`; the frontend treats it as the canonical, only origin.
  `None` means no session has started, which is a different fact from
  an origin of zero — the anchor a file with no stated start time
  produces. `TraceStore::session_started` is what separates them; a
  frontend that inferred "no origin" from a falsy zero made its
  renderers fall back to inventing one.

Frontend (`apps/gui/src`):

- `format.ts::formatElapsed(seconds)` renders the elapsed-time string;
  `formatTimestamp(ts, base)` is `formatElapsed(ts − base)`. Under
  `time_display = calendar`, `formatCalendarCell` and `calendarWindow`
  render the same instants as calendar time (rule 2).
- `useTrace` derives `baseTimestampSeconds = sessionStartSeconds` and
  every renderer subtracts it. The row table, the by-id table, and the
  events view pass it straight to `formatTimestamp`.
- The plot renders against the same origin: it passes
  `sessionStartSeconds` as `DecimatedRequest.origin`, so its x-axis
  `t = 0` is the session start (not the first frame in its window).
- `TraceState.traceStartOffsetSeconds` is **retained but dormant**. It
  is still set by per-trace Clear / Start-after-Stop, but it is no
  longer added to the rendered origin. Keeping the field (rather than
  deleting the machinery) leaves a per-view re-zero one wiring change
  away if it is ever wanted again, without resurrecting the
  multi-origin confusion in the meantime.

## Invariants

- **Rendered time is `frame.timestamp − session_start`, everywhere** —
  read as elapsed time, or under `time_display = calendar` as the
  instant it names; the reading is app-wide, so two panels never show
  the same frame in different readings. If two panels disagree about a
  frame's time, one of them is not using the session origin — a bug.
- **Rendered time is never negative.** Frames stamped before
  `session_start` are dropped by the buffer guard; if a negative time
  appears, the guard let a stale frame through — or something that is
  not a frame is being rendered against an origin that does not cover
  it. An import's origin covers everything it brought in (rule 5)
  precisely so the second case cannot arise.
- **No renderer invents an origin.** A panel with no origin to render
  against waits; it does not substitute its own window's first frame,
  its first sample, or the wall clock. Every such substitute was a
  second origin, and the panels disagreed.
- **A new session start re-zeroes every panel in the same render.**
  There is one number to change and no per-view state to reconcile.
- **A scrolling view's viewport position is a function of _time_, not
  of data arrival.** Following the live edge means the window's right
  edge advances with elapsed real time (`advanceLiveEdge`), with the
  data filling in behind it — not stepping to the newest frame's
  timestamp on each refresh. Data arrival is uncorrelated with when a
  view repaints, so stepping to it translates the whole view by a
  random amount per frame: every fixed-time feature (gridlines, enum
  tiles, their labels) judders in lockstep, and the jump scales with
  pixels-per-second, so zooming in makes it worse. Prediction alone is
  not enough, though: a clock corrected only once it has drifted _far_
  from the data may sit anywhere inside that tolerance, so the trace's
  leading edge wanders in the window — at a 1.5 s zoom a lead of even a
  few hundred ms is a visibly empty plot. So each update also pulls the
  edge a fraction of the way toward the data, which locks it to the
  data's rate (the offset decays to zero on a live bus) while still
  filtering arrival jitter. A hard resync is reserved for a capture
  re-anchor and for falling far enough behind that nudging can't catch
  up.
- **The live edge is a model fact, not an index lookup.** A scrolling
  view needs "the newest data that exists", which is _not_ the same as
  "the timestamp of the last row". Frames are stored in arrival order
  and a multi-bus capture interleaves deliveries, so the last row is
  routinely not the newest frame — a 23-hour two-bus capture dipped
  ~1.1 s and recovered, several times a minute. The store therefore
  maintains a running max (`RawStore::max_ts`), monotonic by
  construction, and the window's floor, that edge, and the store length
  are read together under one lock so the three describe the same
  instant. Defending in the view instead was considered and rejected: a
  view can only refuse to move backwards, it cannot recover the true
  edge, and every other consumer of the same number (the buffered-span
  readout, the time↔index search) would still be wrong.
- **Fetch cadence and redraw cadence are separate, and the window
  moves at most once per frame.** A view's data fetches run on their
  own loop (the plot's per-area resample); the *window* those fetches
  feed is one panel-level quantity, recomputed from one clock read and
  fanned out to every renderer in the panel at most once per animation
  frame. Sliding once per fetch instead is what makes the cost
  quadratic in renderers: with N stacked plot areas each reporting its
  own resample, every report pushed a new x window into all N canvases,
  N times per resample interval. The dedup that ought to have absorbed
  it cannot, because two areas reporting the "same" tick read
  `performance.now()` milliseconds apart and so derive two different
  windows — the redraw is real work for a difference nobody can see.
  Coalescing also removes the last coupling that stopped fetch rate
  from being tunable: with the slide on its own frame budget, fetching
  less often costs resolution, not smoothness.
- **A panel's x window is panel-wide.** Every renderer stacked in one
  panel requests the same visible slice and moves as one — there is no
  such thing as one area following the live edge while another sits
  parked in history. Panel-level state (the plot's `xSyncRef`) is what
  makes that true, and several behaviours depend on it: the coalesced
  slide above has one window to compute, and *Fit Data* cannot lean on
  a sibling area to keep the data extent fresh (see the plot's
  `fetchWindowExtent`).
- **The clock may predict past the data, but only by the resync
  tolerance.** That ceiling is what stops the window sliding on into
  empty space when a stream goes quiet, without needing a "has it
  stopped?" timer tuned between the longest gap between frames and the
  user's patience. It also means "no new data this tick" needs no
  special case: the common cause is a second plot area reporting the
  same tick milliseconds later, and treating that as a stall would
  discard the elapsed time between the two calls and rewind the edge
  once per extra axis.

## Consequences

- The trace view and the plot share the session origin, not just a
  hook. A new trace renderer (e.g. a statistics overlay) subtracts the
  same `session_start` and inherits the shared timescale for free.
- The frontend never holds an absolute "row 0 timestamp" of its own,
  and no renderer anchors on its window's first frame. Whatever zero a
  panel shows is `session_start`, derived every render.
- Per-trace re-zero is not a user-visible feature today. The dormant
  offset field documents that this was a deliberate removal, not an
  oversight.

## Rejected alternatives

- **Per-trace re-zero applied to the display** (the original decision
  here). A trace's *Clear* or *Stop→Start* captured "now in
  session-relative seconds" and rooted that trace's time column there.
  Looked like a useful escape hatch; in practice it meant two trace
  panels over the same buffer showed different times for the same
  frame. Superseded by the single origin; the offset field survives
  but is no longer a display input.
- **The plot anchoring its x-axis at its window's first frame**
  (`ts(winStart)`). This was a third origin — different again from
  both the session start and any per-trace offset — so the plot's
  marker for an event sat at a different time than the trace row for
  the same event. Replaced by feeding the session start as the plot's
  x-axis origin.
- **Per-trace "row 0 timestamp" captured as wall-clock.** An even
  earlier form, briefly used by the trace view: a third source of
  truth that drifted from the session start, re-broke on every panel
  mount, and silently survived session restarts — a frequent source of
  negative-time bugs.
- **Re-zero on Pause/Resume.** Conflates "stop streaming in" with
  "re-zero my view." Pause means freeze what I'm looking at; the time
  column should not jump.

## See also

- [ADR 0046](0046-one-ingest-pathway.md) — the single ingest seam the
  replay anchor lives on, and the `WindowedSource` filter that applies
  the selected import range — which bounds what rule 5's "earliest
  timestamp the import brings in" ranges over.
- `examples/time-origins/` — the fixture set that pins both import
  rules: a BLF with no stated start time, a BLF whose objects are out of
  timestamp order, and an MF4 whose earliest content is a signal.
- [ADR 0005](0005-dockview-panel-layout.md) — the panel host these
  renderers run inside.
- [ADR 0007](0007-uplot-plot-renderer.md) — the plot renderer; this
  ADR governs its time column and x-axis origin too.
- [ADR 0035](0035-timeline-event-model.md) — timeline events render
  through the same origin, so an event marker reads the same time in
  the trace, the plot, and the events view.
