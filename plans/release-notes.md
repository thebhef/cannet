# Release notes — the work on this branch

What changed for someone using cannet since v0.10.0. Everything here
is on `main` (the last tier merged 2026-11-07) except the items marked
**pending**, which sit on the branch chain awaiting review. No version
number is claimed.

Items marked **New** did not exist before. **Changed** is a deliberate
difference you may notice even though nothing was wrong. **Fixed**
repaired something broken.

---

## Math signals

- **New:** the Database panel gains a third branch, **Computed**, holding
  signals you define yourself from other signals. Right-click the tree,
  pick a function, and the definition is created and expanded ready to
  fill in.
- **New:** seventeen functions — sum, difference, product, scale, min,
  max, average, median and range of a set, exponential filter,
  integration, derivative, duty cycle, frequency, a statistic over the
  whole capture, instantaneous RMS, and a constant horizontal line.
- **New:** operands are filled by dragging a signal in from anywhere, by
  a fuzzy-searched picker over the database tree, or — for a set — by a
  name pattern that keeps collecting signals as they appear. A math
  signal may take another math signal as an operand.
- **New:** a two-operand function's A and B are *slots*. A signal dropped
  on B while A is still empty is B's operand and stays B's; only a set
  closes up as it is edited, because its members are a membership rather
  than positions.
- **New:** what a pattern collects folds into one row reading the pattern
  and its count — `Cell.* (24 matches)` — which opens to the members on
  demand. A set over a battery pack is the pattern you wrote, not two
  dozen rows under it. Signals picked by hand stay listed one per row.
- **New:** every field commits as you leave it. There is no Save button,
  and each commit is one undo step, so Ctrl/Cmd+Z reverses a math edit
  like any other. Deleting a definition is one click on the trash beside
  its name, and undo brings it back whole.
- **New:** a definition is stored the moment its function is picked, even
  while it is unfinished. Every surface says what is still missing, and
  the signal serves nothing until it is complete.
- **New:** math signals drag onto plots and signal views like any other
  signal, and the Database panel's value column shows what each one
  currently evaluates to. Its disclosure opens the same editor in place,
  wherever it sits.
- **New:** a math row carries one bus color chip per bus feeding it —
  transitively, through any math operands — and reads "Math - Multiple
  Busses" when several do. In a signal view those chips sit in the
  message cell, the bus cell names the buses, and the `msg/s` column
  reports the computed series' own cadence. A constant line or a
  capture-wide statistic reports none: it is two points spanning the
  capture, not a series with a rate.
- **New:** Save Capture to MDF carries computed signals as channels in a
  Computed group. BLF carries frames only, and now names the computed
  signals it leaves behind alongside the file-backed ones.
- **Changed:** a constant line and a capture-wide statistic draw solid. A
  value you authored is data, not the plot extrapolating past it.
- **Fixed:** a constant line (HLine) can be given any unit. Its Units
  picker offered only ratio, scalar, angle, information and solid-angle
  units, so a threshold in °C or V could not be labelled as one.
- **Fixed:** editing a definition redraws every plot and view showing it.
  The host recomputed correctly and nothing was told to ask again, so a
  plotted series went on drawing the numbers it held before the edit.
- **Fixed:** a capture-wide statistic draws as one flat line at the value
  it currently holds. A capture arrives in pieces, and each piece's
  answer was left beneath the line, so the statistic drew as the rising
  staircase that produced it.
- Definitions live in the project file under a stable id, so renaming one
  is safe. A pattern is resolved against the project's own bus names, so
  it stands up on the first look after a project opens and follows a bus
  rename.

## Units

- **New:** a math signal's unit is also its **conversion target**. Every
  operand whose own unit the app recognises is converted before the
  function runs, so a set matching milliamps beside amps computes
  correctly, each member scaled by its own factor. An operand that cannot
  be converted passes through unscaled and says so, rather than being
  converted wrongly.
- **New:** every function **derives** an output unit when you name none —
  a product of amps and seconds ships as `A·s`, an integration of a
  current over hours as `Ah`, a derivative of an amp-hour counter per
  second as `Ah/s`.
- **New:** a unit is chosen as a base unit and an SI prefix, in a
  two-column picker: base on the left, the whole prefix ladder on the
  right. It is offered in the math editor, on the View signals panel's
  unit chip, and on a plot series' unit readout. The library is the only
  way to name a conversion target — there is no box for a spelling of
  your own, because a name nothing converts through looked exactly like
  a unit that did. One an older project file stored still loads, still
  resolves and still displays.
- **Changed:** every list of units comes out in one order — what the unit
  measures, then the base unit, then up the prefix ladder. Voltage reads
  mV, V, kV, MV; charge reads mAh, Ah, C. A unit sits in the same place
  in the picker's base column, in a source-unit list and in the settings
  table alike.
- **New:** the picker is locked to the kind of thing being measured
  wherever choosing means a real conversion, and it offers the derived
  unit as a row of its own — picking that again clears an override, so
  there is no separate reset.
- **New:** time is a parameter of integration and derivative, chosen from
  the unit library. Changing it re-derives the output unit.
- **New:** picked operands carry a manual gain and offset and a
  source-unit override, for a database that describes a signal loosely or
  not at all. The definition itself takes an output gain and offset.
- **New:** converting a plot series through its unit readout merges it
  into that unit's lane — values and axis extent both.
- **Fixed:** converting a plot series takes effect where its values are
  *drawn*, not only where its unit is named. A stopped panel's window
  never moves, so the readout used to change while the curve stayed put;
  a reopened panel's saved unit likewise reached the plot only once
  something else happened to redraw it.
- **New:** what a DBC's unit *string* means is now editable, in Settings
  under **Unit customizations**: one row per unit, carrying the spellings
  that read as it. Each row's project and user checkboxes say where its
  mappings persist, and the project wins where both map one string.
  Changing an entry rescales every math signal that depends on it, and
  every plot showing one redraws.
- **Fixed:** a spelling added to or removed from that table shows up at
  once. It used to appear only after the panel was closed and reopened.
- **New:** a unit can also be **composed** from ones the app already
  knows, on the same table: a name, and the string it is built from.
  `VA` = `V * A`, `Nm` = `N * m`, `kVA` = `1000 * V * A`,
  `perSec` = `1 / s`. Terms are separated by `*` (or `·`) and `/`, a term
  that reads as a number is a plain factor, and a definition may name
  another one whatever order the two were entered in.
- **New:** a composed unit is a unit in every respect, not a label. It
  has a dimension and a conversion factor, it is recognised when a
  database spells its name, it is offered in the pickers in its
  dimension's place, and it converts against what it composes — `VA`
  reads in watts, `kVA` at ×1000. It persists at project or user scope
  like a spelling does, by the same checkboxes. A name already taken, a
  term that names nothing, or a malformed string is refused where it was
  typed, with the reason; a definition that later stops holding says why
  on its own row rather than quietly doing nothing.
- A `%` unit string reads as the 0–100 **percent** and `%1.0` as the
  bare 0–1 **ratio**. The spelling is the only thing that can say which:
  a DBC's unit field is free text and the numbers it carries are data,
  not a declaration. Both are defaults, so a project whose databases mean
  the other thing by either remaps it like any other spelling.
- **New:** a signal whose unit string the app cannot place is flagged in
  the View signals panel — a mark beside the name, and an **Unknown unit**
  filter in the toolbar showing exactly those rows. Adding the mapping
  clears the flag without reopening anything. A signal that declares no
  unit is never flagged.
- **New:** the View signals panel's unit column is also a repair surface.
  Reassigning a unit there is **reinterpretation**, not conversion: any
  unit may be chosen, kinds may cross, and no scaling is applied — the
  decoded value is simply read as the unit you chose, everywhere that
  signal appears. The choice persists with the project.
- **New:** that panel's unit column sorts like its neighbours —
  case-folded, so mV and MV sit beside V rather than on either side of
  it, with the rows declaring no unit grouped at the end whichever way
  the sort runs.
- **Fixed:** imported file-backed signals now appear in the View signals
  panel at all. They were skipped, so their units could not be inspected
  or repaired.
- Temperatures convert as absolute readings, so °C, °F and K are handled
  correctly rather than merely scaled.
- **New:** every unit the unit library carries is offered — 2289 units
  over 109 dimensions, prefixed forms included — instead of a hand-typed
  list. A database's unit string is recognised by the library's symbol,
  singular or plural.
- **New:** a unit you define in the settings view's Units section may be
  a composition of one unit: `mph = mile / hour` displays `mph`,
  converts 1:1 with `mi/h`, and a database that writes `mph` reads as it.
- **Changed:** the Units section is a gridview grouped by dimension, in
  a scrolling space of its own. Dimensions open collapsed except one
  holding a unit this project maps or composes; the filter opens what it
  matches.
- **Changed:** a math signal's output-unit picker offers every dimension
  its composition can mean, the composition order's first reading
  preselected — `N · m` opens on energy with torque beneath.

## Export

- **Changed:** Export now opens a dialog before the save picker, settling
  what the file is called and which slice of the capture goes into it.
- **New:** the name is a template with a live preview. `{project}`,
  `{start}` and `{now}` resolve as you type, each also accepting an
  explicit time format. An invalid template is rejected in the preview,
  with the reason. The template, folder and format are remembered for
  next time.
- **Changed:** an explicit time format inside a token is written with
  the date-pattern letters the Date/time pattern setting uses —
  `{start:yyyy-MM-dd}` — not the C-style `%Y-%m-%d` ones. A template
  saved with the old letters reports an error in the preview and at
  write time until it is retyped; nothing converts it for you. The bare
  token still gives the ISO basic form.
- **New:** the range defaults to the whole capture, up to the live edge
  when the write finishes. A timeline over the capture takes both bounds,
  with the capture's own events as clickable ticks, and presets for the
  whole capture, the last 1 / 5 / 30 minutes, and the window the plot is
  showing. Each bound is also a text field taking a wall-clock time,
  seconds from the start, or one of the capture's events.
- **New:** a clock bound in a capture that runs longer than a day takes a
  day prefix: `3d 12:30:00` is half past noon on the capture's fourth
  day, counted in local calendar days from the day it started. A bound
  past the first midnight also *reads back* with its prefix, so two
  instants days apart cannot show as the same string. A bare clock keeps
  its short meaning — the capture's own day, or the next one when it is
  earlier than the start — while an explicit day never rolls, so one
  landing before the capture starts is refused rather than pushed
  forward.
- **Changed:** the write runs in the background and the app stays live. A
  status-bar chip names the file and its progress and carries a Cancel;
  cancelling stops the write and removes the partial file.
- A capture with no wall-clock anchor takes and shows seconds from the
  start only — there are no instants to name.

## Databases an MF4 carries

- **Fixed (pending):** the DBCs embedded in an MF4 decode its frames.
  They were loaded at import but assigned to no bus, with no way to
  assign them, so they decoded nothing.
- **New (pending):** the channel-mapping dialog lists the capture's
  databases under the channel rows, each with a checkbox per bus. A row
  starts on the buses the capture names for it, follows the channel rows
  until you change it, and is inert while *CAN messages* is unticked.
- **New (pending):** a capture says which bus a database is for the way
  python-can writes it and asammdf reads it: the bus's frame group links
  the attachment. Imports read that, and Save Capture to MDF writes it.
- **Changed (pending):** Save Capture to MDF writes data frames one
  channel group per bus, so each bus can link its own databases.
  asammdf then decodes each bus with the right one. Frames on different
  buses that share a timestamp read back in bus order.
- **Fixed (pending):** a capture's own databases survive Save Capture
  to MDF. They were skipped, since there is no file on disk to re-read.
- **New (pending):** the project panel lists a capture's databases,
  marked *from the capture*, assignable and removable like any other.
  They are not saved with the project, and *Reload all from disk*
  leaves them alone.
- **Fixed (pending):** a capture's database could end up written into a
  saved project as a path that cannot be opened. It no longer can.
- **New (pending):** when a relaunch restores a capture, the databases
  it arrived with come back too, on the buses they were assigned to.
- **New (pending):** importing another MF4 adds to the capture
  databases already loaded, so an MF4 can be how a set of databases
  arrives. A capture replaces only the ones it carries its own copy of,
  by name. The project's own databases are untouched.
- **New (pending):** the Database view names a capture's database by
  the attachment's name, marked with the capture file it came from.
- **Fixed (pending):** in the project panel, a database assigned to no
  bus read "all buses". It decodes nothing, and now reads "no bus".

## Very large captures

- **Fixed:** exporting a very large capture as BLF no longer kills the
  app. The BLF writer copied the whole capture into memory before writing
  a byte — around 80 GB for a six-day, 546-million-frame capture — and
  the allocation that finally failed took the process down with nothing
  in the log. It walks the capture in chunks now, as the MDF writer
  already did.
- **Fixed:** reopening the app over a large restored capture no longer
  freezes it. The first lookup of a time on the capture's timeline walked
  all of its metadata at once, on the thread that draws the window — 40
  to 80 seconds of a frozen app on a six-day capture, once per launch.
  That index is now built as the capture is written and saved beside it,
  so a restored capture comes back with it and only has to catch up on
  whatever arrived after the last flush.

## Loggers

- **New:** a **logger** is a project element that writes the capture to
  disk while it is switched on. Add one from the toolbar's Add menu or
  the palette.
- **New:** its panel takes a folder and a file, both templates resolved
  by the same tokens an export name uses, plus a preview, a format and a
  size cap. `{logger}` is available inside a logger. `{now}` is the moment
  each file is created, so the files of one run carry their own start
  times; `{start}` is the capture's start, the same in all of them.
- **New:** logging runs exactly while the logger is enabled and something
  is connected. Connecting starts it, disconnecting stops it. Unlike the
  RBS Run flag, the enabled flag is saved with the project — logging
  writes locally and puts nothing on a bus.
- **New:** reaching the size cap closes the file and opens the next, with
  `-002`, `-003`… before the extension. A run that starts where files
  already sit takes the next free suffix, so it never overwrites them.
- **New:** the panel lists the folder's contents recursively, with columns
  for name, size, duration, the action buttons, trace start and end,
  message count and modified time. The file being written right now is
  the list's own live row, with its size and count growing — there is no
  separate status line.
- **Fixed:** the action column was a couple of pixels narrower than
  its own Import button, so the button clipped. It is wide enough
  now, and still resizes like any other column.
- **New:** importing a file from that list — the row button, its context
  menu, or Space — opens the same import flow "Import trace…" does, range
  picker included. A folder's context menu offers the platform's own
  reveal command — Show in Finder on macOS, Show in Explorer on
  Windows, Show in file manager on Linux.
- **Fixed:** a logger that has to move a frame's timestamp forward —
  because it arrived stamped before the file's own anchor — now logs
  the same warning Save Capture already does, both when the run
  finishes and at every file a size cap closes along the way. It used
  to say nothing.
- A folder or file template may be typed with either separator and always
  resolves in the running OS's own, so the default `logs/{logger}` is one
  subdirectory on Windows and on macOS alike and a project written on
  either opens correctly on the other.
- **Fixed (pending):** a logger pointed at a OneDrive or SharePoint
  folder no longer downloads files you had offloaded, even with its
  panel hidden. Listing the folder read every file's header, which on a
  cloud folder fetches the file; the list now reads only while the
  panel is on screen, and hiding it, changing its folder, or turning
  the reads off cancels what is queued.
- **New (pending):** **Settings › Logging › Scan file headers** turns
  those reads off altogether. Off, the list shows name, size and
  modified time, with `—` in the start, end, duration and message
  columns; headers already read still show.

## Bus faults

- **Fixed:** pulling a cable no longer plays back minutes later. A fault
  used to turn into a row for every error frame — thousands a second —
  queued behind everything else bound for the host, so a frames/s figure
  kept reading on a disconnected bus, error counts went on climbing after
  the wire was back, and "recovery" showed up minutes after the fact. The
  sidecar now counts a fault as one **bus-error episode** per blast,
  opened at the first error frame and closed a second after the last, and
  reports it directly: the fault reaches the screen within about a second
  of the wire and recovery within about two.
- **Changed:** only the first 16 error frames of each episode become
  trace rows — the rest are counted, not shown — and both the count and
  the cap are configurable (**Settings → Trace → Error frames kept per
  bus-error episode**). An import behaves exactly like a live session: an
  older capture's error rows, one per frame, fold into the same rule on
  the way in and open as episodes plus at most 16 rows each. frames/s and
  bus load leave error frames out entirely, so a disconnected bus reads
  its true data rate — none — instead of an inflated one.
- **New:** the bus-health row says what happened, in a reader's words:
  an episode's count, rate and the kinds it counted, largest first
  (`3,412 errors (1.4k/s): ack 3,412` on a pulled cable, `— ongoing`
  while it hasn't closed), refused sends summarised by reason
  instead of one row per refusal (`sends refused: N (transmit queue
  full)`), a transmit-queue flush count, and periods the scheduler
  couldn't offer that bus.
- **New:** a transmit queue that has accepted nothing for a second is now
  flushed rather than left to retransmit stale frames into a live fault —
  the next period gets through the moment the wire can carry it, instead
  of a channel that could refuse every send for a minute or more with
  nothing recovering it.
- **New:** if the sidecar ever falls more than about a second behind and
  has to drop the oldest frames rather than deliver them late, a
  **dropped-frames gap** marks the span on that bus's timeline. It is
  saved with the capture and exported to BLF as a `GLOBAL_MARKER`.
- **New:** a capture reopened after a relaunch shows its bus-error
  episodes exactly as they read live — kinds, transmit/receive split and
  error counters included — instead of only their count and span.
- **Fixed:** the clock-offset measurement no longer mistakes a backed-up
  reply for a real clock error. A round whose reply took far longer than
  a normal step is now discarded instead of applied — it used to step the
  whole timeline and split one fault into several, misdated episodes.

## Project panel

- **Changed:** the Elements, logical-bus and DBC rows trade text buttons
  for icons. Focus and Open collapse into one "go to it" button.
- **Changed:** removing an element is a single click, since element
  removal is undoable. Removing a bus or a DBC keeps its confirm step,
  because neither is.
- **New:** a logger or RBS row carries a play/stop toggle, reading and
  writing the same state that element's own panel does. It is tinted by
  whether that element's own buses are connected.
- **Changed:** the two Discover buttons in connection management are now
  icon buttons.
- **New:** every element row has **Duplicate**. The copy is named
  "<original> (copy)", lands right after the original, and one undo
  removes it. It shares nothing with the original: a plot's areas are
  re-keyed, a logger is copied switched off, and a transmit element's
  frames are cloned on the host, so each copy edits and runs alone and
  starts stopped.

## Opening and closing

- **Fixed (pending):** a capture imported into a project you never
  saved comes back at the next launch, with its buses, virtual buses
  and bus assignments. It was all lost, because only a saved project
  is reopened.
- **New (pending):** importing a capture into a never-saved project
  gives it a **temporary project** first: a project file named after
  the capture, kept in cannet's own cache space. It reopens like any
  project and is saved on close without asking. **Save project as…**
  moves it where you want it.
- **Fixed (pending):** a capture taken in a project that was first
  saved mid-session is restored at the next launch. It was not,
  because the project's identity was only learned by opening a file.
- **New:** a running cannet holds its project's cache directory
  exclusively, so opening the same project from a second instance is
  refused rather than letting two sessions write one set of capture
  files. The refusal names the process already holding it.
- **Changed:** closing a project with a large capture no longer takes
  the window down and finishes in the background. It now stays up —
  reading **Closing — writing the capture cache…** with the step it is
  on — until the cache is fully written, so a relaunch never races the
  previous instance's shutdown.
- **New:** relaunching over a project with a prior capture shows
  **Restoring prior capture…** in the status bar, with a progress bar
  through its three steps — capture index, capture frames, signal
  caches — from the first file opened until the frames are back. There
  is no chip when there is nothing to restore. A large capture used to
  sit as an empty window for the 12 s or more the reopen took.
- **Changed (pending):** New project starts its seeded views running
  from 0 in every case. With no prior session they used to stay stopped
  until the next connect.

## Reloading the window

- **Fixed (pending):** reloading the window no longer disturbs anything.
  A connected session stays connected, loggers keep writing the same
  file, periodic transmits and rest-of-bus simulation keep running,
  every trace, plot and signals view stays running, paused or stopped
  exactly as it was, and unsaved project edits are kept — the project
  stays marked unsaved. A reload used to stop every view, stop loggers
  and simulation, and revert unsaved edits to the file.
- **Changed (pending):** after a reload the undo history is empty, and
  scroll positions and expanded rows start fresh.

## Transmitting

- **Fixed:** a `Tx` row is now a frame the bus carried. The trace used
  to write a `Tx` row the moment a transmit was handed to the session,
  so a pulled cable, an error-passive or a bus-off controller still
  showed a healthy stream of transmits — in the trace, the plot (the
  decoded samples came from those rows), the per-message counts, the
  status bar's tx rate, a running logger and Save Capture. Now the
  adapter's own echo of each frame it put on the wire is the row
  (`receive_own_messages`, every vendor the sidecar opens), a virtual
  bus echoes a participant's frame once another participant received
  it, and a frame the bus never carries leaves nothing behind. A transmit
  the session refuses outright (no interface, not connected) writes no
  row either: a refusal is reported, never recorded as data. Hardware
  the driver cannot echo shows no `Tx` rows at all. PEAK adapters echo a frame when
  it goes onto the wire, acknowledged or not, so on PEAK (and Vector, as
  a precaution) an echo from a controller that has gone error-passive —
  sixteen failed transmissions in a row — is withheld: a frame
  retransmitted into a pulled cable is not reported as sent, and the
  rows resume within a second of the cable coming back.
- **Changed:** the manual send no longer answers with a row index, and
  its wire status reads `accepted` rather than `sent` — the session
  took the frame; the bus has not spoken yet.
- **New:** a refused send is reported. A manual send the host turns
  away (no route, adapter gone, session closed, queue full), a periodic
  batch it turns away, or a Duplicate that fails, writes one System
  messages row with the reason; the frame's row in the transmit panel
  carries a warning mark, with the reason on hover, until its next
  accepted send. No trace row, count or rate comes from it.

## Plot

- **Changed:** when the A, B and Δt cursor chips would overlap, they
  draw as one row — `A | Δt | B` — centred between the cursors and kept
  inside the plot, instead of piling up with Δt underneath. A cursor
  scrolled out of view pins its chip to the edge on its side, so Δt and
  both times stay readable while you zoom into part of the span; click
  the pinned chip to pan to that cursor at the same zoom. With both
  cursors out of view no chips draw.
- **Changed:** time precision follows the zoom. The x-axis ticks, the
  hover time and the A/B chips share one digit count: four decimals at
  a one-second window, one fewer per decade zoomed out (whole seconds
  at a day), one more per decade zoomed in. Δt follows it but never
  drops below milliseconds. An hour-wide view no longer shows tenths of
  a millisecond on the axis.
- **Fixed:** the bus-error markers on the plot refresh as errors
  arrive. They used to be asked for only when the view moved, so on a
  stopped, paused or scrubbed-back plot a new fault showed only after a
  pan or zoom.
- **Changed:** `Points: On` marks every sample the plot is served, with
  no cap. There used to be a flat 500-marker limit spread evenly along
  the visible range, and an even stride over a min/max envelope lands
  on one leg of it — a run of dots hugging one side of a line that
  swings through both, which read as the plot extrapolating. The dots
  now sit on every extreme the line passes through.
- **Fixed:** pointing at a long capture with `Points: On` no longer
  stalls. Moving the pointer or placing a cursor used to repaint every
  plot's series layer, and uPlot rebuilds every series' markers on every
  repaint, so a saturated window re-rasterized thousands of markers per
  series per pointer move. The crosshair, the cursor lines, the hover
  markers, the event chrome and every readout now draw on an overlay
  canvas of their own, and only a data change repaints the series.
  Sample markers are now solid squares in the series colour, the same
  size as the old ring, drawn as one batched path, and markers that
  would land on the same pixels in a column draw once. A held signal
  gets one marker per pixel column, a noisy one its min and its max,
  and no extreme is ever left bare.
- **Changed:** an enum lane is an ordinary series with tiles drawn over
  it. Its markers are the same markers every other series gets, on the
  plotted value, in an ink that reads over the tile, and they no
  longer appear and vanish with zoom. A state held across a wide
  window is one tile, as before.
- **Changed:** cursor and event readouts leave the data area. Event
  labels sit in a band above the top plot; the A and B time readouts
  and Δt sit between the bottom plot and its time axis; the H1 and H2
  value readouts and ΔH sit in the value gutter beside their axis. The
  cursor lines themselves stay where they were. A panel with events
  gives up 34 pixels of plot height for the two bands, 47 when a label
  wraps to two lines.
- **Changed:** an empty plot area still draws the shared time grid and
  ticks, and takes the A and B cursors by click. A panel with no
  signals anywhere shows the capture's span and follows live, so a
  fresh panel is a timeline rather than a blank.
- **Fixed:** an empty area beside a populated one no longer blanks
  every event marker on the panel.
- **Changed:** the plot's **Bus error** markers are episodes, not one
  per sampled point. A fault that once painted a solid band of markers
  across a window now draws as one, at its first error, labelled with
  the bus, count, span and rate like any other event. When more
  episodes intersect the visible window than fit at one marker each,
  the gap between them doubles until they do, so a wide window reads
  as fewer, longer episodes rather than hitting a cap. Acting on a
  marker washes in its extent from first error to last, the same as a
  linked pair's.
- **New:** a colour pick in the Signals panel or on a plot series
  swatch applies to every selected row, in one change; a right-click on
  an unselected row makes it the selection first.
- **Changed:** collapse is per axis. Every axis head, unified mode's
  included, has one disclosure at its left; the whole-area collapse is
  gone, and a project that saved one opens expanded.
- **Fixed:** a long `bus · ecu · message` label in the legend shrinks
  with its column and keeps its tail instead of vanishing whole. The
  message cells of the Signals, View signals and RBS signals panels
  behave the same.
- **Changed:** copying a plot area is Alt-drag on macOS and Ctrl-drag
  on Windows and Linux. The pointer shows copy while the modifier is
  held, and a drop in the same panel copies too; without the modifier
  a same-panel drop reorders and a cross-panel drop moves, as before.
- **Fixed:** a series draws straight between its own consecutive
  samples. It used to run flat through every neighbouring series'
  timestamp and bend into its next sample from the last of them, so
  how a line was drawn depended on what shared its axis. Enum lanes
  keep their stepped hold.
- **Fixed:** an enum code held for at least one pixel column keeps its
  code at every zoom level. A narrower change may lose its code when
  zoomed far out but still shows as a change in that column or the
  next, so a transition is never hidden.
- **Changed:** the y scale of a paused plot holds what follow-live
  last showed until you ask for Fit Y, Fit Data or type a bound. Fit Y
  and that paused fit use only the samples on screen, so a spike just
  outside the window no longer sets the scale. Follow-live keeps the
  all-time extent, as before.
- **Fixed:** a y bound typed into the axis menu and left by clicking
  elsewhere is kept; it used to need Enter. The menu lists max above
  min, the order the axis reads.
- **New:** an **ignore manual y bounds** chip on the plot toolbar makes
  every axis automatic without clearing the bounds; off, they return.
  The axis menu clears one bound or both, and clearing turns the chip
  off.
- **New (pending):** a **Follow + Fit** chip beside Follow, on `g`. It
  follows the live edge with the left edge held on the first sample, so
  the plot keeps the whole capture in view as it grows. Entering it
  refits y as well, dropping a pinned Fit Y. `f` or `l`
  drops back to Follow at the width it had reached.
  A pan or zoom leaves it, as with Follow; the choice is saved with the
  panel.
- **Fixed:** in calendar time the plot's free cursor always reads its
  hour. It dropped it, as the ticks do, whenever the whole window sat
  inside one hour.

## Events panel

- **Changed:** the tag filter box is shaped like the trace's filter
  box — a search icon and a `filter by tag` placeholder — instead of a
  bare "tag" label beside the input.
- **Changed:** the Events panel is one list again, oldest first: your
  notes, the truncation marker and every bus's bus-error episodes (at
  the configured gap) interleaved by time, paged from the host as the
  trace is. The separate newest-first bus-error section below the list
  is gone. An episode row reads `<bus>: N bus errors over S (R/s)`,
  shows wall time on hover, cannot be edited, and can be selected —
  selecting it draws the episode's extent on the plot while it is
  selected. A tag filter hides episodes (they carry no tag); the
  Diagnostics row's tooltip says the gap they are grouped at.
- **New:** an **episode** is a burst of errors on one bus ended by a
  silence of at least the **episode gap**, a new setting, **Trace →
  Bus-error episode gap** (5 seconds by default, 1 to 3600). The list
  reads a window at a time rather than holding a capture's whole error
  history, and a change to the gap regroups it at once.
- **Changed:** hovering an event row's time — in the Events panel or
  interleaved into the trace — reads the same instant as a message
  row's hover: the local date and time. A bus-error episode row gets
  the same hover. A capture with no wall-clock origin still shows no
  tooltip, as before.

## Dates and times

- **New:** **Settings → General → Date/time pattern** sets how every
  date and time the app shows is written — trace hover, Events, the
  logger's file list, System messages, the BLF channel map — in local
  time, `yyyy-MM-dd HH:mm:ss` by default. The setting previews the
  current time as you type and refuses a pattern it cannot read, with
  the reason. File names and the log keep their ISO form.
- **New:** **Settings → General → Time display** switches every view
  between elapsed time and calendar time; the palette's *Toggle
  calendar time* does the same. Under calendar time the trace, By-ID,
  Events and Signals time cells show the clock time and the hover shows
  elapsed; the plot's x ticks, its axis title ("Time on …"), the hover
  label, the A/B chips and the panel readouts read calendar time, and
  Δt stays a duration. A capture with no wall-clock origin stays
  elapsed.
- **Fixed:** a calendar time's fraction rounds rather than truncates,
  so the elapsed and calendar readings of one frame end in the same
  digit, and a value that rounds up past the minute, hour or day
  carries into it.

## Settings view

- **New:** Storage › Project caches names its projects. Each row leads
  with the project name, the directory path beneath it, a chip saying
  whether the directory is one you made (`project dir`) or one cannet
  chose for a loose project file (`auto-located`, with the reason in its
  tooltip), and the two-stage trash control every other removal uses.
  Cache sizes are measured in the background and read `…` until they
  land; the list follows a Save As at once.
- **Fixed:** the settings view re-reads its file, its overrides and the
  caches list whenever it is shown again, and keeps its scroll position
  across a switch to another panel and back — its inner lists included.
- **Changed:** the project caches list is a gridview.
- **Changed:** the Servers rows live here, as **Connection › Servers**,
  rather than in a panel of their own. The command palette's *Servers*
  entry and *Manage servers…* open the settings view at that section.
  The *Show servers* command is retired.

## Trace panel

- **Changed:** the `Events` chip is gone from the trace toolbar and the
  plot toolbar. The per-kind checklist it used to hide behind sits on
  the toolbar itself, and the chronological trace always interleaves
  timeline events — the checklist alone decides which kinds draw
  (every kind unticked means no event rows). The "Default events
  overlay" setting went with it.
- **New:** a filter box in the toolbar narrows the rows in both modes
  as you type. It searches the bus name, the message name, its
  transmitting ECU, its id in hex and decimal, the signal names, and
  the label of a decoded signal's current enum value; event rows are
  matched on their text. Fuzzy, the way the Database panel's search
  is, and ranked the same way, so `pkstat` finds `PackStatus`.
  Clearing the box restores the full view.
- The filter composes with the panel's sources, show-events and
  collapse-error-frames — it narrows further, never replaces. The
  chronological trace stays paged end to end while a query is active:
  the host does the matching over the whole capture, and the panel
  still shows one page plus the live tail. Ctrl/Cmd+F focuses the
  box. The text is remembered with the layout and never dirties the
  project.
- **New:** the box reports **searching…** while the host is still
  walking a newly-typed query, then its own match count once it
  lands, in both chronological and by-id mode.
- **New:** a signal name or an enum value is a match in its own right.
  Typing a fault enum's label shows exactly the frames whose decoded
  signal carries that value across the whole history, with each row
  opened to the matching signal and weaker message-level matches
  hidden; in by-id mode the value is matched against the signal's whole
  value list. A query whose best match is a message behaves as before.
- **Changed:** a signal name is no longer part of its message's
  searchable text, so a single fuzzy string spanning a message name and
  a signal name no longer matches.
- **New (pending):** the trace panel and the signals panel have the
  **All Data** button the plot already had. It widens a stopped or
  cleared view to the whole session buffer, so a view can be recovered
  without replaying the bus.

## Responsiveness

- **Fixed:** deleting or clearing a project cache of several GB,
  opening or closing a project, Save As across volumes, loading a
  database, changing settings, or attaching a local bus no longer
  freezes the window while it runs. Heavy host work leaves the UI
  thread; a test guards every synchronous command against doing so.
- **Fixed:** the logger's file list appears at once while the files'
  headers are read in the background, one read per file however often
  the list refreshes, and polled panels keep one request in flight.
- **Changed:** a manual transmit onto a full outgoing queue is refused
  with the reason instead of waiting for room.

## Connecting

- **Changed (pending):** connections to a remote cannet server now use
  a post-quantum hybrid key exchange (X25519MLKEM768) over TLS 1.3, so
  bus traffic recorded off the network today cannot be decrypted later
  by a quantum computer. The GUI, the `cannet-client` command and the
  Python client all get it with no setup.
- **Changed (pending):** update the server and everything that
  connects to it together. A cannet server and a cannet GUI or client
  from either side of this change refuse each other, and a Python
  client needs an interpreter built on OpenSSL 3.5 or later.
- **Changed (pending):** a server that generated its own certificate
  replaces it the first time the new version starts, with a stronger
  key. Its fingerprint changes once, so every client shows the server
  as **identity changed** and asks you to accept it again: compare the
  fingerprint with the one the server prints at startup, as on first
  connect. Tokens are kept. A server started with `--cert` / `--key`
  keeps its certificate and fingerprint.
- **Fixed:** a bus that goes bus-off comes back on its own. Disconnect
  the CAN side of a PEAK dongle and reconnect it and the controller
  stayed bus-off for good — opened without PCAN's auto-reset, and
  nothing in cannet ever reset it, while every transmit into it was
  refused. For every vendor the sidecar now resets a controller it has
  read bus-off for a second (Vector and Kvaser in place, anything else
  by reopening the channel), then publishes the recovery to the
  bus-health panel. A reopen closes the old channel before it opens
  the new one — PCAN refuses a second open of a handle the process
  still holds, which is why an earlier build never brought a PEAK
  channel back — and if the open fails the bus reads unavailable and
  is retried on every status poll until it succeeds, instead of the
  dead channel being left in place. On PEAK, bus-off, error-passive
  and a stuck transmit queue each recovered on three of three pulls
  on the bench. PEAK channels deliberately open *without* PCAN's
  own bus-off auto-reset: it fires inside the very status read the
  sidecar polls, so bus-off was never seen, and it leaves the full
  transmit queue stuck — a cable left out for hours came back to a
  controller that sat silent with every send refused. As a safety net
  for any vendor, a channel whose driver refuses sends with a full
  transmit queue while nothing at all arrives for two seconds — not
  even an error frame — is reopened, with one line in the system log.
  The Vector and Kvaser paths have not met hardware yet.
- **Fixed:** the bus-health panel no longer stays at error-passive after
  a PEAK bus recovers. PEAK reports its error counters only inside
  error frames, so when the errors stopped the last fault reading stood
  forever; a status poll that sees no error frame and a clean status
  word now clears them.
- **New:** a bus can be set to **no interface** on purpose. Picking
  "— no interface —" in the project panel now records that choice
  with the project instead of deleting the binding, and a project with
  such a bus connects: the bound buses go live, the unbound one reads
  "unbound" in the connection chip's tooltip, the project graph and
  the bus-health panel, and anything transmitted at it is marked
  undelivered. A bus that simply has no binding is still refused, as
  before — that is a bus nobody has wired up, not one set aside.
- **New:** the Servers section of the settings view greys out a server that does not speak
  this build's protocol, with the reason, before you can connect to
  it; and a connection to one is refused with the same sentence
  instead of retrying forever. See *For application developers*.
- **Fixed:** connecting to a server older than this build is reported
  as that — "older than the client" — instead of as a refused token.
  The server also logs each connection and each refused call now,
  so its log is no longer silent when a client is turned away.
- **Fixed:** a Kvaser interface's receive timestamps no longer jump
  backward roughly every 12 hours. python-can's Kvaser backend's
  receive timer rolls over every 2^32 ticks (just under 11h56m) with
  no correction, so on a long capture the frames right after a
  rollover arrived stamped before the session and were dropped, and
  every frame after that read stale by a further 12 hours per
  rollover. The sidecar now tracks and corrects the rollover itself,
  and logs a warning each time one happens. No other interface is
  affected.
- **New:** a received frame the host has to drop because it is
  stamped before the session started — the symptom of a timestamp
  defect like the Kvaser one above — no longer passes silently. It
  now raises a WARN in the System Messages panel, naming the bus and
  how far before the session start the frame fell, and keeps you
  posted while the drops continue.

## Small fixes

- **Fixed:** which cursor mode a plot toolbar is in is readable again. A
  pressed chip inside a segmented control was, to the eye, the same chip
  as the ones beside it — in the dark theme especially. It now takes the
  accent edge, fill and label a pressed chip outside a segment already
  took, everywhere a segment is a "which one is on" choice: the plot's
  cursor modes and solo paging, and the trace panel's trace mode.
- **Fixed:** a long comment in the Database panel no longer squeezes a
  signal's value out of its own cell. The comment gives up width first
  now; the name and the value hold theirs, so a value is never shown
  without the unit that sits at the end of it.
- **Fixed:** Ctrl/Cmd+F now works in the Settings panel — it focuses the
  search box and selects what is in it, as it already did in the Database
  panel.
- **Fixed:** the Database panel's search box takes a click anywhere in the
  box it draws, not only over the first few characters.
- **Fixed:** on Windows, the mouse pointer no longer stays hidden
  after picking a command in the command palette that opens a native
  dialog, such as Open. WebView2 hides the pointer while you type and
  shows it again on the next mouse move it sees; the dialog used to
  come up before the palette had closed, so the webview never saw that
  move. The palette now closes before the picked command runs.
- **Fixed:** the Database and RBS trees collapse and expand normally
  while a filter string is present. Typing a query still opens the
  path to every match; from then on the chevron and the arrow keys
  work on any row, so a bus, database or ECU you are not interested in
  folds away and stays folded until you open it or clear the filter.

## Diagnostics

- **New (pending):** an error the app's window did not handle now
  reaches `cannet.log` as a warning from source `frontend`, capped at
  five per kind per minute, instead of being lost.
- **New (pending):** a `frontend.log` beside `cannet.log`, rolled the
  same way, records a window stall as it happens, written from a
  helper thread so it survives the app being killed. After a hang it
  says when the stall began, when it ended or that it was ended by a
  kill, which host commands were still outstanding by name, and
  whether the host was answering the window's heartbeat, so a frozen
  window and a frozen host read differently. Window resize bursts,
  scale changes and visibility changes are logged beside it at debug
  level, as the usual suspects.

## For application developers

- **Changed (pending):** `cannet-wire`'s generated Rust types and
  stubs now come from tonic 0.14 and prost 0.14 (previously 0.12 and
  0.13). A Rust program that uses them alongside its own tonic or prost
  needs the same versions. The wire format is unchanged, so a client or
  server built against either version talks to the other.
- **Changed:** `CannetBus` (python client) follows python-can's
  `receive_own_messages` convention: a session's own echoed transmits
  are dropped unless the bus was opened with `receive_own_messages=True`.
- **New:** `cannet-gui --show-points <auto|off|on>` forces every plot
  panel's show-points mode for one run without writing it back to the
  project, so a performance reading of `Points: On` can be taken against
  the unchanged baseline project.
- **New:** a Python client, `clients/cannet-python-client`, registers
  cannet as a python-can interface. An application opens a remote bus with
  `can.Bus(interface="cannet", server=..., channel=...)` — no
  cannet-specific import, and no credential pasted into application code.
  `recv`, iteration, listeners, `send`, `shutdown` and `state` all behave
  as python-can expects.
- The server named in `server=` is resolved against the same trust store
  the GUI writes, so accepting a server stays a decision a person makes in
  the GUI. The library reads that store and never writes it. An unknown
  non-loopback server raises rather than guessing.
- Delivered frame timestamps are corrected for the peer's clock, and
  `can.detect_available_configs()` lists the interfaces every trusted
  server currently offers.
- **New:** the wire protocol states its version, and every client
  checks it. The protobuf package name — `cannet.v1`, already in every
  gRPC method path — is the protocol major. Inside a major only
  additive changes land; a breaking change is a new package served
  beside the old one for a deprecation window, so an existing client
  keeps working until it migrates. The rule is written in the header
  of `cannet.proto`.
- **New:** every server answers `ServerInfo` — the packages it serves,
  its build version and its instance name — in a small unversioned
  package of its own, without a token, so a client whose major the
  server does not serve is told "serves cannet.v2; this client speaks
  cannet.v1" rather than an opaque `UNIMPLEMENTED`, and before it is
  asked for a credential. Servers also advertise the packages they
  serve over mDNS as `proto=`.
- **New:** a console script, **`cannet-client`**, does the trust
  workflow without the GUI. `list` browses the network and merges it
  with the trust store — one row per server with its trust state,
  whether it is answering, and the protocol it serves; `connect`
  walks the same paths the GUI's Servers section does (loopback in the
  clear, a pinned server verified against its stored fingerprint, a
  first contact shown for you to compare and confirm, an explicit
  question before connecting unprotected) and ends by printing the
  working `can.Bus(...)` line; `forget` removes a server's entry. It
  writes the same `servers.json` the GUI owns, so accepting once
  serves every client on the machine.
- **New:** the debug servers (`debug replay`, `debug vbus`) can
  terminate TLS instead of the clear, with `--tls-dir <path>`, for
  testing a TLS-pinned client against them without a production
  server.
- CI now refuses a non-additive change inside `cannet.v1` and a
  checked-in Python stub that no longer matches the `.proto`.
- CI also runs `cargo fmt --all -- --check` as its own job, so a Rust
  change that drifted from the formatter is caught before merge.
