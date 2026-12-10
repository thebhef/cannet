/**
 * `PlotArea` — one uPlot canvas plus its side signal panel: the render
 * unit a `PlotPanel` stacks. Split out of PlotPanel.tsx at the natural
 * component seam; the two share the panel↔area interface
 * (`PlotAreaProps`, below) and the config model in `plotPanelConfig.ts`.
 *
 * This file owns the imperative uPlot lifecycle (construct / resample /
 * draw-hook overlay / mouse + wheel wiring) and the area's side panel
 * (signal rows, drag/drop, per-signal value readouts). The cursor /
 * marker draw layer stays inline in the construction effect's `draw`
 * hook: uPlot installs hooks at construction time and they close over
 * construction-time locals (enum/lane targets, the value-table ref),
 * so it does not cleanly separate into its own module.
 */
import { memo, useCallback, useEffect, useMemo, useRef, useState, type DragEvent, type MutableRefObject } from "react";
import { invoke } from "./ipc";
import uPlot from "uplot";

import {
  isEnumValueTable,
  type SignalDescriptorRecord,
  type SignalExtent,
  type UnitId,
  type ValueTableEntryRecord,
} from "./types";
import {
  convertExtent,
  convertSeries,
  displayAffineOf,
  displayUnitOf,
  type SeriesDisplayUnit,
} from "./plotDisplayUnits";
import { UnitButton } from "./UnitButton";
import { sameUnit } from "./unitSelection";
import { type ColorResolver, type ColorTarget, colorMapLaneFill } from "./colorMap";
import {
  axisAutoRange,
  enumSegments,
  mergeSeries,
  type MergedValue,
  sampleColumns,
  splitExtrapolatedRows,
  windowExtent,
  type ExtrapolatedSegment,
  type ExtrapolatedSpan,
  type RawSeries,
} from "./plotData";
import {
  denormalizeOnAxis,
  enumTickLabels,
  enumTickSplits,
  logDecadeSplits,
  resolveAxisRange,
  type AxisScale,
  type AxisScalePatch,
  type ResolvedAxisRange,
} from "./plotAxisScale";
import { useDismissableMenu } from "./useDismissableMenu";
import { hostSettings, useSetting } from "./hostSettings";
import {
  TICK_SIG_FIGS,
  formatFloat,
  useFloatFormatRule,
  type FloatFormatRule,
} from "./floatFormat";
import {
  PLOT_AREA_DND_MIME,
  fmtVal,
  parseDroppedSignals,
  signalRefKey,
  type CursorMode,
  type NoteEvent,
  type PlotAreaConfig,
  type PlotAreaReports,
  type SignalRef,
  type SignalValueFormat,
  type XSync,
} from "./plotPanelConfig";
import { litLast, wrapMarkerLabel, type PlotExtent } from "./plotEvents";
import {
  copyModifierLabel,
  isCopyDrag,
  parsePlotAreaDragData,
  type PlotAreaDragPayload,
} from "./plotAreaTransfer";
import {
  applyAutoPointFloor,
  applySampleMarkerFilter,
  hoverMarkerColumn,
  showPointsToUplot,
  type ShowPointsMode,
} from "./plotPoints";
import { nextResampleDelayMs } from "./plotPacing";
import { wheelZoomX } from "./followWindow";
import { Combobox, type ComboboxOption } from "./Combobox";
import { ColorChip } from "./ColorChip";
import { Icon } from "./Icon";
import { DisclosureToggle } from "./DisclosureToggle";
import {
  calendarWindow,
  ELAPSED_FRAC_DIGITS,
  formatCalendarCell,
  formatCalendarTime,
  localDay,
  formatDurationSeconds,
  formatElapsed,
  fracDigitsForSpan,
  hasWallClockAnchor,
} from "./format";
import { SIGNAL_DND_MIME, setSignalDragData } from "./dragSignals";
import { centerWindowOn, type Series, valueAt } from "./plotCursors";
import type { PatternResolution } from "./signalSelection";
import { SignalPatternEditor } from "./SignalPatternEditor";
import { type YAxisMode } from "./plotAxisDerivation";
import type { EventSubject } from "./notes";
import { messageEcuKey, signalRowLabel } from "./plotSignalLabel";
import { useUndoGesture } from "./undoGesture";
import { emptyJankMeter, jankPercent, jankPixels, observeScroll, scrollStepMs } from "./scrollJank";
import { useValueTables } from "./useValueTables";
import {
  EXTRAPOLATION_STRIPE_PERIOD_PX,
  laneBandsForVisible,
  laneLabels,
  laneTileBand,
  laneValueRange,
  fitTileLabel,
  normalizeIntoLane,
  stripeOverlay,
  stripedOverlap,
  tileLabelX,
} from "./plotEnumLanes";
import {
  useDecimatedRange,
  type DecimatedOutcome,
  type DecimatedSnapshot,
} from "./useDecimatedRange";
import { useFirstSampleWait } from "./useFirstSampleWait";
import { diagCount, diagGauge } from "./diag"; // DIAG
import { theme, useThemeName } from "./theme";
import { laneLabelInk } from "./laneLabelInk";
import { NameText } from "./NameText";
import { MathSignalEditor } from "./MathSignalEditor";
import { mathBusLabel } from "./mathSignals";
import { useMathSignals } from "./mathSignalsContext";

const ZOOM_STEP = 1.15;
/** Line width (CSS px) for a *selected* series, against 1 for the rest.
 * Enough to pick one trace out of a dense area at a glance without the
 * line reading as a band. */
const EMPTY_SUBJECTS: readonly EventSubject[] = [];

const SELECTED_SERIES_WIDTH = 2;
/** Opacity of a linked pair's extent wash (ADR 0056). Low enough that
 * the lines and the grid read straight through it — the band says
 * *between here and here*, it is not a fill. */
const EXTENT_WASH_ALPHA = 0.16;
/** What a series or a marker line the highlight does not name fades to
 * while some event is being acted on. Faded, never hidden: what the
 * event is *not* about is still the reading it sits in. */
const UNLIT_ALPHA = 0.6;
/** Characters a marker label line holds before it wraps. An event
 * label is free text; left unbounded it runs across the area and over
 * its neighbours' markers. Budgeted in characters rather than as a
 * fraction of the plot, so the chip is the same size on a wide monitor
 * as on a narrow one — a third of a 4K plot is still a paragraph. */
const MARKER_LABEL_MAX_CHARS = 50;
/** Lines a marker label wraps to before it is ellipsised. Two reads as
 * a caption; more starts covering the series it annotates. */
const MARKER_LABEL_MAX_LINES = 2;
/** Stand-in for "an average character" in the label font, which is
 * proportional — the budget above is a character count, and this turns
 * it into the pixel width {@link wrapMarkerLabel} measures against.
 * Mixed case and a space, so it is not skewed by an all-caps or
 * all-narrow sample. */
const MARKER_LABEL_WIDTH_SAMPLE = "abcdefghijklmnopqrstuvwxyz ABCDEFGHIJKLMNOPQRSTUVWXYZ";
/** Floor for `sample_signals`' `max_points` (the host min/max-decimates
 * to at most `2 * max_points`). We ask for ~1× the canvas width — 2
 * points per pixel after the host's 2× envelope, the full resolution a
 * min/max plot can show; the floor catches early-mount cases where
 * `clientWidth` is still small. */
const MIN_DECIMATION_POINTS = 200;

/** Dash pattern an extrapolated stretch of a line is stroked with (ADR
 * 0026): 6 px on, 4 px off, in the series' own color and width. Long
 * enough to read as a line rather than as a dotted rule at a glance,
 * broken enough to read as "not measured" without a legend. */
const EXTRAPOLATION_DASH = [6, 4];

/** Compact tick formatter for the y-axis. Shares the readouts'
 * magnitude rule through {@link formatFloat} so one value can't read
 * `0.0001` in the signal area and `1.0e-4` on the axis beside it; it
 * keeps its own, narrower sig-fig budget, and it does not follow a
 * signal's fixed precision or hex radix — a tick is a position on an
 * axis that several signals may share, not one signal's reading.
 *
 * A **log axis always labels exponentially**: its ticks are decade
 * boundaries, and mixing `1`, `100` and `1.00000e+6` on one axis reads
 * as two different quantities.
 *
 * The rule is passed in rather than read here, because the callback is
 * installed on the uPlot instance at construction — see the rebuild
 * effect's deps. */
function fmtTickValue(v: number, rule: FloatFormatRule, log: boolean): string {
  return formatFloat(v, TICK_SIG_FIGS, { rule, alwaysExponential: log });
}

/** Width (px) the y-axis needs to fit `values` plus tick mark and
 * padding. Used by uPlot's `axis.size` to grow the gutter when a
 * primary signal produces wide labels (e.g. `1.23e+5 degC`). Reuses a
 * single offscreen 2d context — cheap to call per layout pass. */
let axisMeasureCtx: CanvasRenderingContext2D | null = null;
/** Must match the axis `font` in `axisCommon` below — measurement is
 * meaningless if the font differs from what uPlot actually paints. */
const AXIS_FONT = "10px ui-monospace, SFMono-Regular, Menlo, monospace";
/** Fraction of the visible span fetched beyond each edge of the plot's
 * x-window, so the window can slide between fetches without reaching
 * past the data it was given. */
const FETCH_MARGIN_FRACTION = 0.2;
/** EMA weight for the scroll-smoothness meter. Slow enough that the
 * reading is steady to read off the status line, fast enough to respond
 * within a second or so of changing something. */
const JANK_ALPHA = 0.1;
function measureAxisSize(values: string[] | null | undefined): number {
  if (!values || values.length === 0) return 52;
  if (axisMeasureCtx == null) {
    const c = document.createElement("canvas").getContext("2d");
    if (!c) return 80;
    axisMeasureCtx = c;
  }
  axisMeasureCtx.font = AXIS_FONT;
  let widest = 0;
  for (const s of values) {
    const w = axisMeasureCtx.measureText(s).width;
    if (w > widest) widest = w;
  }
  // Tick mark + label gap + a few px of breathing room so the longest
  // label doesn't kiss the canvas edge. Floor at 52 so a bare `0`-only
  // axis doesn't collapse.
  return Math.max(52, Math.ceil(widest) + 18);
}
/** Width (px) of a single tick label in the axis font. Reuses the same
 * offscreen context as {@link measureAxisSize}. */
function measureLabelWidth(text: string): number {
  if (axisMeasureCtx == null) {
    const c = document.createElement("canvas").getContext("2d");
    if (!c) return text.length * 7;
    axisMeasureCtx = c;
  }
  axisMeasureCtx.font = AXIS_FONT;
  return axisMeasureCtx.measureText(text).width;
}

/** The bottom stacked area's x-axis label, with no cursor over the
 * panel. */
const X_AXIS_LABEL = "time (s)";
/** Bold monospace for that label, so the digits appended below are
 * fixed-pitch. The label is centred, so a proportional font would shift
 * it under the plot every time a digit changed shape. Same family as
 * the tick font (`AXIS_FONT`) at uPlot's own label size.
 *
 * Takes the canvas pixel ratio because the overlay paints this label
 * itself and paints in device pixels; the copy handed to uPlot is the
 * CSS-px one, which uPlot scales on its own. */
const xAxisLabelFont = (ratio: number) =>
  `bold ${12 * ratio}px ui-monospace, SFMono-Regular, Menlo, monospace`;
const X_AXIS_LABEL_FONT = xAxisLabelFont(1);

/** The bottom x-axis's label text.
 *
 * With no free cursor over the panel it is the plain axis label. With
 * one, it also carries the cursor's own position on the timeline — the
 * instant every side-panel value readout is taken at, which is
 * otherwise nowhere on screen. Elapsed time since the session origin,
 * at the same precision as the ticks beside it (ADR 0024), so the
 * cursor's time reads on the same scale as everything else.
 *
 * `xMax` is the visible window's upper bound: the cursor's time is
 * padded to the width of the longest string that window can produce, so
 * the label keeps one width — and so one position under uPlot's centred
 * drawing — as the pointer moves. A label that re-centres on every
 * mouse move is worse than no label at all. The width only changes when
 * the *window* crosses a magnitude boundary, which is a pan/zoom, not a
 * mouse move.
 */
function xAxisLabelText(
  hoverX: number | null,
  xMax: number | null,
  fracDigits: number,
  calendar: CalendarAxis | null = null,
  xMin: number | null = null,
): string {
  const win =
    calendar && xMin != null && xMax != null
      ? calendarWindow(calendar.base + xMin, calendar.base + xMax, calendar.base, calendar.pattern)
      : null;
  const label = win ? win.title : X_AXIS_LABEL;
  if (hoverX == null || !Number.isFinite(hoverX)) return label;
  // In calendar mode the cursor reads its date (as short as the window
  // allows) and its time of day at the ticks' precision — always with
  // its hour, which the ticks drop when the whole window shares it.
  const cursorPattern = win?.cursorPattern;
  const read = (t: number): string =>
    cursorPattern && calendar
      ? (formatCalendarCell(calendar.base + t, calendar.base, cursorPattern, 0) ?? "")
      : formatElapsed(t, fracDigits);
  const text = read(hoverX);
  const width = xMax != null && Number.isFinite(xMax) ? read(xMax).length : text.length;
  return `${label} · ${text.padStart(width)}`;
}

/**
 * The calendar reading of the plot's x axis: the panel's wall-clock
 * origin and the user's `date_time_pattern`. `null` when the
 * `time_display` setting is elapsed or there is no wall-clock anchor —
 * the axis then stays elapsed (ADR 0024).
 */
export interface CalendarAxis {
  base: number;
  pattern: string;
}

export function calendarAxis(
  base: number | null,
  timeDisplay: string,
  pattern: string,
): CalendarAxis | null {
  return timeDisplay === "calendar" && base !== null && hasWallClockAnchor(base)
    ? { base, pattern }
    : null;
}

/** One x position as text — a chip or a cursor readout: elapsed at
 * `digits` fractional digits, or the calendar cell (the whole pattern,
 * `.ffff` appended) when `calendar` is set. */
export function plotTimeText(t: number, digits: number, calendar: CalendarAxis | null): string {
  if (calendar) {
    const cell = formatCalendarCell(calendar.base + t, calendar.base, calendar.pattern, digits);
    if (cell !== null) return cell;
  }
  return formatElapsed(t, digits);
}

/** The bottom axis's tick labels for the window `[min, max]`: time of
 * day under a calendar reading (shared leading fields dropped; over a
 * window of more than one day the first tick, and each tick on a later
 * day than the one before it, leads with its date), elapsed seconds
 * otherwise. The window's
 * pattern is resolved once for all the splits. */
export function xTickLabels(
  splits: readonly number[],
  min: number,
  max: number,
  calendar: CalendarAxis | null,
): string[] {
  const win = calendar
    ? calendarWindow(calendar.base + min, calendar.base + max, calendar.base, calendar.pattern)
    : null;
  if (calendar && win) {
    let lastDay: number | null = null;
    return splits.map((v) => {
      const day = localDay(calendar.base + v);
      const dated = win.datedTickPattern !== null && day !== lastDay;
      lastDay = day;
      const pattern = dated && win.datedTickPattern !== null ? win.datedTickPattern : win.tickPattern;
      return formatCalendarCell(calendar.base + v, calendar.base, pattern, 0) ?? "";
    });
  }
  const d = fracDigitsForSpan(max - min);
  return splits.map((v) => formatElapsed(v, d));
}

const Y_AXIS_MODES: YAxisMode[] = ["unified", "per-unit", "individual"];
const Y_AXIS_MODE_OPTIONS: ComboboxOption[] = Y_AXIS_MODES.map((m) => ({ value: m, label: m }));

/** Whether a sampled window has anything to draw at all. The first-sample
 * gate ends on the first *points*, not on the first answer (ADR 0049):
 * the host's serve is bounded in time, so a cold one comes back with the prefix it
 * has decoded and keeps decoding — an answer with points is a plot the
 * user can read, an answer with none is still a blank canvas. */
function hasAnyPoints(snapshot: DecimatedSnapshot): boolean {
  for (const s of snapshot.byKey.values()) if (s.t.length > 0) return true;
  return false;
}

/** Shared drag-over affordance for a signal drop target — the plot-area
 * surface and each signal row use the same one, rather than two
 * hand-copied handlers. `stopEvent` is set on the row so its handler
 * wins over the area surface beneath it. The "copy" cursor is the most
 * legible "you can drop here" across browsers; the real move-vs-add
 * decision happens at drop time via `sourcePanelId`, so the cursor need
 * not match the post-drop semantics. */
function signalDragOver(e: DragEvent<HTMLElement>, stopEvent: boolean): void {
  if (isAreaDrag(e)) return;
  if (!e.dataTransfer.types.includes(SIGNAL_DND_MIME)) return;
  e.preventDefault();
  if (stopEvent) e.stopPropagation();
  e.dataTransfer.dropEffect = "copy";
}

/** Shared drop handler for a signal drop target. Parses the payload,
 * discriminates move (drag started in this same panel — `sourcePanelId`
 * matches) from add, and places each ref at `beforeKey` (`null` =
 * append to the area). Forward iteration preserves drop order. Shared
 * by the area surface (`beforeKey: null`) and each signal row
 * (`beforeKey: <row key>`, `stopEvent: true`). */
function signalDrop(
  e: DragEvent<HTMLElement>,
  opts: {
    beforeKey: string | null;
    stopEvent: boolean;
    panelElementId: string;
    onDropSignal: (ref: SignalRef, beforeKey: string | null, isInternalMove: boolean) => void;
    /// Live patterns the payload carried, for the area to append to its
    /// own list (ADR 0045). The drop never flattens them.
    onDropPatterns: (patterns: readonly string[]) => void;
  },
): void {
  if (isAreaDrag(e)) return;
  const { refs, patterns, sourcePanelId } = parseDroppedSignals(
    e.dataTransfer.getData(SIGNAL_DND_MIME),
  );
  if (refs.length === 0 && patterns.length === 0) return;
  e.preventDefault();
  if (opts.stopEvent) e.stopPropagation();
  const isInternalMove = sourcePanelId === opts.panelElementId;
  for (const r of refs) opts.onDropSignal(r, opts.beforeKey, isInternalMove);
  if (patterns.length > 0) opts.onDropPatterns(patterns);
}

/** Drag-over / drop for a plot-area *reorder* — the gesture that
 * permutes the panel's area stack. It shares the plot area's drop
 * surface with the signal drop above, discriminated by mime type.
 *
 * Deliberately no per-`dragover` state: an insertion marker would be a
 * React commit per mouse move over a canvas whose resample loop is
 * already paced against its own render cost. The drag ghost plus the
 * "move"/"copy" cursor carry the affordance; the areas are large enough that
 * which one the pointer is over is unambiguous. */
function areaDragOver(e: DragEvent<HTMLElement>): void {
  if (!isAreaDrag(e)) return;
  e.preventDefault();
  e.dataTransfer.dropEffect = isCopyDrag(e) ? "copy" : "move";
}

/** Is the drag in flight a plot-area drag? Read from the mime list,
 * which is all `dragover` gets. An area drag also carries the signal
 * payload for panels that only understand signals (ADR 0045), so inside
 * a plot panel — where both handlers sit on the same surfaces — the
 * area half wins and the signal half is ignored. */
function isAreaDrag(e: DragEvent<HTMLElement>): boolean {
  return e.dataTransfer.types.includes(PLOT_AREA_DND_MIME);
}

function areaDrop(
  e: DragEvent<HTMLElement>,
  onDropArea: (payload: PlotAreaDragPayload, copy: boolean) => void,
): boolean {
  const payload = parsePlotAreaDragData(e.dataTransfer.getData(PLOT_AREA_DND_MIME));
  if (!payload) return false;
  e.preventDefault();
  // The copy modifier is read *at the drop*, not at the grab: the user
  // decides move-vs-copy while dragging, and the modifier they are
  // holding when they let go is the answer.
  onDropArea(payload, isCopyDrag(e));
  return true;
}

/** Color swatch in a plot-area signal row. Left-click toggles hidden
 * (preserves prior behaviour); right-click opens the browser's native
 * color picker so the user can re-skin the series — the same
 * `ColorChip` the trace events panel uses. (Native picker chosen over
 * a bespoke palette so we don't paint a custom UI for a one-off
 * control; OSes render their own with eye-droppers and recently-used
 * swatches.) */
function SignalSwatch({
  hidden,
  color,
  onToggleHidden,
  onBeforePick,
  onPickColor,
}: {
  hidden: boolean;
  color: string;
  onToggleHidden: () => void;
  /** Runs before the native picker opens (ADR 0026's swatch
   * right-click) — the row's unselected-row rule: make it the sole
   * selection first, so `onPickColor` always has an unambiguous
   * selection to write. */
  onBeforePick: () => void;
  onPickColor: (hex: string) => void;
}) {
  return (
    <ColorChip
      color={color}
      hidden={hidden}
      onChange={onPickColor}
      swatchClassName="plot-signal-swatch"
      inputClassName="plot-signal-swatch-input"
      pickerAriaLabel="pick series color"
      title={
        hidden
          ? "show this signal · right-click to pick a color"
          : "hide this signal · right-click to pick a color"
      }
      onSwatchClick={(e) => {
        e.stopPropagation();
        onToggleHidden();
      }}
      onSwatchContextMenu={(e) => {
        e.preventDefault();
        e.stopPropagation();
        onBeforePick();
      }}
    />
  );
}

/** The unit beside a signal row's value, which is also the **convert**
 * affordance (ADR 0026).
 *
 * Its picker is **kind-locked**: choosing here is a real conversion, so
 * only like-kind units are offered and both the values drawn and the
 * axis's extent go through the factor. The converted series then belongs
 * to the lane of the unit it reads in, which is how per-unit lanes
 * converge — an mV series joins the V lane at ÷1000. Picking the
 * declared unit again clears the choice.
 *
 * A series whose declared string the project cannot place has no family
 * to offer and no factor to convert by, so its unit is plain text. */
function DisplayUnitChip({
  signal,
  resolved,
  onPick,
}: {
  signal: SignalRef;
  resolved: SeriesDisplayUnit | undefined;
  onPick: (unit: UnitId | null) => void;
}) {
  const shown = resolved?.display ?? signal.unit;
  if (!resolved?.source) {
    return shown ? <span className="plot-signal-unit">{shown}</span> : null;
  }
  const converted = signal.displayUnit != null;
  return (
    <UnitButton
      value={signal.displayUnit ?? resolved.source}
      kind={resolved.kind}
      closeOnPick
      ariaLabel={`display unit for ${signal.signalName}`}
      className={`plot-signal-unit-chip${converted ? " converted" : ""}`}
      title={
        converted
          ? `converted for display — read in ${shown}; pick the declared unit again to undo`
          : "the unit this series reads in — click to convert it (like-kind only)"
      }
      onPick={(unit) => onPick(unit == null || sameUnit(unit, resolved.source) ? null : unit)}
    >
      {shown}
    </UnitButton>
  );
}

/** Default y-gutter width (px) before uPlot's first layout pass has
 * reported one — the floor `measureAxisSize` never goes below. Used to
 * decide whether a right-click landed on the axis or in the plot box. */
const DEFAULT_Y_GUTTER_PX = 52;

/**
 * The y axis's own context menu (ADR 0026): a manual max above a manual
 * min — the order the axis reads, top to bottom — and a log-scale
 * toggle for one derived axis.
 *
 * Both bounds default to **empty, meaning automatic** — the axis keeps
 * the auto-scaling it has always done — so a user who never opens this
 * sees no change, and clearing a field puts the axis back. Committing
 * follows the repo's one inline-edit precedent (`EventRow`): Enter and
 * blur commit, and the menu's Escape dismisses without committing the
 * draft. Clicking outside the menu commits every changed draft: the menu
 * closes on that `mousedown`, which unmounts the boxes before the
 * browser blurs them, so blur alone would drop a bound typed and then
 * left by clicking away.
 *
 * The min box is absent while log is on: a log axis cannot render zero
 * or negatives, so rather than accept a min and then reject it the min
 * becomes derived. The value the user typed is *held* by the store, so
 * turning log back off returns it.
 *
 * A field holding a value carries a trailing × that clears it (the same
 * commit an emptied field makes), and the "clear all bounds" row clears
 * both — the held log-axis min included; the log flag is not a bound and
 * stays. While the panel ignores manual bounds, the one hint line says so
 * and an "apply manual bounds" row, last, stops ignoring them without
 * leaving the menu. The menu has a fixed width and exactly one hint line
 * whatever it reads, so turning the chip off from here neither resizes
 * nor reflows it.
 */
function YAxisScaleMenu({
  position,
  scale,
  boundsIgnored,
  onApplyBounds,
  onSet,
  onClose,
}: {
  position: { x: number; y: number };
  scale: AxisScale | undefined;
  /** The panel's "ignore manual y bounds" chip is on: the boxes still
   * show and edit what is stored, and a hint says it is not applied. */
  boundsIgnored: boolean;
  /** Turn the panel's "ignore manual y bounds" chip off, so the stored
   * bounds apply again. */
  onApplyBounds: () => void;
  onSet: (patch: AxisScalePatch) => void;
  onClose: () => void;
}) {
  const log = !!scale?.log;
  const minText = scale?.min == null ? "" : String(scale.min);
  const maxText = scale?.max == null ? "" : String(scale.max);
  const [minDraft, setMinDraft] = useState(minText);
  const [maxDraft, setMaxDraft] = useState(maxText);
  const commit = (which: "min" | "max", text: string) => {
    const t = text.trim();
    if (t === "") {
      onSet({ [which]: null });
      return;
    }
    const v = Number(t);
    // Unparseable input is left in the box rather than silently
    // committed as a clear — the user is mid-edit, not asking for auto.
    if (Number.isFinite(v)) onSet({ [which]: v });
  };
  const menuRef = useDismissableMenu<HTMLDivElement>(true, (reason) => {
    if (reason === "outside") {
      // The min box is absent on a log axis, so its draft is not an edit.
      if (!log && minDraft !== minText) commit("min", minDraft);
      if (maxDraft !== maxText) commit("max", maxDraft);
    }
    onClose();
  });
  const boundRow = (which: "min" | "max", draft: string, setDraft: (s: string) => void) => {
    const name = `y axis ${which === "min" ? "minimum" : "maximum"}`;
    return (
      <label className="plot-axis-menu-row">
        <span>{which}</span>
        <span className="plot-axis-menu-field">
          <input
            aria-label={name}
            placeholder="auto"
            value={draft}
            onChange={(e) => setDraft(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter") commit(which, draft);
            }}
            onBlur={() => commit(which, draft)}
          />
          {(scale?.[which] != null || draft !== "") && (
            <button
              type="button"
              className="plot-axis-menu-clear"
              aria-label={`clear ${name}`}
              title={`clear the ${which} (automatic)`}
              onClick={() => {
                setDraft("");
                onSet({ [which]: null });
              }}
            >
              <Icon name="x" />
            </button>
          )}
        </span>
      </label>
    );
  };
  return (
    <div
      ref={menuRef}
      className="plot-axis-menu"
      style={{ left: position.x, top: position.y }}
      onContextMenu={(e) => e.preventDefault()}
    >
      <div className="plot-axis-menu-title">y axis</div>
      {boundRow("max", maxDraft, setMaxDraft)}
      {!log && boundRow("min", minDraft, setMinDraft)}
      <label className="plot-axis-menu-row">
        <input
          type="checkbox"
          aria-label="log scale"
          checked={log}
          onChange={(e) => onSet({ log: e.target.checked })}
        />
        <span>log scale</span>
      </label>
      <div className="plot-axis-menu-hint">
        {boundsIgnored
          ? "manual bounds are ignored"
          : log
            ? "min is the smallest positive value"
            : "empty = automatic"}
      </div>
      <button
        type="button"
        className="plot-axis-menu-action"
        aria-label="clear all y axis bounds"
        disabled={scale?.min == null && scale?.max == null && minDraft === "" && maxDraft === ""}
        onClick={() => {
          setMinDraft("");
          setMaxDraft("");
          onSet({ min: null, max: null });
        }}
      >
        clear all bounds
      </button>
      {boundsIgnored && (
        <button
          type="button"
          className="plot-axis-menu-action"
          title="turn the ignore manual y bounds chip off"
          onClick={onApplyBounds}
        >
          apply manual bounds
        </button>
      )}
    </div>
  );
}

/**
 * The signal-row selection's context menu: bulk Hide /
 * Show over whatever is currently selected in this area. Opened by
 * right-clicking a selected row (or, per the row's own handler, a row
 * that becomes the sole selection because it wasn't one already —
 * the platform norm: right-click on an unselected item replaces the
 * selection with it before showing the item's menu). Same floating
 * shell as the y-axis menu (`YAxisScaleMenu`) and the sources picker's
 * context menu.
 *
 * No bulk recolor and no dedicated bulk-remove affordance here —
 * visibility and drag-out are the whole surface.
 *
 * **Sort area** rides along on this same menu: the row
 * context menu is the "context menu on the plot area's signal panel"
 * the grooming asks for, so a one-shot area-wide sort sits alongside
 * the selection-scoped Hide/Show rather than opening a second menu.
 * Unlike Hide/Show it ignores the selection entirely — it reorders the
 * *whole* parent area's manual `signals` list by (generator index,
 * name), once, and drag order is the primary model again the moment
 * it's done.
 */
function SignalSelectionMenu({
  position,
  onHide,
  onShow,
  onSortArea,
  onClose,
}: {
  position: { x: number; y: number };
  onHide: () => void;
  onShow: () => void;
  onSortArea: () => void;
  onClose: () => void;
}) {
  const menuRef = useDismissableMenu<HTMLDivElement>(true, onClose);
  return (
    <div
      ref={menuRef}
      className="plot-selection-menu"
      style={{ left: position.x, top: position.y }}
      onContextMenu={(e) => e.preventDefault()}
    >
      <button
        className="plot-selection-menu-action"
        onClick={() => {
          onHide();
          onClose();
        }}
      >
        Hide
      </button>
      <button
        className="plot-selection-menu-action"
        onClick={() => {
          onShow();
          onClose();
        }}
      >
        Show
      </button>
      <button
        className="plot-selection-menu-action"
        title="reorder this area's signal list by generator index, then name — a one-time sort, not a live mode"
        onClick={() => {
          onSortArea();
          onClose();
        }}
      >
        Sort area
      </button>
    </div>
  );
}

interface PlotAreaProps {
  area: PlotAreaConfig;
  /** Vertical flex-grow weight for this axis (ADR 0026 fit-to-panel).
   * Applied inline on the root; the browser distributes stack height
   * proportionally. Undefined falls back to the CSS default (1). */
  flexGrow?: number;
  /** True when this axis draws nothing — it is collapsed, or every
   * signal on the axis is hidden. The
   * canvas collapses, so the axis claims no plot height (ADR 0026).
   * Only the all-hidden case keeps its side-panel rows (they are how a
   * hidden signal is un-hidden); a deliberate collapse reduces to a
   * label row. */
  collapsed?: boolean;
  /** True when the *solo* mask (`plotSolo.ts`), not the user's own
   * hide state, is what left this axis with nothing to draw — the
   * head toggle's inert state says so instead of blaming hidden rows. */
  collapsedBySolo?: boolean;
  /** True when this axis is collapsed by its own disclosure. Layout
   * only: the series stay on the axis and keep their visibility
   * (ADR 0026). */
  collapsedByAxis?: boolean;
  /** Keys ({@link signalRefKey}) of this axis's rows solo's mask is
   * hiding, from {@link soloMaskedKeys} — a row already hidden on its
   * own isn't included (solo isn't why). The row renderer styles these
   * with a solo marker instead of the plain hidden treatment. */
  soloMaskedKeys?: ReadonlySet<string>;
  /** Keys ({@link signalRefKey}) of this axis's rows that solo
   * *matched* somewhere in the panel but the current page/subset
   * doesn't include — off the page, not merely unmatched
   * ({@link soloOffPageKeys}). These rows don't render at all: the
   * page is the working set, and a match parked on another page has
   * nothing to show here until the user steps to it. Empty (or
   * `undefined`) whenever solo is off or the whole matched set is on
   * show, so it never hides a row the plain mask wouldn't already
   * explain. */
  soloOffPageKeys?: ReadonlySet<string>;
  /** A token identifying solo's current page/subset — `"all"`,
   * `"page:N"`, or `"checked:…"` — that changes exactly when the
   * *scope* solo shows changes (stepping, ticking, clearing). The
   * side panel scrolls itself to the top on a change, so the page's
   * first row lands in view instead of wherever the previous page
   * happened to leave the scroll position. */
  soloScope?: string;
  /** Solo's match count for this (parent) area — `3 of 12 match` in the
   * signal-panel heading — or `null` while solo isn't applying to it
   * (off, or a zero-match area, which is left untouched by design). Set
   * only on the first derived axis, so the chip renders once per
   * logical area. */
  soloChip?: { matched: number; total: number } | null;
  /** True when this collapsed axis heads a contiguous run of collapsed
   * axes — it draws the run's single shared drag handle (ADR 0026). */
  collapsedRunHead?: boolean;
  /** True when this axis is the shared per-unit enum-lanes axis (all of
   * an area's enums stacked as logic-analyzer lanes, ADR 0026). The
   * lane render lands in a later slice; today the axis draws as plain
   * numeric lines. */
  enumLanes?: boolean;
  /** The parent area's name — repeated on every axis of the area. */
  label: string;
  /** This axis's own label (the unit group, or the signal, per-unit /
   * individual modes), or `null` in unified mode where the area's name
   * is the only label. Every axis head carries its own disclosure
   * either way: in unified mode the area *is* the axis. */
  subtitle: string | null;
  /** True for the axis that carries the top-of-column chrome — the
   * event marker labels. That is the *highest axis with a canvas*, not
   * the first one positionally: a collapsed axis has nowhere to draw
   * them. */
  /** True for the axis that carries the top-of-column chrome — the
   * event marker labels. That is the *topmost axis with a canvas*, not
   * the first one positionally: a collapsed axis is a heading row with
   * nowhere to draw them. The mirror of {@link isLast}. */
  isFirst: boolean;
  /** True for the axis that carries the bottom-of-column chrome — the
   * x-axis time label and the A/B cursor delta. That is the *lowest
   * axis with a canvas*, not the last one positionally: a collapsed
   * axis has no uPlot to hang them on. */
  isLast: boolean;
  focused: boolean;
  removable: boolean;
  /** True when this PlotArea instance is the *first derived axis* of
   * its parent area (or the only axis, in unified mode). Per-area
   * chrome (y-axis-mode selector, filter editor + status bar) renders
   * only on the head so we don't surface N copies of the same control
   * when an area is in per-unit or individual mode. */
  isParentHead: boolean;
  winStart: number;
  winEnd: number;
  /** The application-level trace start (absolute seconds, ADR 0024): the
   * x-axis origin, so the plot's `t=0` matches the trace table's. `null`
   * until a session start is known. */
  originSeconds: number | null;
  /** The panel's x-axis origin in absolute (Unix-epoch) seconds — the
   * one every area's x is measured from, so an x value's instant is
   * `baseSeconds + x`. `null` before any area has anchored. Read only
   * to name the calendar time under the bottom axis's hover (ADR 0024). */
  baseSeconds: number | null;
  /** The trace model's re-anchor epoch. Bumped whenever the decoded
   * model changes under the view — a DBC loaded, removed, reloaded in
   * place or re-scoped re-decodes the capture, so the same window over
   * the same signals is different numbers afterwards. It is part of the
   * fetch's identity for the same reason `winEnd` is: without it the
   * decimated source's memo, which keys on the window and the visible
   * slice, would hold the pre-change decode on screen for as long as
   * neither moved — which on a stopped capture is forever. */
  modelEpoch: number;
  live: boolean;
  followLive: boolean;
  /** Show-points tri-state from the panel toolbar — applied to every
   * series on this area's axis. See {@link ShowPointsMode}. */
  showPoints: ShowPointsMode;
  /** Pixel width of this area's right-hand side panel (signal rows
   * + headings). Set from a drag handle between the canvas and the
   * side panel. */
  signalsWidth: number;
  /** Called as the user drags the canvas/side-panel divider. */
  onResizeSignalsWidth: (px: number) => void;
  cursorMode: CursorMode;
  cursorXa: number | null;
  cursorXb: number | null;
  cursorYh1: number | null;
  cursorYh2: number | null;
  /** Panel-level mouse-crosshair x (shared across the whole area
   * stack), or `null` when the pointer isn't over any area. Every
   * area draws the crosshair line at this x and derives its
   * side-panel value readouts from it. */
  hoverX: number | null;
  /** Report this area's uPlot cursor to the panel: an x value while
   * the pointer is over the area, `null` when it leaves. Throttling
   * (one rAF per panel) and owner-aware clearing happen panel-side. */
  onHoverX: (areaId: string, x: number | null) => void;
  events: NoteEvent[];
  /** A linked pair's extent, projected onto this panel's x axis
   * (ADR 0056). **Empty at rest** — a band draws only while one of the
   * pair is selected or hovered, so the plot with nothing acted on
   * carries no wash at all. */
  eventExtents: readonly PlotExtent[];
  /** The event ids an act of highlighting lights up — the event being
   * acted on and whatever it is linked to. Empty means dim nothing, so
   * every marker line draws at full strength. */
  litEventIds: ReadonlySet<string>;
  /** This axis's series the highlight names, by `signalRefKey`. Empty
   * for an axis that holds none, which is also how an axis says "dim
   * nothing here": an event about signals on another plot has no
   * opinion about this one. */
  litKeys: ReadonlySet<string>;
  xSyncRef: MutableRefObject<XSync>;
  registerInstance: (id: string, u: uPlot | null) => void;
  /** A live plot's interaction surface, borrowed while this axis is
   * `collapsed` — it renders no canvas, so it has no uPlot and no
   * pointer surface of its own. See the placeholder effect. */
  plotSurface: () => HTMLElement | null;
  /** Declare the y-gutter width this axis needs and get back the one
   * the whole panel has agreed on (the widest anyone needs), so every
   * plot box starts at the same x. Called from uPlot's `axis.size`. */
  reportGutterNeed: (areaId: string, needed: number) => number;
  /** A user pan/zoom moved the shared x-window. `keepFollow` leaves
   * follow-live on — a zoom whose intent is "change the scale", not
   * "stop tracking the live edge". */
  onUserXChange: (min: number, max: number, fromId: string, keepFollow?: boolean) => void;
  onAreaResampled: (areaId: string, firstT: number | null, lastT: number | null) => void;
  onPlaceCursorX: (which: "a" | "b", t: number) => void;
  onPlaceCursorY: (which: "h1" | "h2", v: number) => void;
  /** Author an event at display-relative time `t`, about `subjects`
   * (ADR 0056). The note cursor's plain click passes none; Shift+click
   * over a selection passes what that selection is about. */
  onAddNote: (t: number, subjects: readonly EventSubject[]) => void;
  /** What this area's signal selection is about (ADR 0056), resolved by
   * the panel. Empty when the selection is elsewhere or names nothing
   * structural, which is what turns the Shift+click gesture off. */
  selectionSubjects: readonly EventSubject[];
  /** The area→panel reporting surface (measurement series, perf
   * timings, effective rate, cache size, x-axis base) — one grouped
   * object instead of six parallel callbacks. See {@link PlotAreaReports}. */
  reports: PlotAreaReports;
  /** Panel-level bump → invalidate the per-trace auto-normalise range
   * (Fit Data / Clear use this so y rescales fresh on the next tick). */
  resetYEpoch: number;
  /** Panel-level bump on any programmatic x-window change → re-sample the
   * new slice. Needed for a *stopped* trace, whose self-paced resample
   * loop is off, so a goto / Fit Data / pan otherwise never refetches. */
  xEpoch: number;
  /** Toolbar's "fit y" — incremented to ask every area to refit y
   * from its currently rendered data. */
  fitYEpoch: number;
  /** Follow + fit was entered — drop any pinned Fit Y and redraw *now*
   * against the capture's extent. Unlike {@link resetYEpoch} it does not
   * wait for the next fetch: the x window need not have moved (a quiet
   * bus, a stopped trace), and then no fetch is coming. */
  refitYEpoch: number;
  /** Reveal the per-row y-range / cached-t-range diagnostic readout
   * (panel-level "diag" toggle). */
  showDiag: boolean;
  /** Set this area's primary signal (drives y-axis labels/units).
   * `null` reverts to the first-non-hidden default. */
  onSetPrimarySignal: (key: string | null) => void;
  /** A signal row was clicked — apply it to the parent area's selection
   * (`plotAreaSelection.ts`). Plain click also promotes the row to
   * primary (see the row's handler); Ctrl and Shift only select. */
  onSelectSignal: (key: string, modifiers: { mod: boolean; shift: boolean }) => void;
  /** Set the area's y-axis mode (unified / per-unit / individual). */
  onSetYAxisMode: (mode: YAxisMode) => void;
  /** Collapse / expand this derived axis alone (ADR 0026). */
  onToggleAxisCollapsed: () => void;
  onFocus: () => void;
  onRemoveArea: () => void;
  /** This area's grip (or its collapsed run's shared handle) started a
   * drag: the panel writes the area's payloads onto the transfer
   * (ADR 0045). */
  onDragArea: (dataTransfer: DataTransfer) => void;
  /** A plot-area drag was dropped on this one. What it means — a
   * reorder of this panel's stack, or an area arriving from another
   * panel, moved or (Ctrl) copied — is the panel's decision, from the
   * payload and the modifier held at the drop. */
  onDropArea: (payload: PlotAreaDragPayload, copy: boolean) => void;
  onRemoveSignal: (key: string) => void;
  /** A signal was dropped here. `beforeKey` null ⇒ append to this area;
   * otherwise insert before that row (re-order / move). `isInternalMove`
   * is true when the drag started inside this same plot panel
   * (sourcePanelId in the drag payload matched the panel's elementId);
   * in that case the parent runs move semantics (strip from origin,
   * insert at target). Otherwise drop is an add (Database panel, trace
   * cell, by-id cell, another plot panel). */
  onDropSignal: (ref: SignalRef, beforeKey: string | null, isInternalMove: boolean) => void;
  onToggleHidden: (ref: SignalRef) => void;
  /** `signalKey` → how that series reads and converts for display: what
   * its declared unit string means, the family a kind-locked picker
   * offers, the spelling it reads as, and the affine carrying it there.
   * All four are the host's answers (`resolve_display_units`, ADR 0025);
   * this applies them to the already-paged data it draws. A series with
   * no entry reads as its database declared it and scales by nothing. */
  displayUnits: ReadonlyMap<string, SeriesDisplayUnit>;
  /** Read this series in another unit, or `null` to read it as declared
   * again. Kind-locked at the picker, so this is always a conversion the
   * host can make. */
  onSetDisplayUnit: (ref: SignalRef, unit: UnitId | null) => void;
  /** Replace this area's regex pattern list (`signalSelection.ts`);
   * `undefined` / empty clears it, leaving just the manual picks. */
  onSetPatterns: (patterns: string[] | undefined) => void;
  /** Convert regex → manual: materialize the area's current effective
   * series into the persisted manual list and clear the patterns. */
  onMaterializePatterns: () => void;
  /** This axis's manual y bounds + log flag, or `undefined` when the
   * axis is fully automatic (ADR 0026). The panel holds the sparse
   * store keyed by derived-axis id. */
  yScale?: AxisScale;
  /** The panel's "ignore manual y bounds" chip is on: draw and fit as
   * though {@link yScale} held no min or max (the log flag still
   * applies — it is not a bound). The menu keeps showing and editing
   * the stored bounds (ADR 0026). */
  ignoreManualY?: boolean;
  /** Set the panel's "ignore manual y bounds" chip; the y-axis menu
   * turns it off to apply the stored bounds again. */
  onIgnoreManualY: (on: boolean) => void;
  /** Set / clear one of those settings. A `null` bound is a clear. */
  onSetYScale: (patch: AxisScalePatch) => void;
  /** Keys of this area's *manual* picks — how the row renderer tells
   * a manual pick (removable) from a pattern-derived row (removed by
   * editing the pattern; shows a pattern badge instead of ×). */
  /** This axis's slice of the parent area's selected signal keys — the
   * rows drawn highlighted, and the series drawn bold. The panel scopes
   * it per axis so a selection click leaves the memoised areas that
   * hold no selected row untouched. */
  selectedKeys: ReadonlySet<string>;
  manualKeys: ReadonlySet<string>;
  /** The area's patterns evaluated against the catalog: per-pattern
   * match counts / invalid flags for the filter status line. */
  patternResolutions: readonly PatternResolution[];
  /** The signal catalog, for the pattern editor's live match counts. */
  catalog: readonly SignalDescriptorRecord[];
  /** Bus-id → bus-name resolution for the per-signal side panel.
   * Each signal row displays its bus name so a `(message, signal)`
   * shown on two different buses is unambiguous. */
  busNameLookup: ReadonlyMap<string, string>;
  /** Bus-id → render color, for the swatch shown before the bus name
   * in each signal row (matches the bus's graph color). */
  busColorLookup: ReadonlyMap<string, string>;
  /** `messageEcuKey` → transmitting ECU, for the signal row's message
   * line. The ECU isn't part of a plotted signal's identity, so the
   * panel resolves it from the catalog once and shares it. */
  ecuLookup: ReadonlyMap<string, string>;
  /** `signalKey` → how that signal's values should read (fixed
   * precision / float / hex). Resolved from the catalog once per panel,
   * for the same reason as `ecuLookup`: it is a DBC fact, not part of a
   * plotted signal's identity. */
  valueFormats: ReadonlyMap<string, SignalValueFormat>;
  /** Signal value→color resolver (ADR 0029): tints an enum lane box by
   * its held value. Read live in the draw hook via a ref. */
  resolveColor: ColorResolver;
  /** A series' render color, through the panel's shared resolution
   * point (ADR 0026): the user's pick on that series, else what the
   * signal's identity resolves to. Nothing is stored for an unpicked
   * series, so this is read live — via a ref in the draw hooks. */
  seriesColor: (s: SignalRef) => string;
  /** The owning plot panel's element id. Stamped on this panel's
   * internal signal-row drags via `setSignalDragData(..., elementId)`
   * and compared against the dropped payload's `sourcePanelId` so
   * drops originating inside this same panel are treated as moves;
   * everything else (Database panel, trace cell, another plot panel) is
   * an add. */
  panelElementId: string;
  /** Bulk-set the parent area's current selection hidden/shown — the
   * selection's context menu Hide / Show. */
  onSetSelectionHidden: (hidden: boolean) => void;
  /** Bulk-set the parent area's current selection's colour pick — the
   * swatch's right-click picker (ADR 0026), applied to the selection
   * a right-clicked row belongs to instead of just that row. */
  onSetSelectionColor: (color: string) => void;
  /** A selected row started a drag: fan the whole selection into the
   * drag payload instead of just the grabbed row (DatabasePanel
   * precedent, ADR 0045). */
  onDragSelection: (dataTransfer: DataTransfer) => void;
  /** The row context menu's one-shot "Sort area" action: reorders
   * the *parent* area's whole manual `signals` list. */
  onSortArea: () => void;
}

/** The lookup's stand-in for a signal whose value table hasn't resolved
 * (or that has none) — one shared array, so the per-table label cache
 * keys on a stable identity instead of a fresh literal per draw. */
const NO_VALUE_TABLE: readonly ValueTableEntryRecord[] = [];

/**
 * Stroke every extrapolated stretch of every series dashed (ADR 0026).
 *
 * The stretches come from the host's classification, already reduced to
 * merged-column index pairs by `splitExtrapolatedRows`, which blanked
 * the same columns out of `u.data` so uPlot's own stroke stops at the
 * data. So this adds no ink the plot did not already have — it redraws
 * what was removed, dashed, in the series' own color and width.
 *
 * A stretch whose far column carries no value is the past-the-end tail:
 * it is held **flat** out to the last column the axis has, which is
 * exactly the extent the series was drawn to before the classification
 * existed. That is the extent overdraw, made honest rather than cut.
 */
export function drawExtrapolatedSegments(
  ctx: CanvasRenderingContext2D,
  u: uPlot,
  o: {
    segments: readonly (readonly ExtrapolatedSegment[])[];
    signals: readonly { hidden?: boolean }[];
    color: (seriesIdx0: number) => string;
    ratio: number;
  },
): void {
  const xs = u.data[0] as number[] | undefined;
  if (!xs || o.segments.length === 0) return;
  ctx.save();
  ctx.setLineDash(EXTRAPOLATION_DASH.map((d) => d * o.ratio));
  for (let i = 0; i < o.segments.length; i++) {
    const segs = o.segments[i];
    if (segs.length === 0) continue;
    const seriesOpt = u.series[i + 1];
    if (!seriesOpt || seriesOpt.show === false || o.signals[i]?.hidden) continue;
    const row = u.data[i + 1] as (number | null)[] | undefined;
    if (!row) continue;
    ctx.strokeStyle = o.color(i);
    // The same width the solid stroke was drawn with — including the
    // bold a selected series gets, which is written onto the series
    // object rather than resolved from a function.
    ctx.lineWidth = (typeof seriesOpt.width === "number" ? seriesOpt.width : 1) * o.ratio;
    for (const { i0, i1 } of segs) {
      const v0 = row[i0];
      if (v0 == null) continue;
      // `??` and not `||`: a held value of 0 is a value.
      const v1 = row[i1] ?? v0;
      ctx.beginPath();
      ctx.moveTo(u.valToPos(xs[i0], "x", true), u.valToPos(v0, "y", true));
      ctx.lineTo(u.valToPos(xs[i1], "x", true), u.valToPos(v1, "y", true));
      ctx.stroke();
    }
  }
  ctx.restore();
}

/** Radius of a hover marker, in CSS pixels before the canvas ratio.
 * Comfortably larger than the 3 px square a sample marker is drawn as,
 * because the two are shown together and the hover one has to be the
 * one the eye lands on. */
const HOVER_MARKER_RADIUS_PX = 3;

/**
 * Mark, on every series of this area, the sample nearest the panel's
 * shared hover x (ADR 0026).
 *
 * **Panel-wide by construction.** The x comes in as the panel-level
 * `hoverX` — the same value the crosshair is drawn at, folded from
 * whichever area the pointer is actually in — so an area draws these
 * whether or not it is the hovered one. That is the whole point: a
 * hovered panel reveals where its samples are on *all* of its stacked
 * areas at once, the way the crosshair already spans them.
 *
 * **Honest by construction.** The candidate columns are the series' own
 * sample columns ([`hoverMarkerColumn`]), so hover changes when a marker
 * is drawn and never where. The per-series hover point this replaces —
 * uPlot's own — snapped to the nearest *merged* column, which is a
 * neighbour's reading as often as it is one of this series'.
 *
 * Drawn over the enum tiles for the same reason a lane's sample markers
 * are: the tiles are 65-75 % opaque and would swallow it. The ring in
 * the plot background is what keeps it legible on a tile, a stripe or a
 * gridline.
 */
/**
 * A linked pair's extent, as an event-colored wash at low opacity
 * (owner ruling, ADR 0056).
 *
 * **Nothing at rest.** `extents` is empty unless one of a pair — or a
 * bus-error episode, whose extent is its first error to its last — is
 * hovered or selected, so at rest this paints not one pixel and the plot
 * shows exactly what it always showed: the marker lines.
 *
 * Over the data and under the annotation — after the lines and the enum
 * tiles, before the marker lines, the cursors and the hover markers. A
 * wash that hid a readout would be worse than no band; one the series
 * shows through says *between here and here* and stays out of the way.
 *
 * A pair at one instant is a zero-width band; it is floored to a single
 * device pixel rather than dropped, so "these two are linked, and they
 * happened together" still reads.
 */
export function drawEventExtents(
  ctx: CanvasRenderingContext2D,
  u: uPlot,
  o: {
    extents: readonly PlotExtent[];
    top: number;
    height: number;
    left: number;
    width: number;
    ratio: number;
  },
): void {
  if (o.extents.length === 0) return;
  ctx.save();
  ctx.globalAlpha = EXTENT_WASH_ALPHA;
  for (const ex of o.extents) {
    const x0 = u.valToPos(Math.min(ex.t0, ex.t1), "x", true);
    const x1 = u.valToPos(Math.max(ex.t0, ex.t1), "x", true);
    if (x1 < o.left || x0 > o.left + o.width) continue;
    ctx.fillStyle = ex.color ?? theme().eventMarker;
    ctx.fillRect(x0, o.top, Math.max(x1 - x0, 1 * o.ratio), o.height);
  }
  ctx.restore();
}

export function drawHoverMarkers(
  ctx: CanvasRenderingContext2D,
  u: uPlot,
  o: {
    hoverX: number | null;
    signals: readonly { hidden?: boolean }[];
    /** Per series (0-based), the merged columns it has a sample at. */
    sampleColumns: readonly (readonly number[] | undefined)[];
    color: (seriesIdx0: number) => string;
    ratio: number;
    left: number;
    width: number;
  },
): void {
  if (o.hoverX == null) return;
  const xs = u.data[0] as number[] | undefined;
  if (!xs) return;
  ctx.save();
  ctx.lineWidth = 1 * o.ratio;
  ctx.strokeStyle = theme().background;
  for (let i = 0; i < o.signals.length; i++) {
    const seriesOpt = u.series[i + 1];
    if (!seriesOpt || seriesOpt.show === false || o.signals[i]?.hidden) continue;
    const col = hoverMarkerColumn(o.sampleColumns[i] ?? [], xs, o.hoverX);
    if (col == null) continue;
    const row = u.data[i + 1] as (number | null)[] | undefined;
    const v = row?.[col];
    if (v == null) continue;
    const x = u.valToPos(xs[col], "x", true);
    if (x < o.left || x > o.left + o.width) continue;
    ctx.fillStyle = o.color(i);
    ctx.beginPath();
    ctx.arc(x, u.valToPos(v, "y", true), HOVER_MARKER_RADIUS_PX * o.ratio, 0, Math.PI * 2);
    ctx.fill();
    ctx.stroke();
  }
  ctx.restore();
}

/** Draw the logic-analyzer value tiles for one enum series into a
 * pixel band (ADR 0026). Each constant-value segment of the (stepped)
 * line gets an opaque-ish box carrying its label, centred on the
 * visible part of the box (`tileLabelX`); a colormap targeting
 * the signal (ADR 0029) tints the box by the held value. Shared by the
 * single-enum axis (one full-height centered band) and each lane of
 * the combined enum-lanes axis (one call per signal, its lane band).
 *
 * The segments are runs of equal consecutive **served** values
 * (`enumSegments`), which is shaping already-paged data for the
 * renderer rather than re-deriving a model fact: the serve keeps each
 * column's first and last sample beside its extremes, so a run held for
 * a column arrives with its code, and a narrower one leaves a value
 * change that draws as a one-pixel tick (ADR 0026).
 *
 * **Draws under the series layer, and returns its labels rather than
 * drawing them.** The tiles are ~65-85 % opaque, so anything under them
 * is swallowed — which is why the lane used to mark its own samples on
 * top of them, a second marker mechanism beside uPlot's. Painting the
 * tiles before the line and the point layer instead lets uPlot's
 * markers land *on* the tile, where they are legible, and leaves the
 * labels the one thing that still has to sit above the line: the caller
 * replays them with {@link drawEnumTileLabels} from the `draw` hook. */
export function drawEnumTiles(
  ctx: CanvasRenderingContext2D,
  u: uPlot,
  o: {
    seriesIdx: number;
    table: readonly ValueTableEntryRecord[];
    target: ColorTarget | null;
    resolveColor: ColorResolver;
    /** Top / bottom of the tile band, in canvas pixels. */
    bandTop: number;
    bandBot: number;
    /** Fallback border/label color when no colormap tints the value. */
    accent: string;
    left: number;
    width: number;
    ratio: number;
    /** The signal's raw sample values (enum codes), index-aligned with
     * `u.data`. The lanes axis passes these because it plots normalized
     * lane positions, which can't be matched against a value table; the
     * single-enum axis plots raw codes already and omits it. */
    rawValues?: MergedValue[];
    /** The stretches of this signal's window the host classified as
     * extrapolation (ADR 0026), in the plot's own time base. The tile
     * still draws — a lane's held state is information whether or not
     * the signal is still arriving — with background-color hatching
     * over the stale part of it. */
    extrapolated?: readonly ExtrapolatedSpan[];
  },
): TileLabel[] {
  const seriesOpt = u.series[o.seriesIdx];
  const ts = u.data[0] as number[] | undefined;
  const vs = o.rawValues ?? (u.data[o.seriesIdx] as (number | null)[] | undefined);
  if (!ts || !vs || seriesOpt?.show === false) return [];
  const labels: TileLabel[] = [];
  const labelFor = laneLabels(o.table);
  const bandH = o.bandBot - o.bandTop;
  const padX = 4 * o.ratio;
  for (const seg of enumSegments(ts, vs)) {
    const x0 = u.valToPos(seg.t0, "x", true);
    // `tEnd` is the next-sample timestamp (where the value changes),
    // matching the stepped line's hold, so the box reaches the visual
    // transition instead of cutting off at the last same-value sample.
    const x1 = u.valToPos(seg.tEnd, "x", true);
    // Clip-trim the box against the visible plot region; a segment past
    // the canvas still labels its visible portion (`tileLabelX`).
    const visStart = Math.max(x0, o.left);
    const visEnd = Math.min(x1, o.left + o.width);
    const segW = visEnd - visStart;
    if (segW <= 0) continue;
    // Enum codes are integers, but arrive as f64 from the host.
    const raw = Math.round(seg.v);
    const mapColor = o.target ? o.resolveColor(o.target, raw) : null;
    const accent = mapColor ?? o.accent;
    // A run narrower than a device pixel would antialias to nothing, and
    // it is the mark that the value changed here: the serve keeps a value
    // change in every column where one happened even when the code is too
    // narrow to keep (ADR 0026). So it draws as a tick one CSS pixel wide
    // in its accent, the full band tall, kept inside the visible region:
    // never a tile, and never a label.
    if (segW < o.ratio) {
      ctx.fillStyle = accent;
      ctx.fillRect(Math.min(visStart, o.left + o.width - o.ratio), o.bandTop, o.ratio, bandH);
      continue;
    }
    // Cut to what the visible part of the tile can hold. A `VAL_` label
    // has no length limit, so this is the common case, not the corner:
    // without it the tile draws mute.
    const fitted = fitTileLabel(ctx, labelFor(raw), segW - padX * 2);
    const lbl = fitted?.text ?? "";
    const tw = fitted?.width ?? 0;
    const labelX = fitted
      ? tileLabelX({ lo: x0, hi: x1 }, { lo: o.left, hi: o.left + o.width }, tw, padX)
      : null;
    // ~65-85% fills keep the stepped line faintly visible underneath.
    const fill = mapColor ? colorMapLaneFill(mapColor) : theme().laneFillDefault;
    // The label's ink is measured against the ground this tile paints,
    // not assumed to be the accent: the fill is a tint of the accent, so
    // on a light theme the two collapse into each other (ADR 0026).
    const { ink, halo } = laneLabelInk(fill, accent, theme());
    ctx.fillStyle = fill;
    ctx.fillRect(visStart, o.bandTop, segW, bandH);
    // Hatch the stale part of the tile, and only that part: a tile that
    // went stale halfway through shows, in one picture, when it was a
    // reading and when it stopped being one. Drawn over the fill and
    // under the border and label, so the tile keeps its own edges.
    let striped = false;
    for (const span of o.extrapolated ?? []) {
      const overlap = stripedOverlap(seg.t0, seg.tEnd, span);
      if (!overlap) continue;
      const sx0 = Math.max(u.valToPos(overlap.from, "x", true), visStart);
      const sx1 = Math.min(u.valToPos(overlap.to, "x", true), visEnd);
      if (sx1 <= sx0) continue;
      striped = true;
      const rect = { x0: sx0, x1: sx1, yTop: o.bandTop, yBot: o.bandBot };
      const { lineWidth, lines } = stripeOverlay(
        rect,
        EXTRAPOLATION_STRIPE_PERIOD_PX * o.ratio,
      );
      ctx.save();
      ctx.beginPath();
      ctx.rect(sx0, o.bandTop, sx1 - sx0, bandH);
      ctx.clip();
      ctx.strokeStyle = theme().background;
      ctx.lineWidth = lineWidth;
      ctx.beginPath();
      for (const l of lines) {
        ctx.moveTo(l.x0, l.y0);
        ctx.lineTo(l.x1, l.y1);
      }
      ctx.stroke();
      ctx.restore();
    }
    ctx.strokeStyle = accent;
    ctx.strokeRect(visStart + 0.5, o.bandTop + 0.5, segW - 1, bandH - 1);
    if (labelX != null) {
      labels.push({
        text: lbl,
        width: tw,
        x: labelX,
        y: Math.round((o.bandTop + o.bandBot) / 2),
        // Never taller than the band, so a plate on a thin lane cannot
        // erase its neighbours.
        boxH: Math.min(13 * o.ratio, bandH),
        padX,
        ink,
        halo,
        striped,
      });
    }
  }
  return labels;
}

/** One tile label, held back by {@link drawEnumTiles} so the caller can
 * draw it after the series layer. */
export interface TileLabel {
  text: string;
  /** Measured width of `text` in the font the tiles were drawn with. */
  width: number;
  x: number;
  y: number;
  boxH: number;
  padX: number;
  ink: string;
  halo: string;
  /** The tile under it carries extrapolation hatching, so the glyphs
   * need the halo that keeps the stripes out of them. */
  striped: boolean;
}

/** Draw the labels {@link drawEnumTiles} held back, after the stepped
 * line and uPlot's point layer have gone down over the tiles.
 *
 * They are the one part of a lane that must stay on top: a tile's label
 * is the only place the held value's *name* appears, and a line crossing
 * its glyphs is exactly what the measured ink and the plate exist to
 * prevent. `ctx` must carry the same font the tiles were measured in. */
export function drawEnumTileLabels(
  ctx: CanvasRenderingContext2D,
  labels: readonly TileLabel[],
  ratio: number,
): void {
  for (const l of labels) {
    // A plate behind the label, in the chip fill and with the chip
    // geometry the cursor and Δ labels already use (ADR 0026). How
    // solid it is is a per-theme number: a light theme's tinted tiles
    // collapse into their own accent and its labels are read off the
    // plate; a dark theme's don't and it takes 0, which paints
    // nothing — so this is one draw path on every theme rather than a
    // branch, and the theme that reads well is left pixel-identical.
    ctx.save();
    ctx.globalAlpha = theme().laneLabelBoxOpacity;
    ctx.fillStyle = theme().canvasChipFill;
    ctx.fillRect(l.x - l.padX, l.y - l.boxH / 2, l.width + l.padX * 2, l.boxH);
    ctx.restore();
    ctx.fillStyle = l.ink;
    ctx.textAlign = "left";
    ctx.textBaseline = "middle";
    // Stripes cut straight through the glyphs, so a label over them
    // gets a halo first — the background color, which is what the
    // stripes are painted in, except where the ink itself landed on
    // that side of the luminance axis and the halo has to oppose it.
    // Canvas shadow alpha tops out at one pass, so the strength is
    // stacked passes; how many is a per-theme number (`theme.ts`),
    // because a light theme's stripes carry far more contrast and
    // swallow a single one. A solid box has already put an opaque
    // plate between the glyphs and the stripes, so there the passes
    // would paint background over background and fringe past the
    // box's edge — the box *is* the halo on such a theme.
    if (l.striped && theme().laneLabelBoxOpacity < 1) {
      ctx.save();
      ctx.shadowColor = l.halo;
      ctx.shadowBlur = 3 * ratio;
      for (let i = 0; i < theme().laneLabelShadowPasses; i++) {
        ctx.fillText(l.text, l.x, l.y);
      }
      ctx.restore();
    }
    ctx.fillText(l.text, l.x, l.y);
  }
}

/** Height (CSS px) of one line of chip text on the canvas — the chip
 * geometry every cursor and event readout already used inside the plot
 * box, now that they are drawn outside it. */
const CANVAS_CHIP_LINE_PX = 13;
/** Clearance (CSS px) between a gutter's chips and the plot-box edge
 * they hang off, on both sides of the chip. */
const GUTTER_CHIP_GAP_PX = 2;
/** uPlot's own top padding for a plot that has a y axis and no top axis
 * (`round(xAxisOpts.size / 3)`) — the easement that keeps the topmost y
 * tick label from being chopped. The event-label gutter is reserved
 * *above* it and never inside it: an opaque chip sharing those pixels
 * would cover the tick label the easement exists for (ADR 0026). */
const Y_TICK_EASEMENT_PX = 17;
/** Vertical strip (CSS px) the bottom drawing axis reserves between its
 * plot box and its x tick labels for the A/B time chips and Δt (ADR
 * 0026): one chip line plus clearance either side. */
const TIME_CURSOR_GUTTER_PX = CANVAS_CHIP_LINE_PX + GUTTER_CHIP_GAP_PX * 2;
/** uPlot's default x-axis tick length, and the gap between the ticks
 * and the tick values, both CSS px. The time-cursor gutter is added to
 * that gap, so the tick marks keep their length and the values move
 * down by exactly the gutter. */
const X_TICK_SIZE_PX = 10;
const X_AXIS_VALUE_GAP_PX = 5;
/** What the bottom drawing axis reserves above its label (CSS px):
 * uPlot's own 34 px of tick marks and tick values, plus the time-cursor
 * gutter inserted between them and the plot box. The overlay hangs the
 * axis's time label off exactly this, because it is what uPlot's own
 * label position is measured from. */
const X_AXIS_SIZE_PX = 34 + TIME_CURSOR_GUTTER_PX;
/** The band uPlot reserves for that label. */
const X_AXIS_LABEL_SIZE_PX = 16;

/** Horizontal padding (CSS px) inside a chip, either side of its text. */
const CHIP_PAD_X_PX = 4;

/** Draw one chip — a filled, outlined box of `lines` lines of text,
 * centred vertically on `cy` and hung off `x` by its centre or its left
 * edge. The shape the cursor readouts, the Δ chips and the event labels
 * all share. */
function drawChip(
  ctx: CanvasRenderingContext2D,
  lines: readonly string[],
  o: { x: number; anchor: "center" | "left"; cy: number; color: string; ratio: number },
): void {
  const padX = CHIP_PAD_X_PX * o.ratio;
  const h = CANVAS_CHIP_LINE_PX * o.ratio;
  const tw = Math.max(...lines.map((l) => ctx.measureText(l).width));
  const boxH = h * lines.length;
  const bx = o.anchor === "center" ? o.x - tw / 2 - padX : o.x;
  const by = o.cy - boxH / 2;
  ctx.fillStyle = theme().canvasChipFill;
  ctx.fillRect(bx, by, tw + padX * 2, boxH);
  ctx.strokeStyle = o.color;
  ctx.strokeRect(bx, by, tw + padX * 2, boxH);
  ctx.fillStyle = o.color;
  ctx.textAlign = o.anchor === "center" ? "center" : "left";
  ctx.textBaseline = "middle";
  const tx = o.anchor === "center" ? o.x : bx + padX;
  lines.forEach((l, i) => ctx.fillText(l, tx, by + h * i + h / 2));
}

/** The wrap width an event label chip is measured against, in whatever
 * unit `measure` reports. A character budget, so a chip is the same
 * size on a wide monitor as on a narrow one — but never wider than the
 * plot it labels. Shared by the gutter's sizing pass and its draw pass,
 * which have to agree or the gutter is the wrong height. */
function markerLabelWrapWidth(
  measure: (text: string) => number,
  plotWidth: number,
  padX: number,
): number {
  const charW = measure(MARKER_LABEL_WIDTH_SAMPLE) / MARKER_LABEL_WIDTH_SAMPLE.length;
  return Math.max(1, Math.min(plotWidth - padX * 2, MARKER_LABEL_MAX_CHARS * charW));
}

/** Must match the font the chips are painted in, in the draw hook
 * below — a gutter sized against a different font is the wrong height. */
const MARKER_LABEL_FONT = "600 9.5px ui-monospace, monospace";
/** `undefined` until the first measurement, then the scratch context or
 * `null` where the platform has no 2d canvas. */
let markerMeasureCtx: CanvasRenderingContext2D | null | undefined;
/** Width (CSS px) of `text` in the marker-label font. Where there is no
 * 2d context to measure with, falls back to a fixed advance — the font
 * is monospace, so that is the shape of the answer anyway, and a gutter
 * sized from an estimate beats one sized from nothing. */
function measureMarkerLabel(text: string): number {
  if (markerMeasureCtx === undefined) {
    markerMeasureCtx = document.createElement("canvas").getContext("2d");
    if (markerMeasureCtx) markerMeasureCtx.font = MARKER_LABEL_FONT;
  }
  return markerMeasureCtx ? markerMeasureCtx.measureText(text).width : text.length * 5.7;
}

/** The narrowest an event label chip draws (CSS px): {@link drawChip}'s
 * padding either side and one character of the marker-label font. The
 * chips are painted on the canvas, so this — not a stylesheet — is
 * where a chip's minimum width lives; a plot has room for its width
 * over this many markers. */
export function eventChipMinWidthPx(): number {
  const charW = measureMarkerLabel(MARKER_LABEL_WIDTH_SAMPLE) / MARKER_LABEL_WIDTH_SAMPLE.length;
  return 2 * CHIP_PAD_X_PX + charW;
}

/** The labels a set of plot events puts in the top gutter. What the
 * gutter is sized against, and the key a change to it has to re-run
 * that sizing under. */
export function eventChipLabels(events: readonly NoteEvent[]): string[] {
  return events.map((e) => e.label);
}

/**
 * Height (CSS px) of the top gutter the event label chips draw in (ADR
 * 0026) — uPlot's `padding[0]` on the top drawing axis.
 *
 * The chips left the data area so they stop covering the series they
 * annotate, and the band takes **only what the labels it is holding
 * need**: `wrapMarkerLabel` caps a chip at two lines, so the band is
 * one chip line (17 px) or two (30 px), and nothing at all with no
 * labels to hold.
 *
 * The band sits **on top of** uPlot's tick easement rather than inside
 * it, so the padding is `17 + band`: the chips are opaque, and the
 * easement is there to keep the topmost y tick label readable.
 */
export function eventChipGutterPx(
  labels: readonly string[],
  plotWidthCss: number,
  measure: (text: string) => number,
): number {
  let lines = 0;
  if (labels.length > 0) {
    const width = markerLabelWrapWidth(measure, plotWidthCss, 4);
    for (const l of labels) {
      lines = Math.max(lines, wrapMarkerLabel(l, measure, width, MARKER_LABEL_MAX_LINES).length);
      if (lines >= MARKER_LABEL_MAX_LINES) break;
    }
  }
  if (lines === 0) return Y_TICK_EASEMENT_PX;
  return Y_TICK_EASEMENT_PX + lines * CANVAS_CHIP_LINE_PX + GUTTER_CHIP_GAP_PX * 2;
}

/**
 * The event marker labels, in the top gutter (ADR 0026).
 *
 * The marker *lines* still cross the data area — that is what ties a
 * label to the instant it names — but the chip hangs above the plot
 * box, in the space {@link eventChipGutterPx} reserved for it, so a
 * label can no longer sit on top of the series it annotates. Once per
 * panel, on the top drawing axis: collapsing that axis moves the chips
 * to the next one down rather than taking them away.
 *
 * `ctx` must carry the marker-label font, because the wrap the gutter
 * was sized against was measured in it.
 */
export function drawEventLabelChips(
  ctx: CanvasRenderingContext2D,
  u: uPlot,
  o: {
    events: readonly NoteEvent[];
    litEventIds: ReadonlySet<string>;
    /** The plot box, device px. */
    left: number;
    width: number;
    top: number;
    /** The whole gutter above it, device px — the chip band plus the
     * tick easement at its foot, which the chips stay out of. */
    gutter: number;
    ratio: number;
  },
): void {
  // The chip band is the gutter less the tick easement at its foot.
  // Clipping to the band and not to the whole gutter is what stops a
  // chip reaching the topmost y tick label (ADR 0026).
  const band = o.gutter - Y_TICK_EASEMENT_PX * o.ratio;
  if (o.events.length === 0 || band <= 0) return;
  ctx.save();
  ctx.beginPath();
  ctx.rect(o.left, o.top - o.gutter, o.width, band);
  ctx.clip();
  const wrapWidth = markerLabelWrapWidth((t) => ctx.measureText(t).width, o.width, 4 * o.ratio);
  // While an event is being acted on, the ones it says nothing about go
  // quiet; `litEventIds` is empty at rest, so then every chip draws
  // exactly as it always has. Lit ones draw last, so nothing paints
  // over the one the reader is pointing at.
  const dim = o.litEventIds.size > 0;
  for (const ev of litLast(o.events, o.litEventIds)) {
    const xp = u.valToPos(ev.t, "x", true);
    if (xp < o.left - 4 || xp > o.left + o.width + 4) continue;
    const lines = wrapMarkerLabel(
      ev.label,
      (t) => ctx.measureText(t).width,
      wrapWidth,
      MARKER_LABEL_MAX_LINES,
    );
    if (lines.length === 0) continue;
    const boxH = CANVAS_CHIP_LINE_PX * o.ratio * lines.length;
    ctx.globalAlpha = dim && !o.litEventIds.has(ev.id) ? UNLIT_ALPHA : 1;
    // Bottom-aligned to the top of the easement, so a two-line chip
    // grows upward into the gutter the extra line was reserved in and
    // every chip still sits as close as it can to the line it names.
    drawChip(ctx, lines, {
      x: xp,
      anchor: "center",
      cy: o.top - (Y_TICK_EASEMENT_PX + GUTTER_CHIP_GAP_PX) * o.ratio - boxH / 2,
      color: ev.color ?? theme().eventMarker,
      ratio: o.ratio,
    });
  }
  ctx.globalAlpha = 1;
  ctx.restore();
}

/** The box width {@link drawChip} would give a single-line `text` chip
 * — for measuring whether two chips' natural positions would collide,
 * before either is drawn. */
function chipBoxWidth(ctx: CanvasRenderingContext2D, text: string, ratio: number): number {
  return ctx.measureText(text).width + 2 * CHIP_PAD_X_PX * ratio;
}

/** Whether two chip boxes, each `width` wide and centred on `x`, would
 * share any pixels. */
function boxesOverlap(xa: number, wa: number, xb: number, wb: number): boolean {
  return Math.abs(xa - xb) < (wa + wb) / 2;
}

/** A box on the bottom axis that names one time: its x value `t`
 * (capture-relative seconds, the plot's x) and its extent in CSS px,
 * the coordinate system a DOM pointer event compares against. */
export interface TimeHitBox {
  t: number;
  left: number;
  top: number;
  width: number;
  height: number;
}

/** Whether `(cssX, cssY)` lies in `b`, edges included. */
function inTimeHitBox(b: TimeHitBox, cssX: number, cssY: number): boolean {
  return cssX >= b.left && cssX <= b.left + b.width && cssY >= b.top && cssY <= b.top + b.height;
}

/** The pinned chip's hit box for the gutter's click-to-pan, the cursor
 * it belongs to, and that cursor's own time — what the pan recentres
 * on. */
export interface PinnedCursorChip extends TimeHitBox {
  cursor: "a" | "b";
}

/** A drawn A or B chip's box; `pinned` marks the one (at most) pinned
 * to an edge, which is the one a click pans to. */
export interface CursorChipBox extends PinnedCursorChip {
  pinned: boolean;
}

/**
 * The calendar-time tooltip for a pointer at `(cssX, cssY)` over the
 * bottom axis: the local date and time of the first box it lands in —
 * a cursor chip or an x tick label — read through the trace time
 * cell's own formatter, so the two views name an instant identically
 * (ADR 0024). `null` on a miss, and everywhere when `baseSeconds` (the
 * panel's x-axis origin, absolute seconds) is not a wall clock: there
 * is then no instant to name.
 */
export function timeHoverTooltip(
  cssX: number,
  cssY: number,
  boxes: readonly TimeHitBox[],
  baseSeconds: number | null,
  pattern: string,
  timeDisplay: string = "elapsed",
): string | null {
  if (baseSeconds === null || !hasWallClockAnchor(baseSeconds)) return null;
  const hit = boxes.find((b) => inTimeHitBox(b, cssX, cssY));
  if (!hit) return null;
  // The tooltip is the other reading of the instant the box shows.
  return timeDisplay === "calendar"
    ? formatElapsed(hit.t, ELAPSED_FRAC_DIGITS)
    : formatCalendarTime(baseSeconds + hit.t, baseSeconds, pattern);
}

/**
 * The hit boxes of the bottom axis's tick labels (CSS px, canvas
 * origin): one per split, centred on its tick and `measure(label)`
 * wide, spanning the band uPlot draws the tick values in — below the
 * tick marks, their gap and the time-cursor gutter, above the axis
 * label. Built when a pointer asks rather than at paint time: the
 * splits are uPlot's, recorded by the axis `values` callback, and
 * `valToPos` answers for the scale they were drawn at.
 */
export function xTickLabelBoxes(
  u: uPlot,
  ticks: { splits: readonly number[]; labels: readonly string[] },
  o: { plotLeft: number; plotBottom: number; measure: (text: string) => number },
): TimeHitBox[] {
  const offset = X_TICK_SIZE_PX + X_AXIS_VALUE_GAP_PX + TIME_CURSOR_GUTTER_PX;
  const top = o.plotBottom + offset;
  const height = X_AXIS_SIZE_PX - offset;
  return ticks.splits.map((t, i) => {
    const width = o.measure(ticks.labels[i] ?? "");
    const x = o.plotLeft + u.valToPos(t, "x");
    return { t, left: x - width / 2, top, width, height };
  });
}

/**
 * Whether a pointer at `(cssX, cssY)` landed on `hit`'s box, and if so,
 * the pan that follows: the visible span unchanged, recentred on the
 * pinned cursor's time (same rule as jumping to an event marker). Calls
 * `pan` and returns `true` on a hit; otherwise touches nothing and
 * returns `false`, so the caller knows whether to swallow the event.
 *
 * Pulled out of the pointer listener itself so the hit-test and the
 * pan it produces can be driven directly in a test, with a fake `pan`,
 * instead of only through a real pointer event and a real uPlot
 * instance.
 */
export function routeCursorChipClick(
  hit: PinnedCursorChip | null,
  cssX: number,
  cssY: number,
  xs: { min: number | null; max: number | null },
  defaultWidthSeconds: number,
  pan: (min: number, max: number) => void,
): boolean {
  if (!hit || !inTimeHitBox(hit, cssX, cssY)) return false;
  const [min, max] = centerWindowOn(hit.t, xs, defaultWidthSeconds);
  pan(min, max);
  return true;
}

/**
 * The A and B time chips and Δt, in the gutter between the bottom
 * drawing axis's plot box and its x tick labels (ADR 0026).
 *
 * The cursor lines stay on the canvas; only the readouts move out, so
 * they can no longer cover the series they are read against. Once per
 * panel, beside the x-axis time label they now sit with: one x is one
 * time however many areas it crosses.
 *
 * Returns the box of every A/B chip drawn (see {@link CursorChipBox}),
 * in CSS px: the hover names each one's calendar time, and the one
 * flagged `pinned` is where a click routes into a pan. Empty when
 * nothing drew. Δt has no box — a duration names no instant.
 */
export function drawTimeCursorChips(
  ctx: CanvasRenderingContext2D,
  u: uPlot,
  o: {
    cursorXa: number | null;
    cursorXb: number | null;
    /** The plot box's horizontal extent, device px. */
    left: number;
    width: number;
    /** The gutter below it, device px. */
    gutterTop: number;
    gutter: number;
    /** Fractional digits the x-axis ticks are showing, so a chip reads
     * at the precision of the tick under it (ADR 0024). */
    xDigits: number;
    /** Calendar reading of the chips' times; Δt stays a duration. */
    calendar?: CalendarAxis | null;
    ratio: number;
  },
): CursorChipBox[] {
  const cal = o.calendar ?? null;
  const a = o.cursorXa;
  const b = o.cursorXb;
  if (a == null && b == null) return [];
  const inBounds = (xp: number) => xp >= o.left && xp <= o.left + o.width;
  const xaRaw = a != null ? u.valToPos(a, "x", true) : null;
  const xbRaw = b != null ? u.valToPos(b, "x", true) : null;
  // Resolved before any drawing starts, so a cursor (or the only one
  // there is) that's scrolled out of view draws nothing at all rather
  // than a half-drawn or doubly-pinned chip set: with two cursors,
  // *neither* end of the span is in view; with one, there is no span —
  // only a point, and it is not in view either.
  const nothingToShow =
    xaRaw != null && xbRaw != null
      ? !inBounds(xaRaw) && !inBounds(xbRaw)
      : !inBounds((xaRaw ?? xbRaw) as number);
  if (nothingToShow) return [];
  ctx.save();
  ctx.beginPath();
  ctx.rect(o.left, o.gutterTop, o.width, o.gutter);
  ctx.clip();
  const cy = o.gutterTop + o.gutter / 2;
  // A span is what the cursors were placed to measure, so Δt never
  // goes coarser than milliseconds even once the position labels have
  // zoomed out past that — finer when the ticks' own digits are finer.
  const deltaDigits = Math.max(3, o.xDigits);
  const clampX = (xp: number) => Math.min(Math.max(xp, o.left), o.left + o.width);
  // Every A/B chip drawn, in device px — converted to the returned CSS
  // px boxes once, at the end. `drawEdgeChip` or the row branch below
  // flags the one cursor that is pinned, if any.
  const drawn: { cursor: "a" | "b"; t: number; x: number; w: number; pinned: boolean }[] = [];
  // A cursor scrolled out of the visible window still names a place on
  // the timeline, so — as long as the *other* cursor is still in view —
  // its chip pins to the edge on its side instead of disappearing, and
  // clicking it pans there (the span the cursors measure stays
  // reachable even once you've zoomed into part of it).
  const drawEdgeChip = (cursor: "a" | "b", xpRaw: number, t: number, text: string, color: string) => {
    const xp = clampX(xpRaw);
    const w = chipBoxWidth(ctx, text, o.ratio);
    if (xp === xpRaw) {
      drawChip(ctx, [text], { x: xp, anchor: "center", cy, color, ratio: o.ratio });
      drawn.push({ cursor, t, x: xp - w / 2, w, pinned: false });
      return;
    }
    // Pinned: a centred chip would hang half its box past the gutter's
    // clip, so anchor it by the edge it's pinned to instead.
    const x = xpRaw < o.left ? o.left : o.left + o.width - w;
    drawChip(ctx, [text], { x, anchor: "left", cy, color, ratio: o.ratio });
    drawn.push({ cursor, t, x, w, pinned: true });
  };
  if (a != null && b != null && xaRaw != null && xbRaw != null) {
    const aText = `A ${plotTimeText(a, o.xDigits, cal)}`;
    const deltaText = `Δt ${formatDurationSeconds(Math.abs(b - a), deltaDigits)}`;
    const bText = `B ${plotTimeText(b, o.xDigits, cal)}`;
    const xa = clampX(xaRaw);
    const xb = clampX(xbRaw);
    const xDelta = (xa + xb) / 2;
    const wA = chipBoxWidth(ctx, aText, o.ratio);
    const wDelta = chipBoxWidth(ctx, deltaText, o.ratio);
    const wB = chipBoxWidth(ctx, bText, o.ratio);
    const overlapRow =
      boxesOverlap(xa, wA, xDelta, wDelta) ||
      boxesOverlap(xDelta, wDelta, xb, wB) ||
      boxesOverlap(xa, wA, xb, wB);
    if (overlapRow) {
      // A narrow span puts the three chips' natural (centred) boxes on
      // overlapping pixels, which buries the Δt reading under A and B.
      // Lay them out as one row instead — still centred on the cursor
      // midpoint — rather than stacked on top of each other.
      const gap = CHIP_PAD_X_PX * o.ratio;
      const total = wA + wDelta + wB + gap * 2;
      const rowLeft = Math.min(Math.max((xa + xb) / 2 - total / 2, o.left), o.left + o.width - total);
      const deltaX = rowLeft + wA + gap;
      const bX = deltaX + wDelta + gap;
      drawChip(ctx, [aText], { x: rowLeft, anchor: "left", cy, color: theme().cursorA, ratio: o.ratio });
      drawChip(ctx, [deltaText], { x: deltaX, anchor: "left", cy, color: theme().axisText, ratio: o.ratio });
      drawChip(ctx, [bText], { x: bX, anchor: "left", cy, color: theme().cursorB, ratio: o.ratio });
      // At most one side is out of view here (both-out bailed above),
      // so at most one is flagged.
      drawn.push({ cursor: "a", t: a, x: rowLeft, w: wA, pinned: !inBounds(xaRaw) });
      drawn.push({ cursor: "b", t: b, x: bX, w: wB, pinned: !inBounds(xbRaw) });
    } else {
      // Δt first: the two cursor times are the readings and the span
      // between them is derived from them, so when a narrow span puts
      // all three chips on the same pixels, the readings are what
      // survive. Its midpoint of two in-bounds positions is always
      // itself in bounds, so it never needs pinning.
      drawChip(ctx, [deltaText], { x: xDelta, anchor: "center", cy, color: theme().axisText, ratio: o.ratio });
      // "<letter> <time>", so a chip says both which cursor and where —
      // the trace's elapsed-time format, at the ticks' adaptive
      // precision.
      drawEdgeChip("a", xaRaw, a, aText, theme().cursorA);
      drawEdgeChip("b", xbRaw, b, bText, theme().cursorB);
    }
  } else {
    // A lone cursor — already known to be in view, or `nothingToShow`
    // would have returned above. (Only a *pair*, with the other end in
    // view, is worth pinning and reaching back to when it isn't.)
    const t = a ?? (b as number);
    const xpRaw = (xaRaw ?? xbRaw) as number;
    const text = `${a != null ? "A" : "B"} ${plotTimeText(t, o.xDigits, cal)}`;
    const color = a != null ? theme().cursorA : theme().cursorB;
    drawChip(ctx, [text], { x: xpRaw, anchor: "center", cy, color, ratio: o.ratio });
    const w = chipBoxWidth(ctx, text, o.ratio);
    drawn.push({ cursor: a != null ? "a" : "b", t, x: xpRaw - w / 2, w, pinned: false });
  }
  ctx.restore();
  return drawn.map(({ cursor, t, x, w, pinned }) => ({
    cursor,
    t,
    pinned,
    left: x / o.ratio,
    top: o.gutterTop / o.ratio,
    width: w / o.ratio,
    height: o.gutter / o.ratio,
  }));
}

/**
 * The H1 / H2 value cursor chips and ΔH, in the y gutter at each
 * cursor's own height (ADR 0026).
 *
 * Per axis rather than once per panel: a y cursor is a value on *this*
 * axis's scale, so unlike the time chips it has nowhere else to be
 * said. The horizontal cursor lines stay on the canvas; the chips move
 * into the strip the y ticks live in, where they cover an axis label
 * rather than a reading.
 */
export function drawValueCursorChips(
  ctx: CanvasRenderingContext2D,
  u: uPlot,
  o: {
    cursorYh1: number | null;
    cursorYh2: number | null;
    /** The plot box's left edge, device px — the y gutter is `[0,
     * left]` — and its vertical extent, which bounds the gutter. */
    left: number;
    top: number;
    height: number;
    ratio: number;
  },
): void {
  const h1 = o.cursorYh1;
  const h2 = o.cursorYh2;
  if (h1 == null && h2 == null) return;
  ctx.save();
  ctx.beginPath();
  ctx.rect(0, o.top, o.left, o.height);
  ctx.clip();
  // Left-aligned at a fixed x, so the three chips read as one column.
  // The gutter is sized by the tick labels and never by a cursor: a
  // width that moved with a transient reading would slide every plot
  // box in the stack sideways as that cursor was placed.
  const x = GUTTER_CHIP_GAP_PX * o.ratio;
  const chip = (v: number, text: string, color: string) => {
    const yp = u.valToPos(v, "y", true);
    if (yp < o.top - 4 || yp > o.top + o.height + 4) return;
    drawChip(ctx, [text], { x, anchor: "left", cy: yp, color, ratio: o.ratio });
  };
  if (h1 != null && h2 != null) {
    chip((h1 + h2) / 2, `ΔH ${fmtVal(Math.abs(h2 - h1))}`, theme().axisText);
  }
  if (h1 != null) chip(h1, "H1", theme().cursorA);
  if (h2 != null) chip(h2, "H2", theme().cursorB);
  ctx.restore();
}

/**
 * The bottom drawing axis's own time label, drawn on the hover overlay.
 *
 * uPlot reserves the band (the axis carries a blank label, so the space
 * is its own layout's) but paints nothing in it: the text carries the
 * free cursor's position on the timeline, which changes on every
 * pointer move, and re-running uPlot's axis pass for that would take
 * the whole series layer with it (ADR 0026). Same font, same colour and
 * the same centred position uPlot would have drawn it at — it is the
 * axis label, just painted a layer up.
 */
export function drawXAxisTimeLabel(
  ctx: CanvasRenderingContext2D,
  u: uPlot,
  o: {
    hoverX: number | null;
    /** The plot box, device px. */
    left: number;
    top: number;
    width: number;
    height: number;
    ratio: number;
    /** Calendar reading: the label carries the window's date(s). */
    calendar?: CalendarAxis | null;
  },
): void {
  const text = xAxisLabelText(
    o.hoverX,
    u.scales.x.max ?? null,
    fracDigitsForSpan((u.scales.x.max ?? 0) - (u.scales.x.min ?? 0)),
    o.calendar ?? null,
    u.scales.x.min ?? null,
  );
  ctx.save();
  ctx.font = xAxisLabelFont(o.ratio);
  ctx.fillStyle = theme().axisText;
  ctx.textAlign = "center";
  ctx.textBaseline = "top";
  // Centred on the plot box and hung below the axis, exactly where
  // uPlot puts a bottom axis's label: its label position is the foot of
  // the plot box plus the axis's own reserved size.
  ctx.fillText(
    text,
    Math.round(o.left + o.width / 2),
    Math.round(o.top + o.height + X_AXIS_SIZE_PX * o.ratio),
  );
  ctx.restore();
}

/**
 * Everything the **pointer and the cursors** put on a plot area, painted
 * on the overlay canvas rather than into uPlot's own draw (ADR 0026).
 *
 * The split is by input, not by looks: a mark whose position or presence
 * follows the shared hover x, an A/B/H cursor or the lit event set draws
 * here, and everything tied to the *data* — the dashed extrapolation
 * stretches, the lane tiles and their labels — stays in the `draw` hook
 * where the data is. That is what makes a hover free: uPlot caches a
 * series' line path but rebuilds its point layer on every repaint, so a
 * `redraw` for a moved crosshair re-rasterized every marker of every
 * series of every stacked area.
 *
 * Order and clipping are the draw hook's, unchanged: lines and markers
 * inside the plot box, readouts in the gutters outside it, each of the
 * chip functions clipping to its own gutter so none of them can paint
 * over a series.
 */
export function drawHoverOverlay(
  ctx: CanvasRenderingContext2D,
  u: uPlot,
  o: {
    events: readonly NoteEvent[];
    litEventIds: ReadonlySet<string>;
    eventExtents: readonly PlotExtent[];
    cursorXa: number | null;
    cursorXb: number | null;
    cursorYh1: number | null;
    cursorYh2: number | null;
    hoverX: number | null;
    signals: readonly { hidden?: boolean }[];
    /** Per series (0-based), the merged columns it has a sample at. */
    sampleColumns: readonly (readonly number[] | undefined)[];
    color: (seriesIdx0: number) => string;
    showPoints: ShowPointsMode;
    /** Whether this area carries the panel's top / bottom once-per-panel
     * gutter — the same anchoring the drawing axes already use. */
    isFirst: boolean;
    isLast: boolean;
    /** Calendar reading of the bottom axis's chips and label. */
    calendar?: CalendarAxis | null;
  },
): CursorChipBox[] {
  const ratio = u.ctx.canvas.width / u.width || 1;
  const { left, top, width, height } = u.bbox;
  ctx.save();
  ctx.beginPath();
  ctx.rect(left, top, width, height);
  ctx.clip();
  ctx.font = `600 ${9.5 * ratio}px ui-monospace, monospace`;
  ctx.lineWidth = 1 * ratio;
  // The *line* only. Every readout that used to ride one — an event's
  // label chip, a cursor's time — draws in a gutter outside the plot
  // box (ADR 0026), after this clip is released.
  const vline = (xVal: number, color: string, dash: number[]) => {
    const xp = u.valToPos(xVal, "x", true);
    if (xp < left - 4 || xp > left + width + 4) return;
    ctx.strokeStyle = color;
    ctx.setLineDash(dash.map((d) => d * ratio));
    ctx.beginPath();
    ctx.moveTo(xp, top);
    ctx.lineTo(xp, top + height);
    ctx.stroke();
    ctx.setLineDash([]);
  };
  // A linked pair's extent, as an event-colored wash at low opacity
  // (owner ruling) — behind the marker lines, because it is the region
  // the two of them bound. Drawn **only** while one of the pair is being
  // acted on: `eventExtents` is empty at rest, so this loop and
  // everything the highlight adds below costs nothing and paints nothing
  // on a plot nobody is pointing at.
  drawEventExtents(ctx, u, { extents: o.eventExtents, top, height, left, width, ratio });
  // While an event is being acted on, the ones it says nothing about go
  // quiet, so the pair (or the single event) reads at a glance.
  // `litEventIds` is empty at rest, and then every line draws exactly as
  // it always has.
  const dimLines = o.litEventIds.size > 0;
  // Lit markers draw last so nothing paints over the one the reader is
  // pointing at — fading its neighbours and then burying its label under
  // one of their chips would say two opposite things at once.
  for (const ev of litLast(o.events, o.litEventIds)) {
    ctx.globalAlpha = dimLines && !o.litEventIds.has(ev.id) ? UNLIT_ALPHA : 1;
    vline(ev.t, ev.color ?? theme().eventMarker, ev.id === "__t0" ? [] : [2, 3]);
  }
  ctx.globalAlpha = 1;
  // The A/B cursors are panel-level, so their *lines* cross every
  // stacked area — that is what makes a reading in one area line up with
  // a reading in another. Their timestamps are not: one x is one time
  // however many areas it crosses, and repeating it down the stack is
  // the same number said N times over the data. They ride the bottom
  // drawing axis, in the gutter above its tick labels, with the x-axis
  // time label and the Δt chip — so everything the panel says about
  // *when* is in one place (ADR 0026).
  if (o.cursorXa != null) {
    vline(o.cursorXa, theme().cursorA, [4, 3]);
  }
  if (o.cursorXb != null) {
    vline(o.cursorXb, theme().cursorB, [4, 3]);
  }
  // The shared mouse crosshair (panel-level, like A/B): drawn in *every*
  // stacked area at the same x, so the hover in one area lines up with
  // the readouts everywhere. No label — it tracks the pointer; `vline`
  // clips it when the x falls outside this area's window, same as A/B.
  if (o.hoverX != null) {
    vline(o.hoverX, theme().crosshair, [4, 3]);
  }
  // ...and the markers that go with it (ADR 0026). Same shared x, so a
  // pointer resting in *any* area of the panel reveals every area's
  // nearest samples at once — the parity the per-instance hover point
  // uPlot draws could never have, since a uPlot instance only knows
  // about its own pointer. Drawn after the crosshair so it sits on the
  // line rather than under it.
  //
  // `off` means off here as everywhere else; `auto` and `on` both
  // reveal, because what the hover adds is one marker per series and
  // neither the density rule nor the ≤32 floor has an opinion about a
  // single column under the pointer. Those two go on governing the
  // *static* markers, which is where the modes differ.
  if (o.showPoints !== "off") {
    drawHoverMarkers(ctx, u, {
      hoverX: o.hoverX,
      signals: o.signals,
      sampleColumns: o.sampleColumns,
      color: o.color,
      ratio,
      left,
      width,
    });
  }
  // The *line* only, like `vline`: H1/H2 and ΔH read out in the y gutter
  // now (ADR 0026).
  const hline = (yVal: number, color: string) => {
    const yp = u.valToPos(yVal, "y", true);
    if (yp < top - 4 || yp > top + height + 4) return;
    ctx.strokeStyle = color;
    ctx.setLineDash([4 * ratio, 3 * ratio]);
    ctx.beginPath();
    ctx.moveTo(left, yp);
    ctx.lineTo(left + width, yp);
    ctx.stroke();
    ctx.setLineDash([]);
  };
  if (o.cursorYh1 != null) hline(o.cursorYh1, theme().cursorA);
  if (o.cursorYh2 != null) hline(o.cursorYh2, theme().cursorB);
  ctx.restore();
  // Out of the data area and into the gutters (ADR 0026). Everything
  // above this line is a line that ties a readout to a place in the
  // data; everything below is a readout, and a readout drawn over the
  // series it is read from is the defect these gutters answer. Each
  // function clips to its own gutter, so none of them can paint inside
  // the plot box.
  ctx.font = `600 ${9.5 * ratio}px ui-monospace, monospace`;
  ctx.lineWidth = 1 * ratio;
  if (o.isFirst) {
    // The gutter the chips hang in is `u.bbox.top`, which is the top
    // padding the same `isFirst` sized.
    drawEventLabelChips(ctx, u, {
      events: o.events,
      litEventIds: o.litEventIds,
      left,
      width,
      top,
      gutter: top,
      ratio,
    });
  }
  let chips: CursorChipBox[] = [];
  if (o.isLast) {
    chips = drawTimeCursorChips(ctx, u, {
      cursorXa: o.cursorXa,
      cursorXb: o.cursorXb,
      left,
      width,
      // Below the tick marks, which keep their length: the gutter was
      // inserted into the gap between them and the tick values.
      gutterTop: top + height + X_TICK_SIZE_PX * ratio,
      gutter: TIME_CURSOR_GUTTER_PX * ratio,
      xDigits: fracDigitsForSpan((u.scales.x.max ?? 0) - (u.scales.x.min ?? 0)),
      calendar: o.calendar,
      ratio,
    });
    drawXAxisTimeLabel(ctx, u, {
      hoverX: o.hoverX,
      left,
      top,
      width,
      height,
      ratio,
      calendar: o.calendar,
    });
  }
  drawValueCursorChips(ctx, u, {
    cursorYh1: o.cursorYh1,
    cursorYh2: o.cursorYh2,
    left,
    top,
    height,
    ratio,
  });
  return chips;
}

/** The overlay canvas of one plot area, and the context it is painted
 * through. */
export interface HoverOverlay {
  canvas: HTMLCanvasElement;
  ctx: CanvasRenderingContext2D;
}

/**
 * Stack a second canvas over a constructed uPlot instance for
 * {@link drawHoverOverlay} to paint on, or `null` where the environment
 * has no 2D context.
 *
 * It goes inside `u.over` — uPlot's own topmost layer, so nothing it
 * draws can be buried by the series — but it is sized and offset to the
 * *whole* canvas rather than to the plot box, because the readouts it
 * carries live in the gutters outside it. That also keeps the
 * coordinates uPlot's own: `u.bbox` addresses the same pixels here as it
 * does in the `draw` hook.
 *
 * `pointer-events: none`, so the surface uPlot listens on is unchanged.
 */
export function createHoverOverlay(u: uPlot): HoverOverlay | null {
  const canvas = document.createElement("canvas");
  canvas.className = "plot-hover-overlay";
  u.over.appendChild(canvas);
  const ctx = canvas.getContext("2d");
  if (!ctx) {
    canvas.remove();
    return null;
  }
  const overlay = { canvas, ctx };
  syncHoverOverlay(overlay, u);
  return overlay;
}

/** Match the overlay canvas to the instance's current size and plot box.
 * Called before every paint rather than from a resize hook: the plot box
 * moves for reasons that are not resizes (the event-label gutter grows
 * with its labels), and the check is two integer comparisons. */
export function syncHoverOverlay(o: HoverOverlay, u: uPlot): void {
  const dev = u.ctx.canvas;
  // Assigning either dimension clears the canvas, so only do it when it
  // actually changed — the paint that follows clears it anyway.
  if (o.canvas.width !== dev.width) o.canvas.width = dev.width;
  if (o.canvas.height !== dev.height) o.canvas.height = dev.height;
  const ratio = dev.width / u.width || 1;
  const style = o.canvas.style;
  style.position = "absolute";
  style.pointerEvents = "none";
  // `u.over` sits at the plot box's origin; back the overlay out to the
  // canvas's, so device-pixel coordinates line up with uPlot's.
  style.left = `${-u.bbox.left / ratio}px`;
  style.top = `${-u.bbox.top / ratio}px`;
  style.width = `${u.width}px`;
  style.height = `${u.height}px`;
}

/** Memoised: a plot panel re-renders for its own reasons (toolbar
 * menus, the ~2 Hz perf badge, cursor placement) far more often than
 * any area's inputs change, and an area render walks its whole signal
 * list. The panel holds up its end by handing every callback down as a
 * stable identity — the per-axis bundle in `AxisHandlers` and the
 * grouped `PlotAreaReports` — so this memo can actually hit. */
export const PlotArea = memo(function PlotArea(p: PlotAreaProps) {
  diagCount("render.PlotArea"); // DIAG
  // The side-panel resize persists on every mouse move; the gesture is
  // what makes the whole drag one undo step.
  const undoGesture = useUndoGesture();
  const {
    area,
    flexGrow,
    collapsed,
    collapsedBySolo,
    collapsedByAxis,
    soloMaskedKeys,
    soloOffPageKeys,
    soloScope,
    soloChip,
    collapsedRunHead,
    enumLanes,
    label,
    subtitle,
    isFirst,
    isLast,
    focused,
    removable,
    isParentHead,
    winStart,
    winEnd,
    originSeconds,
    baseSeconds,
    modelEpoch,
    live,
    followLive,
    showPoints,
    signalsWidth,
    onResizeSignalsWidth,
    cursorMode,
    cursorXa,
    cursorXb,
    cursorYh1,
    cursorYh2,
    hoverX,
    onHoverX,
    events,
    eventExtents,
    litEventIds,
    litKeys,
    xSyncRef,
    registerInstance,
    plotSurface,
    reportGutterNeed,
    onUserXChange,
    onAreaResampled,
    onPlaceCursorX,
    onPlaceCursorY,
    onAddNote,
    selectionSubjects,
    reports,
    resetYEpoch,
    xEpoch,
    fitYEpoch,
    refitYEpoch,
    showDiag,
    onSetPrimarySignal,
    onSelectSignal,
    onSetYAxisMode,
    onToggleAxisCollapsed,
    onFocus,
    onRemoveArea,
    onDragArea,
    onDropArea,
    onRemoveSignal,
    onDropSignal,
    onToggleHidden,
    displayUnits,
    onSetDisplayUnit,
    onSetPatterns,
    onMaterializePatterns,
    yScale,
    ignoreManualY,
    onIgnoreManualY,
    onSetYScale,
    selectedKeys,
    manualKeys,
    patternResolutions,
    catalog,
    busNameLookup,
    busColorLookup,
    ecuLookup,
    valueFormats,
    resolveColor,
    seriesColor,
    panelElementId,
    onSetSelectionHidden,
    onSetSelectionColor,
    onDragSelection,
    onSortArea,
  } = p;

  /// The shared **math signal** listing (`docs/CONTEXT.md`), read from
  /// the context rather than drilled through the panel: a math row
  /// names its definition by *stable id*, so everything a row shows —
  /// the display name, the resolved unit, the buses feeding it, and the
  /// definition the expanded editor writes — is looked up here. The
  /// same listing the Database panel's Computed branch renders, so the
  /// two surfaces cannot answer differently about one definition.
  const { mathSignals } = useMathSignals();
  const mathById = useMemo(
    () => new Map(mathSignals.map((m) => [m.id, m])),
    [mathSignals],
  );
  const mathRecordFor = (s: SignalRef) =>
    s.math ? mathById.get(s.signalName) ?? null : null;
  /// Which math rows are expanded into their editor. **View-local**:
  /// an expansion is a look at a definition, not a fact about it, so it
  /// is not persisted and every plot area holds its own.
  const [expandedMath, setExpandedMath] = useState<ReadonlySet<string>>(
    () => new Set<string>(),
  );

  /** Fold dropped patterns into this area's own list (ADR 0045): live,
   * deduped, and never flattened to their current matches — that is
   * what the explicit materialize path is for. */
  const appendPatterns = useCallback(
    (incoming: readonly string[]) =>
      onSetPatterns([...new Set([...(area.patterns ?? []), ...incoming])]),
    [area.patterns, onSetPatterns],
  );

  /** How often the live loop below re-samples, from `settings.json`
   * (ADR 0034). Drawing stays pinned to rAF — this is the fetch, which
   * is where the host-side cost is. */
  const fetchIntervalMs = useSetting("plot_fetch_interval_ms");
  // The calendar reading of the x axis (ADR 0024): ticks, title, chips.
  // A ref, because the uPlot closures outlive a render; the effect below
  // re-labels the axis when the reading changes.
  const timeDisplay = useSetting("time_display");
  const datePattern = useSetting("date_time_pattern");
  const calendar = calendarAxis(baseSeconds, timeDisplay, datePattern);
  const calendarRef = useRef(calendar);
  calendarRef.current = calendar;
  const calendarKey = calendar ? `${calendar.base}|${calendar.pattern}` : "";

  /** How a float reads, from `settings.json` (ADR 0034). Reactive
   * because the y-axis tick formatter is a closure the uPlot instance
   * keeps — it is in the rebuild effect's deps, so a settings change
   * re-labels the axis rather than waiting for a relaunch. The value
   * readouts below re-render with this component. */
  const floatRule = useFloatFormatRule();

  /** The active theme. Read here for two reasons: the side panel's
   * swatches resolve a color while rendering (and this component is
   * behind a `memo`, so nothing else would re-render it), and the
   * canvas needs the redraw below. */
  const themeName = useThemeName();

  const canvasRef = useRef<HTMLDivElement | null>(null);
  /** The empty stand-in drawn in the canvas column while collapsed. */
  const placeholderRef = useRef<HTMLDivElement | null>(null);
  /** The side panel's own scroll container. Solo's off-page rows drop
   * out of the list entirely (item 5), so the useful "scroll into
   * view" a page step needs reduces to scrolling this back to the top
   * — the short on-show list then starts right at the head. */
  const signalsScrollRef = useRef<HTMLDivElement | null>(null);
  useEffect(() => {
    if (signalsScrollRef.current) signalsScrollRef.current.scrollTop = 0;
  }, [soloScope]);
  const uplotRef = useRef<uPlot | null>(null);
  /** The canvas the hover chrome draws on, stacked over `uplotRef`'s
   * (ADR 0026). Created with the instance and removed with it. */
  const overlayRef = useRef<HoverOverlay | null>(null);
  /** The current overlay paint, reachable from the `draw` hook — which
   * is registered once per instance and would otherwise keep the props
   * the instance was built with. */
  const paintHoverOverlayRef = useRef<() => void>(() => {});
  /** The last-painted A/B chips' hit boxes, read by the gutter's
   * click-to-pan and calendar-time hover listeners (set up once in the
   * `ready` hook, so they need a ref rather than a closure over this
   * render's props). Rewritten on every repaint, so a stale box can
   * never outlive the frame it was drawn in. */
  const cursorChipBoxesRef = useRef<CursorChipBox[]>([]);
  /** The bottom axis's current tick splits and their labels, as uPlot's
   * `values` callback last produced them — what the hover hit-tests a
   * tick label against. */
  const xTicksRef = useRef<{ splits: readonly number[]; labels: readonly string[] }>({ splits: [], labels: [] });
  const seriesRef = useRef<Map<string, Series>>(new Map());
  const presentRef = useRef<Map<string, number | null>>(new Map());
  const resampleBusyRef = useRef(false);
  /** True while the host's last answer for this area was a *prefix* —
   * the serve ran out of its catch-up budget (ADR 0049). It runs the
   * re-sample loop below alongside `live`, because "the view
   * re-requests" is not something a running trace's loop can be relied
   * on to do: a restored capture is stopped, and a cold pyramid rebuild
   * under it would otherwise leave the first prefix on screen until the
   * user zoomed or hit Fit Data. Cleared by the completeness token, so
   * the loop stops the moment the host says it has caught up. */
  const [catchingUp, setCatchingUp] = useState(false);
  // The plot's time-addressed windowed source (ADR 0025): it owns the
  // fetch + cache lifecycle (descriptor-memo, re-anchor, base/extent),
  // leaving `resample` only the renderer-shaping. Methods are stable
  // (`useCallback`), so destructure them for the resample closure.
  const range = useDecimatedRange();
  const { sample: sampleRange, current: currentRange, reset: resetRange } = range;
  /** Per-signal y-range pinned by a manual Fit Y (signal key → [lo, hi]
   * snapshot of the rendered extent at the moment Fit Y was hit). Only
   * read while {@link manualFitYRef} is set — it's a view-local user
   * override of the display, not model state. In follow-live the
   * y-extent otherwise comes from the host's `signal_min_max` (ADR 0025);
   * paused, from {@link heldRangesRef}. */
  const manualRangesRef = useRef<Map<string, { lo: number; hi: number }>>(new Map());
  /** Per-signal y-range a paused axis holds (ADR 0026), in the unit the
   * signal *decodes* in so a display-unit pick carries it like the
   * host's extent. Every follow-live tick rewrites it with the extents
   * it draws, so turning follow-live off keeps exactly that range; a
   * paused tick only reads it, seeding a missing entry (a plot that
   * starts paused, a signal added while paused, the refit after Fit
   * Data) from the samples on screen. Cleared by Fit Data. */
  const heldRangesRef = useRef<Map<string, { lo: number; hi: number }>>(new Map());
  /** True while a manual Fit Y override is active — the per-tick
   * normalisation in `resample` reads {@link manualRangesRef} instead of
   * the host extent. Cleared by Fit Data. */
  const manualFitYRef = useRef(false);
  /** Rolling scroll-smoothness meter, fed from the draw hook. */
  const jankRef = useRef(emptyJankMeter());
  /** The y-range actually used to normalise each signal on the most
   * recent resample — the widen-only latch, the manual Fit Y pin, or
   * the !follow-live hold, whichever was active. Surfaced in
   * the side-panel rows so users can see what range the auto-norm is
   * operating against. */
  const effectiveRangesRef = useRef<Map<string, ResolvedAxisRange>>(new Map());
  /** The primary signal's `{lo, hi, unit}` as of the most recent
   * resample, read by the y-axis value formatter to render real units
   * on the y-tick labels (the underlying data is normalised to
   * [0, 1]). Lives in a ref because the formatter is captured at
   * uPlot construction time and we don't want to recreate the chart
   * every time the primary changes. */
  const primaryAxisRef = useRef<(ResolvedAxisRange & { unit: string | null }) | null>(null);
  /** One-shot: have we already done the post-mount rebuild that
   * compensates for restored-from-project panels where the canvas
   * isn't laid out yet at uPlot's first construction? */
  const postMountRebuildDoneRef = useRef(false);
  /** The signal set the live uPlot instance was constructed for, so the
   * construction effect can tell a set change (cache is stale) from a
   * rebuild for any other reason (cache is still good). `null` before
   * the first construction. */
  const builtSignalSetRef = useRef<string | null>(null);
  /** Set by the construction effect when the fresh — and therefore
   * empty — uPlot instance should be repainted from the windowed
   * source's cached window instead of waiting on a refetch. Consumed by
   * the next resample. */
  const repaintFromCacheRef = useRef(false);
  /** The host's per-signal all-time extents from the most recent fetch
   * that asked for them, so a repaint normalises against the same range
   * the drawn window was normalised against (ADR 0025 — the extent is a
   * model fact; this is just the last answer, not a substitute for it).
   * Keyed by signal, like the decimation cache, so it survives a
   * reorder of the very list the sidecar answered in. */
  const hostExtentsRef = useRef<ReadonlyMap<string, SignalExtent> | null>(null);
  /** Read through a ref for the same reason the color resolver is: the
   * fetch loop applies it, and closing over the prop would rebuild that
   * loop whenever any series' display unit moved. */
  const displayUnitsRef = useRef(displayUnits);
  displayUnitsRef.current = displayUnits;
  const lastResampleTsRef = useRef(0);
  const rateEmaRef = useRef(0);
  /** Synchronous cost (ms) of the last resample's render section — what
   * the fetch loop paces itself against so a many-series area can't take
   * the whole UI thread (`plotPacing.ts`). */
  const renderCostMsRef = useRef(0);
  const [valueTick, setValueTick] = useState(0); // bump → re-render side panel
  /** Filter-editor visibility (ADR 0020). Closed by default;
   * the "filter…" button in the side-panel head toggles it. The
   * editor itself is rendered below the head row when open, so it
   * stacks above the signals list. */
  const [filterEditOpen, setFilterEditOpen] = useState(false);
  // Bumped from the first ResizeObserver tick when the canvas turns
  // out to be a different size than what uPlot was constructed at
  // (typical on initial mount — dockview hasn't laid the panel out
  // yet). The construction effect depends on this, so bumping it
  // destroys + rebuilds uPlot at the now-correct size.
  const [resizeTick, setResizeTick] = useState(0);

  const areaId = area.id;
  const signals = area.signals;
  /** The signal list in **order** — what the uPlot instance is built
   * against, since its series array is index-parallel with `signals`.
   * Only the instance keys on this: reordering the rows does cost a
   * destroy + rebuild, and nothing else. */
  const signalSetKey = signals.map(signalRefKey).join("|");
  /** The same list as a **set** — what the sampled data keys on. The
   * decimation cache is a map from signal key to series, so a reorder
   * leaves every sample it holds valid; only a signal joining or leaving
   * makes it stale. Deriving both from one place (rather than spelling
   * the join out again at each use) is what keeps the cache descriptor
   * and the built-instance compare from drifting apart. */
  const signalMembershipKey = signals.map(signalRefKey).sort().join("|");
  /** The signals that draw — hidden by the user or masked by solo, a
   * signal is neither fetched nor merged. The merge builds one row per
   * series across the union of every series' timestamps, so a series
   * that draws nothing still cost a full-width row and widened the
   * union for everyone else; at hundreds of solo-paged signals on one
   * axis that ran the renderer out of heap. The sampled window keys on
   * this set, so showing a signal refetches. */
  const drawnSignals = useMemo(() => signals.filter((s) => !s.hidden), [signals]);
  const drawnMembershipKey = drawnSignals.map(signalRefKey).sort().join("|");
  /** "Nothing drawn *yet*" for the current signal set, as opposed to
   * "nothing to draw". A membership change re-anchors the windowed
   * source, so the next sample is a cold whole-window one — seconds
   * against a large buffer with a cold decimation cache. Gated behind a
   * short delay so a fast add never flashes it. A reorder keeps the
   * cache, so it isn't a wait at all. */
  const { waiting: buildingFirstSample, settled: firstSampleSettled } = useFirstSampleWait(
    signals.length > 0 ? signalMembershipKey : null,
  );
  /** Live mirror of `signals` for the uPlot draw hook, which is
   * captured at construction and so would otherwise see the signal
   * list as it was then — `signalSetKey` deliberately excludes
   * `hidden` and carries no color, so neither rebuilds the instance. */
  const signalsRef = useRef(signals);
  signalsRef.current = signals;
  /** Live mirror of the selection for the construction effect, which is
   * not re-run on a selection change (that is the point) but must build
   * a rebuilt instance with the widths the selection already implies. */
  const selectedKeysRef = useRef(selectedKeys);
  selectedKeysRef.current = selectedKeys;
  /** Same, for the transient highlight: a rebuild mid-hover must open
   * with the fade already applied rather than flashing every series
   * bright for one draw. */
  const litKeysRef = useRef(litKeys);
  litKeysRef.current = litKeys;
  /** Which signal's raw range / unit drives the y-axis labels. Falls
   * back to the first non-hidden signal if the configured key is no
   * longer present (signal removed). `null` when the area is empty. */
  const primarySignal: SignalRef | null = (() => {
    const configured = area.primarySignalKey
      ? signals.find((s) => signalRefKey(s) === area.primarySignalKey)
      : null;
    if (configured) return configured;
    return signals.find((s) => !s.hidden) ?? signals[0] ?? null;
  })();
  const primaryKey = primarySignal ? signalRefKey(primarySignal) : null;
  // resample() is a stable useCallback — without a ref it would close
  // over a stale `primaryKey` and clobber `primaryAxisRef` back to the
  // old primary every tick (very visible while autoscrolling: the
  // labels flicker to the new primary then revert).
  const primaryKeyRef = useRef(primaryKey);
  primaryKeyRef.current = primaryKey;
  // Same problem for the primary's color, which the y-axis stroke /
  // ticks / labels read each draw to match the trace.
  const primaryColorRef = useRef<string | null>(
    primarySignal ? seriesColor(primarySignal) : null,
  );
  primaryColorRef.current = primarySignal ? seriesColor(primarySignal) : null;
  /** Live mirror of the series-color resolver, for the same reason as
   * `signalsRef`: the draw hooks and the function strokes are captured
   * at construction, and a recolor must not need a rebuild. */
  const seriesColorRef = useRef(seriesColor);
  seriesColorRef.current = seriesColor;
  // Same reason as the colormap resolver below: a series stroke is a
  // function uPlot calls per draw, so a generator rule changing the
  // answer only reaches the canvas on the next one. A running plot
  // redraws on every sample; a paused/stopped one needs the nudge.
  useEffect(() => {
    uplotRef.current?.redraw();
  }, [seriesColor]);
  // Live value→color resolver for the draw hook (ADR 0029): updated each
  // render so a colormap edit re-tints the enum lane on the next draw
  // without rebuilding the uPlot instance.
  const colorResolverRef = useRef<ColorResolver>(resolveColor);
  colorResolverRef.current = resolveColor;
  // uPlot draws imperatively, so a colormap edit only re-tints the enum
  // lane on the next redraw. A running plot redraws on every sample; for
  // a paused/stopped one, force a redraw when the resolver changes.
  useEffect(() => {
    uplotRef.current?.redraw();
  }, [resolveColor]);

  // Same reason, for a theme change: the axis stroke / grid / tick
  // colors are functions uPlot resolves per draw and the draw hook
  // reads `theme()` live, so one redraw is all it takes — but a plot
  // that isn't receiving samples would keep the old chrome until
  // something else nudged it, which is exactly the stale canvas the
  // switch must not leave behind.
  useEffect(() => {
    uplotRef.current?.redraw();
  }, [themeName]);

  // Draw the selection in the plot: a selected series gets a bold line.
  // uPlot re-reads `series[i].width` on every draw, so applying the
  // selection is a write onto the live instance plus a redraw — never a
  // rebuild, which at the series counts this panel targets is the cost
  // the pacing work exists to avoid.
  useEffect(() => {
    const u = uplotRef.current;
    if (!u) return;
    let changed = false;
    signals.forEach((s, i) => {
      const series = u.series[i + 1]; // series[0] is x
      if (!series) return;
      const w = selectedKeys.has(signalRefKey(s)) ? SELECTED_SERIES_WIDTH : 1;
      if (series.width === w) return;
      series.width = w;
      changed = true;
    });
    if (changed) u.redraw();
  }, [selectedKeys, signals]);

  // The transient highlight (ADR 0056): while an event is being acted
  // on, the series it names stay lit and the rest of *this axis* fade.
  // The same live-instance write the selection above is — uPlot re-reads
  // `series[i].alpha` every draw — so a hover costs a redraw, never a
  // rebuild.
  //
  // Opacity, not width: width is already the *selection*'s language on
  // this canvas, and spending it here would make two unrelated states
  // look the same. An axis the highlight names nothing on hands back an
  // empty `litKeys` and fades nothing, so an event about signals on
  // another plot leaves this one alone.
  useEffect(() => {
    const u = uplotRef.current;
    if (!u) return;
    let changed = false;
    signals.forEach((s, i) => {
      const series = u.series[i + 1]; // series[0] is x
      if (!series) return;
      const a = litKeys.size > 0 && !litKeys.has(signalRefKey(s)) ? UNLIT_ALPHA : 1;
      if (series.alpha === a) return;
      series.alpha = a;
      changed = true;
    });
    if (changed) u.redraw();
  }, [litKeys, signals]);

  /** Repaint the hover overlay from the current props: clear it and
   * re-draw the crosshair, the cursors, their readouts and the event
   * chrome. Cheap by construction — one canvas, a handful of lines and
   * chips — and it never touches the series layer, which is the whole
   * point (ADR 0026). */
  const paintHoverOverlay = () => {
    const u = uplotRef.current;
    const overlay = overlayRef.current;
    if (!u || !overlay) return;
    syncHoverOverlay(overlay, u);
    overlay.ctx.clearRect(0, 0, overlay.canvas.width, overlay.canvas.height);
    const lr = liveRef.current;
    cursorChipBoxesRef.current = drawHoverOverlay(overlay.ctx, u, {
      events: lr.events,
      litEventIds: lr.litEventIds,
      eventExtents: lr.eventExtents,
      cursorXa: lr.cursorXa,
      cursorXb: lr.cursorXb,
      cursorYh1: lr.cursorYh1,
      cursorYh2: lr.cursorYh2,
      hoverX: lr.hoverX,
      signals: signalsRef.current,
      sampleColumns: sampleColumnsRef.current,
      color: (i) => seriesColorRef.current(signalsRef.current[i] ?? signals[i]),
      showPoints,
      // `lr.isFirst`, not the prop: the area above this one can collapse
      // without rebuilding this instance, and that is exactly when this
      // axis starts carrying the event chips.
      isFirst: lr.isFirst,
      calendar: calendarRef.current,
      isLast,
    });
  };
  paintHoverOverlayRef.current = paintHoverOverlay;

  // Repaint the overlay when a band appears, moves or goes. The extents
  // and the lit set are chrome, so this costs one overlay canvas and
  // never the series layer (ADR 0026) — which matters most exactly here,
  // since an extent appears while the pointer is moving over an event.
  useEffect(() => {
    paintHoverOverlayRef.current();
  }, [eventExtents, litEventIds]);

  // Value-table support for enum / state signals. When the
  // area shows *exactly one* signal *and* that signal's `VAL_`
  // table makes it an enum (>= 2 members — `isEnumValueTable`; a
  // single-member SNA sentinel stays numeric), the area switches to
  // "enum mode": auto-normalisation is bypassed (the values are
  // discrete enum codes, no rescaling), the series is rendered
  // stepped (not linearly interpolated between codes), and the
  // y-axis draws its ticks on the table's raw codes.
  // Multi-signal areas keep current behaviour for the axis itself;
  // the per-signal table cache below feeds the side panel so a
  // labelled value reads as `<label> (<raw>)` on an exact raw match
  // for every signal regardless of axis mode — single-member tables
  // included.
  const valueTables = useValueTables(signals);
  // Axis-level enum mode is still gated on `signals.length === 1`
  // (the stepped path + raw-code y-axis ticks + label band only
  // make sense on a single-enum axis); derive that from the
  // per-signal map.
  const valueTable = useMemo<ValueTableEntryRecord[] | null>(() => {
    if (signals.length !== 1) return null;
    return valueTables.get(signalRefKey(signals[0])) ?? null;
  }, [signals, valueTables]);
  // Combined enum-lanes axis (ADR 0026): the panel flags this axis (its
  // derived `kind`) as holding all of an area's enums, drawn as stacked
  // logic-analyzer lanes. This wins over single-enum mode — a lone enum
  // on a per-unit area is a one-lane enum-lanes axis, not the old
  // centered-ribbon render. The resample + draw hook read lane state
  // through refs so a table-fetch tick doesn't recreate the
  // (deps-stable) resample callback.
  const laneMode = enumLanes === true && signals.length > 0;
  const laneModeRef = useRef(laneMode);
  laneModeRef.current = laneMode;
  const valueTablesRef = useRef(valueTables);
  valueTablesRef.current = valueTables;
  // Merged raw sample rows (enum codes), one per signal, index-aligned
  // with the y columns of `u.data`. The lanes axis plots normalized
  // lane positions, so the draw hook reads its values from here to
  // match them against a value table. Null off the lanes axis.
  const laneRawRef = useRef<MergedValue[][] | null>(null);
  // Per signal, the merged-column stretches the host classified as
  // extrapolation (ADR 0026), same row order as `u.data`'s y columns.
  // The resample blanks them out of the solid stroke and leaves them
  // here; the draw hook strokes them dashed. A ref rather than state
  // because it is regenerated on the same tick as the data it indexes
  // into, and nothing about it should re-render React.
  const extrapolatedRef = useRef<ExtrapolatedSegment[][]>([]);
  // The same classification in the plot's *time* base, one list per
  // signal — what a tile axis needs, since a tile is placed by the times
  // its run spans rather than by column index. Kept beside the column
  // form rather than derived in the draw hook: both are regenerated by
  // the resample that produced the data they describe.
  const extrapolatedSpansRef = useRef<readonly (readonly ExtrapolatedSpan[])[]>([]);
  // Per signal, the merged columns it actually has a sample at. uPlot's
  // point layer selects from this and from nothing else — on a lane
  // exactly as on a line — so a marker can only ever sit on a reading
  // (ADR 0026). Regenerated by the resample that produced the columns it
  // indexes into.
  const sampleColumnsRef = useRef<number[][]>([]);
  // The tile labels the `drawAxes` pass held back for the `draw` hook to
  // paint over the series layer (ADR 0026). Written once per draw by the
  // pass that measured them.
  const tileLabelsRef = useRef<TileLabel[]>([]);
  // The lane draw hook reads tables live from `valueTablesRef`, so it
  // needs no uPlot rebuild when they resolve — but a stopped trace
  // won't redraw on its own. Nudge one so lane labels appear once the
  // tables land. Cheap and a no-op on numeric axes.
  useEffect(() => {
    uplotRef.current?.redraw();
  }, [valueTables]);
  const enumMode = !laneMode && isEnumValueTable(valueTable) && signals.length === 1;
  // Ref mirrors so the resample callback (closure over the initial
  // signal set) sees the up-to-date enum-mode state without being
  // recreated on every value-table tick.
  const enumModeRef = useRef(enumMode);
  enumModeRef.current = enumMode;
  const valueTableRef = useRef(valueTable);
  valueTableRef.current = valueTable;

  /** Manual y control (ADR 0026) is offered on *numeric* axes only. An
   * enum-lanes axis takes its geometry from `laneBandsForVisible` and a
   * single-enum axis from its value table's raw range, so neither a
   * min/max nor a log mapping means anything on them — the menu omits
   * them rather than offering something inert, and any setting a mode
   * change left behind is ignored while the axis renders that way. */
  const yScaleSettable = !laneMode && !enumMode;
  // With manual bounds ignored, the axis is automatic in every respect —
  // the draw, the paused hold, Fit Y's pin check — because each of them
  // reads this, not the stored setting.
  const effectiveYScale = !yScaleSettable
    ? undefined
    : ignoreManualY
      ? yScale?.log
        ? { log: true }
        : undefined
      : yScale;
  // Read through a ref for the same reason the enum state is: the
  // resample callback is deps-stable and would otherwise close over the
  // setting as it was when the signal set last changed.
  const yScaleRef = useRef(effectiveYScale);
  yScaleRef.current = effectiveYScale;
  /** Log changes the *shape* of the axis, not just its numbers: the
   * tick splits move onto decade boundaries, which uPlot takes at
   * construction. Toggling it is a user gesture, so rebuilding the
   * instance is cheap and keeps the splits callback honest. */
  const logActive = !!effectiveYScale?.log;
  /** Series that hold data but nothing positive, so a log axis draws
   * none of them. Named rather than counted: the point of the message
   * is that a *specific* trace is missing, not that something is. */
  const [logEmptySignals, setLogEmptySignals] = useState<string>("");
  /** Where the axis's scale menu is open, in client coordinates.
   * `null` when closed. */
  const [axisMenu, setAxisMenu] = useState<{ x: number; y: number } | null>(null);
  /** Where the selection's context menu (Hide / Show) is
   * open, in client coordinates. `null` when closed. */
  const [selectionMenu, setSelectionMenu] = useState<{ x: number; y: number } | null>(null);
  /** Width the y gutter currently reserves — what tells a right-click
   * on the *axis* from one in the plot box, where uPlot owns the
   * gesture (right-drag box zoom). Tracked from the same `axis.size`
   * report the panel latches, so it follows the agreed width rather
   * than guessing; it moves rarely, so the state write is cheap. */
  const [gutterPx, setGutterPx] = useState(DEFAULT_Y_GUTTER_PX);
  const gutterPxRef = useRef(gutterPx);
  const trackGutter = useCallback(
    (id: string, needed: number) => {
      const w = reportGutterNeed(id, needed);
      if (w !== gutterPxRef.current) {
        gutterPxRef.current = w;
        setGutterPx(w);
      }
      return w;
    },
    [reportGutterNeed],
  );

  const withSuppressed = useCallback(
    (fn: () => void) => {
      const sync = xSyncRef.current;
      const prev = sync.suppress;
      sync.suppress = true;
      try {
        fn();
      } finally {
        sync.suppress = prev;
      }
    },
    [xSyncRef],
  );

  const liveRef = useRef({
    winStart,
    winEnd,
    originSeconds,
    baseSeconds,
    followLive,
    cursorMode,
    cursorXa,
    cursorXb,
    cursorYh1,
    cursorYh2,
    hoverX,
    isFirst,
    events,
    eventExtents,
    litEventIds,
    onUserXChange,
    onHoverX,
    onAreaResampled,
    onPlaceCursorX,
    onPlaceCursorY,
    onAddNote,
    selectionSubjects,
    reports,
  });
  useEffect(() => {
    liveRef.current = {
      winStart,
      winEnd,
      originSeconds,
      baseSeconds,
      followLive,
      cursorMode,
      cursorXa,
      cursorXb,
      cursorYh1,
      cursorYh2,
      hoverX,
      isFirst,
      events,
      eventExtents,
      litEventIds,
      onUserXChange,
      onHoverX,
      onAreaResampled,
      onPlaceCursorX,
      onPlaceCursorY,
      onAddNote,
      selectionSubjects,
      reports,
    };
  });

  const recordRate = useCallback(() => {
    const now = performance.now();
    const dt = (now - lastResampleTsRef.current) / 1000;
    lastResampleTsRef.current = now;
    if (dt > 0 && dt < 5) {
      rateEmaRef.current = rateEmaRef.current === 0 ? 1 / dt : 0.2 * (1 / dt) + 0.8 * rateEmaRef.current;
    }
  }, []);

  const resample = useCallback(async () => {
    const u = uplotRef.current;
    if (!u) return;
    if (resampleBusyRef.current) return;
    diagCount("plotarea.resample"); // DIAG
    resampleBusyRef.current = true;
    const t0 = performance.now();
    // Start of this tick's *synchronous* section — everything from the
    // sample landing to `setData` runs without yielding, and it is what
    // the loop paces itself against (`plotPacing.ts`). Set once the
    // round-trip is back so the host's latency (which costs the UI
    // thread nothing) never inflates the back-off.
    let syncStart = t0;
    try {
      const lr = liveRef.current;
      if (signals.length === 0) {
        setCatchingUp(false); // nothing to catch up on
        resetRange();
        withSuppressed(() => u.setData([[]]));
        seriesRef.current = new Map();
        presentRef.current = new Map();
        lr.reports.series(areaId, new Map());
        lr.onAreaResampled(areaId, null, null);
        lr.reports.base(areaId, null);
        lr.reports.cache(areaId, 0);
        recordRate();
        lr.reports.rate(areaId, rateEmaRef.current);
        setValueTick((v) => v + 1);
        return;
      }

      // Fetch past both edges of the visible window. The window slides
      // continuously between fetches (ADR 0024: viewport position is a
      // function of time), so a slice cut exactly to the window is
      // already stale by the time it renders — the edge it has drifted
      // toward has no data, and the next fetch snaps it back. That reads
      // as contiguous points flickering in from either end. The margin
      // covers the drift; `maxPoints` scales with it so resolution per
      // visible pixel is unchanged.
      const vis = xSyncRef.current;
      let fetchMin = vis.xMin;
      let fetchMax = vis.xMax;
      if (fetchMin != null && fetchMax != null && fetchMax > fetchMin) {
        const pad = (fetchMax - fetchMin) * FETCH_MARGIN_FRACTION;
        fetchMin -= pad;
        fetchMax += pad;
      }
      const canvasW = (canvasRef.current?.clientWidth || 600) * (1 + 2 * FETCH_MARGIN_FRACTION);
      // One `max_points` per canvas pixel: the host min/max-decimates to
      // at most `2 * max_points`, i.e. the min and max of each pixel
      // column — the full resolution a min/max envelope can show.
      const maxPts = Math.max(MIN_DECIMATION_POINTS, Math.round(canvasW));

      // Follow-live auto-norm reads the host's all-time per-signal extent
      // (`signal_min_max`, ADR 0025) so a peak that has scrolled out of
      // the raw window still sets the y-scale. It is a scalar model query,
      // not part of the windowed `DecimatedRange` — so it rides the
      // sample's round-trip as a sidecar (no extra wall-clock) and fires
      // only on a real fetch. Skip it when a manual Fit Y is pinned, when
      // paused/zoomed (the held range is used instead), or in enum mode
      // (no normalisation).
      const enumActivePre = enumModeRef.current && valueTableRef.current != null;
      // Lane axes get their y from the value tables, not observed data
      // (ADR 0026), so they need no host extent either.
      const wantHostExtent =
        lr.followLive && !manualFitYRef.current && !enumActivePre && !laneModeRef.current;
      const sigQuery = drawnSignals.map((s) => ({
        busId: s.busId,
        messageId: s.messageId,
        extended: s.extended,
        signalName: s.signalName,
        fileBacked: s.fileBacked ?? false,
        math: s.math ?? false,
      }));
      const sidecar = wantHostExtent
        ? () => invoke<(SignalExtent | null)[]>("signal_min_max", { signals: sigQuery })
        : undefined;

      // The shared windowed source owns the fetch + cache lifecycle: the
      // window anchor is the trace window `[winStart, winEnd)`, the
      // visible-x slice is sent as absolute-seconds bounds (avoiding the
      // average-rate frame-index error on zoomed panels with non-uniform
      // per-id rates), and the descriptor-memo skips the round-trip when
      // nothing changed.
      // A rebuilt uPlot starts empty while the windowed source still
      // holds the window that was on screen. Draw that cached window
      // straight back instead of dropping the cache to force a refetch:
      // the refetch is a whole round-trip, and a cold one — dropping the
      // cache drops the `base` that makes it a *slice* fetch — so the
      // panel would sit blank for as long as a full-window sample takes.
      // The normal fetch cycle resumes on the next tick.
      const cached = repaintFromCacheRef.current ? currentRange() : null;
      repaintFromCacheRef.current = false;
      const outcome: DecimatedOutcome<(SignalExtent | null)[]> = cached
        ? { kind: "sampled", snapshot: cached, extra: null }
        : await sampleRange<(SignalExtent | null)[]>(
            {
              // Membership, not order: the cache is keyed by signal, so
              // re-anchoring it on a reorder would throw away a window
              // every sample of which is still valid. The model epoch
              // rides in front of it — the same window's samples are
              // not the same numbers once the DBC set has moved.
              descriptor: `${modelEpoch}:${drawnMembershipKey}`,
              // Provenance rides along, exactly as it does on the
              // extent sidecar above: a file-backed series — and a math
              // one — is keyed by it host-side, so a query that dropped
              // the flag would name a message identity nothing decodes
              // and come back empty.
              signals: drawnSignals.map((s) => ({
                key: signalRefKey(s),
                busId: s.busId,
                messageId: s.messageId,
                extended: s.extended,
                signalName: s.signalName,
                fileBacked: s.fileBacked ?? false,
                math: s.math ?? false,
              })),
              winStart: lr.winStart,
              winEnd: lr.winEnd,
              xMin: fetchMin,
              xMax: fetchMax,
              origin: lr.originSeconds,
              maxPoints: maxPts,
            },
            sidecar,
          );
      syncStart = performance.now();
      // uPlot was rebuilt while the fetch was in flight — this resample
      // belongs to the old instance; the rebuild kicks a fresh one.
      if (uplotRef.current !== u) return;
      if (outcome.kind === "pending") return; // nothing real yet — retry next tick
      // ADR 0049: the completeness token is the only evidence of
      // completeness, and a partial answer is continued by the *view*.
      // Latch it so the re-sample loop runs for a catch-up as well as
      // for a live capture — a restored (stopped) trace has no other
      // tick, and a cold pyramid rebuild under one serves prefixes for
      // as long as it runs.
      setCatchingUp(outcome.kind === "sampled" && !outcome.snapshot.complete);
      // The wait ends at the first *paint* or at the host's "that is all
      // there is", whichever comes first. A serve is bounded in time, so
      // a cold one answers with the prefix it has decoded: points to
      // draw means the area is no longer waiting even though the rebuild
      // runs on, while a partial answer that decoded nothing yet is still
      // "nothing *yet*" and keeps the placeholder up. Everything else —
      // an empty window, a memoised one, a completed answer however
      // empty — is definitive.
      if (
        outcome.kind !== "sampled" ||
        outcome.snapshot.complete ||
        hasAnyPoints(outcome.snapshot)
      )
        firstSampleSettled();

      if (outcome.kind === "empty") {
        // Window collapsed (trace just started, no frames yet, or the
        // visible x range collapsed). Clear the plot and keep ticking.
        withSuppressed(() => u.setData([[] as number[], ...signals.map(() => [] as number[])] as uPlot.AlignedData));
        seriesRef.current = new Map();
        presentRef.current = new Map();
        lr.reports.series(areaId, new Map());
        lr.onAreaResampled(areaId, null, null);
        lr.reports.cache(areaId, 0);
        recordRate();
        lr.reports.rate(areaId, rateEmaRef.current);
        return;
      }

      // Cached-points gauge: biggest series currently in the window.
      const snap = currentRange();
      let biggestCache = 0;
      if (snap) for (const c of snap.byKey.values()) if (c.t.length > biggestCache) biggestCache = c.t.length;
      lr.reports.cache(areaId, biggestCache);

      if (outcome.kind === "unchanged") {
        // Same request as last fetch — keep the rendered data, just feed
        // the follow-live edge and tick the rate readout.
        lr.onAreaResampled(areaId, outcome.firstT, outcome.lastT);
        recordRate();
        lr.reports.rate(areaId, rateEmaRef.current);
        return;
      }

      // outcome.kind === "sampled" — render the fresh window.
      const { snapshot } = outcome;
      // Keyed by signal, not by position: the sidecar answers in the
      // order it was asked, but the answer outlives that order (a
      // reorder rebuilds the chart and repaints from cache without
      // re-asking), and a positional read would then normalise each
      // series against another signal's extent.
      if (outcome.extra) {
        const extents = new Map<string, SignalExtent>();
        drawnSignals.forEach((s, i) => {
          const e = outcome.extra?.[i];
          // Cached in the unit the signal *decodes* in, which is the
          // unit the host answered in. The carry into the drawn unit
          // happens where the range is read, below: this answer outlives
          // the display choice that was in force when it arrived, and an
          // extent already carried through one factor cannot be carried
          // through the next.
          if (e) extents.set(signalRefKey(s), e);
        });
        hostExtentsRef.current = extents;
      }
      const hostExtents = hostExtentsRef.current;
      const base = snapshot.base;
      lr.reports.hostMs(areaId, snapshot.sliceMs + snapshot.decodeMs);
      // Areas share x, so a panel-level base from any area lets
      // session-scoped notes project onto this panel's x-axis.
      lr.reports.base(areaId, base);

      // Already-paged data shaped for the renderer that draws it: each
      // series carried into the unit it is *read* in. The affine is the
      // host's (ADR 0025); a series nobody converted passes the very
      // same arrays through, allocating nothing.
      // A hidden series is empty even when a repaint from cache still
      // holds its samples (it was visible when they were fetched).
      const seriesRel: RawSeries[] = signals.map((s) => {
        const key = signalRefKey(s);
        const raw = (s.hidden ? undefined : snapshot.byKey.get(key)) ?? { t: [], v: [] };
        return convertSeries(raw, displayAffineOf(displayUnitsRef.current, key));
      });
      // Auto-normalisation: every series on this axis is re-mapped to
      // [0, 1] from the *axis's* min/max — the union of what each
      // visible series holds (ADR 0026 — an axis draws one scale). One
      // scale per axis is what makes the tick labels true of every
      // series drawn against them: a series scaled privately would be
      // drawn at an amplitude the axis does not state. Signals with
      // very different natural ranges are separated by the y-axis
      // *mode* (per-unit, individual), not by a private scale under a
      // shared axis. The side-panel value column still shows the raw
      // value (`seriesRef` keeps the un-normalised series for that);
      // the y-axis tick labels map back through the axis range to real
      // engineering values.
      //
      // The per-signal `(lo, hi)` driving the normalise (the axis union
      // happens below) is resolved by mode — no JS-held latch anymore:
      //
      //  * **Manual Fit Y** — the user-pinned `manualRangesRef`
      //    snapshot is used as-is until the next Fit Data / Clear.
      //  * **Follow-live ON** — the host's all-time per-signal extent
      //    (`hostExtents`, from `signal_min_max`). The host sees every
      //    decoded sample, so a peak that scrolled out of the raw
      //    window still sets the scale and the y-axis never "snaps
      //    back" — and it's a host-owned model fact (ADR 0025), not a
      //    range latched in a React ref.
      //  * **Follow-live OFF** — the range the axis was showing when
      //    follow-live went off, held across pan and zoom
      //    (`heldRangesRef`): paused, the scale changes only when asked
      //    (Fit Y, Fit Data, a manual bound). Each follow-live tick
      //    rewrites the hold with the extents it draws. A signal with
      //    no held range — the plot started paused, the signal was added
      //    while paused, Fit Data just cleared the hold — is seeded once
      //    from the min/max of its samples inside the visible x-window;
      //    the served slice's fetch margin is excluded, so a spike just
      //    off screen does not set the scale (`windowExtent`). A partial
      //    serve (ADR 0049) seeds nothing: the seed waits for the
      //    complete answer.
      //
      // Two rules apply to every one of those branches:
      //
      //  * **A hidden signal contributes nothing.** It isn't drawn, so
      //    it must not set the scale the drawn signals share — an axis
      //    auto-scales to its data (ADR 0026), and what is hidden is
      //    not on the axis. The host still owns each signal's all-time
      //    extent (ADR 0025); *which* of those extents an axis unions
      //    is a view decision, so it is made here rather than by
      //    telling the host what the user has hidden.
      //  * **A degenerate extent still counts.** A signal that never
      //    moves has `hi === lo`. Dropping it left it with no range at
      //    all, so it fell back to the canvas midline and stopped
      //    sharing its axis's scale — a constant 3000 A limit drew
      //    mid-canvas next to a 500 A signal filling the canvas. It
      //    contributes its one value to the axis union instead, and an
      //    axis whose *whole* union is one value is widened to a
      //    minimum range by `axisAutoRange` so it still reads as that
      //    value (ADR 0026).
      const ranges = new Map<string, { lo: number; hi: number }>();
      const held = lr.followLive ? new Map<string, { lo: number; hi: number }>() : heldRangesRef.current;
      signals.forEach((s) => {
        if (s.hidden) return;
        const key = signalRefKey(s);
        if (manualFitYRef.current) {
          const m = manualRangesRef.current.get(key);
          if (m) ranges.set(key, m);
          // Paused, a signal Fit Y never saw takes the held path below.
          if (m || lr.followLive) return;
        }
        // Host and held ranges are in the unit the signal decodes in,
        // and the axis scales to the unit the series is *drawn* in — so
        // a converted series' range goes through the very same affine
        // its values do.
        let r: { lo: number; hi: number } | null | undefined;
        if (lr.followLive) {
          const e = hostExtents?.get(key);
          if (e) r = { lo: e.lo, hi: e.hi };
        } else {
          r = held.get(key);
          if (!r) {
            const { xMin, xMax } = xSyncRef.current;
            const raw = snapshot.byKey.get(key);
            r = raw ? windowExtent(raw, xMin, xMax) : null;
          }
        }
        if (!r) return;
        if (lr.followLive || snapshot.complete) held.set(key, r);
        ranges.set(key, convertExtent(r, displayAffineOf(displayUnitsRef.current, key)));
      });
      if (lr.followLive && !manualFitYRef.current) heldRangesRef.current = held;
      // One scale for the axis (ADR 0026): the per-signal latches above
      // feed `axisAutoRange`, which unions them into the single range
      // every series here is normalised by — so the range the axis
      // labels is the range each series was drawn against.
      const keys = signals.map((s) => signalRefKey(s));
      const auto = axisAutoRange(keys, ranges);
      // Manual y control (ADR 0026) sits on top of that: a user-set
      // bound replaces the derived one — and so beats the follow-live
      // extent and the visible fit alike — while an unset bound keeps
      // auto-scaling, constant widening included.
      //
      // A log axis derives its own minimum from the data: the smallest
      // positive value the axis actually holds. That is not recoverable
      // from the axis's `(lo, hi)` — a range spanning zero has a
      // non-positive `lo` and positive samples both — so it is folded
      // over the sampled values, and only when a log axis asked for it.
      const setting = yScaleRef.current;
      let minPositive: number | null = null;
      if (setting?.log) {
        signals.forEach((s, i) => {
          if (s.hidden) return;
          for (const v of seriesRel[i].v) {
            if (v > 0 && (minPositive == null || v < minPositive)) minPositive = v;
          }
        });
      }
      const axisRange = resolveAxisRange(auto, setting, minPositive);
      // A log axis with nothing positive on it can draw no series at
      // all; name them so the view says why it is empty.
      const noPositive: string[] =
        axisRange == null && setting?.log
          ? signals.filter((s, i) => !s.hidden && seriesRel[i].v.length > 0).map((s) => s.signalName)
          : [];
      setLogEmptySignals(noPositive.join(", "));
      // Enum-mode: skip auto-normalisation and pass raw enum codes
      // through. The y scale is pinned to the table's raw-value range
      // below so the trace's discrete codes plot at their natural
      // positions and the axis ticks (set in `opts`) land on the
      // codes themselves.
      const enumActive = enumModeRef.current && valueTableRef.current != null;
      const effective = new Map<string, ResolvedAxisRange>();
      // Lane axis: normalise each enum into its own lane band on the
      // [0, 1] scale (ADR 0026). The lane's value range is a *table*
      // fact (padded raw min/max), independent of observed data; a
      // signal with no table draws flat at its lane midline.
      const laneActive = laneModeRef.current;
      // Merge onto the shared time axis *first*, then normalise the
      // merged rows. The lane draw hook has to match plotted samples
      // against a value table, which only works on the model values
      // (raw enum codes) — so it needs a raw array index-aligned with
      // `u.data`. Merging first makes that alignment structural: both
      // arrays are the same rows, one derived from the other.
      //
      // Equivalent to normalising first, because `mergeSeries` derives
      // its x column from timestamps alone and only ever copies a
      // sample's value — at its own column, or held — never
      // interpolating: holding a normalised value is the same as
      // normalising a held one. The `null` before a series' first
      // sample and the `undefined` between its samples must be carried
      // through untouched (every branch below skips `== null`).
      // The x-window the merge falls back on when a lone one-sample
      // series leaves it a single column — the only case a span is
      // consulted at all. The visible slice when there is one, else the
      // window's own frame bounds.
      const shown = xSyncRef.current;
      const span =
        shown.xMin != null && shown.xMax != null
          ? { from: shown.xMin, to: shown.xMax }
          : snapshot.firstT != null && snapshot.lastT != null
            ? { from: snapshot.firstT, to: snapshot.lastT }
            : null;
      // A tile axis (lanes, a single enum) draws a stepped line and a
      // tile per held run, so its rows are sample-and-held across every
      // column. A line's row carries only its own samples between its
      // first and last, so its line is straight between them whatever
      // else shares the axis (ADR 0026).
      const tileAxis = laneActive || enumActive;
      const mergedRaw = mergeSeries(seriesRel, span, { hold: tileAxis });
      const xs = mergedRaw[0] as number[];
      const rawRows = mergedRaw.slice(1);
      // Extrapolated stretches (ADR 0026), differentiated two ways
      // because the two renderers say "no data behind this" differently.
      //
      // A *line* is dashed: the stretch is blanked out of the row so
      // uPlot's own stroke stops at the data, and the draw hook
      // re-strokes it dashed. Blanking happens before the normalisation
      // below, so the blanks are carried through it rather than
      // normalised into values — every branch there skips `null`.
      //
      // A *tile* is hatched, and a hatched tile still has to be drawn —
      // a lane's held state is information whether or not the signal is
      // still arriving. Blanking a lane row would delete the tile
      // instead of marking it, since `enumSegments` ends a run at a
      // `null`. So a tile axis keeps its row whole and the draw hook
      // stripes the stale sub-stretch of each tile.
      extrapolatedRef.current = tileAxis
        ? []
        : splitExtrapolatedRows(xs, rawRows, seriesRel);
      extrapolatedSpansRef.current = seriesRel.map((s) => s.extrapolated ?? []);
      // Where each series' markers may go — computed from the raw
      // timestamps against the same `xs` the rows were built on, before
      // any blanking or normalisation touches them, so it describes the
      // samples rather than whatever the merge made of them.
      sampleColumnsRef.current = sampleColumns(xs, seriesRel);
      const displayRows: MergedValue[][] = laneActive
        ? (() => {
            // Hidden lanes drop out of the layout, so the visible ones
            // share the whole axis height (ADR 0026).
            const bands = laneBandsForVisible(signals.map((s) => !!s.hidden));
            return rawRows.map((row, i) => {
              const laneBand = bands[i];
              // No lane: the series isn't drawn (`show: false`), so
              // leave its raw codes rather than invent a position.
              if (laneBand == null) return row;
              if (seriesRel[i].v.length === 0) return row; // all null anyway
              // Into the **tile** band, not the whole lane band. The
              // tile is the centred 60 % of the lane, so a code at
              // either end of its table used to plot in the gap between
              // lanes — for a two-code enum, code 0 sat below the tile
              // entirely — and a marker on the plotted value landed off
              // the tile it belongs to (ADR 0026). Asked for the
              // nominal band (no pixel floor), which is the smallest
              // tile that can be drawn, so the plotted value is inside
              // the tile at every lane height.
              const band = laneTileBand(laneBand, 0);
              const table = valueTablesRef.current.get(signalRefKey(signals[i]));
              if (table && table.length > 0) {
                const range = laneValueRange(table);
                return row.map((v) => (v == null ? null : normalizeIntoLane(v, range, band)));
              }
              const mid = (band.lo + band.hi) / 2;
              return row.map((v) => (v == null ? null : mid));
            });
          })()
        : enumActive
        ? rawRows
        : // Normalise **in place**. `rawRows` were just allocated by
          // `mergeSeries` and, off the lane path, nothing else reads them
          // (`laneRawRef` is only set in lane mode), so a `map` here just
          // buys a second array per series — one full `signals.length ×
          // xs.length` allocation per tick, churned every tick. A
          // Chromium CPU profile of a 512-series area put those two
          // `map`s at 17 % of the UI thread and most of another 14 % in
          // the GC they fed.
          rawRows.map((row, i) => {
            if (seriesRel[i].v.length === 0) return row; // all null anyway
            const r = axisRange;
            if (r && r.hi > r.lo) {
              effective.set(keys[i], r);
              if (r.log) {
                // Non-positive samples are **dropped** (`null`, so uPlot
                // leaves a gap), not clamped onto the floor — a clamped
                // point reads as a real reading (ADR 0026).
                const loE = Math.log10(r.lo);
                const inv = 1 / (Math.log10(r.hi) - loE);
                for (let j = 0; j < row.length; j++) {
                  const v = row[j];
                  if (v != null) row[j] = v > 0 ? (Math.log10(v) - loE) * inv : null;
                }
                return row;
              }
              const span = r.hi - r.lo;
              for (let j = 0; j < row.length; j++) {
                const v = row[j];
                if (v != null) row[j] = (v - r.lo) / span;
              }
              return row;
            }
            if (setting?.log) {
              // A log axis over a series with nothing positive in it has
              // no range at all. Blank the row rather than fall to the
              // midline below, which would draw a flat line where the
              // axis can show no reading (the side panel says so).
              for (let j = 0; j < row.length; j++) row[j] = null;
              return row;
            }
            // No range available yet — nothing on the axis has decoded,
            // so it has no range at all (an axis of constants does,
            // widened to a minimum range). Render at the canvas midline
            // so the line is *visible* — without this fallback the raw values
            // get drawn against the y = [0, 1] pin and clipped to
            // nothing.
            for (let j = 0; j < row.length; j++) {
              if (row[j] != null) row[j] = 0.5;
            }
            return row;
          });
      const merged = [xs, ...displayRows] as uPlot.AlignedData;
      // Raw codes for the lane draw hook, same row order as `u.data`.
      laneRawRef.current = laneActive ? rawRows : null;
      // Live edge for follow-live / Fit Data: the trace window's true
      // last-frame time (`snapshot.lastT`, from the host's
      // `last_seconds`). The `xs` fallback covers the very first fetch,
      // before `last_seconds` has landed.
      const liveEdgeT =
        snapshot.lastT ?? (xs.length > 0 ? xs[xs.length - 1] : null);
      // Window-start floor for the shared x-window (ADR 0024): the trace
      // window's first-frame session-relative time (`snapshot.firstT`),
      // with the merged data's first x as the pre-`from_seconds` fallback.
      const windowStartT =
        snapshot.firstT ?? (xs.length > 0 ? xs[0] : null);

      withSuppressed(() => {
        // `setData(data, false)` keeps the current scales — we set
        // them ourselves a couple of lines down. Passing `true` here
        // (auto-fit to data extent first) produced a transient re-fit
        // every tick that visibly nudged the axis tick layout / the
        // canvas bbox by a pixel or two — the "wiggle" the user
        // reported in the gridlines/labels.
        u.setData(merged, false);
        const { xMin, xMax } = xSyncRef.current;
        if (xMin != null && xMax != null) u.setScale("x", { min: xMin, max: xMax });
        if (enumActive && valueTableRef.current != null) {
          const rows = valueTableRef.current;
          const lo = Math.min(...rows.map((r) => r.raw));
          const hi = Math.max(...rows.map((r) => r.raw));
          u.setScale("y", { min: lo - 0.5, max: hi + 0.5 });
        } else {
          // y is always auto-derived (ADR 0026): the data was already
          // normalised to [0, 1] above and the y-axis formatter
          // converts ticks back into the primary signal's real units.
          u.setScale("y", { min: 0, max: 1 });
        }
      });

      const sm = new Map<string, Series>();
      const pv = new Map<string, number | null>();
      signals.forEach((s, i) => {
        const key = signalRefKey(s);
        const ser = seriesRel[i];
        sm.set(key, ser);
        pv.set(key, ser.v.length > 0 ? ser.v[ser.v.length - 1] : null);
      });
      seriesRef.current = sm;
      presentRef.current = pv;
      effectiveRangesRef.current = effective;
      // Refresh the range/unit the y-axis value formatter converts
      // normalised tick positions back through. Prefer the parent
      // area's primary signal, but only when it's actually on *this*
      // derived axis — in per-unit mode each axis is a different unit
      // group, so the primary lives on at most one of them. For every
      // other axis (and when no primary is set) fall back to this
      // axis's first ranged signal, so labels read real units (V, A, %)
      // instead of the normalised [0, 1]. Read through the ref — the
      // closure's `primaryKey` goes stale on promotion.
      const pk = primaryKeyRef.current;
      let labelKey: string | null = pk && effective.has(pk) ? pk : null;
      if (!labelKey) {
        for (const s of signals) {
          const k = signalRefKey(s);
          if (effective.has(k)) {
            labelKey = k;
            break;
          }
        }
      }
      if (labelKey) {
        const r = effective.get(labelKey)!;
        const sig = signals.find((s) => signalRefKey(s) === labelKey);
        // The axis states the unit its ticks are in, and its ticks are
        // the values as drawn — so a converted primary labels the axis
        // with its display unit.
        primaryAxisRef.current = { ...r, unit: sig ? displayUnitOf(displayUnitsRef.current, sig) : null };
      } else {
        primaryAxisRef.current = null;
      }
      lr.reports.series(areaId, sm);
      lr.onAreaResampled(areaId, windowStartT, liveEdgeT);
      lr.reports.perf(areaId, performance.now() - t0);
      recordRate();
      lr.reports.rate(areaId, rateEmaRef.current);
      setValueTick((v) => v + 1);
    } catch {
      /* a failed sample just leaves the last one on screen */
    } finally {
      renderCostMsRef.current = performance.now() - syncStart;
      resampleBusyRef.current = false;
    }
  }, [
    signals,
    drawnSignals,
    drawnMembershipKey,
    modelEpoch,
    areaId,
    withSuppressed,
    recordRate,
    sampleRange,
    currentRange,
    resetRange,
    firstSampleSettled,
  ]);

  const resampleRef = useRef(resample);
  useEffect(() => {
    resampleRef.current = resample;
  });
  const onUserXChangeRef = useRef(onUserXChange);
  useEffect(() => {
    onUserXChangeRef.current = onUserXChange;
  });

  // (Re)create the uPlot instance when the signal *set* changes.
  useEffect(() => {
    const el = canvasRef.current;
    if (!el) return;
    // Don't construct uPlot until the canvas has real dimensions. A
    // panel restored from a project file mounts before dockview has
    // laid out the layout — so the canvas is 0×0 at mount, uPlot's
    // axis-layout state initialises against the fallback size and never
    // recovers (data is set, but no axes / gridlines draw). Wait for
    // the first non-zero size, then re-run the effect.
    if (!el.clientWidth || !el.clientHeight) {
      const probe = new ResizeObserver(() => {
        if (el.clientWidth && el.clientHeight) {
          probe.disconnect();
          diagCount("uplot.resizeTick.probe"); // DIAG
          setResizeTick((n) => n + 1);
        }
      });
      probe.observe(el);
      return () => probe.disconnect();
    }
    const axisCommon = {
      stroke: () => theme().axisText,
      grid: { stroke: () => theme().axisGrid, width: 1 },
      ticks: { stroke: () => theme().axisTicks, width: 1 },
      font: "10px ui-monospace, SFMono-Regular, Menlo, monospace",
    };
    // Enum-mode hook-up: stepped paths + y-axis ticks on the table's
    // raw codes. The construction effect closes over `valueTable` so a
    // table-fetch resolution (which re-renders + triggers rebuild
    // through the `signalSetKey` dep on this effect) installs the
    // enum-mode opts on the next uPlot instance.
    const enumActiveAtConstruct = enumMode && valueTable != null;
    // Combined enum-lanes axis (ADR 0026): stepped paths for every
    // series, a blank y gutter (tiles carry the labels, the side panel
    // carries identity), and per-signal color targets for the draw
    // hook. The lane *tables* are read live from `valueTablesRef` in
    // the draw hook (a redraw effect below shows labels once they
    // resolve), so this instance need not rebuild when they land.
    const laneModeAtConstruct = laneMode;
    const laneTargetsAtConstruct: (ColorTarget | null)[] = laneModeAtConstruct
      ? signals.map((s) => ({
          messageId: s.messageId,
          extended: s.extended,
          signalName: s.signalName,
          busId: s.busId ?? null,
        }))
      : [];
    /** The ink one lane's sample markers are drawn in, read per draw so
     * a theme or series-color change needs no rebuild.
     *
     * The ground is the tile the marker lands on, represented by the
     * fill this lane's own accent makes — the colormap tint where a
     * colormap targets the lane, the theme's default lane fill
     * otherwise. It is one ink for the whole lane because uPlot styles a
     * series' point layer once, and that is enough: whether the accent
     * survives on a tinted tile is a property of the theme (a dark
     * theme's tints leave it 3.23-5.89:1, a light theme's collapse to
     * 1.03-1.80:1), not of which value the tile holds. */
    const laneMarkerInk = (i: number) => (): string => {
      const signal = signalsRef.current[i] ?? signals[i];
      const accent = seriesColorRef.current(signal);
      const fill = laneTargetsAtConstruct[i]
        ? colorMapLaneFill(accent)
        : theme().laneFillDefault;
      return laneLabelInk(fill, accent, theme()).ink;
    };
    // The enum-mode area holds exactly one signal; capture its identity
    // so the draw hook can resolve a colormap tint for the held value
    // (ADR 0029). Stable for this instance — the effect rebuilds when the
    // signal set changes.
    const enumTarget: ColorTarget | null =
      enumActiveAtConstruct && signals[0]
        ? {
            messageId: signals[0].messageId,
            extended: signals[0].extended,
            signalName: signals[0].signalName,
            busId: signals[0].busId ?? null,
          }
        : null;
    const enumRaws = enumActiveAtConstruct ? valueTable.map((r) => r.raw) : [];
    // An area with nothing plotted has no y scale to show — the same
    // "nothing to draw here" the enum-lanes axis is already in, so it
    // shares that axis's blank gutter rather than a distinct one
    // (owner ruling, ADR 0026: an empty area still shows the shared x
    // grid, ticks and A/B cursors, but no y gridlines or y scale).
    const emptyAtConstruct = signals.length === 0;
    const yAxis: uPlot.Axis = laneModeAtConstruct || emptyAtConstruct
      ? {
          // Blank gutter: no splits / values / grid. The lane tiles
          // carry the value labels and the side panel carries identity,
          // so a y scale would only waste horizontal space (ADR 0026).
          // It still reserves whatever the panel agreed on — the boxes
          // have to start at the same x for the shared cursor to be
          // collinear — it just leaves it empty.
          ...axisCommon,
          size: () => trackGutter(areaId, 14),
          grid: { show: false },
          ticks: { show: false },
          splits: () => [],
          values: () => [],
        }
      : enumActiveAtConstruct
      ? {
          // Ticks sit on the table's raw codes — the only positions on
          // this axis that name anything — and are labelled with the
          // `VAL_` names, not the codes (owner ruling 2026-08-28): the
          // axis is the reader's key to what is drawn, and a bare
          // number on the gutter says nothing the table doesn't say
          // better. The gutter is sized from the labels drawn at the
          // current tick density, so a long table costs only what fits.
          ...axisCommon,
          // Thinned to the density uPlot picked for this axis's height,
          // so a several-hundred-entry table draws the ticks that fit
          // rather than one per row.
          splits: (_u, _idx, min, max, incr) => enumTickSplits(enumRaws, min, max, incr),
          values: (_u, splits) => enumTickLabels(splits, valueTable ?? []),
          // Sized from the numbers actually drawn, like the numeric
          // branch below — the labelled axis reserved a fixed 80 px for
          // text it no longer draws.
          size: (_u, values) => trackGutter(areaId, measureAxisSize(values)),
        }
      : {
          ...axisCommon,
          // Tick *positions* stay on the underlying [0, 1] scale — what
          // changes is how we format each split's value for display.
          // The plot data is normalised to [0, 1], so each split is
          // mapped back through the primary signal's current range to
          // recover a raw signal value for the label (and the signal's
          // unit is suffixed when the DBC supplied one). That mapping
          // is the axis's own: linear by default, by decades when the
          // axis is on a log scale.
          values: (_u, splits) => splits.map((v) => {
            const p = primaryAxisRef.current;
            if (p == null) return fmtTickValue(v, floatRule, logActive);
            const label = fmtTickValue(denormalizeOnAxis(v, p), floatRule, logActive);
            return `${label}${p.unit ? ` ${p.unit}` : ""}`;
          }),
          // A log axis puts its ticks on decade boundaries; uPlot's own
          // even splits over the normalised [0, 1] would read `1`,
          // `3.98`, `15.8`… Installed only when the axis is log at
          // construction, so a linear axis keeps uPlot's default
          // spacing untouched.
          ...(logActive ? { splits: () => logDecadeSplits(primaryAxisRef.current) } : {}),
          // Sized from the formatted tick strings each layout pass: a
          // signal with units like `degC` and 5-digit raw values needs
          // far more than 52 px of gutter, otherwise labels run off the
          // canvas edge. We measure the widest formatted label in the
          // current tick set with a canvas 2d context (cheap; reuses a
          // module-level scratch context).
          // The measurement is a *request*: the panel hands back the
          // width every axis in the stack reserves (the widest anyone
          // needs), latched against tick-text churn. Both parts matter
          // — a per-axis width leaves the plot boxes starting at
          // different x, and an unlatched one makes the left edge
          // twitch frame to frame under an auto-fitted scale.
          size: (_u, values) => trackGutter(areaId, measureAxisSize(values)),
          // Tint the y-axis to match the primary signal's trace so
          // it's obvious which series the labels correspond to. Falls
          // back to the neutral axis color when there's no primary
          // (empty area). uPlot calls these per draw, so the ref read
          // picks up promotions immediately.
          stroke: () => primaryColorRef.current ?? theme().axisText,
          ticks: { stroke: () => primaryColorRef.current ?? theme().axisTicks, width: 1 },
        };
    // Elapsed-time labels widen as you zoom in (more fractional digits,
    // ADR 0024), so a fixed tick spacing lets them collide. Space the
    // ticks by the widest label the current span produces plus a gap, so
    // they never overlap. Applied to *every* stacked area (not just the
    // labelled bottom one) so all areas pick the same tick increment and
    // their shared x-gridlines stay aligned.
    const xTickSpace: uPlot.Axis["space"] = (_u, _axisIdx, min, max) => {
      const d = fracDigitsForSpan((max ?? 0) - (min ?? 0));
      const cal = calendarRef.current;
      const win = cal
        ? calendarWindow(cal.base + (min ?? 0), cal.base + (max ?? 0), cal.base, cal.pattern)
        : null;
      const widest = measureLabelWidth(
        cal && win
          ? // A dated tick is the widest; two can sit side by side.
            (formatCalendarCell(
              cal.base + (max ?? 0),
              cal.base,
              win.datedTickPattern ?? win.tickPattern,
              0,
            ) ?? "")
          : formatElapsed(max ?? 0, d),
      );
      return Math.max(50, Math.ceil(widest) + 22);
    };
    // Only the bottom-most stacked area carries the "time (s)" label and
    // numeric ticks. Upper areas keep gridlines + tick marks (so the
    // shared x-grid still reads across the whole stack) but drop the
    // label and the numbers — they're identical on every area, so
    // repeating them just wastes vertical space.
    //
    // That one label is also where the free cursor's own time is read
    // out. The crosshair is panel-level (one shared x for the whole
    // stack), so the readout is too: it belongs to the single labelled
    // axis at the foot of the panel, not to each area.
    //
    // The label is **blank here and painted on the overlay** instead
    // (`drawXAxisTimeLabel`, ADR 0026). A non-empty `label` is what makes
    // uPlot reserve the band and fix the position, both of which are
    // still wanted; what is not wanted is the text changing on every
    // pointer move, because the only way to repaint an axis is a redraw
    // that takes the whole series layer with it.
    const xAxis: uPlot.Axis = isLast
      ? {
          ...axisCommon,
          label: " ",
          labelFont: X_AXIS_LABEL_FONT,
          labelSize: X_AXIS_LABEL_SIZE_PX,
          // The time-cursor gutter (ADR 0026): A, B and Δt read out in
          // the strip between this axis's plot box and its tick values,
          // so the gap that separates the two grows by the gutter and
          // the axis reserves the same. The tick *marks* keep their
          // length — the strip starts below them.
          gap: X_AXIS_VALUE_GAP_PX + TIME_CURSOR_GUTTER_PX,
          size: X_AXIS_SIZE_PX,
          space: xTickSpace,
          // Ticks share the trace's elapsed-time format (ADR 0024) so
          // the same timeline position reads identically in both views;
          // precision adapts to the visible span so zoomed-in ticks stay
          // distinguishable.
          values: (u, splits) => {
            const labels = xTickLabels(
              splits,
              u.scales.x.min ?? 0,
              u.scales.x.max ?? 0,
              calendarRef.current,
            );
            xTicksRef.current = { splits, labels };
            return labels;
          },
        }
      : { ...axisCommon, size: 18, space: xTickSpace, values: (_u, splits) => splits.map(() => "") };
    // The container outlives this instance, so what this instance hangs
    // on it (the gutter chips' click and calendar-time hover) leaves
    // with it: a rebuild must not leave a destroyed instance panning.
    const elListeners = new AbortController();
    const opts: uPlot.Options = {
      width: el.clientWidth || 600,
      height: Math.max(24, el.clientHeight - 2),
      // Both axes are `auto: false` — we own the range entirely, and
      // every code path that wants to move it does so via an explicit
      // `setScale`. Leaving `auto: true` (uPlot's default) means
      // uPlot's internal range tracker keeps re-fitting the scale to
      // the latest data on each draw, which fights with the normalised
      // [0, 1] / custom-fixed range the panel is trying to hold — the
      // user-visible symptom is the y-axis "jumping" between updates
      // even though our data is already in a fixed range.
      scales: { x: { time: false, auto: false }, y: { auto: false } },
      legend: { show: false },
      // uPlot's built-in drag-select (left-button) is off — we do
      // box-zoom on right-drag instead (see the `ready` hook), so
      // left-clicks are free for placing cursors / notes. The native
      // vertical cursor line (`x`) is off too: the crosshair is
      // panel-level (one shared x across the stacked areas), drawn on
      // our own overlay canvas in every area — the native line would
      // double it up in the hovered one. The horizontal line stays: y
      // is meaningful only under the pointer.
      //
      // uPlot's per-series hover point is off for the same two reasons,
      // one of which the crosshair had first: it is a property of *this*
      // instance's pointer, so it can never appear on the areas the
      // pointer is not in — and it snaps to the nearest **merged**
      // column, which is a neighbour's reading as often as it is this
      // series'. `drawHoverMarkers` draws it on the overlay canvas
      // instead, from the panel's shared hover x and on the series' own
      // samples.
      cursor: { x: false, points: { show: false }, drag: { x: false, y: false } },
      // The event label chips draw in a gutter *above* the plot box
      // rather than inside it (ADR 0026). uPlot re-evaluates a padding
      // function on every layout cycle, so the gutter follows the labels
      // it is holding — and follows `isFirst`, so collapsing the top
      // area hands the gutter to the axis that inherits the chips. The
      // other three sides keep uPlot's own easements (`null`).
      //
      // The plot width is `u.width` less the y gutter, since the x axis
      // takes no horizontal space and uPlot's left easement is zero
      // whenever there is a y axis — which there always is here.
      padding: [
        (u: uPlot) =>
          eventChipGutterPx(
            liveRef.current.isFirst ? eventChipLabels(liveRef.current.events) : [],
            // `|| 0` because uPlot evaluates padding once before it has
            // sized itself; the convergence loop calls again with a real
            // width, and a NaN here would reach `bbox`.
            Math.max(1, (u.width || 0) - gutterPxRef.current),
            measureMarkerLabel,
          ),
        null,
        null,
        null,
      ],
      axes: [xAxis, yAxis],
      series: [
        {},
        ...signals.map((s, i) => ({
          label: `${s.messageName}.${s.signalName}`,
          // Resolved live per draw, like the y-axis stroke below:
          // `signalSetKey` carries no color, so this instance is never
          // rebuilt for a recolor and a captured string would keep the
          // color the series had when it was constructed. uPlot resolves
          // a function stroke on every draw (and hands the same function
          // to the point markers), so the next redraw carries the new
          // color — a pick, a generator change, or a theme switch alike.
          // The construction-time series is the fallback for the one
          // render between a signal-set change and the rebuild it
          // triggers.
          stroke: () => seriesColorRef.current(signalsRef.current[i] ?? s),
          // Selected series draw bold. Unlike `stroke`, uPlot does not
          // call a function for `width` — it reads the number off the
          // series object on every draw — so the selection is applied by
          // writing it there (the effect below) and this is only the
          // starting value a (re)built instance opens with.
          width: selectedKeysRef.current.has(signalRefKey(s)) ? SELECTED_SERIES_WIDTH : 1,
          // Same story for the transient highlight's fade — read off the
          // object every draw, so this is only what a (re)built instance
          // opens with while some event is being acted on.
          alpha:
            litKeysRef.current.size > 0 && !litKeysRef.current.has(signalRefKey(s))
              ? UNLIT_ALPHA
              : 1,
          // `auto` defers to uPlot's density default; `off` never draws
          // markers; `on` draws one at every served sample. See
          // `plotPoints.ts`. A tile axis goes through the same layer as
          // a line — it used to turn it off and mark its own samples
          // over the tiles, which was a second marker mechanism beside
          // this one; the tiles now draw *under* the series layer
          // instead, so uPlot's markers land on them.
          points: {
            ...showPointsToUplot(showPoints),
            // A lane's marker sits on a tile, which is a 65-85 % opaque
            // tint of the accent — so the accent it would otherwise be
            // drawn in all but disappears on it. Same answer as the tile
            // *label*'s (ADR 0026): keep the accent wherever it clears
            // 3:1 against the tile, and otherwise take the extreme
            // opposite the theme's background. One ink per lane rather
            // than one per tile, measured against the fill this lane's
            // own accent makes, because uPlot styles a series' point
            // layer once. The single-enum ribbon is excluded: its line
            // plots the real code against a real y scale, so its markers
            // are as often off the ribbon as on it, and there the accent
            // is read against the plot background like any line's.
            ...(laneModeAtConstruct ? { stroke: laneMarkerInk(i), fill: laneMarkerInk(i) } : {}),
          },
          show: !s.hidden,
          ...((enumActiveAtConstruct || laneModeAtConstruct) && uPlot.paths.stepped
            ? { paths: uPlot.paths.stepped({ align: 1 }) }
            : {}),
        })),
      ],
      hooks: {
        drawAxes: [
          (u: uPlot) => {
            if (!enumActiveAtConstruct && !laneModeAtConstruct) return;
            const ctx = u.ctx;
            const ratio = u.ctx.canvas.width / u.width || 1;
            const { left, top, width, height } = u.bbox;
            let labels: TileLabel[] = [];
            ctx.save();
            ctx.beginPath();
            ctx.rect(left, top, width, height);
            ctx.clip();
            // The same font the `draw` hook uses, because the labels are
            // measured here and painted there.
            ctx.font = `600 ${9.5 * ratio}px ui-monospace, monospace`;
            ctx.lineWidth = 1 * ratio;
            // Logic-analyzer lane (ADR 0026): on an enum-only axis,
            // draw a tinted box over each constant-value segment of the
            // (stepped) line, carrying that value's label. The line and
            // its y-axis ticks are still there; the boxes are what make
            // a glance read "Idle ── Running ──" rather than a step
            // pattern, and they are the only place the value's *name*
            // appears, the axis carrying the raw code alone. Only runs
            // on a tile-axis uPlot (the construction effect rebuilds the
            // instance when the value table resolves), so the cost on
            // numeric axes is zero.
            if (enumActiveAtConstruct && valueTableRef.current) {
              // Single-enum axis: one signal (series index 1), tiles in
              // a centered horizontal ribbon. Decoupling the ribbon from
              // the held value (vs. a per-value lane) keeps labels legible
              // even for a tall table on a short canvas; the stepped line
              // still draws at the real value. Band = max(~22 CSS px, 55%
              // of the plot height), centered.
              const bandH = Math.max(22 * ratio, height * 0.55);
              const bandTop = top + (height - bandH) / 2;
              labels = drawEnumTiles(ctx, u, {
                seriesIdx: 1,
                table: valueTableRef.current,
                target: enumTarget,
                resolveColor: colorResolverRef.current,
                bandTop,
                bandBot: bandTop + bandH,
                accent: primaryColorRef.current ?? theme().axisText,
                left,
                width,
                ratio,
                extrapolated: extrapolatedSpansRef.current[0],
              });
            } else if (laneModeAtConstruct) {
              // Combined enum-lanes axis: one tile row per *visible*
              // signal, in its lane band (ADR 0026). Lane geometry is
              // normalized [0, 1] (top-first); convert to canvas pixels
              // via `valToPos`.
              //
              // Read the signals through the ref, not this hook's
              // closure: hiding a signal deliberately doesn't rebuild
              // the uPlot instance (`signalSetKey` ignores `hidden`), so
              // a captured list would keep drawing the lanes as they
              // were laid out at construction while the data underneath
              // has already re-flowed.
              const laneSignals = signalsRef.current;
              const bands = laneBandsForVisible(laneSignals.map((s) => !!s.hidden));
              laneSignals.forEach((s, i) => {
                const laneNorm = bands[i];
                if (laneNorm == null) return;
                const laneTopPx = u.valToPos(laneNorm.hi, "y", true);
                const laneBotPx = u.valToPos(laneNorm.lo, "y", true);
                const tileNorm = laneTileBand(laneNorm, laneBotPx - laneTopPx);
                // A shared empty table, not a fresh `[]`: the label
                // lookup is cached against the table's identity, and a
                // new array every draw would miss it every draw.
                const table = valueTablesRef.current.get(signalRefKey(s)) ?? NO_VALUE_TABLE;
                labels.push(...drawEnumTiles(ctx, u, {
                  seriesIdx: i + 1,
                  table,
                  target: laneTargetsAtConstruct[i] ?? null,
                  resolveColor: colorResolverRef.current,
                  bandTop: u.valToPos(tileNorm.hi, "y", true),
                  bandBot: u.valToPos(tileNorm.lo, "y", true),
                  accent: seriesColorRef.current(signalsRef.current[i] ?? s),
                  left,
                  width,
                  ratio,
                  // Raw codes: the plotted series holds lane positions.
                  // Without a table the lookup is meaningless either
                  // way, so keep the plotted values there — that's what
                  // draws today (one flat tile at the lane midline).
                  rawValues: table.length > 0 ? (laneRawRef.current?.[i] ?? undefined) : undefined,
                  extrapolated: extrapolatedSpansRef.current[i],
                }));
              });
            }
            ctx.restore();
            tileLabelsRef.current = labels;
          },
        ],
        setScale: [
          (u: uPlot, key: string) => {
            if (key !== "x") return;
            if (xSyncRef.current.suppress) return;
            const { min, max } = u.scales.x;
            if (min == null || max == null || !Number.isFinite(min) || !Number.isFinite(max) || max <= min) return;
            // Ignore a programmatic change echoing back at us — a missed
            // suppress window (uPlot re-fitting on (re)create / resize /
            // a `setData`), or it landing exactly where `applyXAll` put
            // it. Only a real user pan/zoom moves x off the shared
            // window; that drops out of follow-live.
            const { xMin, xMax } = xSyncRef.current;
            if (xMin != null && xMax != null && Math.abs(min - xMin) < 1e-9 && Math.abs(max - xMax) < 1e-9) {
              return;
            }
            diagCount("userx.setscale-hook"); // DIAG
            diagGauge("userx.leak.min", min); // DIAG
            diagGauge("userx.leak.max", max); // DIAG
            liveRef.current.onUserXChange(min, max, areaId);
          },
        ],
        setCursor: [
          (u: uPlot) => {
            // Raw report — the panel rAF-throttles (once per panel,
            // not per area) and folds owner-aware clears.
            const leftPx = u.cursor.left;
            liveRef.current.onHoverX(areaId, leftPx == null || leftPx < 0 ? null : u.posToVal(leftPx, "x"));
          },
        ],
        draw: [
          (u: uPlot) => {
            const lr = liveRef.current;
            const ctx = u.ctx;
            const ratio = u.ctx.canvas.width / u.width || 1;
            const { left, top, width, height } = u.bbox;
            // Scroll-smoothness sample, taken here because this is the
            // one place that sees every repaint and the window position
            // that was actually painted — not what we intended to paint.
            {
              const xs = u.scales.x;
              if (xs.min != null) {
                jankRef.current = observeScroll(jankRef.current, xs.min, performance.now(), JANK_ALPHA);
                const pct = jankPercent(jankRef.current);
                lr.reports.jank(areaId, pct);
                // Also diag gauges, so the ADR 0031 capture carries scroll
                // smoothness into the RenderReport instead of it being
                // eyeballed. Distinct from the report's long-task
                // `jank_fraction`: this is how evenly the window scrolls,
                // not how busy the main thread was.
                //
                // Three numbers, because one is not interpretable: the
                // percentage is a *rate* deviation and so moves with the
                // zoom and with the cadence the window advances at, while
                // the pixels a user can actually see stay put. `_px` is
                // the same wobble with both of those divided out and
                // `_step_ms` is the cadence, without which neither of the
                // other two can be read.
                if (pct != null) diagGauge("scroll_jank_pct", pct);
                const pxPerSecond =
                  xs.max != null && xs.max > xs.min ? width / ratio / (xs.max - xs.min) : 0;
                const px = jankPixels(jankRef.current, pxPerSecond);
                if (px != null) diagGauge("scroll_jank_px", px);
                const step = scrollStepMs(jankRef.current);
                if (step != null) diagGauge("scroll_step_ms", step);
              }
            }
            ctx.save();
            ctx.beginPath();
            ctx.rect(left, top, width, height);
            ctx.clip();
            ctx.font = `600 ${9.5 * ratio}px ui-monospace, monospace`;
            ctx.lineWidth = 1 * ratio;
            // Extrapolated stretches, dashed (ADR 0026). The resample
            // blanked these out of the data, so the solid stroke stopped
            // at the samples and this is what puts the stretch back —
            // same color, same width, dashed, so the picture keeps every
            // pixel it had and says which of them are readings.
            //
            // Before the lane tiles for the same reason the stepped line
            // is: on a lanes axis the line is content the tiles sit in
            // front of, and its dashes are part of the line.
            drawExtrapolatedSegments(ctx, u, {
              segments: extrapolatedRef.current,
              signals: signalsRef.current,
              color: (i) => seriesColorRef.current(signalsRef.current[i] ?? signals[i]),
              ratio,
            });
            // The tile labels the `drawAxes` pass held back (ADR
            // 0026): the tiles themselves went down before the series
            // layer so uPlot's markers land on them, and the labels come
            // back here, over the line — a tile's label is the only
            // place the held value's *name* appears, and it is the one
            // part of a lane that may not be crossed by the waveform.
            //
            // The cursor and event chrome is annotation over this: it
            // draws on the overlay canvas, which is a layer up, so the
            // readouts you are actively pointing at stay legible over
            // the tiles either way.
            drawEnumTileLabels(ctx, tileLabelsRef.current, ratio);
            ctx.restore();
            // …and the chrome the pointer and the cursors drive, on the
            // overlay canvas stacked above this one (ADR 0026). It is
            // repainted from here so that a *data* repaint — a live
            // tick, a pan, a zoom — carries the crosshair and the
            // readouts with it; a hover or a cursor placement repaints
            // the overlay alone, and never asks uPlot to redraw.
            paintHoverOverlayRef.current();
          },
        ],
        ready: [
          (u: uPlot) => {
            const over = u.over;
            over.addEventListener(
              "wheel",
              (e: WheelEvent) => {
                const cmd = e.ctrlKey || e.metaKey;
                const shift = e.shiftKey;
                e.preventDefault();
                const rect = over.getBoundingClientRect();
                // Horizontal scroll (trackpad two-finger sideways, or
                // a mouse tilt-wheel) → pan x. The vertical wheel is
                // for zoom; an explicit "pan with the vertical wheel"
                // is still available via shift.
                const hScroll = Math.abs(e.deltaX) > Math.abs(e.deltaY);
                if (hScroll) {
                  const xs = u.scales.x;
                  if (xs.min == null || xs.max == null) return;
                  const span = xs.max - xs.min;
                  // Trackpad deltaX is roughly pixels per notch on
                  // most platforms; scale by the visible span so the
                  // pan feels the same at any zoom level.
                  const step = (e.deltaX / Math.max(1, rect.width)) * span;
                  const min = xs.min + step;
                  const max = xs.max + step;
                  withSuppressed(() => u.setScale("x", { min, max }));
                  diagCount("userx.wheel.hpan"); // DIAG
                  liveRef.current.onUserXChange(min, max, areaId);
                  return;
                }
                const f = e.deltaY > 0 ? ZOOM_STEP : 1 / ZOOM_STEP;
                if (cmd) {
                  // ⌘/ctrl + wheel → zoom y around the cursor (this area
                  // only). Buried under a modifier — usually you set y
                  // with the per-area range control.
                  const yc = u.posToVal(e.clientY - rect.top, "y");
                  const ys = u.scales.y;
                  if (ys.min == null || ys.max == null) return;
                  u.setScale("y", { min: yc - (yc - ys.min) * f, max: yc + (ys.max - yc) * f });
                  return;
                }
                const xs = u.scales.x;
                if (xs.min == null || xs.max == null) return;
                if (shift) {
                  // shift + wheel → pan x (synced); ~10% of the window per notch.
                  const span = xs.max - xs.min;
                  const step = (e.deltaY > 0 ? 1 : -1) * span * 0.1;
                  const min = xs.min + step;
                  const max = xs.max + step;
                  withSuppressed(() => u.setScale("x", { min, max }));
                  diagCount("userx.wheel.shiftpan"); // DIAG
                  liveRef.current.onUserXChange(min, max, areaId);
                } else {
                  // plain wheel → zoom x around the cursor (synced).
                  const px = e.clientX - rect.left;
                  // `wheelZoomX` owns which point the zoom pivots on and
                  // whether the gesture stops following.
                  const xc = u.posToVal(px, "x");
                  const onLeadingHalf = px >= rect.width / 2;
                  const { min, max, keepFollow } = wheelZoomX(
                    { min: xs.min, max: xs.max },
                    xc,
                    f,
                    liveRef.current.followLive,
                    onLeadingHalf,
                  );
                  withSuppressed(() => u.setScale("x", { min, max }));
                  diagCount("userx.wheel.zoom"); // DIAG
                  liveRef.current.onUserXChange(min, max, areaId, keepFollow);
                }
              },
              { passive: false },
            );
            // Mouse on the plot:
            //   left-click   → place cursor A / H1 / note (cursor mode)
            //   left-drag    → pan x (synced)
            //   right-click  → place cursor B / H2
            //   right-drag   → box-zoom x (synced)
            // Click vs drag is a small movement threshold; uPlot's own
            // left-drag zoom is disabled (see the `cursor` opt).
            const DRAG_PX = 4;
            let drag: { btn: number; sx: number; sy: number; moved: boolean; minX: number; maxX: number } | null = null;
            const onMove = (e: MouseEvent) => {
              if (!drag) return;
              if (!drag.moved && (Math.abs(e.clientX - drag.sx) > DRAG_PX || Math.abs(e.clientY - drag.sy) > DRAG_PX))
                drag.moved = true;
              if (!drag.moved) return;
              if (drag.btn === 0) {
                // pan x: shift the *start* window by the pixel delta.
                const w = over.clientWidth || 1;
                const dxData = ((e.clientX - drag.sx) / w) * (drag.maxX - drag.minX);
                const min = drag.minX - dxData;
                const max = drag.maxX - dxData;
                withSuppressed(() => u.setScale("x", { min, max }));
                diagCount("userx.drag.pan"); // DIAG
                liveRef.current.onUserXChange(min, max, areaId);
              } else {
                // right-drag: draw the box-zoom selection.
                const r = over.getBoundingClientRect();
                const x0 = Math.max(0, Math.min(drag.sx, e.clientX) - r.left);
                const x1 = Math.min(r.width, Math.max(drag.sx, e.clientX) - r.left);
                u.setSelect({ left: x0, top: 0, width: Math.max(0, x1 - x0), height: over.clientHeight }, false);
              }
            };
            const onUp = (e: MouseEvent) => {
              window.removeEventListener("mousemove", onMove);
              window.removeEventListener("mouseup", onUp);
              const d = drag;
              drag = null;
              if (!d) return;
              const r = over.getBoundingClientRect();
              const lr = liveRef.current;
              if (d.btn === 2 && d.moved) {
                u.setSelect({ left: 0, top: 0, width: 0, height: 0 }, false);
                const a = u.posToVal(Math.min(d.sx, e.clientX) - r.left, "x");
                const b = u.posToVal(Math.max(d.sx, e.clientX) - r.left, "x");
                if (b - a > 0) {
                  withSuppressed(() => u.setScale("x", { min: a, max: b }));
                  diagCount("userx.boxzoom"); // DIAG
                  lr.onUserXChange(a, b, areaId);
                }
                return;
              }
              if (d.moved) return; // left-drag pan already applied
              // Shift+left-click authors an event about whatever this
              // area has selected (ADR 0056), at the clicked x. It sits
              // ahead of the cursor-mode dispatch deliberately: it is a
              // modifier gesture of its own, so it reads the same in
              // every mode — including `off`, where a plain click does
              // nothing. With nothing selected it names nothing and
              // falls through, so an unselected area behaves exactly as
              // it did before the gesture existed.
              if (d.btn === 0 && e.shiftKey && lr.selectionSubjects.length > 0) {
                lr.onAddNote(u.posToVal(e.clientX - r.left, "x"), lr.selectionSubjects);
                return;
              }
              if (lr.cursorMode === "off") return;
              const x = u.posToVal(e.clientX - r.left, "x");
              const y = u.posToVal(e.clientY - r.top, "y");
              if (d.btn === 0) {
                if (lr.cursorMode === "x") lr.onPlaceCursorX("a", x);
                else if (lr.cursorMode === "y") lr.onPlaceCursorY("h1", y);
                else if (lr.cursorMode === "note") lr.onAddNote(x, EMPTY_SUBJECTS);
              } else {
                if (lr.cursorMode === "x") lr.onPlaceCursorX("b", x);
                else if (lr.cursorMode === "y") lr.onPlaceCursorY("h2", y);
              }
            };
            over.addEventListener("mousedown", (e: MouseEvent) => {
              if (e.button !== 0 && e.button !== 2) return;
              if (e.button === 2) e.preventDefault();
              const xs = u.scales.x;
              drag = { btn: e.button, sx: e.clientX, sy: e.clientY, moved: false, minX: xs.min ?? 0, maxX: xs.max ?? 1 };
              window.addEventListener("mousemove", onMove);
              window.addEventListener("mouseup", onUp);
            });
            over.addEventListener("contextmenu", (e: MouseEvent) => e.preventDefault());
            // The gutter's pinned cursor chip (ADR 0024) is below the
            // plot box, so `u.over` — sized to the box alone — never
            // sees a click on it; catch it on the whole container
            // instead and hit-test against the box the last paint
            // recorded. Anything else is not ours, so leave it alone.
            const listen = { signal: elListeners.signal };
            el.addEventListener("mousedown", (e: MouseEvent) => {
              // Bail before touching the canvas's rect at all: this
              // fires on every click anywhere in the chart (over bubbles
              // up through `el` too), and most of them have no chip to
              // hit — the common case should cost nothing beyond the
              // ref read.
              const hit = cursorChipBoxesRef.current.find((c) => c.pinned) ?? null;
              if (!hit) return;
              const rect = u.ctx.canvas.getBoundingClientRect();
              const xs = u.scales.x;
              const handled = routeCursorChipClick(
                hit,
                e.clientX - rect.left,
                e.clientY - rect.top,
                { min: xs.min ?? null, max: xs.max ?? null },
                hostSettings().follow_window_ms / 1000,
                // Same pan every drag already takes (ADR 0024):
                // preserve the current span, recentre it on the
                // cursor's time, and go through the shared x-sync so
                // every linked area moves and follow-live drops
                // exactly as a manual pan already does.
                (min, max) => {
                  withSuppressed(() => u.setScale("x", { min, max }));
                  liveRef.current.onUserXChange(min, max, areaId);
                },
              );
              if (handled) {
                e.preventDefault();
                e.stopPropagation();
              }
            }, listen);
            // Calendar time on the bottom axis (ADR 0024): an A/B chip
            // or an x tick label names its instant as local date and
            // time on hover, through the trace time cell's formatter —
            // a native `title`, like the trace's. No repaint: the
            // chips' boxes are the ones the last paint recorded, and a
            // tick label's box is built from uPlot's own splits only
            // once the pointer is below the plot box, where the labels
            // are. Written only when the text changes.
            const setTitle = (text: string | null) => {
              if ((el.getAttribute("title") ?? null) === text) return;
              if (text === null) el.removeAttribute("title");
              else el.setAttribute("title", text);
            };
            el.addEventListener("mousemove", (e: MouseEvent) => {
              const base = liveRef.current.baseSeconds;
              const chips = cursorChipBoxesRef.current;
              // Only the bottom axis draws chips and tick labels.
              if (!isLast || !hasWallClockAnchor(base)) {
                setTitle(null);
                return;
              }
              const ratio = u.ctx.canvas.width / u.width || 1;
              const rect = u.ctx.canvas.getBoundingClientRect();
              const x = e.clientX - rect.left;
              const y = e.clientY - rect.top;
              const plotBottom = (u.bbox.top + u.bbox.height) / ratio;
              const boxes =
                y > plotBottom
                  ? [
                      ...chips,
                      ...xTickLabelBoxes(u, xTicksRef.current, {
                        plotLeft: u.bbox.left / ratio,
                        plotBottom,
                        measure: measureLabelWidth,
                      }),
                    ]
                  : chips;
              setTitle(timeHoverTooltip(
                  x,
                  y,
                  boxes,
                  base,
                  hostSettings().date_time_pattern,
                  hostSettings().time_display,
                ));
            }, listen);
            el.addEventListener("mouseleave", () => setTitle(null), listen);
          },
        ],
      },
    };
    // uPlot needs `data.length === series.length`; start with an
    // empty column per series (the resample below fills them).
    const initialData = [[] as number[], ...signals.map(() => [] as number[])] as uPlot.AlignedData;
    diagCount("uplot.create"); // DIAG
    // Construct inside the suppress window, and seed the shared x-window
    // before anything can observe the instance. uPlot sets its scales
    // during construction, which fires our `setScale` hook; unsuppressed,
    // a fresh instance's default range doesn't match the shared window,
    // so the hook reads it as a user pan — `applyXAll` yanks every area
    // to that default range and follow-live switches off. The rebuild is
    // triggered by the signal set changing, which is exactly what
    // connecting does once DBCs and value tables resolve.
    let u!: uPlot;
    withSuppressed(() => {
      u = new uPlot(opts, initialData, el);
      const { xMin, xMax } = xSyncRef.current;
      if (xMin != null && xMax != null) u.setScale("x", { min: xMin, max: xMax });
    });
    uplotRef.current = u;
    // The second canvas the hover chrome draws on (ADR 0026). Built per
    // instance and torn down with it, so it can never outlive the plot
    // box it is positioned against.
    overlayRef.current = createHoverOverlay(u);
    // The minimum-count floor under `auto` (see `plotPoints.ts`). It
    // wraps the density rule uPlot just installed, so it has to run on
    // the constructed instance rather than on `opts` — and it reads the
    // per-signal sample count per draw, since a fetch changes it without
    // rebuilding the instance.
    if (showPoints === "auto") {
      applyAutoPointFloor(u.series, (seriesIdx) => {
        const s = signalsRef.current[seriesIdx - 1];
        return s ? (seriesRef.current.get(signalRefKey(s))?.t.length ?? 0) : 0;
      });
    }
    // Where those markers may land, in every mode: the series' own
    // sample columns, never the ones the merge held it across (ADR
    // 0026). Read per draw for the same reason the floor is — a fetch
    // changes the columns without rebuilding the instance.
    applySampleMarkerFilter(u.series, (seriesIdx) => sampleColumnsRef.current[seriesIdx - 1] ?? []);
    registerInstance(areaId, u);
    // Only a changed signal *membership* makes the cached window stale
    // (it is anchored to the old set) — drop it, and the host extents
    // that go with it, so the re-sample below rebuilds both from a full
    // fetch. Every other reason this effect re-runs (a reorder, the
    // post-mount layout rebuild below, a resize, an axis / value-table
    // change) leaves the cache valid over an empty instance, so repaint
    // from it instead: throwing it away costs a full-window round-trip
    // and shows a blank panel until that lands. Also clear the
    // busy-guard (a re-sample for the *previous* uPlot may still be in
    // flight; it'll no-op once it sees `uplotRef.current` moved on) so
    // this fresh instance gets its data even when the trace isn't
    // running (no timer to retry it).
    if (builtSignalSetRef.current !== signalMembershipKey) {
      builtSignalSetRef.current = signalMembershipKey;
      hostExtentsRef.current = null;
      resetRange();
    } else {
      repaintFromCacheRef.current = true;
    }
    resampleBusyRef.current = false;
    void resampleRef.current();
    // ...and once more after layout settles, in case the first call ran
    // before the window count had propagated (the data would arrive on
    // the next live tick — but a stopped trace has no tick).
    const raf = requestAnimationFrame(() => void resampleRef.current());

    // The canvas had real dimensions at construction (we guarded for
    // it above), so subsequent resizes just `setSize`. Guard against
    // a feedback loop: uPlot's `setSize` writes the canvas's CSS
    // width/height, which fires the ResizeObserver again — if the
    // delta is zero the redraw is wasted work *and* the side-effects
    // of setting the canvas size can subtly shift its bbox by a
    // sub-pixel, which the user perceives as the plot area "wiggling".
    let lastW = el.clientWidth || 600;
    let lastH = Math.max(24, el.clientHeight - 2);
    const ro = new ResizeObserver(() => {
      const w = el.clientWidth || 600;
      const h = Math.max(24, el.clientHeight - 2);
      if (w === lastW && h === lastH) return;
      lastW = w;
      lastH = h;
      diagCount("uplot.setSize"); // DIAG
      withSuppressed(() => u.setSize({ width: w, height: h }));
    });
    ro.observe(el);

    // Belt-and-braces against the restored-from-project case: even when
    // the canvas had non-zero dimensions at construction, uPlot can
    // still end up with a stuck axis layout (whatever the exact cause —
    // jsdom can't reproduce, so I'm flying blind). The manual fix is
    // drag/drop, which causes uPlot to be re-created. Do that
    // programmatically once, ~250 ms after first mount, by which time
    // the layout has settled. Guarded so we only ever do it once per
    // panel lifetime.
    let postMountRebuildTimer = 0;
    if (!postMountRebuildDoneRef.current) {
      // Set `done` when the timer *fires*, not when we schedule it —
      // StrictMode runs the effect twice (run → cleanup → re-run) in
      // dev; flipping the flag at scheduling time leaves it `true`
      // after the cleanup clears the timer, so the second run skips
      // scheduling and the rebuild never happens.
      postMountRebuildTimer = window.setTimeout(() => {
        postMountRebuildDoneRef.current = true;
        diagCount("uplot.resizeTick.postMount"); // DIAG
        setResizeTick((n) => n + 1);
      }, 250);
    }

    return () => {
      cancelAnimationFrame(raf);
      if (postMountRebuildTimer) window.clearTimeout(postMountRebuildTimer);
      ro.disconnect();
      // A destroyed instance can't report a pointer-leave — clear the
      // shared hover so removing the hovered area doesn't leave a
      // frozen crosshair in the others (owner-aware: a rebuild of a
      // non-hovered area is a no-op).
      liveRef.current.onHoverX(areaId, null);
      registerInstance(areaId, null);
      diagCount("uplot.destroy"); // DIAG
      elListeners.abort();
      el.removeAttribute("title");
      overlayRef.current?.canvas.remove();
      overlayRef.current = null;
      u.destroy();
      if (uplotRef.current === u) uplotRef.current = null;
    };
    // The float rule enters as its three numbers, not as the object:
    // the hook builds a fresh one each render, so the object itself
    // would rebuild the instance on every render.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [
    signalSetKey,
    areaId,
    resizeTick,
    valueTable,
    showPoints,
    isLast,
    logActive,
    floatRule.exponentialBelow,
    floatRule.exponentialFrom,
    floatRule.mantissaDecimals,
  ]);

  // While the trace is running — or while the host is still catching a
  // cold cache up (ADR 0049) — re-sample on a self-paced loop at the
  // configured rate (each tick scheduled after the previous one
  // finishes — decoupled from React re-renders, which lurch / stall at
  // high capture rates, and never piling up). Pause/Stop ends the loop,
  // freezing the window; the leading re-sample on the running→paused
  // edge captures the frozen state. Also re-sample once when the window
  // re-anchors (Clear / Start gives a new `winStart`) or the rate
  // changes.
  //
  // `catchingUp` is what makes ADR 0049's "the view re-requests" true on
  // a *stopped* trace: a restored capture is stopped by construction
  // (the host restores every window stopped), so a pyramid rebuild triggered by opening it had
  // no loop to continue its prefixes — the plot froze on the first one
  // until a zoom or Fit Data forced a fetch. The latch clears on the
  // host's completeness token, so the loop still stops dead on a frozen
  // capture that has nothing left to decode.
  //
  // The interval is a floor, not the cadence: a tick that did expensive
  // synchronous work is followed by proportional idle time, so however
  // many signals the area holds it can never occupy more than a bounded
  // share of the UI thread (`plotPacing.ts`). At the ordinary handful of
  // series the tick is far cheaper than the interval and this is a no-op.
  useEffect(() => {
    void resampleRef.current();
    if (!live && !catchingUp) {
      rateEmaRef.current = 0;
      return;
    }
    let stopped = false;
    let timer = 0;
    const nextDelay = () => nextResampleDelayMs(fetchIntervalMs, renderCostMsRef.current);
    const tick = async () => {
      if (stopped) return;
      try {
        await resampleRef.current();
      } catch {
        /* a transient sample failure must not kill the loop */
      }
      if (stopped) return;
      timer = window.setTimeout(() => void tick(), nextDelay());
    };
    timer = window.setTimeout(() => void tick(), nextDelay());
    return () => {
      stopped = true;
      window.clearTimeout(timer);
      rateEmaRef.current = 0;
      lastResampleTsRef.current = 0;
    };
  }, [live, catchingUp, winStart, fetchIntervalMs]);

  // Re-sample on a window change the loop above cannot see: the first
  // non-empty window after mount (`winEnd` is still `0` on the first
  // render, because `useTrace` hasn't resolved the registry entry yet,
  // so the loop's one-shot resample saw nothing), and any later change
  // while the loop is off — a stopped / paused panel whose window moved
  // under it. While the trace is running the loop already covers every
  // later change, and firing here too put an undeduped `trace-grew`-rate
  // floor (~10 Hz) under the resample cadence: the busy-guard drops only
  // *overlapping* calls, not interleaved ones.
  const sampledWindowRef = useRef(false);
  useEffect(() => {
    if (live && sampledWindowRef.current) return;
    if (winEnd > 0) sampledWindowRef.current = true;
    void resampleRef.current();
  }, [winEnd, live]);

  // Follow + fit was entered: back to the automatic y range, drawn at
  // once from the window already cached — the request for an unmoved
  // window is memoised and would answer "unchanged". Declared ahead of
  // the follow-live effect below so that, when the press also turns
  // follow-live on, this redraw is not the call its busy-guard drops.
  const refitYEpochPrevRef = useRef(refitYEpoch);
  useEffect(() => {
    if (refitYEpochPrevRef.current === refitYEpoch) return;
    refitYEpochPrevRef.current = refitYEpoch;
    manualRangesRef.current = new Map();
    manualFitYRef.current = false;
    heldRangesRef.current = new Map();
    repaintFromCacheRef.current = true;
    void resampleRef.current();
  }, [refitYEpoch]);

  // Forced re-sample when "follow live" toggles (so it snaps to / off
  // the live edge immediately).
  useEffect(() => {
    void resampleRef.current();
  }, [followLive]);

  // Forced re-sample on any programmatic x-window change (goto-event, Fit
  // Data, user pan/zoom). A running trace already refetches via the
  // resample loop; this is what keeps a *stopped* trace from jumping its
  // x-window without pulling the slice at the destination (ADR 0024).
  useEffect(() => {
    void resampleRef.current();
  }, [xEpoch]);

  // Forced re-sample when the decoded model moves under us — a DBC
  // loaded, removed, reloaded in place or re-scoped. A running trace is
  // covered by the loop above, but a stopped one has no tick at all and
  // its window never moves, so nothing else would ever ask the host for
  // the new decode.
  useEffect(() => {
    void resampleRef.current();
  }, [modelEpoch]);

  // Panel asked us to refit y — drop any manual Fit Y override and the
  // paused hold, so the next tick uses the host extent (follow-live) or
  // re-seeds the hold from the samples then on screen.
  useEffect(() => {
    manualRangesRef.current = new Map();
    manualFitYRef.current = false;
    heldRangesRef.current = new Map();
  }, [resetYEpoch]);

  /** Manual Fit Y: snapshot the on-screen extent of each
   * series and pin it as the auto-norm range until Fit Data is hit.
   * Useful when the live capture has wide outliers but the user wants
   * the visible region's detail to fill the canvas. */
  const fitY = useCallback(() => {
    // Lane axes take their y from the value tables, not observed data
    // (ADR 0026) — Fit Y has nothing to snapshot and must not leave a
    // stale manual latch that survives a mode switch.
    if (laneModeRef.current) return;
    // A manual bound is the user's own statement of this axis's scale,
    // so Fit Y leaves a pinned axis exactly as set — neither clearing
    // the bound nor re-latching under it (ADR 0026); the panel names
    // the axes it skipped. A log flag alone is not a pin.
    const pin = yScaleRef.current;
    if (pin?.min != null || pin?.max != null) return;
    const sm = seriesRef.current;
    const { xMin, xMax } = xSyncRef.current;
    const next = new Map<string, { lo: number; hi: number }>();
    for (const [key, ser] of sm) {
      // Only the samples on screen, as the paused auto fit does. A
      // constant series (`hi === lo`) is kept: it still has to
      // contribute its value to the axis's union, the same way the
      // auto path does.
      const r = windowExtent(ser, xMin, xMax);
      if (r) next.set(key, r);
    }
    manualRangesRef.current = next;
    manualFitYRef.current = true;
    // Re-normalise from the window already cached: a stopped or parked
    // window's request is memoised, so a plain resample answers
    // "unchanged" and would keep the old scale on screen.
    repaintFromCacheRef.current = true;
    void resampleRef.current();
  }, [xSyncRef]);
  // Wire the toolbar's "fit y" button to this area's `fitY`. Skip the
  // first run so we don't fire one on initial mount.
  const fitYEpochPrevRef = useRef(fitYEpoch);
  useEffect(() => {
    if (fitYEpochPrevRef.current === fitYEpoch) return;
    fitYEpochPrevRef.current = fitYEpoch;
    fitY();
  }, [fitYEpoch, fitY]);

  // Promoting a signal to primary needs to update the y-axis labels
  // *now* — the next resample is potentially seconds away (e.g. when
  // not following live). We refresh `primaryAxisRef` from the latest
  // effective range and ask uPlot to redraw axes only (the data
  // hasn't changed).
  useEffect(() => {
    if (primaryKey) {
      const r = effectiveRangesRef.current.get(primaryKey);
      if (r) {
        const sig = signals.find((s) => signalRefKey(s) === primaryKey);
        // The axis states the unit its ticks are in, and its ticks are
        // the values as drawn — so a converted primary labels the axis
        // with its display unit.
        primaryAxisRef.current = { ...r, unit: sig ? displayUnitOf(displayUnitsRef.current, sig) : null };
      } else {
        primaryAxisRef.current = null;
      }
    } else {
      primaryAxisRef.current = null;
    }
    const u = uplotRef.current;
    // `redraw(rebuildPaths=false, recalcAxes=true)` — keep the cached
    // series geometry, just re-measure / re-label the axes.
    u?.redraw(false, true);
  }, [primaryKey, signals]);

  // Show / hide series in place when the per-signal `hidden` flags
  // change — no uPlot re-create needed (`signalSetKey` excludes it).
  // `setSeries` alone left the area blank until the next pan/zoom
  // forced a resample, because what a visibility change really moves is
  // the *normalisation* (a hidden series contributes nothing to its
  // group's scale) and that only happens on a resample. A change that
  // only hides repaints from the window already cached — it holds every
  // sample still drawn. One that shows a signal the cached window does
  // not hold (hidden signals are not fetched) asks the host, on a
  // stopped capture as on a live one: no tick is coming to do it.
  const hiddenKey = signals.map((s) => (s.hidden ? "1" : "0")).join("");
  const hiddenKeyPrevRef = useRef(hiddenKey);
  useEffect(() => {
    if (hiddenKeyPrevRef.current === hiddenKey) return;
    hiddenKeyPrevRef.current = hiddenKey;
    const u = uplotRef.current;
    if (!u) return;
    signals.forEach((s, i) => u.setSeries(i + 1, { show: !s.hidden }));
    // Falls back to a real fetch on its own when there is no cached
    // window yet (`resample` reads `currentRange()` through this flag).
    const cached = currentRange()?.byKey;
    repaintFromCacheRef.current =
      cached != null && drawnSignals.every((s) => cached.has(signalRefKey(s)));
    void resampleRef.current();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [hiddenKey]);

  // Re-draw through the factor when a series' display unit moves
  // (ADR 0026 — converting is a real conversion, so the values drawn,
  // the readout and the axis's extent all go through the affine). The
  // host serves the same raw values either way, so this takes the
  // hidden-signal toggle's path above for the same reason: the cached
  // window *is* the data this needs, and what has to be rebuilt from it
  // is the conversion, the normalisation and the side list's readout —
  // and those only happen on a resample. Without it the label moved
  // alone: a stopped panel's window never changes, so nothing would
  // ever redraw it, and a running one drew the old scale until its next
  // tick. It is also what carries a *restored* panel's saved choice
  // into the first window it drew, which was fetched before the host
  // answered what that choice converts by.
  const displayUnitKey = signals
    .map((s) => {
      const d = displayUnits.get(signalRefKey(s));
      return d ? `${d.display}:${d.affine.gain}:${d.affine.offset}` : "";
    })
    .join("|");
  const displayUnitKeyPrevRef = useRef(displayUnitKey);
  useEffect(() => {
    if (displayUnitKeyPrevRef.current === displayUnitKey) return;
    displayUnitKeyPrevRef.current = displayUnitKey;
    repaintFromCacheRef.current = true;
    void resampleRef.current();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [displayUnitKey]);

  // A changed manual bound re-normalises the data, and normalisation
  // only happens on a resample — so take the same proven path the
  // hidden-signal toggle above does: drop the fetch memo (an unchanged
  // request short-circuits before the normalise) and resample. One host
  // fetch per gesture, and it is what makes a *stopped* trace redraw at
  // the new bound instead of waiting for a tick that never comes.
  const yScaleKey = `${effectiveYScale?.min ?? ""}|${effectiveYScale?.max ?? ""}|${logActive ? "log" : ""}`;
  const yScaleKeyPrevRef = useRef(yScaleKey);
  useEffect(() => {
    if (yScaleKeyPrevRef.current === yScaleKey) return;
    yScaleKeyPrevRef.current = yScaleKey;
    resetRange();
    void resampleRef.current();
  }, [yScaleKey, resetRange]);

  // Repaint the overlay when cursors / the shared crosshair / events
  // change (no resample, and no `u.redraw`). uPlot rebuilds every
  // series' point layer on every repaint — it caches the line path and
  // nothing else — so a redraw per pointer move re-rasterized every
  // marker of every series of every stacked area, which is what made
  // `Points: On` unusable on a long trace. None of this chrome is
  // series data, so it draws a layer up instead (ADR 0026).
  useEffect(() => {
    paintHoverOverlayRef.current();
  }, [cursorXa, cursorXb, cursorYh1, cursorYh2, hoverX, events, isFirst, isLast]);

  // The top gutter is sized from the event labels it holds, and uPlot
  // only re-evaluates a padding function during a layout convergence —
  // which a plain redraw skips. So a *label* change asks for one
  // (`recalcAxes`), and every other redraw above stays cheap: the
  // crosshair moves on every mouse move, and re-running axis and
  // padding convergence there would be three layout cycles per frame.
  useEffect(() => {
    uplotRef.current?.redraw(false, true);
    paintHoverOverlayRef.current();
  }, [calendarKey]);

  const eventChipKey = isFirst ? eventChipLabels(events).join(" ") : "";
  const eventChipKeyPrevRef = useRef<string | null>(null);
  useEffect(() => {
    if (eventChipKeyPrevRef.current === eventChipKey) return;
    eventChipKeyPrevRef.current = eventChipKey;
    uplotRef.current?.redraw(false, true);
  }, [eventChipKey]);

  const dh = cursorYh1 != null && cursorYh2 != null ? cursorYh2 - cursorYh1 : null;

  const displayValueFor = (key: string): number | null => {
    void valueTick;
    const s = seriesRef.current.get(key);
    if (s) {
      if (cursorXa != null) return valueAt(s, cursorXa);
      if (hoverX != null) return valueAt(s, hoverX);
    }
    return presentRef.current.get(key) ?? null;
  };
  /** The y-range the auto-normalisation is using for `key` right now —
   * surfaced in the side-panel rows so it's possible to *see*
   * whether the range is stable (latched under follow-live) or
   * changing tick-to-tick. */
  const rangeFor = (key: string): { lo: number; hi: number } | null => {
    void valueTick;
    return effectiveRangesRef.current.get(key) ?? null;
  };
  /** Cache x-origin (the application-level trace start, absolute seconds —
   * ADR 0024) — diagnostic. If this stays the same across a Clear, the cache
   * anchor didn't re-establish and the visible x-axis is in the *old*
   * timescale. */
  const cacheBaseValue = (): number | null => {
    void valueTick;
    return currentRange()?.base ?? null;
  };
  /** Leftmost and rightmost relative-t values cached for `key` —
   * diagnostic for whether the cache covers the visible x range. If
   * the line stops short of an edge, the cache's range here will
   * show why. */
  const cacheTRangeFor = (key: string): { first: number; last: number } | null => {
    void valueTick;
    const s = currentRange()?.byKey.get(key);
    if (!s || s.t.length === 0) return null;
    return { first: s.t[0], last: s.t[s.t.length - 1] };
  };
  /** Format a current value for the side panel. If the signal has a
   * value table, render as `<label> (<raw>)` for enum-style readout;
   * otherwise fall through to numeric, at the precision and radix that
   * signal's DBC implies. The raw is shown rounded — enum codes are
   * integers. `v` comes from `seriesRef`, which holds
   * the un-normalised series, so this matches the code the lane tile
   * labels (the tile inverts its lane normalisation to get there). */
  const formatValueFor = (key: string, v: number | null): string => {
    if (v == null || !Number.isFinite(v)) return "—";
    const table = valueTables.get(key);
    if (table) {
      const raw = Math.round(v);
      const label = table.find((r) => r.raw === raw)?.label;
      if (label) return `${label} (${raw})`;
    }
    return fmtVal(v, valueFormats.get(key));
  };
  // A collapsed axis renders no canvas, so uPlot never constructs here
  // and this row is a hole in the panel's pointer surface: the wheel
  // does nothing and the shared crosshair blanks out as the pointer
  // crosses it. Replay the gesture on a live plot's own surface — every
  // axis shares one x window and one canvas column, so the same
  // `clientX` there is the gesture the user meant.
  //
  // Two things deliberately don't carry over, because the strip has no
  // y scale to interpret them against: ⌘/ctrl + wheel (y zoom) lands on
  // the borrowed axis, and in "y" cursor mode the press isn't forwarded
  // at all rather than dropping H1/H2 at a meaningless value.
  useEffect(() => {
    const el = placeholderRef.current;
    if (!el) return;
    const replay = (e: Event) => {
      const over = plotSurface();
      if (!over) return;
      const m = e as MouseEvent;
      if (e.type !== "wheel" && e.type !== "mousemove" && liveRef.current.cursorMode === "y") return;
      if (e.type === "wheel" || e.type === "contextmenu") e.preventDefault();
      const r = over.getBoundingClientRect();
      const init: MouseEventInit = {
        bubbles: true,
        cancelable: true,
        clientX: m.clientX,
        // Nothing here maps to a y value; aim at the borrowed plot's
        // middle so the replayed press lands inside its box.
        clientY: r.top + r.height / 2,
        button: m.button,
        buttons: m.buttons,
        shiftKey: m.shiftKey,
        ctrlKey: m.ctrlKey,
        metaKey: m.metaKey,
      };
      over.dispatchEvent(
        e.type === "wheel"
          ? new WheelEvent("wheel", { ...init, deltaX: (e as WheelEvent).deltaX, deltaY: (e as WheelEvent).deltaY })
          : new MouseEvent(e.type, init),
      );
    };
    const types = ["wheel", "mousemove", "mouseleave", "mousedown", "contextmenu"];
    for (const t of types) el.addEventListener(t, replay, { passive: false });
    return () => {
      for (const t of types) el.removeEventListener(t, replay);
    };
  }, [collapsed, plotSurface]);

  /** The row's message line: the signal's DBC ancestry, `bus · ecu ·
   * message` — the same hierarchy the picker groups by. A **math**
   * signal has no ancestry at all (ADR 0038 gives it no path), so its
   * line names the buses feeding it instead. */
  const messageLabelFor = (s: SignalRef): string =>
    s.math
      ? mathBusLabel(mathRecordFor(s)?.busIds ?? [], busNameLookup)
      : signalRowLabel(
          s.busId == null ? null : busNameLookup.get(s.busId) ?? s.busId,
          ecuLookup.get(messageEcuKey(s.busId, s.messageId, s.extended)),
          s.messageName,
        );
  const valueTitle = cursorXa != null ? "value at cursor A" : hoverX != null ? "value at crosshair" : "latest value";
  // With both X cursors placed: Δ value (A − B), shown as a second line
  // under the per-signal value.
  const showAbDelta = cursorXa != null && cursorXb != null;
  const deltaAbFor = (key: string): number | null => {
    void valueTick;
    if (cursorXa == null || cursorXb == null) return null;
    const s = seriesRef.current.get(key);
    if (!s) return null;
    const a = valueAt(s, cursorXa);
    const b = valueAt(s, cursorXb);
    return a != null && b != null ? a - b : null;
  };

  /// Collapsed only because nothing on the axis is drawable (every
  /// signal hidden, or masked out by solo). There is no expanded form to
  /// go to, so the head toggle is inert and the rows stay listed — they
  /// are how a hidden signal is un-hidden (ADR 0026).
  const allHiddenCollapse = !!collapsed && !collapsedByAxis;
  /// This row is reduced to a single line. A *deliberate* collapse — this
  /// axis's own — gives the space back: no canvas, no rows, no per-axis
  /// chrome, just the heading (ADR 0026).
  const headingOnly = !!collapsedByAxis;

  return (
    <div
      className={`plot-area${focused ? " focused" : ""}${collapsed ? " collapsed" : ""}${headingOnly ? " heading-only" : ""}`}
      data-area-id={areaId}
      style={flexGrow == null ? undefined : { flexGrow }}
      onMouseDown={onFocus}
      onDragOver={(e) => {
        areaDragOver(e);
        signalDragOver(e, false);
      }}
      onDrop={(e) => {
        if (areaDrop(e, onDropArea)) return;
        signalDrop(e, {
          beforeKey: null,
          stopEvent: false,
          panelElementId,
          onDropSignal,
          onDropPatterns: appendPatterns,
        });
      }}
    >
      <div
        className="plot-area-canvas"
        ref={canvasRef}
        onContextMenu={(e) => {
          // Only on the y-axis gutter: inside the plot box uPlot owns
          // the right button (box zoom / cursor B), and the event
          // bubbles here from its overlay. The gutter is the strip
          // left of the box, whose width the axis reports.
          if (!yScaleSettable) return;
          if (e.clientX - e.currentTarget.getBoundingClientRect().left > gutterPx) return;
          e.preventDefault();
          e.stopPropagation();
          setAxisMenu({ x: e.clientX, y: e.clientY });
        }}
      />
      {axisMenu && (
        <YAxisScaleMenu
          position={axisMenu}
          scale={yScale}
          boundsIgnored={!!ignoreManualY}
          onApplyBounds={() => onIgnoreManualY(false)}
          onSet={onSetYScale}
          onClose={() => setAxisMenu(null)}
        />
      )}
      {selectionMenu && (
        <SignalSelectionMenu
          position={selectionMenu}
          onHide={() => onSetSelectionHidden(true)}
          onShow={() => onSetSelectionHidden(false)}
          onSortArea={onSortArea}
          onClose={() => setSelectionMenu(null)}
        />
      )}
      {collapsed && (
        <div className="plot-area-placeholder" ref={placeholderRef}>
          {collapsedRunHead && (
            // One handle per contiguous run of collapsed axes, on the
            // run's first axis (ADR 0026). It drags this axis's parent
            // area, the same payload the head grip carries — a
            // collapsed axis has no grip of its own to grab (only the
            // parent head has one), and the empty canvas column is the
            // obvious thing to grab instead. A drop lands
            // on whichever area's row it was released over, so
            // targeting a specific area inside a run means dropping on
            // that area's own side-panel strip.
            <div
              className="plot-area-collapsed-handle"
              aria-label="reorder collapsed plot area"
              title={`drag to reorder this plot area, or to move it to another plot panel (${copyModifierLabel()} to copy)`}
              draggable
              onDragStart={(e) => onDragArea(e.dataTransfer)}
            />
          )}
        </div>
      )}
      {buildingFirstSample && !collapsed && (
        // Overlaid on the canvas column rather than placed in the flow,
        // so nothing moves when it clears. The side panel keeps its own
        // width, hence the inline `right`.
        <div
          className="plot-area-building"
          role="status"
          style={{ right: `${signalsWidth}px` }}
          title="building this signal set's decimation cache — the host is decoding this signal's history and the plot paints as points arrive"
        >
          <span className="plot-area-building-bar" aria-hidden="true" />
          <span>building…</span>
        </div>
      )}
      {logEmptySignals !== "" && !collapsed && (
        // A log axis cannot render zero or negatives, and those points
        // are dropped rather than clamped — so a series with nothing
        // positive in it draws nothing at all. Say which one, rather
        // than leaving a silently empty axis (ADR 0026).
        <div
          className="plot-area-note"
          role="status"
          style={{ right: `${signalsWidth}px` }}
          title="a log axis cannot show zero or negative values, and non-positive samples are dropped rather than clamped"
        >
          {logEmptySignals}: no positive values to plot on a log axis
        </div>
      )}
      <div
        className="plot-area-resizer"
        role="separator"
        aria-orientation="vertical"
        title="drag to resize the side panel"
        onMouseDown={(e) => {
          e.preventDefault();
          e.stopPropagation();
          const startX = e.clientX;
          const startWidth = signalsWidth;
          undoGesture.begin();
          const onMove = (ev: MouseEvent) => {
            // Side panel is right of the canvas, so dragging left
            // *widens* the side panel: width = startWidth - delta.
            onResizeSignalsWidth(startWidth - (ev.clientX - startX));
          };
          const onUp = () => {
            window.removeEventListener("mousemove", onMove);
            window.removeEventListener("mouseup", onUp);
            undoGesture.end();
          };
          window.addEventListener("mousemove", onMove);
          window.addEventListener("mouseup", onUp);
        }}
      />
      <div
        className="plot-area-signals"
        style={{ flexBasis: `${signalsWidth}px` }}
        ref={signalsScrollRef}
      >
        <div className="plot-area-signals-head">
          <DisclosureToggle
            // Leftmost on every axis head, the parent's and unified
            // mode's single axis included (ADR 0026): collapse is per
            // axis and nothing else. An axis whose signals are all
            // hidden collapses on its own and has no expanded form to
            // go to, so the toggle is inert there and says why.
            className="plot-axis-collapse"
            expanded={!collapsed}
            ariaLabel={collapsed ? "expand axis" : "collapse axis"}
            disabled={allHiddenCollapse}
            title={
              allHiddenCollapse
                ? collapsedBySolo
                  ? "no signal on this axis matches the solo pattern — clear solo to expand it"
                  : "every signal on this axis is hidden — un-hide one to expand it"
                : collapsed
                  ? "expand this axis"
                  : "collapse this axis to its label — its height goes to the axes still drawing, and its series keep running"
            }
            onToggle={(e) => {
              e.stopPropagation();
              onToggleAxisCollapsed();
            }}
          />
          {isParentHead && (
            // The grip alone is draggable, not the whole head: the head
            // holds a combobox and buttons, and a draggable ancestor
            // eats their pointer gestures. It renders on a single-area
            // panel too — there is nothing to reorder there, but the
            // area can still be dragged to another plot panel.
            <span
              className="plot-area-grip"
              aria-label="reorder plot area"
              title={`drag to reorder this plot area, or to move it to another plot panel (${copyModifierLabel()} to copy)`}
              draggable
              onDragStart={(e) => onDragArea(e.dataTransfer)}
            >
              ⠿
            </span>
          )}
          <span
            className="plot-area-label"
            title={(() => {
              const b = cacheBaseValue();
              return b == null
                ? "no cache yet"
                : `cache x-origin (trace start): ${b.toFixed(3)} s — diagnostic for whether the cache re-anchored after a Clear`;
            })()}
          >
            {label}
          </span>
          {subtitle != null && (
            <span className="plot-area-label-sep" aria-hidden="true">
              ·
            </span>
          )}
          {subtitle != null && (
            <span className="plot-area-axis-label" title={subtitle}>
              <NameText name={subtitle} title={subtitle} />
            </span>
          )}
          {headingOnly && (
            // What the collapsed row says instead of its rows: how many
            // series it stands for — this axis's own.
            <span
              className="plot-area-count-chip"
              title="how many series this collapsed row stands for — they keep running, they just have no canvas"
            >
              {signals.length} {signals.length === 1 ? "signal" : "signals"}
            </span>
          )}
          {soloChip && (
            <span
              className="plot-solo-chip"
              title="how many of this area's series the solo pattern matches"
            >
              {soloChip.matched} of {soloChip.total} match
            </span>
          )}
          {!headingOnly && (
            <button
              className="plot-area-fit-y"
              title="fit y to the visible data"
              onClick={(e) => {
                e.stopPropagation();
                fitY();
              }}
            >
              fit y
            </button>
          )}
          {isParentHead && (
            // `display: contents` span: keeps the trigger a direct flex
            // item of the head while swallowing clicks (the head's own
            // click handler must not fire when using the picker).
            <span style={{ display: "contents" }} onClick={(e) => e.stopPropagation()}>
              <Combobox
                className="plot-area-y-mode"
                title="y-axis mode: unified (one axis), per-unit (one axis per unit), individual (one axis per series)"
                options={Y_AXIS_MODE_OPTIONS}
                value={area.yAxisMode ?? "unified"}
                ariaLabel="y-axis mode"
                onChange={(v) => onSetYAxisMode(v as YAxisMode)}
              />
            </span>
          )}
          {isParentHead && (
            <button
              className="plot-area-filter"
              title={
                !area.patterns?.length
                  ? "add signals by regex pattern (bus/ecu/message/signal)"
                  : "edit the patterns adding signals to this area"
              }
              onClick={(e) => {
                e.stopPropagation();
                setFilterEditOpen((v) => !v);
              }}
            >
              {!area.patterns?.length ? (
                "patterns…"
              ) : (
                <>
                  patterns ({area.patterns.length}) <Icon name="edit" />
                </>
              )}
            </button>
          )}
          {removable && (
            <button
              className="plot-area-remove"
              title="remove this plot area"
              onClick={(e) => {
                e.stopPropagation();
                onRemoveArea();
              }}
            >
              <Icon name="x" />
            </button>
          )}
        </div>
        {!headingOnly && !filterEditOpen && (area.patterns?.length ?? 0) > 0 && (
          <div className="plot-area-filter-status" title="pattern-defined series (ADR 0020 / ADR 0038)">
            {patternResolutions.map((res) => (
              <span className="plot-area-filter-regex" key={res.pattern} title={res.pattern}>
                /{res.pattern}/{" "}
                <span className={res.valid ? "plot-area-filter-count" : "plot-area-filter-error"}>
                  {res.valid ? res.matches.length : "bad regex"}
                </span>
              </span>
            ))}
            <button
              className="plot-area-filter-promote"
              title="convert to manual: keep the matched signals as explicit picks and clear the patterns (one-way)"
              onClick={(e) => {
                e.stopPropagation();
                onMaterializePatterns();
              }}
            >
              ⇨ manual
            </button>
            <button
              className="plot-area-filter-clear"
              title="discard the patterns (manual picks stay)"
              onClick={(e) => {
                e.stopPropagation();
                onSetPatterns(undefined);
              }}
            >
              <Icon name="x" />
            </button>
          </div>
        )}
        {!headingOnly && filterEditOpen && (
          <div onClick={(e) => e.stopPropagation()}>
            <SignalPatternEditor
              patterns={area.patterns ?? []}
              catalog={catalog}
              busNames={busNameLookup}
              onChange={(ps) => onSetPatterns(ps.length ? ps : undefined)}
              onMaterialize={() => {
                onMaterializePatterns();
                setFilterEditOpen(false);
              }}
            />
          </div>
        )}
        {!headingOnly && (cursorYh1 != null || cursorYh2 != null) && (
          <div className="plot-area-ycursors">
            <span className="gold">H1 {fmtVal(cursorYh1)}</span>
            <span className="pink">H2 {fmtVal(cursorYh2)}</span>
            <span>ΔH {fmtVal(dh)}</span>
          </div>
        )}
        {/* A deliberate collapse is a single row, so the side panel ends
            at its heading. The all-hidden collapse keeps its rows — a
            swatch in one of them is how a hidden signal comes back
            (ADR 0026). */}
        {headingOnly ? null : signals.length === 0 ? (
          <div className="plot-area-empty">drag a signal here, or add a pattern above</div>
        ) : (
          // Off-page rows drop out of the list entirely — the page is
          // the working set — so this filters ahead of the map rather
          // than styling them invisible in place (`soloOffPageKeys`).
          // `signals.length` above stays the *unfiltered* count: an
          // area that only looks empty because its match is parked on
          // another page still isn't "drag a signal here".
          (soloOffPageKeys && soloOffPageKeys.size > 0
            ? signals.filter((s) => !soloOffPageKeys.has(signalRefKey(s)))
            : signals
          ).map((s) => {
            const key = signalRefKey(s);
            const v = displayValueFor(key);
            const isPrimary = key === primaryKey;
            const isSelected = selectedKeys.has(key);
            const isSoloMasked = !!soloMaskedKeys?.has(key);
            // A hidden row — including one solo's mask hid, which
            // renders identically (ADR 0026) — has nothing to draw, so
            // it drops to swatch + name: no message, value, or remove
            // control to read. The un-hide affordance stays the
            // swatch, exactly as a full row's hide toggle.
            const compact = !!s.hidden;
            // A **math** row (`docs/CONTEXT.md`) carries the extra
            // things a computed series needs: the definition's display
            // name in place of the stable id the ref stores, a chip per
            // bus feeding it, and a disclosure that opens the shared
            // editor in place. A definition that has been deleted out
            // from under the area leaves the ref behind — the row still
            // renders, under the id, and serves nothing.
            const math = mathRecordFor(s);
            const mathOpen = math != null && expandedMath.has(math.id);
            // The name a row shows. A math ref stores the definition's
            // stable id (so a rename leaves every reference alone), and
            // the id is not what anybody named it — the display name
            // comes from the listing, and an unnamed definition says so
            // rather than showing a UUID.
            const rowName = math ? math.name || "(unnamed)" : s.signalName;
            const rowLabel = math ? rowName : `${s.messageName}.${s.signalName}`;
            return (
              <div
                className={`plot-signal-row${s.math ? " math" : ""}${s.hidden ? " hidden" : ""}${isSoloMasked ? " solo-masked" : ""}${isPrimary ? " primary" : ""}${isSelected ? " selected" : ""}`}
                key={key}
                title={
                  isPrimary
                    ? "primary signal (drives the y-axis units) · ctrl-click / shift-click to select several"
                    : "click to select this signal and make it this area's primary · ctrl-click / shift-click to select several"
                }
                onClick={(e) => {
                  // Don't act on a click that originated on the
                  // swatch / value / remove button — those have their
                  // own handlers (`stopPropagation`).
                  if (e.defaultPrevented) return;
                  const mod = e.ctrlKey || e.metaKey;
                  onSelectSignal(key, { mod, shift: e.shiftKey });
                  // A plain click is today's promote gesture plus the
                  // highlight; the modified chords only build the
                  // selection, leaving the primary where it is.
                  if (!mod && !e.shiftKey) onSetPrimarySignal(key);
                }}
                onContextMenu={(e) => {
                  // The swatch's own context-menu handler (color
                  // picker) stops propagation, so this never fires for
                  // a right-click aimed at it.
                  if (e.defaultPrevented) return;
                  e.preventDefault();
                  e.stopPropagation();
                  // Platform norm: right-click on a row outside the
                  // selection replaces the selection with just that
                  // row before showing its menu (Explorer / Finder /
                  // VS Code); right-click on a row already in the
                  // selection acts on the whole thing. A drag has no
                  // such moment to visibly repoint the selection to
                  // (DatabasePanel's precedent leaves it alone, see the
                  // drag handler below), but a context menu inherently
                  // asks "what does this apply to" and needs an
                  // unambiguous, on-screen answer.
                  if (!isSelected) onSelectSignal(key, { mod: false, shift: false });
                  setSelectionMenu({ x: e.clientX, y: e.clientY });
                }}
                draggable
                onDragStart={(e) => {
                  // A grab that lands on a row already in the
                  // selection drags the whole selection (DatabasePanel
                  // precedent, ADR 0045); the panel resolves it from
                  // the parent area's full effective signal list, since
                  // this axis may hold only part of it (per-unit /
                  // individual mode). Otherwise, drag just this row —
                  // and leave the selection exactly as it is, matching
                  // DatabasePanel: "the panel's visible selection is
                  // unchanged so the user can keep it".
                  if (isSelected) {
                    onDragSelection(e.dataTransfer);
                    return;
                  }
                  // Always emit the array form — the receiving panel
                  // parses both shapes, but the new shape is one less
                  // case to maintain downstream. Strip `color` /
                  // `hidden` so the payload matches the
                  // `DraggableSignalRef` contract. Stamp the source
                  // panel id so a same-panel drop is treated as a
                  // move (across-panel drops fall through to add).
                  setSignalDragData(
                    e,
                    [{
                      busId: s.busId,
                      messageId: s.messageId,
                      extended: s.extended,
                      signalName: s.signalName,
                      messageName: s.messageName,
                      unit: s.unit,
                      // Provenance travels: a math row dropped anywhere
                      // else has to arrive as the same computed series,
                      // not as a DBC identity nothing decodes.
                      ...(s.math ? { math: true as const } : {}),
                      ...(s.fileBacked ? { fileBacked: true as const } : {}),
                    }],
                    panelElementId,
                  );
                }}
                onDragOver={(e) => signalDragOver(e, true)}
                onDrop={(e) =>
                  signalDrop(e, {
                    beforeKey: key,
                    stopEvent: true,
                    panelElementId,
                    onDropSignal,
                    onDropPatterns: appendPatterns,
                  })
                }
              >
                <SignalSwatch
                  hidden={!!s.hidden}
                  color={seriesColor(s)}
                  onToggleHidden={() => onToggleHidden(s)}
                  onBeforePick={() => {
                    if (!isSelected) onSelectSignal(key, { mod: false, shift: false });
                  }}
                  onPickColor={onSetSelectionColor}
                />
                {/* The app's standard disclosure (ADR 0044), leading
                    the row as it does on a Database tree row — and so
                    deliberately far from the row's ✕ at the other end,
                    with the value readout between them: expanding a
                    definition and removing the series must not be
                    neighbouring targets (owner ruling). */}
                {math && !compact && (
                  <DisclosureToggle
                    className="plot-signal-mathdisc"
                    compact
                    tabIndex={-1}
                    expanded={mathOpen}
                    ariaLabel={`edit ${math.name || "(unnamed)"}`}
                    onToggle={(e) => {
                      e.stopPropagation();
                      e.preventDefault();
                      setExpandedMath((prev) => {
                        const next = new Set(prev);
                        if (!next.delete(math.id)) next.add(math.id);
                        return next;
                      });
                    }}
                  />
                )}
                {compact ? (
                  <span
                    className="plot-signal-name"
                    title={`${rowLabel} — drag to another plot area`}
                  >
                    <NameText
                      name={rowName}
                      title={`${rowLabel} — drag to another plot area`}
                    />
                  </span>
                ) : (
                  <>
                    <div className="plot-signal-text">
                      <span
                        className="plot-signal-name"
                        title={`${rowLabel} — drag to another plot area`}
                      >
                        <NameText
                          name={rowName}
                          title={`${rowLabel} — drag to another plot area`}
                        />
                      </span>
                      <span className="plot-signal-message name-row" title={messageLabelFor(s)}>
                        {/* A math series has no bus of its own, so its
                            chips are the buses feeding it — one each,
                            transitively, as the host resolved them
                            (ADR 0025). A DBC-backed row wears the one
                            bus it is bound to. */}
                        {(math ? math.busIds : s.busId ? [s.busId] : []).map((busId) => (
                          <ColorChip
                            key={busId}
                            color={busColorLookup.get(busId) ?? theme().busUnknown}
                            size="dot"
                            swatchClassName="plot-bus-swatch"
                          />
                        ))}
                        <span className="name-row-text">
                          <NameText name={messageLabelFor(s)} />
                        </span>
                      </span>
                    </div>
                    <div className="plot-signal-readout">
                      <span className="plot-signal-value" title={valueTitle}>
                        {formatValueFor(key, v)}
                      </span>
                      {/* The unit beside the value is the **convert**
                        * affordance (ADR 0026): a kind-locked picker,
                        * and the converted series' lane merges into the
                        * target unit's. Only meaningful for numeric
                        * readouts — an enum row already self-labels via
                        * `<label> (<raw>)`, and a unit there (often the
                        * empty string) reads as noise. A single-member
                        * table is not an enum (`isEnumValueTable`), so
                        * its signal keeps the chip. */}
                      {!isEnumValueTable(valueTables.get(key)) && (
                        <DisplayUnitChip
                          signal={s}
                          resolved={displayUnits.get(key)}
                          onPick={(unit) => onSetDisplayUnit(s, unit)}
                        />
                      )}
                      {showAbDelta && (
                        <small className="plot-signal-delta" title="Δ value (cursor A − cursor B)">
                          {/* A difference, not a reading — the plain float
                            * rule, as in the measurement strip. */}
                          Δ {fmtVal(deltaAbFor(key))}
                          {!isEnumValueTable(valueTables.get(key))
                            ? ` ${displayUnitOf(displayUnits, s)}`
                            : ""}
                        </small>
                      )}
                    </div>
                    {manualKeys.has(key) ? (
                      <button
                        className="plot-signal-remove"
                        title="remove this signal"
                        onClick={(e) => {
                          e.stopPropagation();
                          onRemoveSignal(key);
                        }}
                      >
                        <Icon name="x" />
                      </button>
                    ) : (
                      <span
                        className="plot-signal-pattern-badge"
                        title="added by a pattern — edit the area's patterns to remove, or drag/recolor to pin it as a manual pick"
                      >
                        ◇
                      </span>
                    )}
                    {showDiag && (() => {
                      const r = rangeFor(key);
                      const t = cacheTRangeFor(key);
                      if (r == null && t == null) return null;
                      return (
                        <small
                          className="plot-signal-range"
                          title="y-range: auto-normalisation latch (lo … hi). t-range: leftmost / rightmost cached sample's relative time (seconds). Useful for diagnosing a line that doesn't reach the canvas edges — if t doesn't span the visible x range, the cache is missing data there."
                        >
                          {r != null ? (
                            <>
                              y[{fmtVal(r.lo)} … {fmtVal(r.hi)}]
                            </>
                          ) : null}
                          {t != null ? (
                            <>
                              {" "}
                              t[{t.first.toFixed(2)} … {t.last.toFixed(2)}]
                            </>
                          ) : null}
                        </small>
                      );
                    })()}
                  </>
                )}
                {/* The shared editor, in place on the row that opened
                    it (owner ruling: never a dialog). Expanding a math
                    signal *is* editing it — there is no read-only
                    stage in front of it — and every field commits to
                    the registry as it is left, so nothing here holds a
                    draft that unmounting would lose. */}
                {mathOpen && math && (
                  <div
                    className="plot-signal-mathdetail"
                    // The editor is full of its own controls; a click
                    // inside it is not a click on the row, and must not
                    // repoint the area's primary series.
                    onClick={(e) => e.stopPropagation()}
                    onContextMenu={(e) => e.stopPropagation()}
                    draggable={false}
                    onDragStart={(e) => e.stopPropagation()}
                  >
                    <MathSignalEditor record={math} definitions={mathSignals} />
                  </div>
                )}
              </div>
            );
          })
        )}
      </div>
    </div>
  );
});
