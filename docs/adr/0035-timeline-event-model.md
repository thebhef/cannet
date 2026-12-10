# ADR 0035 — Timeline events: one host-side model for markers across every timeseries view

Status: accepted (2026-06-28); amended (2026-10-04) by
[ADR 0060](0060-a-bus-fault-is-an-episode-the-sidecar-reports.md) —
bus-error episodes are reported by the sidecar and feed the bus-error
series; a capture holds at most N error frames per episode

## Context

The trace timeline ([ADR 0024](0024-trace-like-view-timing.md)) already
carries one kind of non-frame entity: user **notes**. A note is
`{ id, timestamp_ns, label }` — a labelled point on the timeline — held
host-side in a session-scoped `NotesStore`, rendered in the plot panel as
an event cursor plus an event list, and round-tripped to BLF
`GLOBAL_MARKER` records on Save / Open Capture (in-file, no sidecar —
[ADR 0010](0010-no-sidecar-files.md)).

Several pending capabilities want more of the same shape:

- a "history truncated here" marker when the disk-spill store drops its
  oldest history, shown in both the plot and the trace;
- message-bound markers (`EVENT_COMMENT`) created from a source message,
  colored and described, filterable by a user tag;
- those same markers rendered in the chronological/filtered trace, not
  just the plot;
- a global panel for browsing, filtering, and editing markers;
- utilities/extensions that scan the stream and emit markers for
  detected conditions (faults, contactor open/close, specific
  commands).

Left unmanaged these drift into per-feature one-offs: each view
re-derives "a labelled point on the timeline," and persistence, export,
and navigation get decided ad hoc per feature. The note feature already
embodies the right shape; the question this ADR settles is whether to
generalise it into one model or let each feature fork it.

## Decision

Establish a single **timeline-event model**.

1. **An event is a labelled entity on the canonical trace timeline**
   (`timestamp_ns`, [ADR 0024](0024-trace-like-view-timing.md)), carrying
   a **kind** and kind-specific metadata. The existing note is its first
   kind.

2. **The host owns it; it is global, not per-panel.** One session-scoped
   event store (today `NotesStore`) is the source of truth, observed by
   every view through change events — never copied authoritatively into a
   panel. This mirrors the existing note rule and CLAUDE.md's thin-views
   principle: a marker placed over a timeline is visible in every view
   over that same timeline because there is one model, not one per panel.

3. **Every history/timeseries view reads it.** The plot (cursor / line),
   the chronological and filtered trace (an event row), and the graph
   view all render events from the same store in their own coordinate
   system. A new timeseries view inherits events for free.

4. **Persistence is per-kind, and durable kinds persist with the
   scratch.** Events that belong to the capture are written into the
   disk-spill scratch ([ADR 0002](0002-disk-spill-store.md) DS-7) so a
   reopened spill restores them — not only a BLF round-trip. *Derived*
   events (e.g. the truncation marker, recomputed from the store's
   low-water mark) are **not** persisted; they regenerate on reopen.

5. **Export is per-kind, and durable kinds export to BLF** as
   `GLOBAL_MARKER` / `EVENT_COMMENT` ([ADR 0010](0010-no-sidecar-files.md)
   — in-file, no sidecar), the interchange home. System/ephemeral events
   (truncation) do not export: they are not user data.

6. **Events are navigable.** A single "goto event" primitive moves any
   timeseries view to an event's time, over the shared model.

7. **A singleton panel is the eventual home** for browsing, filtering,
   and editing events — lifecycle like the project / graph / system-
   messages panels — because events are global, not per-panel.

**Kinds are an open set.** A kind declares four things: is it editable, is
it persisted to the scratch, is it exported to BLF, and how does it
render. Named so far:

| Kind | Editable | Scratch | BLF | Source |
|---|---|---|---|---|
| note | yes | yes | `GLOBAL_MARKER` | user (exists) |
| truncation | no | no (derived) | no | disk-spill low-water mark |
| message-bound | yes | yes | `EVENT_COMMENT` | read from a capture file (no authoring gesture) |
| trigger | no | yes | `EVENT_COMMENT` | plot trigger fires |
| extension/utility | varies | varies | varies | detector output |

**The filter offers groups of kinds, not kinds.** A kind is a model
distinction — what an event is for, and which record it round-trips as.
A filter row is a *reader* distinction, and the two are not the same
list. `note` and `message-bound` differ only in the file record they are
written as, and nothing in the application authors the second, so a row
apiece offered a category the user cannot produce and cannot tell apart
on the row. `bus-error` and `truncation` are both things the tool found
rather than things anyone wrote. Two rows, then — **Notes** and
**Diagnostics** — with every kind in exactly one, since a kind left out
of the groups would be unreachable from the filter and stuck at its
default.

**Nothing is filtered out before the user asks.** Bus errors were once
hidden by default as noise. A fault that produces a hundred thousand
error frames is served as a bounded set of markers, each carrying a
count and a span (see the 2026-09-23 amendment) — and a fault is the
thing a reader most wants surfaced without going looking for it.
Visibility is still view-local, so a view that wants quiet can have it.

## Why

- **One model, many views.** Each feature otherwise re-derives the same
  timeline math, persistence, export, and navigation, and the result is
  inconsistent behaviour across views. The note feature already proved
  the shape; generalising it is cheaper than forking it per feature.
- **Per-kind persistence/export is the load-bearing distinction.** It is
  what lets an ephemeral system marker (truncation) and a durable user
  annotation share rendering and a store without sharing a lifecycle. A
  derived marker is **not** the trace origin and must not be persisted or
  exported as if it were user data — making "did the user author this, or
  did the system derive it?" a property of the kind keeps that honest.
- **Host ownership keeps views thin** (CLAUDE.md; [ADR 0032](0032-machine-local-ui-state-host-side.md))
  and is exactly what makes "visible in every view over the same
  timeline" hold — the reason notes are session-scoped already.
- **A sanctioned output for detectors.** Utilities and extensions
  ([ADR 0051](0051-extension-architecture.md)) that find a condition
  emit an event through the same store and inherit rendering,
  persistence, export, and goto — no per-detector UI plumbing.

## Consequences

- `NotesStore` is the seed of the event store; the note wire shape
  (`{ id, timestamp_ns, label }`) grows a kind discriminant and per-kind
  metadata as kinds are added. The concept rename needs no data
  migration; the scratch and BLF encodings evolve per kind.
- **The event store becomes a formal host-side abstraction**, paralleling
  the frame store's facade-over-backend shape (`TraceStore` over
  `cannet_spill::RawStore`, [ADR 0002](0002-disk-spill-store.md)). Today
  `NotesStore` is an ad-hoc `Mutex<Vec<Note>>` that happens to own its own
  scratch persistence; as the model grows kinds it is named as *the*
  session-scoped event store — the single owner of the event collection,
  its change-event surface, and per-kind persistence/export — so views and
  detectors observe one model rather than a bag of notes. This is the same
  thin-views discipline the frame store already follows: the host owns the
  model, the views are windows onto it. The abstraction is introduced as
  part of building this model out, not as a separate rename.
- The disk-spill truncation marker renders through this model (a plot
  cursor and a trace floor row) as a derived, non-persisted,
  non-exported kind — it never becomes user data, and it is distinct from
  the view's time origin.
- Scratch persistence of durable events is the first persistence instance
  of this model; the BLF path remains the export/import home.
- Colored/described markers, message-bound `EVENT_COMMENT`, rendering in
  the trace views, and the markers panel are all consequences of this
  decision, sequenced separately.
- **Authored events are a separate sparse channel**, not paged through
  the windowed row-page contract ([ADR 0025](0025-frontend-windowed-source-contract.md)).
  The collection is small, bounded by what the user wrote, and held in
  RAM per session, unlike the `O(capture)` frame stream — so views fetch
  the whole authored set, not a window of it. Detector-derived events
  grow with the capture and are paged instead (2026-09-23 amendment).

## Rejected alternatives

- **Per-feature markers** — a truncation line, a trigger line, and notes
  each as their own thing. Duplicates timeline math, persistence, export,
  and navigation, and guarantees the views disagree on behaviour.
- **Frontend-owned events.** Breaks "visible in every view," loses host
  persistence, and contradicts [ADR 0032](0032-machine-local-ui-state-host-side.md)
  and the thin-views rule.
- **Move the view origin to mark a truncation.** Conflates the offset
  anchor ([ADR 0024](0024-trace-like-view-timing.md)) with a timeline
  event and silently shifts every displayed offset. Truncation is an
  event on the timeline, not the timeline's origin.
- **Events as frames in the raw store.** They are not CAN frames, carry
  no arbitration id, and have different persistence/export rules; forcing
  them into the frame contract pollutes the raw store and its by-id index.

## Amendment (2026-08-21) — three source categories, not two

The original decision split events two ways: **user-authored** kinds that
the host stores, persists and exports, and **derived** kinds synthesized in
the frontend and never entering the store (the disk-spill truncation
marker, the only one). A coalesced run of CAN bus errors fits neither. It
is not user-authored, so it has no business in the durable store; but
collapsing a storm at bus frame rate into one event with a count and a span
is domain computation over the frame stream, which CLAUDE.md § "thin views
over a paged model" places host-side — and a frontend that had to see every
error frame in order to collapse them would be exactly the unbounded
accumulation that rule forbids.

So a kind belongs to one of **three source categories**, and the category —
not the individual kind — fixes its lifecycle:

| Category | Who produces it | Editable | Scratch | BLF export | Survives a capture clear |
|---|---|---|---|---|---|
| user-authored | the user | yes | yes | yes | no — cleared with the capture it annotates |
| host-derived | the host, from the frame stream | no | no | no | no — recomputed by its producer |
| frontend-derived | a view, from host data | no | no | no | n/a — never stored anywhere |

Each named kind declares its category, and the four properties follow from
it:

| Kind | Category | Source |
|---|---|---|
| note | user-authored | the user's marker (exists) |
| message-bound | user-authored | created from a message |
| busError | host-derived | a bus's error series (2026-09-23 amendment) |
| trigger | host-derived | a plot trigger firing |
| truncation | frontend-derived | the disk-spill low-water mark |

Two consequences worth stating outright:

- **A host-derived event is not a substitute for the data it summarises.**
  Summarising is a display decision. The error frames a `busError` event
  stands for remain in the capture and are what a save writes; the summary
  is not exported, precisely so the file never carries a lossy restatement
  of records it already holds. Degrading data on the way to disk is the one
  failure this codebase has already decided it will not accept.

  *Amended by
  [ADR 0060](0060-a-bus-fault-is-an-episode-the-sidecar-reports.md):*
  the capture holds the first N error frames of each episode (the
  error-frame cap, applied by the sidecar at acquisition) and the episode
  counts the rest. Those rows are what a save writes, and
  the event is still not exported.
- **The delivery path is shared and the storage is not.** Views read one
  merged, chronological event set regardless of category, so a new category
  costs no view any new plumbing. Only the host-side store distinguishes
  them, because only persistence and export differ.

The `trigger` kind moves from the original table's "not persisted?
persisted" reading to host-derived for the same reason `busError` is: the
host owns the detection, and the frames that caused it are what the file
records.

### Struck 2026-08-26: "the graph view"

Decision point 3 used to list "the graph view" among the timeseries views
that render events, alongside the plot and the trace. **There was never
such a view** — not when this was written and not since. cannet's only
graph view is the **project graph**, a topology of gateways, buses and
filters with no time axis, so a timeline event has no coordinate to land
on there.

The clause is removed from decision point 3 rather than left standing,
by owner ruling. What ships is what the decision should have said: events
render in the plot and in both trace modes, and both do.

## Amendment (2026-09-23) — detector-derived events are a windowed series

The 2026-08-21 amendment held host-derived events in the event store
beside the authored ones and delivered the merged set whole. For bus
errors that meant folding error frames into runs (a new run after a 1 s
gap) and holding at most 256 runs, evicting the oldest — so a capture
with more episodes than that lost markers from every view, and a
restore started with none, since the runs were never persisted.

**A detector-derived kind is a windowed series family served by the
signal cache, and views page it; authored events stay whole.**

- **The bus-error series.** Each bus's error frames are a series of
  `(frame time, running count of error frames on the bus)`, one sample
  per error frame, held as a signal-cache pyramid
  ([ADR 0002](0002-disk-spill-store.md) DS-5): caught up off the UI
  thread within a bounded serve ([ADR 0048](0048-no-model-lock-across-a-rebuild.md),
  [ADR 0049](0049-bounded-serves-and-partial-answers.md)), persisted and
  restored with the capture ([ADR 0047](0047-persisted-signal-pyramids.md)),
  front-trimmed with the scratch cap. A view asks for a bus set over a
  window at a point budget.

  *Amended by
  [ADR 0060](0060-a-bus-fault-is-an-episode-the-sidecar-reports.md):*
  the series is fed by the sidecar's episode reports — each contributes
  the bus's running total at its first and last error — not by one
  sample per error frame, since the capture holds only the first N of
  each episode as rows. Imports feed it through the
  same episode builder.
- **Thinned by level, never merged by a rule.** The series never
  decreases, so the pyramid's min/max fold keeps each bucket's first and
  last sample, and every served point — at whatever level the window
  chose — carries the exact total at its time. Any two consecutive
  served points give an exact count, span and rate. Nothing is evicted.
- **Views read episodes at a gap the reader sets** (owner rulings
  2026-09-24, and 2026-10-02 for the plot). Individual errors are not
  worth a row or a marker each. So the Events panel lists, and the plot
  marks, a bus's **episodes**: bursts in which each error
  follows the last by less than `bus_error_episode_gap_s` (default 5 s,
  minimum 1 s), a silence of at least the gap ending one. The host
  derives them from the series' level 0, incrementally, and holds the
  list beside the series (bounded by capture time ÷ gap, rebuilt from
  level 0 rather than persisted). An episode's id is its last error's,
  `bus-error:{bus}:{n}`, on the plot as in the list.
- **The Events panel is one list** (owner rulings 2026-10-02, order
  2026-10-03). The authored events, the truncation marker's place and
  every bus's episodes are merged **by time, oldest first** — as every
  trace-like view reads — by the host, which also applies the panel's
  kind and tag filters (a tag query drops every untagged row: the
  truncation marker and the episodes) and serves the result paged by
  offset with its count. The authored list stays whole in the store; the
  merge never copies an episode list, but locates a page by rank in each
  list. At equal times the authored events come first, then the
  truncation marker, then the buses in the order asked. The view holds
  one page and derives nothing. An episode row is an event row like any
  other — not editable, but selectable, and selecting it lights it and
  its extent on the plot. A new link still joins two authored events;
  the store holds the reference on one of them.
- **A plot marker is an episode, in the events' own style** (owner
  ruling 2026-10-02). The plot asks for the episodes intersecting its
  window, at most as many as chips fit across it, and draws each as any
  event is drawn — one marker at the first error, labelled with the bus,
  count, span and rate, coloured by its kind and nothing else — its
  extent from first error to last drawn as a linked pair's is, while it
  is acted on ([ADR 0056](0056-an-event-subject-is-a-structural-reference.md)).
  When more intersect the window than fit, the **gap doubles** until they
  do: episodes at `2g` are exactly the gap-`g` episodes merged wherever
  one ends less than `2g` before the next begins, so the host merges the
  window's slice of the held list rather than refolding errors, and says
  which gap it answered at. A long window reads as fewer, longer
  episodes, never as a cap.
- **The event store holds authored events only**, and `notes-changed`
  fires only on an authored change. A host-derived kind keeps its
  category and its lifecycle (not editable, not persisted, not exported
  — the error frames are what a save writes); it is simply not held in
  the store, because a list that grows with the capture cannot be
  delivered whole.

The category table stands; its `busError` row names the bus-error
series. Detectors added later follow the same shape — a series family
the signal cache serves — rather than a list in the event store.
