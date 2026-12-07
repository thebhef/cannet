// @vitest-environment jsdom
//
// The canvas half of the extrapolation rendering (ADR 0026), driven
// against a recording 2D context.
//
// `PlotPanel.dom.test.tsx` mocks uPlot to a stub with no canvas at all,
// so everything the draw hook paints has always been out of its reach —
// the fill, the tiles, the dashes. That is fine for what it does pin
// (the data uPlot is handed), but it leaves the styling untested, and
// the styling is the whole of this feature: a stretch that is blanked
// out of the stroke and then not re-drawn has been *deleted*, not
// labelled. So the two draw functions are exercised directly here, with
// a recorder standing in for the context and a hand-rolled uPlot whose
// only real job is a linear `valToPos`.

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type uPlot from "uplot";

import {
  drawEnumTiles,
  drawEnumTileLabels,
  drawEventExtents,
  drawExtrapolatedSegments,
  drawEventLabelChips,
  drawHoverMarkers,
  drawHoverOverlay,
  drawTimeCursorChips,
  drawValueCursorChips,
  drawXAxisTimeLabel,
  eventChipGutterPx,
  routeCursorChipClick,
  plotTimeText,
  timeHoverTooltip,
  xTickLabelBoxes,
  xTickLabels,
  type TileLabel,
} from "./PlotArea";
import {
  calendarWindow,
  formatCalendarCell,
  formatCalendarTime,
  formatElapsed,
  fracDigitsForSpan,
} from "./format";
import { enumSegments, mergeSeries, sampleColumns, splitExtrapolatedRows } from "./plotData";
import { EXTRAPOLATION_STRIPE_PERIOD_PX } from "./plotEnumLanes";
import { applySampleMarkerFilter, showPointsToUplot } from "./plotPoints";
import { wrapMarkerLabel } from "./plotEvents";
import { THEMES, setActiveTheme, theme, type ThemeName } from "./theme";

// uPlot reads the device pixel ratio through a bare `matchMedia` when
// its module initialises, and vitest's jsdom environment does not put
// jsdom's own on `globalThis`. Hoisted above the imports because the
// call happens as `./PlotArea` pulls uPlot in.
vi.hoisted(() => {
  (globalThis as unknown as { matchMedia?: unknown }).matchMedia ??= () => ({
    addEventListener() {},
    removeEventListener() {},
    matches: false,
  });
});

/** The tile draw as a plot area performs it, in two passes: the tiles
 * go down in the `drawAxes` hook, before the series layer, and the
 * labels they hand back are painted in the `draw` hook, after it. The
 * assertions below read the combined ink, so they drive both. */
function drawTilesAndLabels(
  ctx: CanvasRenderingContext2D,
  u: uPlot,
  o: Parameters<typeof drawEnumTiles>[2],
): TileLabel[] {
  const labels = drawEnumTiles(ctx, u, o);
  drawEnumTileLabels(ctx, labels, o.ratio);
  return labels;
}

/** One recorded canvas operation. */
type Op = {
  op: string;
  args: unknown[];
  dash: number[];
  stroke: string;
  fill: string;
  lineWidth: number;
  /** The opacity the call was made under — the whole of what makes a
   * wash a wash rather than a fill. */
  alpha: number;
};

/** A 2D context that records the calls that put ink on the canvas,
 * carrying the style state each one was made under — a dash set and
 * then reset two calls later tells you nothing unless you know which
 * stroke it was in force for. */
function recorder() {
  const ops: Op[] = [];
  const state = {
    dash: [] as number[],
    strokeStyle: "",
    fillStyle: "",
    lineWidth: 1,
    font: "10px mono",
    shadowColor: "",
    shadowBlur: 0,
    globalAlpha: 1,
    textAlign: "left",
    textBaseline: "middle",
  };
  const saved: (typeof state)[] = [];
  // A call made at `globalAlpha` 0 is recorded as what it is: nothing. A
  // source-over composite at alpha 0 leaves every pixel exactly as it
  // was, so a draw made under it is indistinguishable — in a screenshot
  // and here — from one that never happened. That is what lets the
  // label box take a single unconditional draw path across themes.
  const inked = () => state.globalAlpha !== 0;
  const push = (op: string, ...args: unknown[]) => {
    if (!inked()) return;
    ops.push({
      op,
      args,
      dash: [...state.dash],
      stroke: state.strokeStyle,
      fill: state.fillStyle,
      lineWidth: state.lineWidth,
      alpha: state.globalAlpha,
    });
  };
  const ctx = {
    get lineWidth() {
      return state.lineWidth;
    },
    set lineWidth(v: number) {
      state.lineWidth = v;
    },
    get strokeStyle() {
      return state.strokeStyle;
    },
    set strokeStyle(v: string) {
      state.strokeStyle = v;
    },
    get fillStyle() {
      return state.fillStyle;
    },
    set fillStyle(v: string) {
      state.fillStyle = v;
    },
    get shadowColor() {
      return state.shadowColor;
    },
    set shadowColor(v: string) {
      state.shadowColor = v;
    },
    get shadowBlur() {
      return state.shadowBlur;
    },
    set shadowBlur(v: number) {
      state.shadowBlur = v;
    },
    get globalAlpha() {
      return state.globalAlpha;
    },
    set globalAlpha(v: number) {
      state.globalAlpha = v;
    },
    font: state.font,
    textAlign: state.textAlign,
    textBaseline: state.textBaseline,
    setLineDash: (d: number[]) => {
      state.dash = [...d];
    },
    save: () => saved.push({ ...state }),
    restore: () => {
      const s = saved.pop();
      if (s) Object.assign(state, s);
    },
    beginPath: () => push("beginPath"),
    arc: (...a: number[]) => push("arc", ...a),
    fill: () => push("fill"),
    moveTo: (x: number, y: number) => push("moveTo", x, y),
    lineTo: (x: number, y: number) => push("lineTo", x, y),
    rect: (...a: number[]) => push("rect", ...a),
    clip: () => push("clip"),
    stroke: () => push("stroke"),
    fillRect: (...a: number[]) => push("fillRect", ...a),
    strokeRect: (...a: number[]) => push("strokeRect", ...a),
    fillText: (t: string, x: number, y: number) => {
      if (!inked()) return;
      ops.push({
        op: "fillText",
        args: [t, x, y],
        dash: [...state.dash],
        stroke: state.strokeStyle,
        lineWidth: state.lineWidth,
        alpha: state.globalAlpha,
        // Recorded specially: a shadow pass is the same `fillText` with
        // a shadow set, so the shadow is the only thing telling the
        // passes apart from the final one.
        fill: state.shadowColor ? `shadow:${state.shadowColor}` : state.fillStyle,
      });
    },
    measureText: (t: string) => ({ width: 6 * t.length }),
  };
  return { ctx: ctx as unknown as CanvasRenderingContext2D, ops, state };
}

/** A uPlot stand-in with a linear `valToPos` (1 unit = 10 px in x,
 * y inverted over a 100 px box) so pixel assertions read as times. */
function fakeU(
  data: (number | (number | null)[])[],
  series: { show?: boolean; width?: number }[],
): uPlot {
  return {
    data,
    series: [{}, ...series],
    scales: { x: { min: -Infinity, max: Infinity } },
    valToPos: (v: number, axis: string) => (axis === "x" ? v * 10 : 100 - v),
  } as unknown as uPlot;
}

describe("drawExtrapolatedSegments", () => {
  it("re-strokes a blanked stretch dashed, in the series' own color and width", () => {
    // The stretch was blanked out of the row so uPlot's stroke stopped
    // at the data; this puts it back. Same color and width as the solid
    // half — the dash is the only difference, because the claim is
    // "this is the same series, drawn without data", not "this is
    // something else".
    const { ctx, ops } = recorder();
    const u = fakeU([[0, 1, 2, 3], [5, 6, null, null]], [{ width: 2 }]);
    drawExtrapolatedSegments(ctx, u, {
      segments: [[{ i0: 1, i1: 3 }]],
      signals: [{}],
      color: () => "#abcdef",
      ratio: 1,
    });
    const strokes = ops.filter((o) => o.op === "stroke");
    expect(strokes).toHaveLength(1);
    expect(strokes[0].dash).toEqual([6, 4]);
    expect(strokes[0].stroke).toBe("#abcdef");
    const move = ops.find((o) => o.op === "moveTo");
    const line = ops.find((o) => o.op === "lineTo");
    // From the last sample (x = 1 → 10 px, y = 6 → 94) out to the last
    // column (x = 3 → 30 px), **flat**: the far column carries no value,
    // which is what a past-the-end tail looks like.
    expect(move?.args).toEqual([10, 94]);
    expect(line?.args).toEqual([30, 94]);
  });

  it("scales the dash with the canvas pixel ratio", () => {
    // A hi-dpi canvas is drawn in device pixels, so a literal [6, 4]
    // would come out half-length on a 2× display.
    const { ctx, ops } = recorder();
    drawExtrapolatedSegments(ctx, fakeU([[0, 1], [5, null]], [{}]), {
      segments: [[{ i0: 0, i1: 1 }]],
      signals: [{}],
      color: () => "#fff",
      ratio: 2,
    });
    expect(ops.find((o) => o.op === "stroke")?.dash).toEqual([12, 8]);
  });

  it("draws nothing for a hidden series", () => {
    const { ctx, ops } = recorder();
    drawExtrapolatedSegments(ctx, fakeU([[0, 1], [5, null]], [{}]), {
      segments: [[{ i0: 0, i1: 1 }]],
      signals: [{ hidden: true }],
      color: () => "#fff",
      ratio: 1,
    });
    expect(ops.filter((o) => o.op === "stroke")).toHaveLength(0);
  });

  it("holds a tail at its last value rather than falling to zero", () => {
    // `??`, not `||`: a series holding 0 has a value, and treating it as
    // absent would draw the tail from 0 down to the axis floor.
    const { ctx, ops } = recorder();
    drawExtrapolatedSegments(ctx, fakeU([[0, 1], [0, null]], [{}]), {
      segments: [[{ i0: 0, i1: 1 }]],
      signals: [{}],
      color: () => "#fff",
      ratio: 1,
    });
    expect(ops.find((o) => o.op === "moveTo")?.args).toEqual([0, 100]);
    expect(ops.find((o) => o.op === "lineTo")?.args).toEqual([10, 100]);
  });
});

describe("drawEnumTiles extrapolation hatching", () => {
  const TABLE = [
    { raw: 0, label: "Idle" },
    { raw: 1, label: "Run" },
  ];

  function tileOpts(over: Record<string, unknown> = {}) {
    return {
      seriesIdx: 1,
      table: TABLE,
      target: null,
      resolveColor: vi.fn(),
      bandTop: 40,
      bandBot: 60,
      accent: "#ff0000",
      left: 0,
      width: 1000,
      ratio: 1,
      ...over,
    };
  }

  it("keeps the stale tile and hatches it instead of deleting it", () => {
    // A lane's held state is information whether or not the signal is
    // still arriving. Blanking the row the way a line's is would end the
    // run at the `null` and take the tile with it.
    const { ctx, ops } = recorder();
    const u = fakeU([[0, 10], [0, 0]], [{}]);
    drawTilesAndLabels(ctx, u, tileOpts({ extrapolated: [[4, 10] as const] }));
    // The tile itself still drew, full width.
    const fills = ops.filter((o) => o.op === "fillRect");
    expect(fills).toHaveLength(1);
    expect(fills[0].args).toEqual([0, 40, 100, 20]);
    // And the hatching landed, in the app background color.
    const hatch = ops.filter((o) => o.op === "stroke");
    expect(hatch).toHaveLength(1);
    expect(hatch[0].stroke).toBe(theme().background);
  });

  it("clips the hatching to the stale sub-stretch of a partly-stale tile", () => {
    const { ctx, ops } = recorder();
    const u = fakeU([[0, 10], [0, 0]], [{}]);
    drawTilesAndLabels(ctx, u, tileOpts({ extrapolated: [[4, 10] as const] }));
    // One clip rect, covering x = 4..10 (40..100 px) and the band —
    // not the whole tile, which starts at 0.
    const rects = ops.filter((o) => o.op === "rect");
    const clipRect = rects[rects.length - 1];
    expect(clipRect?.args).toEqual([40, 40, 60, 20]);
  });

  it("hatches at the ruling's period with exactly even bands", () => {
    const { ctx, ops } = recorder();
    const u = fakeU([[0, 10], [0, 0]], [{}]);
    drawTilesAndLabels(ctx, u, tileOpts({ extrapolated: [[0, 10] as const] }));
    const moves = ops.filter((o) => o.op === "moveTo");
    expect(moves.length).toBeGreaterThan(1);
    const starts = moves.map((o) => o.args[0] as number);
    expect(starts[1] - starts[0]).toBeCloseTo(EXTRAPOLATION_STRIPE_PERIOD_PX, 9);
    // Read off the stroke itself: the hatch block restores the context
    // afterwards, so the width is only observable while it is in force.
    const hatch = ops.find((o) => o.op === "stroke");
    expect(hatch?.lineWidth).toBeCloseTo(EXTRAPOLATION_STRIPE_PERIOD_PX / (2 * Math.SQRT2), 9);
  });

  it("draws no hatching on a tile the host did not flag", () => {
    const { ctx, ops } = recorder();
    const u = fakeU([[0, 10], [0, 0]], [{}]);
    drawTilesAndLabels(ctx, u, tileOpts({ extrapolated: [] }));
    expect(ops.filter((o) => o.op === "stroke")).toHaveLength(0);
    expect(ops.filter((o) => o.op === "fillRect")).toHaveLength(1);
  });

  it("halos a label that sits over hatching, and only then", () => {
    // The stripes are drawn in the background color and cut straight
    // through the glyphs, so a label over them needs a halo of the same
    // color. A label over a data-backed tile has nothing to be rescued
    // from and gets none.
    const striped = recorder();
    drawTilesAndLabels(
      striped.ctx,
      fakeU([[0, 10], [0, 0]], [{}]),
      tileOpts({ extrapolated: [[0, 10] as const] }),
    );
    const clean = recorder();
    drawTilesAndLabels(clean.ctx, fakeU([[0, 10], [0, 0]], [{}]), tileOpts({ extrapolated: [] }));

    const shadowPasses = (ops: Op[]) =>
      ops.filter((o) => o.op === "fillText" && String(o.fill).startsWith("shadow:")).length;
    const plainPasses = (ops: Op[]) =>
      ops.filter((o) => o.op === "fillText" && !String(o.fill).startsWith("shadow:")).length;

    expect(shadowPasses(clean.ops)).toBe(0);
    expect(plainPasses(clean.ops)).toBe(1);
    expect(shadowPasses(striped.ops)).toBe(theme().laneLabelShadowPasses);
    // The visible glyph is still drawn once on top, in the accent color.
    expect(plainPasses(striped.ops)).toBe(1);
    const texts = striped.ops.filter((o) => o.op === "fillText");
    expect(texts[texts.length - 1].fill).toBe("#ff0000");
  });

  it("draws no markers of its own: the point layer is uPlot's", () => {
    // The lane used to turn uPlot's point layer off and mark its own
    // served samples over the tiles, because the tiles are 65-85 %
    // opaque and swallowed whatever uPlot drew under them. Two
    // mechanisms deciding where a marker goes is how a held column came
    // to be marked as if it were a reading, so the lane's pass is gone
    // and the tiles draw *before* the series layer instead (ADR 0026).
    // What is left here paints tiles and nothing else.
    const { ctx, ops } = recorder();
    const u = fakeU([[0, 1, 2, 3], [0, 0, 1, 1]], [{}]);
    drawEnumTiles(ctx, u, tileOpts());
    const rects = ops.filter((o) => o.op === "fillRect");
    // Two tiles (code 0 then code 1), each filling the band — and
    // nothing marker-sized.
    expect(rects).toHaveLength(2);
    expect(rects.every((o) => (o.args[3] as number) === 20)).toBe(true);
  });

  it("spends halo passes only where no solid box already carries the label", () => {
    // The halo exists to keep a label off the stripes. A theme that
    // draws a solid box behind the label has already put an opaque plate
    // between the two, so the passes would paint background over
    // background — and their blur would fringe out past the box's edge
    // onto the tile. Dark, which draws no box, keeps its passes exactly.
    //
    // Two things hold a boxed theme at zero: this draw guard, and the
    // theme's own count, which `theme.test.ts` pins at 0 wherever the box
    // is solid. So what this asserts is the drawn outcome, not which of
    // the two produced it; the guard is the rule for a theme that set
    // both.
    const passes = (name: ThemeName) => {
      const before = theme().name;
      setActiveTheme(name);
      const r = recorder();
      drawTilesAndLabels(
        r.ctx,
        fakeU([[0, 10], [0, 0]], [{}]),
        tileOpts({ extrapolated: [[0, 10] as const] }),
      );
      setActiveTheme(before);
      return r.ops.filter((o) => o.op === "fillText" && String(o.fill).startsWith("shadow:"))
        .length;
    };
    expect(passes("dark")).toBe(THEMES.dark.laneLabelShadowPasses);
    expect(passes("light")).toBe(0);
    expect(passes("lighthk")).toBe(0);
  });
});

describe("a held state at the width the categorical serve was introduced against", () => {
  // The V2 scenario: a 100 Hz enum cycling 0..=5 over a 301.3 s window
  // at a 2248-point budget, so one served bucket is one canvas pixel
  // column (134 ms). The serve keeps each bucket's first and last sample
  // beside its extremes, so a run held across a bucket boundary arrives
  // as consecutive equal served values — and a tile is a run of
  // consecutive equal served values, so it arrives as *one tile*, not as
  // a stripe of the bucket extremes either side of it.
  const SPAN = 301.3;
  const COLUMNS = 2248;
  const COLUMN = SPAN / COLUMNS;
  const PX_PER_SECOND = COLUMNS / SPAN;
  const HELD = 3;

  /** The served window: two points per column, cycling, with `held`
   * seconds of code 3 in the middle. */
  function serve(held: number): { ts: number[]; vs: number[]; from: number; to: number } {
    const from = SPAN / 2;
    const to = from + held;
    const ts: number[] = [];
    const vs: number[] = [];
    for (let c = 0; c < COLUMNS; c++) {
      for (const half of [0.25, 0.75]) {
        const t = (c + half) * COLUMN;
        ts.push(t);
        vs.push(t >= from && t < to ? HELD : (c + (half > 0.5 ? 1 : 0)) % 2 === 0 ? 0 : 5);
      }
    }
    return { ts, vs, from, to };
  }

  const atCanvasWidth = (ts: number[], vs: number[]): uPlot =>
    ({
      data: [ts, vs],
      series: [{}, {}],
      scales: { x: { min: -Infinity, max: Infinity } },
      valToPos: (v: number, axis: string) => (axis === "x" ? v * PX_PER_SECOND : 100 - v),
    }) as unknown as uPlot;

  it("draws one tile, spanning the run", () => {
    // 3.21 columns — the width a plain min/max serve used to lose
    // outright, so there was no tile to draw at all.
    const { ts, vs, from, to } = serve(3.21 * COLUMN);
    const { ctx, ops } = recorder();
    drawEnumTiles(ctx, atCanvasWidth(ts, vs), {
      seriesIdx: 1,
      table: [{ raw: HELD, label: "Armed" }],
      target: null,
      resolveColor: vi.fn(),
      bandTop: 40,
      bandBot: 60,
      accent: "#ff0000",
      left: 0,
      width: COLUMNS,
      ratio: 1,
    });
    // The tiles are the runs of equal consecutive served values, and
    // the held code is exactly one of them.
    const segments = enumSegments(ts, vs);
    const held = segments.filter((s) => s.v === HELD);
    expect(held).toHaveLength(1);
    expect(held[0].t0).toBeGreaterThanOrEqual(from);
    expect(held[0].tEnd).toBeLessThanOrEqual(to + COLUMN);
    expect(held[0].tEnd - held[0].t0).toBeGreaterThan(2 * COLUMN);
    // …and one tile is drawn per segment, the held one at the run's own
    // pixel extent rather than at a bucket's.
    const fills = ops.filter((o) => o.op === "fillRect");
    // One per segment that has width; the final segment ends at its own
    // last sample, so it has none until the next fetch extends it.
    expect(fills).toHaveLength(segments.filter((s) => s.tEnd > s.t0).length);
    const tile = fills.find(
      (o) => Math.abs((o.args[0] as number) - held[0].t0 * PX_PER_SECOND) < 1e-6,
    );
    expect(tile).toBeDefined();
    expect(tile!.args[2] as number).toBeCloseTo((held[0].tEnd - held[0].t0) * PX_PER_SECOND, 6);
  });
});

describe("a run narrower than a device pixel", () => {
  // A served code can hold for a sliver of a pixel: a run narrower than
  // a served column may lose its code in the serve, but the serve still
  // changes value in that column (ADR 0026), and that change has to show.
  // A sub-pixel fill antialiases to nothing, so the run draws as a tick
  // one CSS pixel wide, the full band tall, in the tile's accent (its
  // code's colour when a colormap tints it) — on the single-enum ribbon (codes plotted as they are)
  // and on an enum lane (lane positions plotted, raw codes passed).
  const TABLE = [
    { raw: 0, label: "Idle" },
    { raw: 3, label: "Fault" },
  ];
  // 10 px per second: the code-3 run holds 0.02 s, a fifth of a pixel.
  const TS = [0, 1, 1.02, 3];
  const CODES = [0, 3, 0, 0];

  function tickOf(ops: Op[], ratio: number) {
    return ops.find(
      (o) =>
        o.op === "fillRect" &&
        Math.abs((o.args[0] as number) - 10) < 1e-6 &&
        (o.args[2] as number) >= ratio &&
        o.fill === "#ff0000",
    );
  }

  for (const ratio of [1, 2]) {
    const opts = {
      seriesIdx: 1,
      table: TABLE,
      target: null,
      resolveColor: vi.fn(),
      bandTop: 40,
      bandBot: 60,
      accent: "#ff0000",
      left: 0,
      width: 1000,
      ratio,
    };

    it(`marks it on the single-enum ribbon at ratio ${ratio}`, () => {
      const { ctx, ops } = recorder();
      drawEnumTiles(ctx, fakeU([TS, CODES], [{}]), opts);
      const tick = tickOf(ops, ratio);
      expect(tick).toBeDefined();
      expect(tick!.args[1]).toBe(40);
      expect(tick!.args[3]).toBe(20);
    });

    it(`marks it on an enum lane at ratio ${ratio}`, () => {
      const { ctx, ops } = recorder();
      // The lane plots normalised positions; the codes come in `rawValues`.
      const lanePositions = [0.2, 0.8, 0.2, 0.2];
      drawEnumTiles(ctx, fakeU([TS, lanePositions], [{}]), { ...opts, rawValues: CODES });
      expect(tickOf(ops, ratio)).toBeDefined();
    });
  }
});

describe("enum tile label legibility", () => {
  // The owner's report off the light-theme sign-off frame: "light mode
  // legibility is quite poor basically everywhere in the capture. Dark
  // mode legibility is good." The ink was the accent and the fill is a
  // tint of that same accent, so on a light theme the label was drawn in
  // a color a hair off the plate it sits on (1.03-1.80:1 on the
  // fixture's own colormaps). `laneLabelInk` measures instead.

  const TABLE = [{ raw: 1, label: "Running" }];

  /** Draw one tinted tile under `name` and hand back the recorded ops.
   * The tint reaches the tile the way the fixture's colormaps do — the
   * accent *is* the tint, which is the whole of the defect. */
  function tintedTile(name: ThemeName, tint: string, extrapolated: (readonly [number, number])[]) {
    const before = theme().name;
    setActiveTheme(name);
    const r = recorder();
    drawTilesAndLabels(r.ctx, fakeU([[0, 10], [1, 1]], [{}]), {
      seriesIdx: 1,
      table: TABLE,
      target: { messageId: 513, extended: false, signalName: "StoppedMode", busId: null },
      resolveColor: () => tint,
      bandTop: 40,
      bandBot: 60,
      accent: tint,
      left: 0,
      width: 1000,
      ratio: 1,
      extrapolated,
    });
    setActiveTheme(before);
    return r.ops;
  }

  /** The color the visible glyph (the last, un-shadowed pass) was in. */
  const inkOf = (ops: Op[]) => {
    const texts = ops.filter((o) => o.op === "fillText");
    return String(texts[texts.length - 1].fill);
  };
  /** The color the halo passes were in. */
  const haloOf = (ops: Op[]) => {
    const shadows = ops.filter((o) => o.op === "fillText" && String(o.fill).startsWith("shadow:"));
    return [...new Set(shadows.map((o) => String(o.fill).slice("shadow:".length)))];
  };

  it("light: keeps the accent the box rescues, and replaces the pale tints", () => {
    // The label box is what the ink is now measured against, so the
    // accent survives on the tints that read against a near-white plate
    // — the tile's color is the signal's identity — and the two pale
    // ones (amber 2.15:1, green 2.28:1 on `light`) fall back exactly as
    // the shipped rule already made them.
    for (const tint of ["#6b7280", "#3b82f6", "#ef4444"]) {
      expect(inkOf(tintedTile("light", tint, [])), tint).toBe(tint);
      expect(inkOf(tintedTile("lighthk", tint, [])), tint).toBe(tint);
    }
    for (const tint of ["#f59e0b", "#22c55e"]) {
      expect(inkOf(tintedTile("light", tint, [])), tint).toBe("#000000");
      expect(inkOf(tintedTile("lighthk", tint, [])), tint).toBe("#000000");
    }
  });

  it("dark: draws exactly what it drew before", () => {
    // The pin. The owner reads the dark theme fine, so every one of the
    // fixture's tints must still label in its own accent.
    for (const tint of ["#6b7280", "#f59e0b", "#22c55e", "#3b82f6", "#ef4444"]) {
      expect(inkOf(tintedTile("dark", tint, [])), tint).toBe(tint);
    }
  });

  it("keeps the tile's border in the accent whichever ink the label takes", () => {
    // The border is read against the plot background *outside* the tile,
    // where the accent has all the contrast it needs — and it is what
    // carries the signal's identity once the label has stopped.
    const ops = tintedTile("light", "#22c55e", []);
    const border = ops.find((o) => o.op === "strokeRect");
    expect(border?.stroke).toBe("#22c55e");
  });

  it("halos in the background wherever the background reads against the ink", () => {
    // The stripes are painted in the background, so a background halo is
    // what stops them cutting the glyphs — and it is what the dark theme
    // already had. (Which color the halo takes when the ink lands on the
    // background's own side is `laneLabelInk`'s, and measured there: no
    // shipping theme both draws no box and inks that way.)
    const dark = tintedTile("dark", "#3b82f6", [[0, 10]]);
    expect(haloOf(dark)).toEqual([THEMES.dark.background]);
  });
});

describe("the lane label's background box", () => {
  // The owner's call off the phase-9 frames: "having a background box
  // around the text would be better. Dark doesn't need it but I think
  // having it for light...". One draw path, a per-theme opacity — so
  // dark's box is the same call at alpha 0, which paints nothing.

  const TABLE = [{ raw: 1, label: "Running" }];

  /** Draw one untinted tile under `name` and hand back the recorded ops.
   * `seg` is the tile's own extent and `vis` the plot box's, in the fake
   * uPlot's 1 unit = 10 px world. */
  function tile(
    name: ThemeName,
    seg: [number, number] = [0, 10],
    vis: { left: number; width: number } = { left: 0, width: 1000 },
  ) {
    const before = theme().name;
    setActiveTheme(name);
    const r = recorder();
    drawTilesAndLabels(r.ctx, fakeU([seg, [1, 1]], [{}]), {
      seriesIdx: 1,
      table: TABLE,
      target: null,
      resolveColor: vi.fn(),
      bandTop: 40,
      bandBot: 60,
      accent: "#3b82f6",
      ratio: 1,
      ...vis,
    });
    setActiveTheme(before);
    return r.ops;
  }

  /** The box: a `fillRect` in the theme's chip fill. The tile's own fill
   * is `laneFillDefault`, so the two never collide. */
  const boxes = (ops: Op[], name: ThemeName) =>
    ops.filter((o) => o.op === "fillRect" && o.fill === THEMES[name].canvasChipFill);

  it("light: backs the label with a solid box in the chip fill", () => {
    const ops = tile("light");
    // `Running` measures 42 px in the stand-in, centred in a 100 px tile
    // at x = 29; the box is that plus the label's own 4 px padding
    // either side, 13 px tall on the band's centre line — the geometry
    // the canvas chips (cursor labels, Δ readouts) already use.
    expect(boxes(ops, "light").map((o) => o.args)).toEqual([[25, 43.5, 50, 13]]);
    // Under the glyph, not over it.
    const box = boxes(ops, "light")[0];
    const text = ops.find((o) => o.op === "fillText");
    expect(ops.indexOf(box)).toBeLessThan(ops.indexOf(text!));
  });

  it("dark: paints no box at all", () => {
    // The pin, at the draw tier: the theme the owner reads fine is left
    // holding exactly the calls it held before — one fill for the tile
    // and one for nothing else.
    const ops = tile("dark");
    expect(boxes(ops, "dark")).toEqual([]);
    expect(ops.filter((o) => o.op === "fillRect")).toHaveLength(1);
    expect(ops.filter((o) => o.op === "fillText")).toHaveLength(1);
  });

  it("keeps the box inside the tile's visible part, like the label itself", () => {
    // A tile running off both edges of a narrow plot box: the label
    // centres on what is visible (`tileLabelX`), and the box follows it
    // rather than the tile's own midpoint, which is 90 px to the left.
    const ops = tile("light", [-10, 10], { left: 20, width: 60 });
    const [x, , w] = boxes(ops, "light")[0].args as number[];
    expect(x).toBeGreaterThanOrEqual(20);
    expect(x + w).toBeLessThanOrEqual(80);
  });

  it("boxes the ellipsized label on a tile too narrow for the whole one", () => {
    // This assertion used to read "draws no box on a tile too narrow to
    // label", because the label itself was dropped there. It is turned
    // around deliberately: a narrow tile now carries as much of its
    // label as fits (`fitTileLabel`), so it gets a plate like any other.
    const ops = tile("light", [0, 3]);
    expect(ops.filter((o) => o.op === "fillText").map((o) => o.args[0])).toEqual(["Ru…"]);
    expect(boxes(ops, "light")).toHaveLength(1);
  });

  it("draws no box on a tile too narrow for even one character", () => {
    // A box with no text in it would be a blank plate over the tile's
    // own color (ADR 0026).
    const ops = tile("light", [0, 1]);
    expect(ops.filter((o) => o.op === "fillText")).toEqual([]);
    expect(boxes(ops, "light")).toEqual([]);
  });
});

describe("point markers", () => {
  // uPlot's own point layer draws the indices its `points.filter`
  // returns, so which columns a series marks is decided there rather
  // than in a draw hook. The filter is installed on the constructed
  // instance (`applySampleMarkerFilter`), which is what this drives —
  // for an enum lane exactly as for a line, since the lane no longer
  // has a marker pass of its own (ADR 0026).

  function ticks(period: number, until: number, from = 0): number[] {
    const out: number[] = [];
    for (let i = 0; from + i * period <= until + 1e-9; i++) {
      out.push(Number((from + i * period).toFixed(6)));
    }
    return out;
  }

  const ramp = (t: number[]) => ({ t, v: t.map((x) => 50 + x) });

  /** Merge, blank the extrapolated stretches out (as the resample
   * does), install the filter, and return what it hands uPlot for
   * series `k` — plus the row uPlot would be drawing markers on. */
  function markedColumns(series: Parameters<typeof mergeSeries>[0], k: number) {
    const merged = mergeSeries(series);
    const xs = merged[0] as number[];
    const rows = merged.slice(1) as (number | null)[][];
    splitExtrapolatedRows(xs, rows, series);
    const cols = sampleColumns(xs, series);
    const u = fakeU([xs, ...rows], series.map(() => ({})));
    const points = series.map(() => ({}) as { filter?: uPlot.Series.Points["filter"] });
    applySampleMarkerFilter(
      [{}, ...points.map((p) => ({ points: p }))],
      (seriesIdx) => cols[seriesIdx - 1] ?? [],
    );
    const filter = points[k].filter;
    const idxs = typeof filter === "function" ? filter(u, k + 1, true, null) : filter;
    return { xs, row: rows[k], idxs, filter };
  }

  it("marks a one-sample series once, at its sample, and nowhere along its wings", () => {
    // The fixture's `OneShotLevel`: one frame at 10 s, drawn as a
    // horizontal line across the whole window (ADR 0026). The defect
    // this pins: every column that line runs through carried a value, so
    // the point layer drew a marker on each — a chain of dots claiming
    // 400 readings where there was one.
    const oneShot = {
      t: [10],
      v: [12],
      extrapolated: [[0, 10] as const, [10, 20] as const],
    };
    const { xs, row, idxs } = markedColumns([ramp(ticks(0.05, 20)), oneShot], 1);
    expect(idxs).toHaveLength(1);
    expect(xs[(idxs as number[])[0]]).toBe(10);
    // The row is not the source and could not be: even after the wings
    // are blanked out of the solid stroke it still carries a value at a
    // column that is nobody's sample (the wing's far end, which is where
    // the dash starts).
    expect(row.filter((v) => v != null).length).toBeGreaterThan(1);
  });

  it("marks no column inside a stalled stretch, and both readings that bound it", () => {
    // The fixture's `StalledLevel`: 100 ms, silent from 6 s to 13 s, on
    // an axis a 50 ms series fills with columns. Held values across the
    // stall are not readings; the samples at its ends are.
    const stalled = {
      t: [...ticks(0.1, 6), ...ticks(0.1, 20, 13)],
      v: [] as number[],
      extrapolated: [[6, 13] as const],
    };
    stalled.v = stalled.t.map((x) => 30 + x);
    const { xs, idxs } = markedColumns([ramp(ticks(0.05, 20)), stalled], 1);
    const times = (idxs as number[]).map((i) => xs[i]);
    expect(times.filter((t) => t > 6 && t < 13)).toEqual([]);
    expect(times).toEqual(stalled.t);
  });

  it("keeps every marker of a series that really is dense", () => {
    // The control. Nothing here is extrapolated and every column of this
    // series' own is a reading, so the honest answer is the one the plot
    // already drew.
    const dense = ramp(ticks(0.05, 20));
    const sparse = ramp(ticks(1, 20));
    const { xs, idxs } = markedColumns([dense, sparse], 0);
    expect((idxs as number[]).map((i) => xs[i])).toEqual(dense.t);
  });

  it("keeps every marker off the cells the extrapolation blanking takes", () => {
    // uPlot draws a marker only where the row carries a value, so a
    // marker on a cell `splitExtrapolatedRows` blanked is a marker that
    // silently vanishes. It cannot happen by construction — a stretch is
    // extrapolation *because* the series has no sample in it, and the
    // blanking runs strictly between the columns that bound it — and
    // this is the guard that says so, over all three ruled shapes at
    // once: a stall, a dashed tail, and a one-sample hline's two wings.
    const stalled = {
      t: [...ticks(0.1, 6), ...ticks(0.1, 20, 13)],
      v: [] as number[],
      extrapolated: [[6, 13] as const],
    };
    stalled.v = stalled.t.map((x) => 30 + x);
    const stoppedTail = { ...ramp(ticks(0.1, 8)), extrapolated: [[8, 20] as const] };
    const oneShot = { t: [10], v: [12], extrapolated: [[0, 10] as const, [10, 20] as const] };
    const series = [ramp(ticks(0.05, 20)), stalled, stoppedTail, oneShot];
    for (let k = 0; k < series.length; k++) {
      const { row, idxs } = markedColumns(series, k);
      expect((idxs as number[]).filter((i) => row[i] == null)).toEqual([]);
      expect((idxs as number[]).length).toBe(series[k].t.length);
    }
  });

  it("marks every served sample of a long series, uncapped", () => {
    // `Points: On` used to thin to a flat 500 markers on an even
    // stride, which aliases onto one leg of a min/max envelope — a run
    // of dots hugging one side of a line oscillating through both,
    // which is what read as extrapolation. Well past that count here:
    // 2001 samples, 2001 markers.
    const long = ramp(ticks(0.01, 20));
    expect(long.t.length).toBeGreaterThan(2000);
    const { xs, idxs } = markedColumns([long], 0);
    expect((idxs as number[]).map((i) => xs[i])).toEqual(long.t);
  });

  it("marks a lane's own samples, not the columns a dense sibling contributes", () => {
    // The lanes axis is the hard case for the *axis*-wide merge: a 5 Hz
    // lane beside a 2 Hz one shares its columns, so a marker chosen off
    // the merged grid lands right across the stretch where this lane has
    // stopped arriving. The fixture's `StoppedMode` (500 ms, silent
    // after 6 s) beside `DenseMode` (200 ms, the whole capture) — served
    // and filtered through the same path a line takes.
    const stopped = {
      t: ticks(0.5, 6),
      v: ticks(0.5, 6).map(() => 1),
      extrapolated: [[6, 20] as const],
    };
    const dense = { t: ticks(0.2, 20), v: ticks(0.2, 20).map(() => 2) };
    const { xs, idxs } = markedColumns([stopped, dense], 0);
    expect((idxs as number[]).map((i) => xs[i])).toEqual(stopped.t);
  });

  it("returns nothing at all when uPlot's own rule said not to draw", () => {
    // `drawSeries` draws points when `show || idxs`, so an index list
    // returned while `show` is false resurrects the markers the panel's
    // `off` mode — or uPlot's density rule under `auto` — just turned
    // down. The filter narrows what is drawn; it never decides that
    // something is.
    const { filter } = markedColumns([ramp(ticks(1, 20))], 0);
    const u = fakeU([[0, 1], [1, 2]], [{}]);
    expect(typeof filter === "function" ? filter(u, 1, false, null) : null).toBeNull();
  });
});

describe("hover markers", () => {
  // The x these are drawn at is the *panel's*, not this area's: it is
  // folded from whichever area the pointer is in and handed to every
  // area, the same value the crosshair is drawn at. So every case here
  // drives the function the way a **non-hovered** area is driven — a
  // hover x and no pointer of its own — which is the cross-area claim
  // at this tier. (The panel tier pins that the value really does reach
  // the other areas.)

  function ticks(period: number, until: number, from = 0): number[] {
    const out: number[] = [];
    for (let i = 0; from + i * period <= until + 1e-9; i++) {
      out.push(Number((from + i * period).toFixed(6)));
    }
    return out;
  }

  const ramp = (t: number[]) => ({ t, v: t.map((x) => 50 + x) });

  /** Draw what an area holding `series` would draw at `hoverX`.
   * `blank` is what a line axis does to its rows (the extrapolated
   * stretches are cut out of the solid stroke) and what a tile axis
   * deliberately does not — a lane keeps its row whole. */
  function hovered(
    series: Parameters<typeof mergeSeries>[0],
    hoverX: number | null,
    o?: { blank?: boolean; signals?: { hidden?: boolean }[]; left?: number; width?: number },
  ) {
    const merged = mergeSeries(series);
    const xs = merged[0] as number[];
    const rows = merged.slice(1) as (number | null)[][];
    if (o?.blank !== false) splitExtrapolatedRows(xs, rows, series);
    const u = fakeU([xs, ...rows], series.map(() => ({})));
    const { ctx, ops } = recorder();
    drawHoverMarkers(ctx, u, {
      hoverX,
      signals: o?.signals ?? series.map(() => ({})),
      sampleColumns: sampleColumns(xs, series),
      color: (i) => ["#aa0000", "#00bb00"][i] ?? "#ffffff",
      ratio: 1,
      left: o?.left ?? 0,
      width: o?.width ?? 1000,
    });
    const marks = ops
      .filter((op) => op.op === "arc")
      .map((op) => ({
        t: Number((((op.args[0] as number) / 10)).toFixed(6)),
        y: op.args[1] as number,
        r: op.args[2] as number,
        fill: op.fill,
      }));
    return { xs, ops, marks };
  }

  it("marks each series' own nearest sample, in an area the pointer is not in", () => {
    // Two cadences that do not share a column near the pointer, so
    // "each series' own" is falsifiable: a single shared answer would
    // put both markers at the same x.
    const a = ramp(ticks(0.5, 10));
    const b = ramp(ticks(1, 10, 0.4));
    const { marks } = hovered([a, b], 3.2);
    expect(marks.map((m) => m.t)).toEqual([3, 3.4]);
    expect(marks.map((m) => m.fill)).toEqual(["#aa0000", "#00bb00"]);
    // Drawn as a disc, wider than the 3 px square a sample marker is.
    expect(marks.every((m) => m.r === 3)).toBe(true);
  });

  it("keeps a stopped series' marker on its last reading rather than under the pointer", () => {
    // The honesty rule, at the hover seam: the merged row carries a
    // held value at the pointer's column — that is what the per-series
    // hover point this replaces snapped to — but the series has no
    // reading there. Its last one is at 6 s and that is where the
    // marker stays, beside the dashed stretch that says why.
    const stopped = { ...ramp(ticks(0.5, 6)), extrapolated: [[6, 20] as const] };
    const dense = ramp(ticks(0.2, 20));
    const { marks } = hovered([stopped, dense], 12);
    expect(marks.map((m) => m.t)).toEqual([6, 12]);
  });

  it("marks a lane the same way, over a row that was deliberately kept whole", () => {
    // A tile axis never blanks its row (a lane's held state is
    // information), so every column of a stale lane carries a value and
    // the merged grid alone would have marked the pointer's. The
    // sample columns are what stops it — the same seam, the same
    // answer, on the renderer that had no hover marker at all.
    const stale = { t: ticks(0.5, 6), v: ticks(0.5, 6).map(() => 1), extrapolated: [[6, 20] as const] };
    const dense = { t: ticks(0.2, 20), v: ticks(0.2, 20).map(() => 2) };
    const { marks } = hovered([stale, dense], 12, { blank: false });
    expect(marks.map((m) => m.t)).toEqual([6, 12]);
    // On the lane's own plotted position (y = 1 → 99 px in the stand-in),
    // not on the pointer's column and not on the tile band.
    expect(marks[0].y).toBe(99);
    expect(marks[1].y).toBe(98);
  });

  it("marks nothing inside a stall, and the reading on whichever side is nearer", () => {
    const stalled = {
      t: [...ticks(0.2, 7), ...ticks(0.2, 20, 15)],
      v: [] as number[],
      extrapolated: [[7, 15] as const],
    };
    stalled.v = stalled.t.map((x) => 30 + x);
    const dense = ramp(ticks(0.2, 20));
    expect(hovered([stalled, dense], 9).marks[0].t).toBe(7);
    expect(hovered([stalled, dense], 13).marks[0].t).toBe(15);
  });

  it("draws nothing at all once the pointer has left the panel", () => {
    const { marks } = hovered([ramp(ticks(0.5, 10))], null);
    expect(marks).toEqual([]);
  });

  it("draws nothing for a hidden series", () => {
    const { marks } = hovered([ramp(ticks(0.5, 10))], 3.2, { signals: [{ hidden: true }] });
    expect(marks).toEqual([]);
  });

  it("does not draw a marker that would land outside the plot box", () => {
    // A series whose nearest sample is off to the left of the visible
    // window: the crosshair is in frame, its reading is not, and a
    // marker clamped to the edge would claim a sample at the edge.
    const stopped = { ...ramp(ticks(0.5, 6)), extrapolated: [[6, 20] as const] };
    const dense = ramp(ticks(0.2, 20));
    const { marks } = hovered([stopped, dense], 12, { left: 100, width: 200 });
    expect(marks.map((m) => m.t)).toEqual([12]);
  });
});

describe("a lane label too long for its tile", () => {
  // `VAL_` labels carry no length limit at all, so a tile is routinely
  // narrower than its label. Dropping the label there leaves the tile
  // saying nothing — and the tiles are the overlay the enum axis
  // relies on to name a value (ADR 0026), so a dropped label is the
  // whole reading gone.
  const LONG = "TractionInverterStatorWindingOverTemperature";

  /** One untinted tile carrying `label`, `seg` wide in the fake
   * uPlot's 1 unit = 10 px world. The stand-in measures 6 px a
   * character. */
  function labelOf(label: string, seg: [number, number] = [0, 10]): string | null {
    const r = recorder();
    drawTilesAndLabels(r.ctx, fakeU([seg, [1, 1]], [{}]), {
      seriesIdx: 1,
      table: [{ raw: 1, label }],
      target: null,
      resolveColor: vi.fn(),
      bandTop: 40,
      bandBot: 60,
      accent: "#3b82f6",
      left: 0,
      width: 1000,
      ratio: 1,
    });
    const text = r.ops.find((o) => o.op === "fillText");
    return text ? (text.args[0] as string) : null;
  }

  it("ellipsizes at the end rather than vanishing", () => {
    // 100 px of tile, 4 px padding either side: 92 px, 15 characters.
    const drawn = labelOf(LONG);
    expect(drawn).not.toBeNull();
    expect(drawn!.endsWith("…")).toBe(true);
    expect(LONG.startsWith(drawn!.slice(0, -1))).toBe(true);
    expect(drawn!.length * 6).toBeLessThanOrEqual(92);
  });

  it("CONTROL: a label that fits is drawn whole, with no ellipsis", () => {
    // The discrimination: same tile, a short label, no truncation. If
    // this also came back ellipsized the test above would be reporting
    // the helper rather than the fit.
    expect(labelOf("Running")).toBe("Running");
  });

  it("draws nothing at all when not even one character and the mark fit", () => {
    expect(labelOf(LONG, [0, 1])).toBeNull();
  });

  it("keeps the front of the label, which is what tells two labels apart", () => {
    // Enum labels are prose, read left to right — the opposite of a DBC
    // symbol, whose distinguishing part is its tail.
    const a = labelOf("HighVoltageBatteryCellOverTemperature")!;
    const b = labelOf("CabinHeatPumpCondenserOverPressure")!;
    expect(a).not.toBe(b);
  });
});

describe("drawEventExtents", () => {
  const box = { top: 0, height: 100, left: 0, width: 400, ratio: 1 };
  const u = () => fakeU([[0, 1, 2]], [{}]);

  it("paints nothing at rest — the whole of what 'nothing draws at rest' means", () => {
    const r = recorder();
    drawEventExtents(r.ctx, u(), { ...box, extents: [] });
    expect(r.ops).toEqual([]);
  });

  it("washes the pair's span in the event's color, at low opacity", () => {
    const r = recorder();
    drawEventExtents(r.ctx, u(), {
      ...box,
      extents: [{ key: "a b", t0: 1, t1: 3, color: "#ff0000" }],
    });
    expect(r.ops).toHaveLength(1);
    const [op] = r.ops;
    expect(op.op).toBe("fillRect");
    // 1 unit = 10 px: the band spans exactly the two events' times.
    expect(op.args).toEqual([10, 0, 20, 100]);
    expect(op.fill).toBe("#ff0000");
    // A wash, not a fill: the series and the grid read through it.
    expect(op.alpha).toBeGreaterThan(0);
    expect(op.alpha).toBeLessThan(0.25);
  });

  it("leaves the context's opacity where it found it", () => {
    const r = recorder();
    drawEventExtents(r.ctx, u(), {
      ...box,
      extents: [{ key: "a b", t0: 1, t1: 3, color: "#ff0000" }],
    });
    expect(r.state.globalAlpha).toBe(1);
  });

  it("falls back to the plot's event color when the pair's earlier end has none", () => {
    const r = recorder();
    drawEventExtents(r.ctx, u(), {
      ...box,
      extents: [{ key: "a b", t0: 0, t1: 1, color: undefined }],
    });
    expect(r.ops[0].fill).toBe(theme().eventMarker);
  });

  it("draws a pair at one instant as a hairline rather than dropping it", () => {
    const r = recorder();
    drawEventExtents(r.ctx, u(), {
      ...box,
      ratio: 2,
      extents: [{ key: "a b", t0: 2, t1: 2, color: "#00ff00" }],
    });
    expect(r.ops[0].args).toEqual([20, 0, 2, 100]);
  });

  it("takes the span as it is given it, either way round", () => {
    const r = recorder();
    drawEventExtents(r.ctx, u(), {
      ...box,
      extents: [{ key: "a b", t0: 3, t1: 1, color: "#ff0000" }],
    });
    expect(r.ops[0].args).toEqual([10, 0, 20, 100]);
  });

  it("skips a band entirely outside the plot box", () => {
    const r = recorder();
    drawEventExtents(r.ctx, u(), {
      ...box,
      width: 15,
      extents: [
        { key: "far", t0: 5, t1: 6, color: "#ff0000" },
        { key: "near", t0: 0, t1: 1, color: "#00ff00" },
      ],
    });
    expect(r.ops.map((o) => o.fill)).toEqual(["#00ff00"]);
  });
});

// The cursor and event chrome in its gutters (ADR 0026). The claim each
// case below makes is a *place*: these readouts used to be painted
// inside the data area, over the series they are read from, and the
// whole of the fix is that they are not any more. So the assertions are
// on coordinates, and every one of them ends in "and none of it is
// inside the plot box".

describe("eventChipGutterPx", () => {
  // 6 px per character, as the recorder measures — so the 50-character
  // budget is 300 px and a 400 px plot wraps at the budget.
  const measure = (t: string) => 6 * t.length;

  it("takes uPlot's own easement alone when there is nothing to hold", () => {
    // The 17 px uPlot already reserves keeps the topmost y tick label
    // from being chopped. With no chips, the gutter is that and no more.
    expect(eventChipGutterPx([], 400, measure)).toBe(17);
  });

  it("adds a chip band on top of the easement, never inside it", () => {
    // One chip line plus its clearance is 17 px, and it is 17 px *above*
    // the easement — an opaque chip sharing those pixels would cover the
    // tick label the easement exists for.
    expect(eventChipGutterPx(["brake on"], 400, measure)).toBe(34);
  });

  it("grows to a second line for a label that needs one", () => {
    const long = "the brake pedal was pressed hard while the pack was still charging";
    expect(wrapMarkerLabel(long, measure, 300, 2)).toHaveLength(2);
    expect(eventChipGutterPx([long], 400, measure)).toBe(47);
  });

  it("never grows past two lines, however long the label", () => {
    const essay = Array.from({ length: 60 }, (_, i) => `word${i}`).join(" ");
    expect(eventChipGutterPx([essay], 400, measure)).toBe(47);
  });

  it("takes what the widest of its labels needs, not the last one", () => {
    const long = "the brake pedal was pressed hard while the pack was still charging";
    expect(eventChipGutterPx([long, "ok"], 400, measure)).toBe(47);
    expect(eventChipGutterPx(["ok", "also ok"], 400, measure)).toBe(34);
  });

  it("wraps against the plot it labels when that is narrower than the budget", () => {
    // Same label, same budget, narrower plot: the chip may not be wider
    // than the area it hangs over, so a narrow area takes two lines
    // where a wide one took one.
    const label = "brake pedal pressed";
    expect(eventChipGutterPx([label], 400, measure)).toBe(34);
    expect(eventChipGutterPx([label], 80, measure)).toBe(47);
  });
});

describe("drawEventLabelChips", () => {
  /** A plot box with a 47 px gutter above it: uPlot's 17 px tick
   * easement plus a 30 px band for two chip lines. */
  const box = { left: 0, width: 400, top: 60, gutter: 47, ratio: 1 };
  /** The easement the chips may not enter — the bottom 17 px of the
   * gutter, where the topmost y tick label is drawn. */
  const EASEMENT = 17;
  const ev = (id: string, t: number, label: string) => ({ id, t, label, color: "#ff8800" });
  const u = () => fakeU([[0, 1, 2, 3]], [{}]);

  /** Every inked op's vertical extent, as `[y0, y1]`. */
  const spans = (ops: ReturnType<typeof recorder>["ops"]) =>
    ops
      .filter((o) => o.op === "fillRect" || o.op === "strokeRect" || o.op === "fillText")
      .map((o) =>
        o.op === "fillText"
          ? [o.args[2] as number, o.args[2] as number]
          : [o.args[1] as number, (o.args[1] as number) + (o.args[3] as number)],
      );

  it("draws a label above the plot box, never inside it", () => {
    const r = recorder();
    drawEventLabelChips(r.ctx, u(), { ...box, events: [ev("n1", 2, "brake on")], litEventIds: new Set() });
    expect(r.ops.some((o) => o.op === "fillText" && o.args[0] === "brake on")).toBe(true);
    // Every pixel of it is above the plot box's top edge.
    for (const [, y1] of spans(r.ops)) expect(y1).toBeLessThanOrEqual(box.top);
  });

  it("leaves the tick easement clear, so a chip cannot cover the topmost tick label", () => {
    // The gutter is added *above* the easement uPlot already reserves,
    // not taken out of it: the chip is opaque, and the label it would
    // otherwise sit on is the axis's own reading.
    const r = recorder();
    drawEventLabelChips(r.ctx, u(), { ...box, events: [ev("n1", 2, "brake on")], litEventIds: new Set() });
    expect(r.ops.some((o) => o.op === "fillText")).toBe(true);
    for (const [, y1] of spans(r.ops)) expect(y1).toBeLessThanOrEqual(box.top - EASEMENT);
  });

  it("clips to the gutter, so nothing it draws can reach the data area", () => {
    const r = recorder();
    drawEventLabelChips(r.ctx, u(), { ...box, events: [ev("n1", 2, "brake on")], litEventIds: new Set() });
    // The band only — the easement is not part of it, so the clip
     // itself is what stops a chip reaching the tick label.
    const clip = r.ops.find((o) => o.op === "rect");
    expect(clip?.args).toEqual([box.left, box.top - box.gutter, box.width, box.gutter - EASEMENT]);
  });

  it("grows a two-line chip upward, so its last line still sits on the marker", () => {
    const r = recorder();
    const long = "the brake pedal was pressed hard while the pack was still charging";
    drawEventLabelChips(r.ctx, u(), { ...box, events: [ev("n1", 2, long)], litEventIds: new Set() });
    const texts = r.ops.filter((o) => o.op === "fillText");
    expect(texts).toHaveLength(2);
    const plate = r.ops.find((o) => o.op === "fillRect");
    // Two chip lines tall, bottom edge two px clear of the easement.
    expect(plate?.args[3]).toBe(26);
    expect((plate?.args[1] as number) + 26).toBe(box.top - EASEMENT - 2);
  });

  it("centres the chip on the marker it names", () => {
    const r = recorder();
    drawEventLabelChips(r.ctx, u(), { ...box, events: [ev("n1", 2, "hi")], litEventIds: new Set() });
    // 1 unit = 10 px, so the marker is at x = 20.
    expect(r.ops.find((o) => o.op === "fillText")?.args[1]).toBe(20);
  });

  it("skips a marker outside this area's window", () => {
    const r = recorder();
    drawEventLabelChips(r.ctx, u(), {
      ...box,
      events: [ev("far", 90, "far"), ev("near", 1, "near")],
      litEventIds: new Set(),
    });
    expect(r.ops.filter((o) => o.op === "fillText").map((o) => o.args[0])).toEqual(["near"]);
  });

  it("fades the events a highlight does not name, and draws the lit one last", () => {
    const r = recorder();
    drawEventLabelChips(r.ctx, u(), {
      ...box,
      events: [ev("lit", 1, "lit"), ev("other", 2, "other")],
      litEventIds: new Set(["lit"]),
    });
    const texts = r.ops.filter((o) => o.op === "fillText");
    expect(texts.map((o) => o.args[0])).toEqual(["other", "lit"]);
    expect(texts[0].alpha).toBeLessThan(1);
    expect(texts[1].alpha).toBe(1);
  });

  it("leaves the context's opacity where it found it", () => {
    const r = recorder();
    drawEventLabelChips(r.ctx, u(), {
      ...box,
      events: [ev("lit", 1, "lit"), ev("other", 2, "other")],
      litEventIds: new Set(["lit"]),
    });
    expect(r.state.globalAlpha).toBe(1);
  });

  it("paints nothing when there are no events", () => {
    const r = recorder();
    drawEventLabelChips(r.ctx, u(), { ...box, events: [], litEventIds: new Set() });
    expect(r.ops).toEqual([]);
  });
});

describe("drawTimeCursorChips", () => {
  /** The plot box is [0, 200] vertically; the gutter sits below it,
   * past the 10 px tick marks. */
  const box = { left: 0, width: 400, gutterTop: 210, gutter: 17, xDigits: 3, ratio: 1 };
  const u = () => fakeU([[0, 1, 2, 3]], [{}]);

  it("draws A and B below the plot box, in the gutter above the tick labels", () => {
    const r = recorder();
    // Far enough apart (80 px of separation) that the three boxes'
    // natural positions don't collide under the harness's 6 px/char
    // measureText — see "puts each chip at its own cursor" below for
    // the exact widths.
    drawTimeCursorChips(r.ctx, u(), { ...box, cursorXa: 1, cursorXb: 19 });
    const texts = r.ops.filter((o) => o.op === "fillText");
    expect(texts.map((o) => String(o.args[0]).slice(0, 2))).toEqual(["Δt", "A ", "B "]);
    // Every one of them inside the gutter band and none above it — i.e.
    // none inside the plot box.
    for (const o of r.ops) {
      if (o.op === "fillText") expect(o.args[2] as number).toBeGreaterThanOrEqual(box.gutterTop);
      if (o.op === "fillRect" || o.op === "strokeRect") {
        expect(o.args[1] as number).toBeGreaterThanOrEqual(box.gutterTop);
      }
    }
  });

  it("clips to the gutter band", () => {
    const r = recorder();
    drawTimeCursorChips(r.ctx, u(), { ...box, cursorXa: 1, cursorXb: 19 });
    expect(r.ops.find((o) => o.op === "rect")?.args).toEqual([0, 210, 400, 17]);
  });

  it("puts each chip at its own cursor and Δt between them", () => {
    const r = recorder();
    // A "1.000" (7 chars → 50 px wide) and B "19.000" (8 chars → 56 px)
    // are 180 px apart at cursor A=10 px, cursor B=190 px — comfortably
    // past every pairwise box-collision threshold (the widest, A-to-Δt,
    // needs only 100 px — see the row test below for a span that doesn't
    // clear it).
    drawTimeCursorChips(r.ctx, u(), { ...box, cursorXa: 1, cursorXb: 19 });
    const at = (prefix: string) =>
      r.ops.find((o) => o.op === "fillText" && String(o.args[0]).startsWith(prefix))?.args[1];
    expect(at("A ")).toBe(10);
    expect(at("B ")).toBe(190);
    expect(at("Δt")).toBe(100);
  });

  it("collides into one row — A, Δt, B, left to right — centred on the cursor midpoint", () => {
    const r = recorder();
    // A=19, B=21: only 20 px apart, well inside the ~100 px a chip pair
    // needs to clear each other at this font. The row's own width (164
    // px) still fits inside the 400 px box without hitting an edge, so
    // this isolates the collision-row layout from the edge-clamp below.
    drawTimeCursorChips(r.ctx, u(), { ...box, cursorXa: 19, cursorXb: 21 });
    const textOps = r.ops.filter((o) => o.op === "fillText");
    expect(textOps.map((o) => String(o.args[0]).slice(0, 2))).toEqual(["A ", "Δt", "B "]);
    const xs = textOps.map((o) => o.args[1] as number);
    expect(xs[0]).toBeLessThan(xs[1]);
    expect(xs[1]).toBeLessThan(xs[2]);
    // The row's own bounding box — not the padded text positions — is
    // what's centred on the cursor midpoint (200 px).
    const rects = r.ops.filter((o) => o.op === "fillRect");
    const left = Math.min(...rects.map((o) => o.args[0] as number));
    const right = Math.max(...rects.map((o) => (o.args[0] as number) + (o.args[2] as number)));
    expect((left + right) / 2).toBeCloseTo(200, 0);
  });

  it("clamps the collision row so it doesn't run off the plot's left edge", () => {
    const r = recorder();
    // A=1, B=3: the same narrow, colliding span as the row test above,
    // but centred near x=0 — the row's natural centring would start it
    // well left of the plot box, so it clamps to the box's own left
    // edge instead of running off it.
    drawTimeCursorChips(r.ctx, u(), { ...box, cursorXa: 1, cursorXb: 3 });
    const rects = r.ops.filter((o) => o.op === "fillRect");
    const left = Math.min(...rects.map((o) => o.args[0] as number));
    expect(left).toBe(box.left);
  });

  it("formats Δt at the ticks' precision, never coarser than milliseconds", () => {
    const deltaOf = (rec: ReturnType<typeof recorder>) =>
      rec.ops.find((o) => o.op === "fillText" && String(o.args[0]).startsWith("Δt"))?.args[0];
    // xDigits 1 is coarser than milliseconds — Δt floors at 3 anyway,
    // because the span is what the cursors were placed to measure.
    const r1 = recorder();
    drawTimeCursorChips(r1.ctx, u(), { ...box, xDigits: 1, cursorXa: 0, cursorXb: 1.2346 });
    expect(deltaOf(r1)).toBe("Δt 1.235 s");
    // xDigits 4 is finer than milliseconds — Δt follows it up.
    const r2 = recorder();
    drawTimeCursorChips(r2.ctx, u(), { ...box, xDigits: 4, cursorXa: 0, cursorXb: 1.23456 });
    expect(deltaOf(r2)).toBe("Δt 1.2346 s");
  });

  // A chip's box is the `fillRect` two ops before its own `fillText` —
  // `drawChip` always emits that pair (fillRect, strokeRect) right
  // before the text — so this reads a chip's actual drawn box
  // regardless of whether it ended up centred or pinned to an edge.
  const chipBox = (r: ReturnType<typeof recorder>, prefix: string) => {
    const i = r.ops.findIndex((o) => o.op === "fillText" && String(o.args[0]).startsWith(prefix));
    const rect = r.ops[i - 2];
    return { x: rect.args[0] as number, width: rect.args[2] as number };
  };

  it("pins a cursor scrolled past the right edge there, Δt following it in, and reports the box", () => {
    const r = recorder();
    // A=5 (50 px, on screen) and B=100 (1000 px, far past the 400 px
    // box) are 95 s apart but nowhere near colliding once B is pinned —
    // see "puts each chip at its own cursor" for the collision math.
    const hit = drawTimeCursorChips(r.ctx, u(), { ...box, cursorXa: 5, cursorXb: 100 });
    const at = (prefix: string) =>
      r.ops.find((o) => o.op === "fillText" && String(o.args[0]).startsWith(prefix))?.args[1] as number;
    expect(at("A ")).toBe(50);
    // B's chip is left-anchored once pinned, so its *box* — not its
    // (now left-edge) text position — is what ends flush with the
    // plot's right edge.
    const bBox = chipBox(r, "B ");
    expect(bBox.x + bBox.width).toBe(box.left + box.width);
    // Δt still centres on the midpoint of where the chips actually
    // are (50 and the 400 px edge B is pinned to), not of the cursors'
    // true, off-screen positions.
    expect(at("Δt")).toBe((50 + box.width) / 2);
    // The returned pinned box is what a click routes against — device
    // px here (`ratio: 1`), so it matches B's drawn box directly.
    const aBox = chipBox(r, "A ");
    expect(hit).toEqual([
      { cursor: "a", t: 5, pinned: false, left: aBox.x, top: box.gutterTop, width: aBox.width, height: box.gutter },
      { cursor: "b", t: 100, pinned: true, left: bBox.x, top: box.gutterTop, width: bBox.width, height: box.gutter },
    ]);
  });

  it("draws nothing when both cursors are scrolled off — there's no span left to show", () => {
    const r = recorder();
    // A=-1 (−10 px, past the left edge) and B=41 (410 px, past the
    // right edge): both ends of the span are out of view.
    const hit = drawTimeCursorChips(r.ctx, u(), { ...box, cursorXa: -1, cursorXb: 41 });
    expect(r.ops).toEqual([]);
    expect(hit).toEqual([]);
  });

  it("says nothing about a cursor that is not placed", () => {
    const r = recorder();
    drawTimeCursorChips(r.ctx, u(), { ...box, cursorXa: 1, cursorXb: null });
    expect(r.ops.filter((o) => o.op === "fillText").map((o) => String(o.args[0]).slice(0, 2))).toEqual(["A "]);
  });

  it("paints nothing when neither cursor is placed", () => {
    const r = recorder();
    drawTimeCursorChips(r.ctx, u(), { ...box, cursorXa: null, cursorXb: null });
    expect(r.ops).toEqual([]);
  });

  it("draws nothing for a lone cursor outside this area's window — no span, same rule as both off", () => {
    const r = recorder();
    const hit = drawTimeCursorChips(r.ctx, u(), { ...box, width: 15, cursorXa: 9, cursorXb: null });
    expect(r.ops).toEqual([]);
    expect(hit).toEqual([]);
  });

  // Every cursor chip drawn reports its box (CSS px), so the gutter's
  // hover can name that cursor's calendar time (ADR 0024). Δt never
  // does: a duration has no instant.
  const drawnBox = (r: ReturnType<typeof recorder>, prefix: string) => {
    const b = chipBox(r, prefix);
    return { left: b.x, top: box.gutterTop, width: b.width, height: box.gutter };
  };

  it("reports a lone cursor's chip box, unpinned", () => {
    const r = recorder();
    const boxes = drawTimeCursorChips(r.ctx, u(), { ...box, cursorXa: null, cursorXb: 7 });
    expect(boxes).toEqual([{ cursor: "b", t: 7, pinned: false, ...drawnBox(r, "B ") }]);
  });

  it("reports both chips of a separated pair, and nothing for Δt", () => {
    const r = recorder();
    const boxes = drawTimeCursorChips(r.ctx, u(), { ...box, cursorXa: 1, cursorXb: 19 });
    expect(boxes).toEqual([
      { cursor: "a", t: 1, pinned: false, ...drawnBox(r, "A ") },
      { cursor: "b", t: 19, pinned: false, ...drawnBox(r, "B ") },
    ]);
  });

  it("reports the chips where the collision row actually put them", () => {
    const r = recorder();
    const boxes = drawTimeCursorChips(r.ctx, u(), { ...box, cursorXa: 19, cursorXb: 21 });
    expect(boxes).toEqual([
      { cursor: "a", t: 19, pinned: false, ...drawnBox(r, "A ") },
      { cursor: "b", t: 21, pinned: false, ...drawnBox(r, "B ") },
    ]);
  });

  it("flags the pinned chip of a collision row, which the click still routes to", () => {
    const r = recorder();
    // A=-0.5 is just off the left edge, B=1 just inside: they collide,
    // so the row draws, with A pinned.
    const boxes = drawTimeCursorChips(r.ctx, u(), { ...box, cursorXa: -0.5, cursorXb: 1 });
    expect(boxes).toEqual([
      { cursor: "a", t: -0.5, pinned: true, ...drawnBox(r, "A ") },
      { cursor: "b", t: 1, pinned: false, ...drawnBox(r, "B ") },
    ]);
    const pan = vi.fn();
    const pinned = boxes.find((b) => b.pinned) ?? null;
    const a = drawnBox(r, "A ");
    expect(routeCursorChipClick(pinned, a.left + 1, a.top + 1, { min: 0, max: 10 }, 5, pan)).toBe(true);
    // Recentred on A (t = -0.5), clamped at the timeline start like any pan.
    expect(pan).toHaveBeenCalledWith(0, 10);
  });

  it("reports CSS px at a pixel ratio above 1", () => {
    const r = recorder();
    const boxes = drawTimeCursorChips(r.ctx, u(), { ...box, ratio: 2, gutterTop: 420, gutter: 34, cursorXa: 1, cursorXb: null });
    const b = chipBox(r, "A ");
    expect(boxes).toEqual([{ cursor: "a", t: 1, pinned: false, left: b.x / 2, top: 210, width: b.width / 2, height: 17 }]);
  });
});

describe("timeHoverTooltip", () => {
  /// 2023-11-14T22:06:40Z — a wall-clock session origin.
  const BASE = 1_699_999_600;
  const PATTERN = "yyyy-MM-dd HH:mm:ss";
  const chip = { t: 3.25, left: 100, top: 210, width: 50, height: 17 };
  const tick = { t: 10, left: 300, top: 242, width: 30, height: 19 };

  it("names a cursor chip's time as calendar time", () => {
    expect(timeHoverTooltip(120, 215, [chip, tick], BASE, PATTERN)).toBe(
      formatCalendarTime(BASE + 3.25, BASE, PATTERN),
    );
  });

  it("names a tick label's split as calendar time", () => {
    expect(timeHoverTooltip(315, 250, [chip, tick], BASE, PATTERN)).toBe(
      formatCalendarTime(BASE + 10, BASE, PATTERN),
    );
  });

  it("says nothing between targets", () => {
    expect(timeHoverTooltip(200, 215, [chip, tick], BASE, PATTERN)).toBeNull();
    expect(timeHoverTooltip(120, 230, [chip, tick], BASE, PATTERN)).toBeNull();
  });

  it("says nothing anywhere without a wall-clock origin", () => {
    for (const base of [null, 12.5]) {
      expect(timeHoverTooltip(120, 215, [chip, tick], base, PATTERN)).toBeNull();
      expect(timeHoverTooltip(315, 250, [chip, tick], base, PATTERN)).toBeNull();
    }
  });
});

describe("xTickLabelBoxes", () => {
  // fakeU: 1 unit = 10 px from the plot box's left edge.
  const u = () => fakeU([[0, 1, 2, 3]], [{}]);
  const measure = (s: string) => s.length * 6;

  it("centres a box on each split, in the tick-value band below the time-cursor gutter", () => {
    const boxes = xTickLabelBoxes(u(), { splits: [1, 5], labels: ["1", "5.00"] }, { plotLeft: 52, plotBottom: 200, measure });
    expect(boxes.map((b) => b.t)).toEqual([1, 5]);
    expect(boxes[0]).toMatchObject({ left: 62 - 3, width: 6 });
    expect(boxes[1]).toMatchObject({ left: 102 - 12, width: 24 });
    for (const b of boxes) {
      // Below the tick marks, the gap and the cursor gutter...
      expect(b.top).toBeGreaterThan(200 + 15);
      expect(b.height).toBeGreaterThan(0);
    }
  });

  it("hit-tests against the label the user sees", () => {
    const BASE = 1_699_999_600;
    const [b] = xTickLabelBoxes(u(), { splits: [5], labels: ["5.00"] }, { plotLeft: 52, plotBottom: 200, measure });
    const pattern = "yyyy-MM-dd HH:mm:ss";
    expect(timeHoverTooltip(102, b.top + 1, [b], BASE, pattern)).toBe(
      formatCalendarTime(BASE + 5, BASE, pattern),
    );
    expect(timeHoverTooltip(102 + 13, b.top + 1, [b], BASE, pattern)).toBeNull();
  });
});

describe("routeCursorChipClick", () => {
  // CSS px, matching a `drawTimeCursorChips` pinned-chip return at some
  // `ratio` other than 1 — the hit-test and the pan it produces don't
  // care which.
  const hit = { cursor: "b" as const, t: 42, left: 100, top: 210, width: 56, height: 17 };

  it("ignores a click when nothing is pinned", () => {
    const pan = vi.fn();
    expect(routeCursorChipClick(null, 110, 215, { min: 0, max: 10 }, 5, pan)).toBe(false);
    expect(pan).not.toHaveBeenCalled();
  });

  it("ignores a click outside the pinned box", () => {
    const pan = vi.fn();
    // Just past the box's right edge and just above its top.
    expect(routeCursorChipClick(hit, hit.left + hit.width + 1, hit.top, { min: 0, max: 10 }, 5, pan)).toBe(false);
    expect(routeCursorChipClick(hit, hit.left, hit.top - 1, { min: 0, max: 10 }, 5, pan)).toBe(false);
    expect(pan).not.toHaveBeenCalled();
  });

  it("pans to the pinned cursor's time, span unchanged, on a hit — inclusive of the box's own edges", () => {
    const pan = vi.fn();
    // A 10 s-wide window, hitting the box's exact top-left corner.
    expect(routeCursorChipClick(hit, hit.left, hit.top, { min: 0, max: 10 }, 5, pan)).toBe(true);
    // t=42, span 10 → centred window [37, 47].
    expect(pan).toHaveBeenCalledWith(37, 47);
  });

  it("falls back to the given default width when the current scale is degenerate", () => {
    const pan = vi.fn();
    expect(routeCursorChipClick(hit, hit.left, hit.top, { min: null, max: null }, 5, pan)).toBe(true);
    expect(pan).toHaveBeenCalledWith(42 - 2.5, 42 + 2.5);
  });
});

describe("drawValueCursorChips", () => {
  /** A 52 px y gutter left of a plot box 100 units tall. */
  const box = { left: 52, top: 0, height: 100, ratio: 1 };
  const u = () => fakeU([[0, 1, 2, 3]], [{}]);

  it("draws H1, H2 and ΔH in the y gutter, left of the plot box", () => {
    const r = recorder();
    drawValueCursorChips(r.ctx, u(), { ...box, cursorYh1: 80, cursorYh2: 40 });
    const texts = r.ops.filter((o) => o.op === "fillText");
    expect(texts.map((o) => String(o.args[0]).slice(0, 2))).toEqual(["ΔH", "H1", "H2"]);
    // The whole of each chip is left of the plot box's left edge.
    for (const o of r.ops) {
      if (o.op === "fillText") expect(o.args[1] as number).toBeLessThanOrEqual(box.left);
      if (o.op === "fillRect" || o.op === "strokeRect") {
        expect((o.args[0] as number) + (o.args[2] as number)).toBeLessThanOrEqual(box.left);
      }
    }
  });

  it("clips to the gutter, so a wide ΔH cannot reach into the plot box", () => {
    const r = recorder();
    drawValueCursorChips(r.ctx, u(), { ...box, cursorYh1: 80, cursorYh2: 40 });
    expect(r.ops.find((o) => o.op === "rect")?.args).toEqual([0, 0, 52, 100]);
  });

  it("puts each chip at its own cursor's height and ΔH between them", () => {
    const r = recorder();
    drawValueCursorChips(r.ctx, u(), { ...box, cursorYh1: 80, cursorYh2: 40 });
    const at = (prefix: string) =>
      r.ops.find((o) => o.op === "fillText" && String(o.args[0]).startsWith(prefix))?.args[2];
    // y is inverted over a 100 px box: 80 → 20, 40 → 60, midpoint → 40.
    expect(at("H1")).toBe(20);
    expect(at("H2")).toBe(60);
    expect(at("ΔH")).toBe(40);
  });

  it("says nothing about a cursor that is not placed", () => {
    const r = recorder();
    drawValueCursorChips(r.ctx, u(), { ...box, cursorYh1: 80, cursorYh2: null });
    expect(r.ops.filter((o) => o.op === "fillText").map((o) => String(o.args[0]))).toEqual(["H1"]);
  });

  it("paints nothing when neither cursor is placed", () => {
    const r = recorder();
    drawValueCursorChips(r.ctx, u(), { ...box, cursorYh1: null, cursorYh2: null });
    expect(r.ops).toEqual([]);
  });

  it("skips a cursor scrolled out of this axis's range", () => {
    const r = recorder();
    drawValueCursorChips(r.ctx, u(), { ...box, cursorYh1: -50, cursorYh2: null });
    expect(r.ops.filter((o) => o.op === "fillText")).toEqual([]);
  });
});

// The hover overlay: the one pass that paints everything the pointer and
// the cursors drive, on its own canvas (ADR 0026). The claims here are
// about *composition* — that one call puts the whole set down, in the
// gutters the gutter phase put them in — since each individual chip
// function is pinned above.
describe("drawHoverOverlay", () => {
  /** A uPlot stand-in with a real plot box: 40 px of y gutter, a 30 px
   * top gutter, a 600×300 box, and the same linear `valToPos` the rest
   * of this file reads pixel assertions through. */
  function overlayU(data: (number | (number | null)[])[]): uPlot {
    return {
      data,
      series: [{}, { show: true }],
      width: 700,
      height: 400,
      bbox: { left: 40, top: 30, width: 600, height: 300 },
      ctx: { canvas: { width: 700, height: 400 } },
      scales: { x: { min: 0, max: 10 } },
      valToPos: (v: number, axis: string) => (axis === "x" ? 40 + v * 10 : 330 - v),
    } as unknown as uPlot;
  }

  const OPTS = {
    events: [],
    litEventIds: new Set<string>(),
    eventExtents: [],
    cursorXa: null,
    cursorXb: null,
    cursorYh1: null,
    cursorYh2: null,
    hoverX: null,
    signals: [{}],
    sampleColumns: [[0, 1, 2]],
    color: () => "#abcdef",
    showPoints: "auto" as const,
    isFirst: true,
    isLast: true,
  };

  it("draws the shared crosshair and the pointer's nearest sample in one pass", () => {
    const { ctx, ops } = recorder();
    const u = overlayU([[0, 1, 2], [5, 6, 7]]);
    drawHoverOverlay(ctx, u, { ...OPTS, hoverX: 1.1 });
    // The crosshair: a dashed vertical at the hovered x, top to bottom
    // of the plot box.
    const moves = ops.filter((o) => o.op === "moveTo");
    const crosshair = moves.find((o) => o.args[0] === 51);
    expect(crosshair?.args).toEqual([51, 30]);
    expect(ops.find((o) => o.op === "stroke")?.dash).toEqual([4, 3]);
    // The hover marker, on the series' own sample nearest the pointer
    // (x = 1 → 50 px), not on the pointer.
    const arcs = ops.filter((o) => o.op === "arc");
    expect(arcs).toHaveLength(1);
    expect(arcs[0].args[0]).toBe(50);
  });

  it("draws no hover marker with points off, and keeps the crosshair", () => {
    // `off` means off for the static markers and for this one alike;
    // the crosshair is not a marker and stays either way.
    const { ctx, ops } = recorder();
    const u = overlayU([[0, 1, 2], [5, 6, 7]]);
    drawHoverOverlay(ctx, u, { ...OPTS, hoverX: 1.1, showPoints: "off" });
    expect(ops.filter((o) => o.op === "arc")).toHaveLength(0);
    expect(ops.filter((o) => o.op === "moveTo").map((o) => o.args[0])).toContain(51);
  });

  it("keeps every cursor readout out of the plot box", () => {
    // The gutter rule (ADR 0026), asserted over the whole pass rather
    // than one chip at a time: A/B and Δt below the box, H1/H2 and ΔH
    // left of it. A readout inside the box is the defect the gutters
    // answer.
    const { ctx, ops } = recorder();
    const u = overlayU([[0, 1, 2], [5, 6, 7]]);
    drawHoverOverlay(ctx, u, {
      ...OPTS,
      cursorXa: 2,
      cursorXb: 6,
      cursorYh1: 40,
      cursorYh2: 80,
    });
    const texts = ops.filter((o) => o.op === "fillText");
    expect(texts.length).toBeGreaterThan(0);
    for (const t of texts) {
      const x = t.args[1] as number;
      const y = t.args[2] as number;
      const insideBox = x > 40 && x < 640 && y > 30 && y < 330;
      expect({ text: t.args[0], insideBox }).toEqual({ text: t.args[0], insideBox: false });
    }
  });

  it("carries the panel's once-per-panel gutters only on the axes that anchor them", () => {
    // `isFirst` / `isLast` are the anchors the gutters already used, so
    // a collapse moves the chrome rather than losing it.
    const { ctx, ops } = recorder();
    const u = overlayU([[0, 1, 2], [5, 6, 7]]);
    drawHoverOverlay(ctx, u, {
      ...OPTS,
      isFirst: false,
      isLast: false,
      cursorXa: 2,
      cursorYh1: 40,
    });
    const texts = ops.filter((o) => o.op === "fillText").map((o) => o.args[0] as string);
    // No A chip and no axis label — both belong to the bottom drawing
    // axis — but the H chip is per-axis and stays.
    expect(texts.some((t) => t.startsWith("A "))).toBe(false);
    expect(texts.some((t) => t.includes("time (s)"))).toBe(false);
    expect(texts).toContain("H1");
  });
});

describe("drawXAxisTimeLabel", () => {
  function labelU(): uPlot {
    return {
      data: [[0, 1]],
      series: [{}, {}],
      width: 700,
      height: 400,
      bbox: { left: 40, top: 30, width: 600, height: 300 },
      ctx: { canvas: { width: 700, height: 400 } },
      scales: { x: { min: 0, max: 10 } },
      valToPos: (v: number, axis: string) => (axis === "x" ? 40 + v * 10 : 330 - v),
    } as unknown as uPlot;
  }

  const BOX = { left: 40, top: 30, width: 600, height: 300, ratio: 1 };

  it("reads out the free cursor's own time beside the axis label", () => {
    const { ctx, ops } = recorder();
    drawXAxisTimeLabel(ctx, labelU(), { ...BOX, hoverX: 1.5 });
    const text = ops.find((o) => o.op === "fillText");
    expect(text?.args[0] as string).toContain("time (s)");
    expect(text?.args[0] as string).toContain("·");
  });

  it("is the plain label with no cursor over the panel", () => {
    const { ctx, ops } = recorder();
    drawXAxisTimeLabel(ctx, labelU(), { ...BOX, hoverX: null });
    expect(ops.find((o) => o.op === "fillText")?.args[0]).toBe("time (s)");
  });

  it("hangs under the axis, centred on the plot box, where uPlot drew it", () => {
    // uPlot still reserves the band (the axis carries a blank label);
    // this is the same position its own renderer would have used —
    // centred on the plot box, the foot of the box plus the axis's
    // reserved size.
    const { ctx, ops } = recorder();
    drawXAxisTimeLabel(ctx, labelU(), { ...BOX, hoverX: null });
    const text = ops.find((o) => o.op === "fillText");
    expect(text?.args[1]).toBe(340);
    expect(text?.args[2]).toBe(330 + 34 + 17);
  });
});

describe("the marker path uPlot actually builds", () => {
  // Every other assertion in this file drives one of our own draw
  // functions. This one drives **uPlot's** `drawSeries` — the pass that
  // builds a series' point path, uncached, on every repaint — because
  // the thing under test is what that pass is made of. A recording
  // `Path2D` is the instrument: rects or arcs, and how many.

  type PathOp = { op: string; args: number[] };

  /** Build a real uPlot over `data` with the panel's own `points` spec
   * and marker filter, repaint it once, and return every path
   * operation the repaint recorded. */
  async function pathOpsOfOneRepaint(
    data: [number[], number[]],
    points: uPlot.Series.Points,
  ): Promise<PathOp[]> {
    const ops: PathOp[] = [];
    class RecordingPath2D {
      rect(...args: number[]) {
        ops.push({ op: "rect", args });
      }
      arc(...args: number[]) {
        ops.push({ op: "arc", args });
      }
      moveTo(...args: number[]) {
        ops.push({ op: "moveTo", args });
      }
      lineTo(...args: number[]) {
        ops.push({ op: "lineTo", args });
      }
      bezierCurveTo(...args: number[]) {
        ops.push({ op: "bezierCurveTo", args });
      }
      closePath() {}
    }
    (globalThis as unknown as { Path2D: unknown }).Path2D = RecordingPath2D;
    HTMLCanvasElement.prototype.getContext = function (this: HTMLCanvasElement) {
      // Everything the draw does is ink we do not read here; the path
      // builder is what we are recording. `canvas` is the real element
      // so the canvas-to-CSS pixel ratio is uPlot's own.
      const self = this;
      return new Proxy({} as Record<string, unknown>, {
        get(t, k) {
          if (k === "canvas") return self;
          if (k === "measureText") return () => ({ width: 10 });
          if (k in t) return t[k as string];
          return () => {};
        },
        set(t, k, v) {
          t[k as string] = v;
          return true;
        },
      });
    } as unknown as HTMLCanvasElement["getContext"];

    const uPlotCtor = (await import("uplot")).default;
    const root = document.createElement("div");
    document.body.appendChild(root);
    const u = new uPlotCtor({ width: 600, height: 300, series: [{}, { points }] }, data, root);
    // Every column of this one series is one of its own samples, so the
    // panel's filter narrows nothing — which is the case `Points: On`
    // is expensive in.
    applySampleMarkerFilter(u.series as unknown as { points?: object }[], () =>
      data[0].map((_, i) => i),
    );
    ops.length = 0;
    u.redraw(false, false);
    // uPlot coalesces synchronous redraws into one microtask, so an
    // unflushed loop measures a single repaint — or, here, none at all.
    await new Promise((resolve) => setTimeout(resolve, 0));
    u.destroy();
    root.remove();
    return ops;
  }

  /** A sawtooth dense enough that many samples share a pixel column —
   * the shape a min/max serve produces and the one the collapse is for. */
  const sawtooth = (): [number[], number[]] => {
    const xs: number[] = [];
    const ys: number[] = [];
    for (let i = 0; i < 2000; i++) {
      xs.push(i);
      ys.push(i % 2 === 0 ? 0 : 100);
    }
    return [xs, ys];
  };

  it("puts down rects and not one arc", async () => {
    const ops = await pathOpsOfOneRepaint(sawtooth(), showPointsToUplot("on"));
    expect(ops.filter((o) => o.op === "arc")).toEqual([]);
    // One rect per marker plus the clip uPlot's `drawPath` makes for the
    // line and the one the point path carries; the markers are the
    // square ones, and there is at least one per pixel column the data
    // swings across.
    const squares = ops.filter((o) => o.op === "rect" && o.args[2] === o.args[3]);
    expect(squares.length).toBeGreaterThan(100);
    for (const s of squares) {
      expect(Number.isInteger(s.args[0])).toBe(true);
      expect(Number.isInteger(s.args[1])).toBe(true);
    }
  });

  it("CONTROL: uPlot's own builder draws the same series as arcs", async () => {
    // The falsifiable half. Without our `paths` the same repaint over
    // the same data builds a `moveTo` + `arc` per marker — four cubic
    // Béziers each, flattened and anti-aliased at raster, rebuilt every
    // repaint of every series of every plot area. That is the cost.
    const ops = await pathOpsOfOneRepaint(sawtooth(), { show: true, width: 0 });
    expect(ops.filter((o) => o.op === "arc").length).toBeGreaterThan(100);
  });

  it("collapses a column the signal is held across to a single rect", async () => {
    // The same 2000 samples at one value: every marker lands on the
    // same device pixel of its column, so a column that used to cost up
    // to four arcs costs one rect — and no column is left bare.
    const xs = Array.from({ length: 2000 }, (_, i) => i);
    const held: [number[], number[]] = [xs, xs.map(() => 42)];
    const ops = await pathOpsOfOneRepaint(held, showPointsToUplot("on"));
    const squares = ops.filter((o) => o.op === "rect" && o.args[2] === o.args[3]);
    const tops = new Set(squares.map((s) => s.args[1]));
    expect(tops.size).toBe(1);
    // One per pixel column of the plot box, not one per sample.
    expect(squares.length).toBeLessThan(700);
    expect(squares.length).toBeGreaterThan(100);
  });
});

describe("the line path uPlot builds over a merged row", () => {
  // A ranged series is drawn with uPlot's default linear path over the
  // merged grid. This drives the real builder — a recording `Path2D`
  // is the instrument — so the claim checked is the drawn line itself:
  // its vertices sit at the series' own samples, whatever else shares
  // the axis (ADR 0026).

  type PathOp = { op: string; args: number[] };

  /** Build a real uPlot over `data`, draw only series 1's line (every
   * other series hidden, no markers), and return that line's path
   * operations plus the gaps uPlot clipped out of it. */
  async function lineOf(
    data: (number | null | undefined)[][],
  ): Promise<{ ops: PathOp[]; gaps: unknown[]; xPos: (x: number) => number }> {
    // One op list per path: the line's stroke is the first path the
    // series builds; a fill or a gap clip would be paths of their own.
    const paths: PathOp[][] = [];
    class RecordingPath2D {
      ops: PathOp[] = [];
      constructor() {
        paths.push(this.ops);
      }
      rect() {}
      arc() {}
      closePath() {}
      moveTo(...args: number[]) {
        this.ops.push({ op: "moveTo", args });
      }
      lineTo(...args: number[]) {
        this.ops.push({ op: "lineTo", args });
      }
    }
    (globalThis as unknown as { Path2D: unknown }).Path2D = RecordingPath2D;
    HTMLCanvasElement.prototype.getContext = function (this: HTMLCanvasElement) {
      const self = this;
      return new Proxy({} as Record<string, unknown>, {
        get(t, k) {
          if (k === "canvas") return self;
          if (k === "measureText") return () => ({ width: 10 });
          if (k in t) return t[k as string];
          return () => {};
        },
        set(t, k, v) {
          t[k as string] = v;
          return true;
        },
      });
    } as unknown as HTMLCanvasElement["getContext"];

    const uPlotCtor = (await import("uplot")).default;
    const root = document.createElement("div");
    document.body.appendChild(root);
    const series: uPlot.Series[] = [{}];
    for (let k = 1; k < data.length; k++) {
      series.push({ show: k === 1, points: { show: false } });
    }
    const u = new uPlotCtor(
      { width: 600, height: 300, scales: { x: { time: false } }, series },
      data as uPlot.AlignedData,
      root,
    );
    // The first draw is committed in a microtask after construction.
    await new Promise((resolve) => setTimeout(resolve, 0));
    const built = (u.series[1] as unknown as { _paths?: { gaps?: unknown[] | null } })._paths;
    const gaps = built?.gaps ?? [];
    const ops = paths.find((p) => p.length > 0) ?? [];
    const xPos = (x: number) => Math.round(u.valToPos(x, "x", true));
    u.destroy();
    root.remove();
    return { ops, gaps, xPos };
  }

  it("bends only at the series' own samples, not at a neighbour's columns", async () => {
    // A samples at 0 and 4; B at 1, 2, 3. A held across B's columns drew
    // flat to t=3 and then diagonally into 40 — a corner where A has no
    // message.
    const series = [
      { t: [0, 4], v: [0, 40] },
      { t: [1, 2, 3], v: [10, 20, 30] },
    ];
    const merged = mergeSeries(series);
    const { ops, gaps, xPos } = await lineOf(merged);
    const vertices = ops.filter((o) => o.op === "lineTo" || o.op === "moveTo");
    expect(vertices.map((o) => Math.round(o.args[0]))).toEqual([xPos(0), xPos(4)]);
    // A straight join, not a broken line: nothing was clipped out.
    expect(gaps).toEqual([]);
  });

  it("still breaks the solid line across an extrapolated stall", async () => {
    // The dashes are drawn over a stall the solid stroke must not cover,
    // so the blanked stretch stays a gap even with a neighbour's columns
    // inside it.
    const series = [
      { t: [0, 1, 9, 10], v: [1, 2, 3, 4], extrapolated: [[1, 9] as const] },
      { t: [0, 2, 4, 6, 8, 10], v: [0, 0, 0, 0, 0, 0] },
    ];
    const merged = mergeSeries(series);
    const rows = merged.slice(1);
    splitExtrapolatedRows(merged[0] as number[], rows, series);
    const { ops, gaps } = await lineOf([merged[0], ...rows]);
    expect(ops.filter((o) => o.op === "lineTo" || o.op === "moveTo")).toHaveLength(4);
    expect(gaps).toHaveLength(1);
  });
});

const cellAt = (seconds: number, pattern: string, digits = 0): string =>
  formatCalendarCell(seconds, 1_699_999_600, pattern, digits) as string;

describe("plot calendar time (time_display = calendar)", () => {
  // 2023-11-14T22:06:40Z; pinned to UTC so the strings are exact.
  const BASE = 1_699_999_600;
  const PATTERN = "yyyy-MM-dd HH:mm:ss";
  const CAL = { base: BASE, pattern: PATTERN };
  const lineU = (min: number, max: number): uPlot =>
    ({
      data: [[min, max]],
      series: [{}, {}],
      width: 700,
      height: 400,
      bbox: { left: 40, top: 30, width: 600, height: 300 },
      ctx: { canvas: { width: 700, height: 400 } },
      scales: { x: { min, max } },
      valToPos: (v: number, axis: string) => (axis === "x" ? 40 + v * 10 : 330 - v),
    }) as unknown as uPlot;
  const BOX = { left: 40, top: 30, width: 600, height: 300, ratio: 1 };

  beforeEach(() => {
    vi.stubEnv("TZ", "UTC");
  });
  afterEach(() => {
    vi.unstubAllEnvs();
  });

  it("labels ticks with the window's time of day, not elapsed seconds", () => {
    const w = calendarWindow(BASE + 0, BASE + 10, BASE, PATTERN);
    expect(w).not.toBeNull();
    const labels = xTickLabels([0, 5, 10], 0, 10, CAL);
    expect(labels).toEqual([0, 5, 10].map((v) => cellAt(BASE + v, w!.tickPattern)));
    expect(labels[0]).toMatch(/^06:40/);
  });

  it("dates the first tick and each tick that starts a new day", () => {
    expect(xTickLabels([0, 3600, 7200, 10800], 0, 10800, CAL)).toEqual([
      "14 22:06:40",
      "23:06:40",
      "15 00:06:40",
      "01:06:40",
    ]);
    // A one-day window dates no tick: the title names the day.
    expect(xTickLabels([0, 3600], 0, 3600, CAL)).toEqual(["22:06:40.0", "23:06:40.0"]);
  });

  it("dates the hovered time, as short as the window allows", () => {
    const { ctx, ops } = recorder();
    drawXAxisTimeLabel(ctx, lineU(0, 7200), { ...BOX, hoverX: 7200, calendar: CAL });
    expect(ops.find((o) => o.op === "fillText")?.args[0]).toBe(
      "Time on 2023-11-14 and 2023-11-15 · 15 00:06:40.0",
    );
  });

  it("keeps elapsed ticks without a calendar reading", () => {
    expect(xTickLabels([0, 5, 10], 0, 10, null)).toEqual(
      [0, 5, 10].map((v) => formatElapsed(v, fracDigitsForSpan(10))),
    );
  });

  it("names the date in the axis label for a one-day window", () => {
    const { ctx, ops } = recorder();
    drawXAxisTimeLabel(ctx, lineU(0, 10), { ...BOX, hoverX: null, calendar: CAL });
    expect(ops.find((o) => o.op === "fillText")?.args[0]).toBe("Time on 2023-11-14");
  });

  it("names both dates for a window across midnight", () => {
    const { ctx, ops } = recorder();
    drawXAxisTimeLabel(ctx, lineU(0, 7200), { ...BOX, hoverX: null, calendar: CAL });
    expect(ops.find((o) => o.op === "fillText")?.args[0]).toBe(
      "Time on 2023-11-14 and 2023-11-15",
    );
  });

  it("appends the hovered time of day to the title", () => {
    const { ctx, ops } = recorder();
    drawXAxisTimeLabel(ctx, lineU(0, 10), { ...BOX, hoverX: 2, calendar: CAL });
    const text = ops.find((o) => o.op === "fillText")?.args[0] as string;
    expect(text.startsWith("Time on 2023-11-14 · ")).toBe(true);
    expect(text).toContain("06:42");
  });

  it("reads the hovered time with its hour when the ticks drop it", () => {
    // A window inside one hour ticks as mm:ss; the cursor still names
    // the hour.
    expect(calendarWindow(BASE + 0, BASE + 10, BASE, PATTERN)?.tickPattern).toMatch(/^mm:ss/);
    const { ctx, ops } = recorder();
    drawXAxisTimeLabel(ctx, lineU(0, 10), { ...BOX, hoverX: 2, calendar: CAL });
    const text = ops.find((o) => o.op === "fillText")?.args[0] as string;
    expect(text.split(" · ")[1]).toMatch(/^14 22:06:42/);
  });

  it("keeps the elapsed label on a relative timeline", () => {
    const { ctx, ops } = recorder();
    drawXAxisTimeLabel(ctx, lineU(0, 10), { ...BOX, hoverX: null, calendar: null });
    expect(ops.find((o) => o.op === "fillText")?.args[0]).toBe("time (s)");
  });

  it("reads A and B as calendar cells while Δt stays a duration", () => {
    const box = { left: 0, width: 400, gutterTop: 210, gutter: 17, xDigits: 3, ratio: 1 };
    const cal = recorder();
    drawTimeCursorChips(cal.ctx, lineU(0, 40), { ...box, cursorXa: 1, cursorXb: 19, calendar: CAL });
    const texts = cal.ops.filter((o) => o.op === "fillText").map((o) => String(o.args[0]));
    expect(texts).toContain(`A ${cellAt(BASE + 1, PATTERN, 3)}`);
    expect(texts).toContain(`B ${cellAt(BASE + 19, PATTERN, 3)}`);
    const el = recorder();
    drawTimeCursorChips(el.ctx, lineU(0, 40), { ...box, cursorXa: 1, cursorXb: 19 });
    const dt = (r: ReturnType<typeof recorder>) =>
      r.ops
        .filter((x) => x.op === "fillText")
        .map((x) => String(x.args[0]))
        .find((t) => t.startsWith("Δt"));
    expect(dt(cal)).toBeDefined();
    expect(dt(cal)).toBe(dt(el));
  });

  it("plotTimeText is the elapsed reading without a calendar", () => {
    expect(plotTimeText(1.5, 3, null)).toBe(formatElapsed(1.5, 3));
    expect(plotTimeText(1.5, 3, CAL)).toBe(cellAt(BASE + 1.5, PATTERN, 3));
  });

  it("swaps the hover tooltip to elapsed time in calendar mode", () => {
    const chip = { t: 3.25, left: 100, top: 210, width: 50, height: 17 };
    expect(timeHoverTooltip(120, 215, [chip], BASE, PATTERN, "calendar")).toBe(formatElapsed(3.25));
    expect(timeHoverTooltip(120, 215, [chip], BASE, PATTERN, "elapsed")).toBe(
      formatCalendarTime(BASE + 3.25, BASE, PATTERN),
    );
    expect(timeHoverTooltip(120, 215, [chip], 5, PATTERN, "calendar")).toBeNull();
  });
});
