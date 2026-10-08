# cannet

cannet is a CAN bus traffic analyzer: a Tauri GUI renders windowed
views over a host-side model of CAN frames captured from a BLF replay,
real hardware (via per-vendor servers / sidecars), or a loopback bus.

This file is a glossary — the project's shared language. It is not a
spec and carries no implementation detail.

## Language

### Bus and transport

**Bus**:
A logical CAN bus — one shared medium. Multiple **interfaces** can
sit on the same bus and see each other's traffic. In the project,
buses are first-class: a Project Bus carries name and bit-rate,
and **interface bindings** map a server's interface onto a project
bus. A project bus carries **at most one binding** — "many
interfaces on one medium" describes the physical/simulated bus,
not project bindings. A virtual-bus server simulates one bus with
N interfaces as nodes on it.

**Interface**:
The wire-level endpoint a server exposes — what a client subscribes
to. One interface represents one node's view of a bus. A server
publishes an interface set through `ListInterfaces` /
`WatchInterfaces`; a session subscribes by `interface_id`. On the
virtual-bus server, a `Subscribe` is also an **exclusive claim** —
one session at a time owns an interface, mirroring how only one
node occupies a hardware port.
_Avoid_: "channel" for an interface (CAN-FD channel numbering is a
separate, BLF-internal thing).

### Servers

**Cannet server**:
The production server — a headless process an operator launches on a
**server host** to make that host's CAN hardware reachable over the
network. It supervises vendor **sidecars** and exposes their
interfaces, unchanged, at a single endpoint the GUI connects to.
_Avoid_: "rig" / "rig mode" — the machine is a server host, the
process is the cannet server.

**Protocol package**:
What a cannet client and server have to agree on to talk at all:
`cannet.v1`, the protobuf package name, which is the wire's major
version (ADR 0059). A server states the packages it serves through
the unversioned **`ServerInfo`** RPC — which every client calls before
anything else, and which answers without a token — and advertises them
over mDNS as the `proto=` TXT key. A client whose package is not
served refuses terminally, with a sentence naming both sides: "serves
cannet.v2; this client speaks cannet.v1".
_Avoid_: "protocol version number" — there is no number, only the
package name. _Avoid_: reading the mDNS `ver=` key as one; that is the
build string.

**Sidecar**:
A vendor-hardware driver process, reachable only from the machine it
runs on, supervised by whoever needs it — the GUI for local hardware,
a cannet server for remote hardware. Never addressed by the user
directly.
_Avoid_: "sidecar file" — that unrelated term names the forbidden
companion-file pattern (ADR 0010).

**Control lane** / **data lane**:
The two halves of a session's stream from a sidecar to the host. The
data lane carries frames, bounded per interface; when it overflows,
the oldest frames are dropped and a **dropped-frames gap** reports
them. The control lane carries what describes the bus — controller
state, **bus-error episodes**, refused-send summaries, the clock, logs
— keeps only the latest of each per interface, and is always delivered
first, so a fault reaches the screen however far behind the frames
are (ADR 0060).

**Servers section**:
The **Connection › Servers** section of the settings view, listing every
server this machine knows about — what is advertising on the network
merged with what has been accepted here, one row per `host:port` — and
the one place an identity is trusted, a token entered, a server
forgotten, or an address **added by hand** (ADR 0041). Trusting a
server is a decision the machine makes once, not a project's; a
project only references the `host:port` a bus is bound to. A bus row
has no server affordance beyond *Manage servers…*, which opens the
settings view scrolled here.
_Avoid_: "Servers panel" — it was a singleton panel of its own until
the rows moved into the settings view, and no panel answers to that
name now. _Avoid_: confusing it with a **server section**, singular,
which is one server's collapsible element in the project panel (below).
_Avoid_: "trusted-servers list" for this — one merged list, not a
separate pinned-only one. _Avoid_: "add a server to a bus" — a bus is
bound to an interface on a server this machine already trusts.

**Add server…**:
The section's affordance for a server discovery cannot produce — one on
another subnet, one started `--no-mdns`. Typing its `host:port` dials
it exactly as a browsed row's *Trust…* does, and the question that
comes back is answered in the same dialog; an address that was refused
leaves nothing stored. A server reached with nothing to ask — a
loopback proxy — is kept in the list by the entry recording that the
operator added it, and *Forget* takes it back out.
_Avoid_: "typed address" as a bus-level idea — the old per-bus address
field is gone, and an address is added once, for the machine.

**Unknown server** (on a bus):
What a bus row says when its binding names a server this machine
cannot reach without an answer from the user: *unknown server
`host:port`* when nothing is known about the address, *not trusted on
this machine* when it is in the Servers section unaccepted, and a
changed-identity line when the certificate stopped matching the pin.
The host decides which addresses those are — a loopback proxy is
reached in the clear and is never flagged.
_Avoid_: calling it an error; the binding is intact and the fix is one
decision in the settings view's Servers section.

**Server section**:
One trusted server's collapsible element in the project panel's
*Connection* section, a sibling of **Local interfaces**: the server's
name, host name, `host:port`, reachability, and the interfaces it
offers, each annotated with the bus it feeds or `(unassigned)`. A
section is open while one of its interfaces is bound to a bus and
folded otherwise; the fold is view state, the contents are the host's.
Only trusted servers get one — a discovered-but-unaccepted server
lives in the Servers section until it is trusted. While a session is
live, the header also carries the **clock offset** — see below.
_Avoid_: confusing it with the **Servers section** of the settings
view (above) — that one is the machine's whole list; this one is one
server's place in a project's wiring.
_Avoid_: "remote server row" — the old bound-only listing, which
showed a server because the project referenced it rather than because
this machine trusts it.

**Clock offset**:
How far a connected server's wall clock is measured to be from this
machine's, tracked for the life of the session and shown on its
**Server section** header (e.g. `+4.2 s`). Every frame the session
delivers is already corrected by this amount before it reaches the
trace — the badge reports what was found, not an uncorrected error.
Styled as a warning above 100 ms, absent (not zero, not an error) for
a peer built before the measurement existed or a session whose first
round hasn't settled.
_Avoid_: implying the number is a fault — a clock a long way off is
routine across independently-clocked hosts, and cannet corrects for it
either way.

**Trust state**:
What a server's row says about its standing with this machine, decided
host-side: **trusted** (a stored decision reaches it without asking),
**new** (nothing stored yet), or **identity changed** (it presented a
certificate that is not the pinned one, and the connection was
refused). A trusted server that is not advertising is greyed, not
hidden.

### Data and model

**Bus-error episode**:
A burst of error frames on one bus: every error in it follows the one
before by less than the **episode gap** (`bus_error_episode_gap_s`,
default 5 s, minimum 1 s), and a silence of at least the gap ends it.
It is known by its first and last error — so it carries a count, a
span and a rate — and its id is its last error's ordinal on the bus.
The sidecar counts the errors and reports each episode as it happens,
at a 1 s gap, with counts by kind (ACK, bit, form, …) and the error
counters (ADR 0060); the host merges those at the reader's gap. The
**Events panel** lists each as a row among the authored events (not
editable, but selectable) and the plot draws one marker each (at a
doubled gap when more fall in its window than fit). Only the first
error frames of an episode are trace rows — see **error-frame cap**.
_Avoid_: "run" — the removed coalescer's word, at a fixed 1 s gap.

**Add to capture**:
Importing a BLF *into* the open capture rather than in place of it —
the second mode of the import chip beside **Import** (which replaces).
The file joins the capture's calendar axis: the origin moves earlier
if the file starts earlier, and each bus's frames are admitted only at
or after that bus's **coverage**, the rest trimmed and reported by the
**trace import census**. The capture's identity (and so its signal
pyramids) survives. _Avoid_: "merge" — nothing is interleaved or
deduplicated; the frames are appended like live traffic.

**Append** (connect):
Connecting without clearing the capture — Ctrl/Cmd+click on the
connect chip, or the `connection.append` command. Live frames continue
the capture after the gap, whether it was stopped by Disconnect,
restored from the scratch after a relaunch or crash, or assembled by
**Reload all**; a timeline event marks each continuation. Plain
**Connect** still starts a fresh capture unless the *Connect appends by
default* setting swaps the two. _Avoid_: "reconnect" (there is no
such action), "resume" (the RBS **Run** flag's word).

**Coverage** (of a bus):
The `[earliest, latest]` timestamp span the capture holds for one bus,
kept by the capture model as frames arrive and persisted with the
scratch. It gates every **Add to capture** and **Append**: a bus's
series must stay in time order for its signal pyramids to serve, so
new frames for a bus are admitted only at or after its coverage's
latest timestamp. Per bus, never per capture: files for different
buses over the same period both fit.

**Reload all** (logger):
The logger grid's context-menu action that clears the capture and then
adds every file in that logger's folder, oldest first, skipping files
still being written. Its sibling **Import selected** adds the
selected files to the capture without clearing. _Avoid_: "reload"
alone — that is what a webview or a DBC does.

**Capture**:
The recorded stream of CAN frames from one session, of indefinite
length. The live capture and a saved `.blf` are the same logical thing
in different storage; "Save Capture" persists it.
_Avoid_: "trace" for the data, "log".

**Capture model**:
The host-side representation of the open capture — the source-of-truth
raw frame store plus its derived projections. The GUI never owns
capture data; it renders windows over the capture model.
_Avoid_: "TraceStore" as a name for the whole model — that code symbol
is only the raw-frame part.

**DBC bus assignment**:
The set of buses a loaded DBC is applied to, and the boundary that
governs decode: a database decodes a frame only when the frame's bus is
in its assigned set, so a database assigned to no bus decodes nothing.
Loading a file makes it available; assigning it to a bus makes it
decode. The same message id on two buses is two different signal
instances (two copies of one ECU), not one. Every frame has a bus: one
whose channel maps to none is dropped at import rather than stored.
Priority among databases assigned to the same bus is the project's
load order; two of them defining the same id is a collision the
Database panel warns about, naming which one wins.
_Avoid_: "DBC filter" — assignment selects which frames a database may
speak for, it does not narrow a view. _Avoid_: "unscoped" for an
unassigned database — it decodes nothing, not everything.

**Derived projection**:
A host-side structure computed from the raw frames and kept current as
they arrive — the decoded-signal cache and the latest-by-id index.
Bounded and rebuildable from the raw store; never a second source of
truth.

**Dropped-frames gap**:
A span of a bus's timeline whose frames never reached the host: the
sidecar's **data lane** overflowed and it dropped the oldest frames
rather than deliver them late, and said how many and over what span.
Shown on the timeline as an event, so a trace that is missing frames
says so; a durable event, saved with the capture and exported as a
`GLOBAL_MARKER`, since nothing can recompute it from the frames.
_Avoid_: "overrun" — that is the vendor driver's own receive queue
overflowing, before the sidecar reads anything.

**Encoding fingerprint**:
A short hash of everything decode reads for one signal — start bit,
width, byte order, signedness, factor, offset, float kind, mux arm and
gate — taken over the **winning** definition alone: the one database
that decodes the series (assigned to its bus, first in load order or
named by a pick). It answers "which definition were these samples
decoded under", and is what decides whether a cached series is still
valid when the DBC set changes. Deliberately outside it, because none
of them changes a decoded number: value tables and attributes, what
else the winning database is assigned to, and the databases behind it
that supply no sample (ADR 0054).

**Error-frame cap**:
How many error frames of each **bus-error episode** reach a session
and become trace rows — the first N (default 16, set per session on
its `Subscribe` as `max_error_frames_per_episode`); the rest are only
counted in the episode. It resets when the episode ends, so every
blast gets its first N rows. Live captures and imports apply it alike,
and a save writes the rows the trace holds.

**File-backed signal**:
A signal imported from a capture file as an already-decoded value
series (MDF's "message-independent" signal channels, and its
per-message DBC-decoded groups) — no bus message in *this* model
carries it and no loaded DBC decodes it. It lives in the capture model with
the same series shape as a DBC-decoded signal, differing only in
**provenance**: DBC-backed signals derive from frames and keep their
message relationship; file-backed signals have none, and a DBC reload
never changes them. They appear in series-shaped views (catalog,
plot, signal grid), never as trace rows.
_Avoid_: "message-independent signal" outside file-format contexts —
in the model the term is file-backed.

**Temporary project**:
A project file cannet made rather than the user: importing a capture
into a project that was never saved creates one, named after the
capture, in a project directory in cannet's cache space. It is an
ordinary project in every respect but where it lives — it has an
identity, the next launch reopens it, and its capture, buses and
virtual buses come back — and it counts as **never saved**: closing
saves it without asking, a further import gets a temporary project of
its own, and Save As is how the user keeps it.
_Avoid_: "unsaved project" for one of these — an unsaved project has no
file at all.

**Capture database**:
A database a capture file carries — an MF4's embedded DBC attachment —
loaded by importing it. It is listed, assigned to buses and decodes
frames like any loaded database, but it is the **session's**, not the
project's: it is loaded under an identity (`<capture>#<attachment
name>`) rather than a path, no saved project names it, nothing reloads
it from disk, and it is kept with the capture — written back out on a
save, and restored with the capture it arrived with. Importing another
capture leaves it loaded, unless that capture carries a database of the
same name, which replaces it. A capture says
which bus channels a database is for by its frame group's
`CAN_DataFrame` channel linking the attachment, the convention
python-can writes and asammdf reads.
_Avoid_: "embedded DBC" for the loaded thing — that is the attachment
in the file.

**Math signal**:
A signal **computed** host-side from other signals by a user-authored
definition — a sum, a difference, an exponential filter, a statistic
over a set, a constant line. It is a third **provenance** beside
DBC-backed and file-backed: no message carries it and no database
defines it, and it lives in the capture model with the same series
shape as either — same pyramid, same paged serve, same completeness —
differing only in how it is filled. Its definition carries a **stable
id**, which is what everything referencing it stores, so the display
name is free to change. A definition may take another math signal as
an operand; cycles are refused when a definition is written.

A definition stores **intent, not numbers**: its unit is the
conversion *target*, and each operand's factor is derived at serve time
from that operand's own unit — so a set whose members carry different
units gets a correct factor per member, and editing what a unit string
means rescales every dependent channel. An operand that cannot be
converted passes through unscaled and is reported, never converted
wrongly. Manual per-operand and per-definition `(gain, offset)` pairs
sit beside that for what a database does not describe cleanly.

A math signal exists from the moment its function is picked and is
filled in field by field, each field committing as it is left — so an
**unfinished** definition is stored rather than refused. The registry
says what is still missing (a name, an operand, a parameter in range, a
pattern that compiles), every surface shows that, and the series serves
nothing meanwhile. Only a duplicate id and a cycle are refused: neither
is a state the user could be left in and repair. A fixed-arity
function's operands are **named slots** — A and B for a difference —
and an empty one stays empty: filling B does not make that operand A.
_Avoid_: "computed channel", "virtual signal", "formula" — in the
model the term is math signal (the Database view's branch for them is
labelled Computed).

**Filter predicate**:
A frame-matching condition (by id, bus, signal value, …). Applying one
narrows every data view to the matching frames — the filtered Trace
lists them in order, the filtered By-ID view is a keyed snapshot
recomputed over them. The predicate defines the subset; it is not
itself a view.

**Generator**:
A project rule that _derives_ a signal attribute from a partial regex
match on the signal's name — `Cell(\d+)` makes the captured number the
signal's color-wheel slot, so `Cell1…Cell16` read consistently
wherever they appear instead of taking hash-assigned colors. Rules are
ordered and the first one that both matches and yields a usable
capture wins; a signal no rule claims keeps its identity-hash color.
_Avoid_: "signal filter" — a generator selects nothing, it only
derives.

**Parked cache**:
A decoded-signal cache whose definition changed under it. Its files
are renamed aside rather than deleted and held in a bounded pool, so
if that definition comes back the samples are reused instead of
re-decoded. Reclaimed oldest-first when the pool exceeds its byte
bound, and discarded whole when the capture changes.
_Avoid_: "orphaned" / "dangling" — both imply there is no way back,
and a park exists precisely because there is.

**Logger**:
A project element that writes the live capture to file for as long as
it is **enabled** and something is **connected** — one panel per
logger, holding a templated folder and file, a preview, and the file
size it splits at. A logger writes BLF. Where **Save Capture** writes a slice of
what has already been captured, a logger is a standing instruction
that keeps writing as frames arrive. Its enabled flag *is* persisted
with the project, deliberately unlike the RBS **Run** flag: logging
writes locally and puts nothing on a bus, so opening a project can
resume one without transmitting.
_Avoid_: "recording" / "recorder" — the term is logger, and "capture"
already names the data.

**Trace import census**:
The header-only pass over an entire capture file that runs when a file
is picked, **before** any frame is imported (`scan_blf_channels` /
`scan_mdf_channels`). It reads object headers end to end to find the
distinct channel numbers, the total frame count, the first and last
timestamps, the capture start time and the markers — everything the
channel-to-bus mapping dialog must show before frames flow. So opening
a large file costs two full passes: the census, then the import pump
that actually moves frames into the capture model. Shortened to
"census" in code and comments; the full name is the one to use when
the phase needs distinguishing from the import.
Both passes report their progress and can be cancelled, and they do it
against different denominators: the census discovers the frame count,
so it reports against the file's length, while the import already has
the count the census returned and reports against frames.
_Avoid_: "scan" alone, which is also what the plot's resample and the
DBC sweep do. _Avoid_: calling the census "the import" — the import is
the second pass, and the two differ in what they have produced when
they are cancelled: a census has produced nothing, an import has
frames in the store.

**Working project**:
The open project as the user has it right now, saved or not — what Save
would write — and whether it is **dirty** (has changes the file lacks).
The frontend pushes its half (layout, elements, buses, bindings, DBC
list, local virtual buses, signal colours) to the host on each edit; the
host's own registries (transmit pool, math signals, signal database
picks and units) stay the source for the rest. Session state in memory;
the project file changes only on Save.
_Avoid_: "the project" when the file on disk is meant.

### Transmit

**Calculated field**:
A signal on a transmitted message whose value the host recomputes on
every send — a **sequence counter** (incrementing value with a
rollover) or a **CRC** (computed over a stated byte range of the
just-encoded payload, optionally prefixed with an E2E Data ID). The
designation lives in the DBC (`CannetCounter` / `CannetCrc`
attributes); overrides layer on top per message. Received frames with
a designation are verified at ingest.
_Avoid_: "checksum signal" — the mechanism covers counters too.

**Tx row**:
A trace row in the `Tx` direction is a frame the bus carried for us —
the driver's echo of our own transmit, arriving on the receive path —
and a send the bus never carries leaves none.
_Avoid_: "tx-confirm" — nothing is confirmed at send time, and a send
refused at enqueue leaves no row either (ADR 0061).

**Only the wire writes data**:
The rule that a row, count, sample, rate, logger or export record comes
only from what the wire reported — a received frame or the driver's
echo — never from a transmit **intent** (an enqueue answer, a `send()`
return, a route being up). A refusal is reported in the system log and
the transmit element's "last send failed" mark, never as data. See ADR
0061.
_Avoid_: "delivered" / "undelivered" for a transmit — delivery is the
wire's to report; "sent" for an accepted enqueue — say "accepted".

**Rest-of-bus simulation (RBS)**:
Transmitting a configured set of DBC messages on a cadence with live,
editable signal values — cannet plays every node except the device
under test. The config is a sparse-override `.cannet_rbs` document
the user owns — in memory until first saved, a file thereafter; the
project references it by path through an RBS element. The Run flag is
session state, never persisted — no project file can arm one, so
opening a project never transmits (ADR 0028).
_Avoid_: "remaining bus simulation" (Vector's term) in code — the
repo's name is RBS / rest-of-bus.

### Views

**View**:
A GUI panel that renders a bounded window of the capture model. A view
owns only its scroll position, selection, and rendering — never capture
data, nor a model fact (order, extent, rate, decimation).

**Trace**:
The chronological view of a capture — frames in arrival order. Names a
*view*, never the data.
_Avoid_: "trace" for the capture itself, or for a plotted signal.

**Trace window**:
The slice of the session buffer one trace-style element shows — a start,
an end (none while **running**) and whether it is paused — moved only by
the run controls (Start, Stop, Pause, Resume, Clear, All Data) and by
session events (a session start, an import's end, a restore, project
open / close). Session state the host holds per element; never saved,
and the views only mirror it.
_Avoid_: "window" for the visible rows a view has paged in.

**Rejoin**:
What a frontend boot does when the host already holds a project: it
takes up the session as it stands — the working project, the trace
windows, the connection, the loggers and the simulation untouched —
instead of opening the project file again. Only a process launch, which
holds nothing, opens; every reload rejoins (ADR 0063).
_Avoid_: "reconnect" (the connection never dropped), "restore" (that
is a relaunch bringing a prior capture back, ADR 0002 DS-7).

**Events panel**:
The view of the timeline events alone: **one list, oldest first**, of
the authored events (notes and message-bound comments), the
history-truncated marker and every bus's **bus-error episodes**,
merged by time. The host merges, filters (by kind and by tag) and pages
it; the panel holds one page. Its rows are selectable — two authored
events selected can be linked.

**By-ID view**:
The keyed snapshot of a capture — one summary row per arbitration id
(its latest frame plus stats: count, period, last payload). Bounded by
id-space, not by capture length.

**Database view**:
The one catalog surface over every signal-defining artifact the
session holds — loaded DBCs, capture-carried signal definitions, and
any format added later (ADR 0052). Each format's branch is organised
the way that format organises signals (DBC: bus → DBC → ECU → message
→ signal), never normalised into a shared hierarchy. It is the primary
place a signal is chosen for another view: rows drag out carrying a
provenance-keyed signal reference, so a drop target never asks which
format a signal came from. Naming is format-neutral only at the panel
level — operations on one format still name it ("Add DBC…").
_Avoid_: "DBC panel" — the panel outgrew the one format it was named
for; the palette keeps the old name only as a search keyword.

**Gridview**:
The shared tree/grid interaction base every grid-like view
instantiates — one row space of branch nodes and leaf rows, with a
row cursor, a selection, disclosures, and drag. A view supplies
rows and cell content; the gridview supplies the interaction.
_Avoid_: per-panel one-off row interaction.

**Branch node**:
A gridview row that structures other rows — expanding it adds its
children to the row space, collapsing removes them.

**Leaf row**:
A gridview row with no children. A leaf *with content* expands in
place — its content block (e.g. a trace row's decoded signals)
grows the row and adds no rows.
_Avoid_: "children" for a leaf's expanded content.

**Cursor (active row)**:
The one row a gridview's keyboard navigation is on. Not the
selection — moving the cursor collapses the selection to it.

**Selection**:
The set of gridview rows (and pattern chips) the click gestures — and
Shift+Up/Down from the keyboard — have selected; what a drag carries
and a bulk action acts on. Ephemeral — never persisted.

**Date/time pattern**:
The `date_time_pattern` setting (ADR 0062): one TR35 pattern every
displayed calendar time renders through — a trace or By-ID row's
time-cell hover, the plot's A/B chip and x-tick hovers (each is the
other reading while `time_display` is `calendar`), the export
extent labels, the logger grid's start / end / modified columns, the
System Messages column, and the BLF channel-map modal's capture
start. Default `yyyy-MM-dd HH:mm:ss`, local time; the settings panel
previews it live as it is typed, and a pattern that fails to parse is
refused with its own error, the stored value unchanged.
_Avoid_: confusing it with the export / logger name template's own
`{start:…}` / `{now:…}` tokens — a separate pattern, typed per
template, for file names rather than display — or with the export
range's From / To fields, which take and echo their own fixed
wall-clock/offset syntax rather than this setting's pattern.

**Time display**:
The `time_display` setting (ADR 0024 rule 2): how every timeline view
— trace, By-ID, Events, Signals, plots — reads a frame's time.
`elapsed` (the default) is time since the session origin; `calendar`
is the instant itself through the **date/time pattern**. One app-wide
choice, never per view; the command palette's *Toggle calendar time*
flips it. A relative timeline (no wall-clock anchor) names no instant
and reads elapsed under either. In calendar mode a table time cell
shows the whole pattern plus the elapsed column's fraction digits; a
plot's ticks read time of day, and its x-axis title carries the date —
`Time on <date>`, `Time on <d1> and <d2>`, or `Time between <first>,
<last>` as the window spans one, two or more dates. Once it spans
more than one, the first tick and each tick that starts a new day
lead with a short date.
_Avoid_: "real time" or "absolute time" for the calendar reading, and
"relative time" for elapsed — a relative *timeline* is the anchorless
case, which is a different fact.

### Plot view

**Plot panel**:
A dockview panel that plots signals over time. Holds one or more
**plot areas**, the shared time (x) **scale** across them, and the
panel toolbar (fit, follow-live, follow + fit, show-points).

**Follow + fit**:
Following the live edge with the scale's left edge held on the
capture's first sample, so the visible span widens as data arrives.
**Follow-live** on its own keeps a fixed width and slides.

**Plot area**:
A curated group of **series** within a plot panel, plus its **y-axis
mode**. Its membership is either hand-picked (manual mode) or
computed from a name regex (filter mode) — see ADR 0020. A plot area
renders as one or more **axes**.
_Avoid_: "axis" for a plot area — an area can hold several axes.

**Y-axis mode**:
A plot-area property choosing how the area's series map to **axes**
and how each axis's y **scale** derives: **unified** (one axis,
series grouped by unit on a shared y scale), **per-unit** (one axis
per unit, plus one shared **enum-lanes axis** collecting all the
area's enums), or **individual** (one axis per series). Despite the
colloquial name, it tunes the _number of axes_ and the _y scale_, not
a single "y axis". y scales are always auto-derived — there is no
fixed-range mode.

**Axis**:
A single drawing surface: data plotted against one y **scale** and
the panel's shared x scale. Matplotlib's `Axes`. How many axes a
plot area has, and which series land on each, is the area's choice.
An axis renders its series in one of two styles: a normal **line**
(with optional points), or a **logic-analyzer lane**.
_Avoid_: "plot area" for a single axis; "axis" for a scale or ruler.

**Enum-lanes axis**:
The shared axis that per-unit mode gives an area's enum series. Each
enum is a horizontal **lane** (config order, top-first) with its
stepped waveform normalized into the lane's band and an opaque label
tile on each constant-value segment. A lane's y range is a _table
fact_ (the value table's raw min/max, padded), independent of
observed data / follow-live / Fit Y. The axis has no y gutter — the
tiles carry the labels, the side panel carries identity — and a
colormap (ADR 0029) tints tiles by value.

**Logic-analyzer lane**:
The lane render style described above. In an **enum-lanes axis** there
is one lane per enum. A single enum on its own axis (`individual`
mode, or a manual single-enum area) uses the older variant: one
centered horizontal label ribbon down the middle of the plot,
decoupled from the held value's y position so a tall value table
doesn't collapse the labels to a few pixels, with the stepped line
still drawn at the actual value. Under unified mode an enum plots as a
plain numeric line with no labels.

**Scale**:
The value dimension of an axis — its **y scale** (signal values) or
the shared **x scale** (time). Signals sharing a unit share a y
scale.
_Avoid_: "axis" for a scale; the surface is the axis, the dimension
is the scale.

**Series**:
One plotted signal on an axis. Color is per-series; any series can
be its axis's **primary signal**.
_Avoid_: "trace" for a plotted signal — the code's current "per-trace"
naming is this overload, on the list to retire.

**Primary signal**:
The series whose unit and value range drive an axis's visible y
**scale** labels. The user selects it by clicking a series (per plot
area). An axis that doesn't hold the area's primary — e.g. every
per-unit axis but one — labels through its own first ranged signal
instead. Either way the labels show real engineering values, never a
0–1 normalised ratio. (The blank-gutter **enum-lanes axis** is exempt:
its tiles carry the labels.)

**Axis weight** (fit-to-panel):
The vertical share a derived **axis** takes of its panel's height. All
of a panel's axes always fit (no stack scrolling); each carries a
flex-grow weight (default 1, persisted per axis id). A draggable
**splitter** between two adjacent axes trades weight between that pair
(conserving their sum); double-click equalizes them.

**Collapse** (axis):
Giving up drawing space without giving up the thing that occupied it.
Collapse exists only on an **axis** — there is no plot-area collapse —
and the disclosure toggle is the leftmost element of every axis head,
unified mode's single axis included. A collapsed axis is one heading
row (label, signal count) and takes no **axis weight**, so its share
redistributes to the axes still drawing and the splitter that would
trade with it is suppressed. Collapse is *layout*: the series stay,
keep ingesting, and keep their visibility — distinct from **hiding** a
signal, which takes it out of what is drawn. Persisted per axis id
(beside the weights, same lifecycle).
_Avoid_: "hide" for a collapse, and "collapse" for a hidden signal's
row treatment.

**Overlay canvas** (plot):
A second canvas stacked over an **axis**'s plotting canvas, covering
the whole plot including its gutters. It carries everything the
pointer and the cursors drive — the crosshair, the A/B and H1/H2
cursor lines, the hover markers, the event lines and their label
chips, and the cursor readouts in the gutters. The data is drawn on
the canvas underneath: the lines, the **logic-analyzer lane** tiles,
the dashed extrapolated stretches. That is the whole of the split, and
it is what keeps pointing at a long capture cheap — moving the pointer
repaints the overlay canvas alone and never the series (ADR 0026).
_Avoid_: "overlay" for a lane tile or anything else that is part of
the drawn data.

### Extensions

**Extension**:
Third-party, user-installed code that extends cannet — a supervised
child process, spawned and owned by the GUI host, that observes
filtered frames/events/signals from the capture model, may transmit
(if its manifest declares it), and may contribute one or more views.
Persists across cannet upgrades as long as the Extension API version
it targets is still supported. (ADR 0051.)
_Avoid_: "plugin" — resolved in favor of "Extension" to match the
VS Code-derived vocabulary this architecture borrows (Extension Host,
contributed views).

**Extension host connection**:
The gRPC connection an Extension process holds with the GUI host —
the _only_ channel it has. Carries frame/event/signal subscriptions,
transmit requests, and (for a contributed view) an opaque
`postMessage` relay to/from that view's webview. An Extension never
dials a bus source (sidecar/cannet server) directly.
_Avoid_: "Extension session" — reads as a capture Trace's own start/
stop lifecycle, which this isn't.

**Extension manifest**:
The package-level declaration inside an extension's `.cannet-extension`
archive: id, version, the Extension API version it targets, its
entrypoint, whether it requests transmit capability, and the path to
its contributed view's webview assets, if any. The host reads it
before launch to gate transmit and to refuse an incompatible Extension
API version with a clear error rather than a crash.

**Extension API version**:
The **protocol package major** — `cannet.v1`, the package name
`cannet.proto` declares and every gRPC method path carries. Additive
changes to the wire schema (new fields, RPCs, oneof variants) never
change it; a breaking change is a new package, served beside the old
one for a deprecation window. An Extension's manifest declares the
package it targets; the host refuses to launch an Extension naming a
package it does not serve (ADR 0059 — there is no separate integer).

**Contributed view**:
A dockview panel an Extension supplies: a sandboxed webview loading
that Extension's bundled HTML/JS/CSS, whose only data channel is an
opaque `postMessage` relay through the extension host connection. The
host never interprets the relayed payload — the Extension owns the
view's rendering and its performance.

## Flagged ambiguities

**"trace"** was used for three different things: the captured data, the
chronological view panel, and a plotted signal. Resolved — **Capture**
for the data, **Trace** only for the chronological view, **Series** for
a plotted signal.

**"axis"** is the drawing surface (matplotlib's `Axes`), not the y/x
ruler — that dimension is the **scale**. The **y-axis mode** feature
keeps its colloquial name but tunes the number of axes and how the y
scale derives, not a single "y axis". See
[ADR 0026](adr/0026-plot-areas-compose-axes-configure.md).

## Example dialogue

— "How long can a capture run?"
— "Indefinitely. The raw frame store is the source of truth and spills
   to disk, so the capture isn't bounded by RAM."
— "Does the trace panel scroll all of it?"
— "Yes — the trace is a view. It windows the capture model, fetching
   only the rows on screen. The plot is the same, except a plot area
   shows one or more series, each a decimated window of a signal."
— "How are several signals with different units drawn together?"
— "That's the plot area's y-axis mode. In unified mode they share one
   axis and one scale — the union of everything drawn on it, with the
   ticks in the primary signal's real units, so an amplitude read off
   the axis is true of every series. In per-unit mode each unit gets
   its own axis; an enum gets its own axis too, drawn as a
   logic-analyzer lane."
— "Where do the decoded signal values live?"
— "In a derived projection, the decoded-signal cache. It's rebuildable
   from the raw frames, so it can be bounded — the raw store can't."
