import { afterAll, describe, expect, it, vi } from "vitest";

import {
  calendarWindow,
  formatBytes,
  formatCalendarCell,
  formatCalendarTime,
  formatCanIdHex,
  formatData,
  formatDurationSeconds,
  formatElapsed,
  formatFrameCount,
  formatId,
  formatSignalValue,
  formatTimestamp,
  fracDigitsForSpan,
  hasWallClockAnchor,
} from "./format";
import type { TraceFrameRecord } from "./types";

describe("formatCanIdHex", () => {
  it("pads a standard id to 3 hex digits", () => {
    expect(formatCanIdHex(0x100, false)).toBe("100");
    expect(formatCanIdHex(0, false)).toBe("000");
  });

  it("pads an extended id to 8 hex digits", () => {
    expect(formatCanIdHex(0x100, true)).toBe("00000100");
    expect(formatCanIdHex(0x1fffffff, true)).toBe("1FFFFFFF");
  });
});

describe("formatId", () => {
  it("prefixes a standard id with s: and 3 hex digits", () => {
    const frame = { id: 0x100, extended: false } as TraceFrameRecord;
    expect(formatId(frame, "hex")).toBe(`s:${formatCanIdHex(0x100, false)}`);
    expect(formatId(frame, "hex")).toBe("s:100");
  });

  it("prefixes an extended id with x: and 8 hex digits", () => {
    const frame = { id: 0x100, extended: true } as TraceFrameRecord;
    expect(formatId(frame, "hex")).toBe(`x:${formatCanIdHex(0x100, true)}`);
    expect(formatId(frame, "hex")).toBe("x:00000100");
  });

  it("renders the id in base ten when asked, unpadded", () => {
    // The `can_id_format` setting's other value. Decimal has no
    // natural width, so there is nothing to pad to.
    expect(formatId({ id: 0x100, extended: false } as TraceFrameRecord, "decimal")).toBe("s:256");
    expect(formatId({ id: 0x1fffffff, extended: true } as TraceFrameRecord, "decimal")).toBe(
      "x:536870911",
    );
  });

  it("keeps the s: / x: discriminator in both formats", () => {
    // 11-bit and 29-bit ids overlap numerically, so the prefix is the
    // only thing saying which frame a row is — it is not part of the
    // formatting choice.
    const std = { id: 0x100, extended: false } as TraceFrameRecord;
    const ext = { id: 0x100, extended: true } as TraceFrameRecord;
    for (const format of ["hex", "decimal"] as const) {
      expect(formatId(std, format).startsWith("s:")).toBe(true);
      expect(formatId(ext, format).startsWith("x:")).toBe(true);
      expect(formatId(std, format)).not.toBe(formatId(ext, format));
    }
  });
});

describe("formatBytes", () => {
  it("renders space-separated uppercase hex bytes", () => {
    expect(formatBytes([0, 0xab, 255])).toBe("00 AB FF");
  });

  it("renders an empty payload as an empty string", () => {
    expect(formatBytes([])).toBe("");
  });
});

describe("formatData", () => {
  it("formats a frame's payload the same way as formatBytes", () => {
    const frame = { data: [1, 2, 0xff] } as TraceFrameRecord;
    expect(formatData(frame)).toBe(formatBytes(frame.data));
    expect(formatData(frame)).toBe("01 02 FF");
  });
});

describe("formatElapsed", () => {
  it("shows only seconds (no leading zero) below a minute, 4 decimals", () => {
    expect(formatElapsed(0)).toBe("0.0000");
    expect(formatElapsed(5.871)).toBe("5.8710");
    expect(formatElapsed(59.99991)).toBe("59.9999");
  });

  it("adds minutes once past 60s, zero-padding the seconds", () => {
    expect(formatElapsed(65.5)).toBe("1:05.5000");
    expect(formatElapsed(600)).toBe("10:00.0000");
  });

  it("adds hours and days only when the magnitude needs them", () => {
    expect(formatElapsed(3661.5)).toBe("1:01:01.5000");
    expect(formatElapsed(90061.5)).toBe("1:01:01:01.5000");
  });

  it("carries fractional rounding instead of emitting a 60s segment", () => {
    // 59.99996 → 60.0000 would be wrong; it must roll to 1:00.0000.
    expect(formatElapsed(59.99996)).toBe("1:00.0000");
  });

  it("renders a (defensive) negative elapsed with a leading minus", () => {
    expect(formatElapsed(-1.25)).toBe("-1.2500");
  });

  it("renders the requested number of fractional digits", () => {
    expect(formatElapsed(5.871, 6)).toBe("5.871000");
    expect(formatElapsed(65.5, 5)).toBe("1:05.50000");
    expect(formatElapsed(0.1234567, 7)).toBe("0.1234567");
    expect(formatElapsed(0, 9)).toBe("0.000000000");
  });

  it("carries fractional rounding into the minutes segment at any precision", () => {
    expect(formatElapsed(59.9999996, 6)).toBe("1:00.000000");
    expect(formatElapsed(59.9999999996, 9)).toBe("1:00.000000000");
  });

  it("drops the trailing dot at 0 fractional digits", () => {
    expect(formatElapsed(5.871, 0)).toBe("6");
    expect(formatElapsed(3661.5, 0)).toBe("1:01:02");
  });
});

describe("fracDigitsForSpan", () => {
  it("gives the trace's 4-digit default at a 1 s span", () => {
    expect(fracDigitsForSpan(1)).toBe(4);
  });

  it("drops one digit per decade of zoom out, down to 0 at an hour", () => {
    expect(fracDigitsForSpan(10)).toBe(3);
    expect(fracDigitsForSpan(60)).toBe(3);
    expect(fracDigitsForSpan(600)).toBe(2);
    expect(fracDigitsForSpan(3600)).toBe(1);
    expect(fracDigitsForSpan(86_400)).toBe(0);
  });

  it("adds one digit per decade of zoom below a 1 s span", () => {
    expect(fracDigitsForSpan(0.5)).toBe(5);
    expect(fracDigitsForSpan(0.1)).toBe(5);
    expect(fracDigitsForSpan(0.05)).toBe(6);
    expect(fracDigitsForSpan(0.001)).toBe(7);
  });

  it("caps at 9 digits (nanosecond resolution)", () => {
    expect(fracDigitsForSpan(1e-7)).toBe(9);
  });

  it("falls back to 4 for degenerate spans", () => {
    expect(fracDigitsForSpan(0)).toBe(4);
    expect(fracDigitsForSpan(-5)).toBe(4);
    expect(fracDigitsForSpan(NaN)).toBe(4);
    expect(fracDigitsForSpan(Infinity)).toBe(4);
  });
});

describe("formatDurationSeconds", () => {
  it("renders plain seconds with trailing zeros trimmed — no SI scaling", () => {
    expect(formatDurationSeconds(0.05)).toBe("0.05 s");
    expect(formatDurationSeconds(0.00003)).toBe("0.00003 s");
    expect(formatDurationSeconds(1.5)).toBe("1.5 s");
  });

  it("drops the decimal point for whole seconds", () => {
    expect(formatDurationSeconds(2)).toBe("2 s");
    expect(formatDurationSeconds(0)).toBe("0 s");
  });

  it("keeps seconds even for long durations (no mm:ss segments)", () => {
    expect(formatDurationSeconds(90.25)).toBe("90.25 s");
  });

  it("renders a signed duration as-is", () => {
    expect(formatDurationSeconds(-0.25)).toBe("-0.25 s");
  });

  it("rounds at nanosecond resolution", () => {
    expect(formatDurationSeconds(0.1234567894)).toBe("0.123456789 s");
  });

  it("renders a dash for missing values", () => {
    expect(formatDurationSeconds(null)).toBe("—");
    expect(formatDurationSeconds(undefined)).toBe("—");
    expect(formatDurationSeconds(NaN)).toBe("—");
  });

  it("rounds to a given precision instead of nanoseconds, trimming the same way", () => {
    expect(formatDurationSeconds(2, 2)).toBe("2 s");
    expect(formatDurationSeconds(2.5, 2)).toBe("2.5 s");
    expect(formatDurationSeconds(0.05, 2)).toBe("0.05 s");
    expect(formatDurationSeconds(1.239, 2)).toBe("1.24 s");
  });

  it("leaves whole seconds alone at 0 fractional digits (no spurious trim)", () => {
    expect(formatDurationSeconds(20, 0)).toBe("20 s");
    expect(formatDurationSeconds(100, 0)).toBe("100 s");
  });
});

describe("formatTimestamp", () => {
  it("renders elapsed seconds since the base origin", () => {
    expect(formatTimestamp(125.5, 100)).toBe("25.5000");
    expect(formatTimestamp(100, 100)).toBe("0.0000");
  });

  it("falls back to the raw timestamp when there is no base yet", () => {
    expect(formatTimestamp(7.5, null)).toBe("7.5000");
  });
});

describe("formatCalendarTime", () => {
  // The rendered string is locale-dependent (the tooltip follows the
  // machine's own zone, so these must not pin one), but the *instant* it
  // names is not: the same epoch second in two zones has to come out as
  // two different wall clocks, nine hours apart and across a date
  // boundary. Node re-reads `TZ` on assignment, so each test stubs the
  // zone it needs and the suite restores the machine's own at the end.
  afterAll(() => {
    vi.unstubAllEnvs();
  });

  // 2023-11-14T22:13:20.123Z — 07:13 the next morning in Tokyo.
  const instant = 1_700_000_000.123;
  const anchor = 1_699_999_000;
  const DEFAULT_PATTERN = "yyyy-MM-dd HH:mm:ss";

  it("renders the default pattern at the machine's own offset", () => {
    vi.stubEnv("TZ", "UTC");
    expect(formatCalendarTime(instant, anchor, DEFAULT_PATTERN)).toBe("2023-11-14 22:13:20");

    vi.stubEnv("TZ", "Asia/Tokyo");
    // Nine hours on: the next calendar day, 07:13.
    expect(formatCalendarTime(instant, anchor, DEFAULT_PATTERN)).toBe("2023-11-15 07:13:20");
  });

  it("renders a custom pattern, zone name included", () => {
    vi.stubEnv("TZ", "Asia/Tokyo");
    expect(formatCalendarTime(instant, anchor, "dd/MM/yyyy HH:mm:ss.SSS zzz")).toBe(
      "15/11/2023 07:13:20.123 GMT+9",
    );
  });

  it("has no instant to name when the session has no wall-clock origin", () => {
    expect(formatCalendarTime(instant, null, DEFAULT_PATTERN)).toBeNull();
  });

  it("has no instant to name when the origin is a capture-relative timeline", () => {
    // A BLF with no measurement start time anchors the session on its
    // first frame, whose timestamps run from the file's own zero — a
    // handful of seconds, never a wall clock.
    expect(formatCalendarTime(0.05, 0.05, DEFAULT_PATTERN)).toBeNull();
    expect(formatCalendarTime(3600, 0, DEFAULT_PATTERN)).toBeNull();
  });
});

describe("formatCalendarCell", () => {
  // Pinned to UTC: the cell renders the machine's own zone, and these
  // vectors are exact strings.
  afterAll(() => {
    vi.unstubAllEnvs();
  });
  // 2023-11-14T22:13:20Z.
  const base = 1_700_000_000;
  const PATTERN = "yyyy-MM-dd HH:mm:ss";

  it("renders the whole pattern, then the elapsed column's fraction", () => {
    vi.stubEnv("TZ", "UTC");
    expect(formatCalendarCell(base + 0.12345, base, PATTERN, 4)).toBe("2023-11-14 22:13:20.1235");
    expect(formatCalendarCell(base + 0.5, base, "dd/MM/yyyy HH:mm:ss", 4)).toBe(
      "14/11/2023 22:13:20.5000",
    );
  });

  it("rounds the fraction, carrying into every field above it", () => {
    vi.stubEnv("TZ", "UTC");
    expect(formatCalendarCell(base + 0.99994, base, PATTERN, 4)).toBe("2023-11-14 22:13:20.9999");
    // second, minute, hour, day, year
    expect(formatCalendarCell(base + 0.99996, base, PATTERN, 4)).toBe("2023-11-14 22:13:21.0000");
    expect(formatCalendarCell(base + 39.99996, base, PATTERN, 4)).toBe("2023-11-14 22:14:00.0000");
    expect(formatCalendarCell(base + 1599.99996, base, PATTERN, 4)).toBe("2023-11-14 22:40:00.0000");
    expect(formatCalendarCell(base + 6399.99996, base, PATTERN, 4)).toBe("2023-11-15 00:00:00.0000");
    const newYearsEve = 1_798_761_599; // 2026-12-31T23:59:59Z
    expect(formatCalendarCell(newYearsEve + 0.99996, newYearsEve, PATTERN, 4)).toBe(
      "2027-01-01 00:00:00.0000",
    );
  });

  it("carries the appended fraction into the am/pm flip", () => {
    vi.stubEnv("TZ", "UTC");
    const noon = 1_788_609_599; // 2026-09-05T11:59:59Z
    expect(formatCalendarCell(noon + 0.99996, noon, "h:mm:ss a", 4)).toBe("12:00:00 PM.0000");
  });

  it("agrees with the elapsed column in the last digit", () => {
    vi.stubEnv("TZ", "UTC");
    for (const frac of [0.12346, 0.123449, 0.99996, 0.00004, 0.00006]) {
      const elapsed = formatElapsed(frac).replace(/^.*\./, "");
      const calendar = formatCalendarCell(base + frac, base, PATTERN, 4)!.replace(/^.*\./, "");
      expect(calendar).toBe(elapsed);
    }
  });

  it("appends nothing at zero fraction digits", () => {
    vi.stubEnv("TZ", "UTC");
    expect(formatCalendarCell(base + 0.5, base, PATTERN, 0)).toBe("2023-11-14 22:13:20");
  });

  it("gives a pattern that has its own S field no second fraction", () => {
    vi.stubEnv("TZ", "UTC");
    expect(formatCalendarCell(base + 0.12345, base, "HH:mm:ss.SSS", 4)).toBe("22:13:20.123");
    // How a plot tick renders: `calendarWindow`'s pattern, no extra digits.
    expect(formatCalendarCell(base + 0.12345, base, "mm:ss.SSSS", 0)).toBe("13:20.1235");
  });

  it("renders the machine's own zone", () => {
    vi.stubEnv("TZ", "Asia/Tokyo");
    expect(formatCalendarCell(base + 0.25, base, PATTERN, 4)).toBe("2023-11-15 07:13:20.2500");
  });

  it("has nothing to show without a wall-clock anchor", () => {
    expect(formatCalendarCell(base, null, PATTERN, 4)).toBeNull();
    expect(formatCalendarCell(3.5, 0, PATTERN, 4)).toBeNull();
  });
});

describe("calendarWindow", () => {
  afterAll(() => {
    vi.unstubAllEnvs();
  });
  // 2023-11-14T22:13:20Z.
  const base = 1_700_000_000;
  const PATTERN = "yyyy-MM-dd HH:mm:ss";
  const DAY = 86_400;

  it("drops the hour when the whole window sits in one hour", () => {
    vi.stubEnv("TZ", "UTC");
    expect(calendarWindow(base, base + 1, base, PATTERN)).toEqual({
      tickPattern: "mm:ss.SSSS",
      datedTickPattern: null,
      cursorPattern: "dd HH:mm:ss.SSSS",
      title: "Time on 2023-11-14",
    });
    // Zoomed in: more fraction digits, never fewer than minutes.
    expect(calendarWindow(base, base + 0.0625, base, PATTERN)).toMatchObject({
      tickPattern: "mm:ss.SSSSSS",
      title: "Time on 2023-11-14",
    });
  });

  it("keeps the hour once the window crosses one", () => {
    vi.stubEnv("TZ", "UTC");
    // 22:59:59 to 23:00:01.
    expect(calendarWindow(base + 2_799, base + 2_801, base, PATTERN)).toMatchObject({
      tickPattern: "HH:mm:ss.SSSS",
      datedTickPattern: null,
      title: "Time on 2023-11-14",
    });
  });

  it("names both dates of a window across midnight", () => {
    vi.stubEnv("TZ", "UTC");
    // 22:13:20 to 00:13:20 the next day.
    expect(calendarWindow(base, base + 7_200, base, PATTERN)).toEqual({
      tickPattern: "HH:mm:ss.S",
      datedTickPattern: "dd HH:mm:ss.S",
      cursorPattern: "dd HH:mm:ss.S",
      title: "Time on 2023-11-14 and 2023-11-15",
    });
  });

  it("gives a dated tick the shortest date the window needs", () => {
    vi.stubEnv("TZ", "UTC");
    const dated = (days: number, pattern = PATTERN) =>
      calendarWindow(base, base + days * DAY, base, pattern)?.datedTickPattern;
    // Inside one month: the day alone.
    expect(dated(3)).toBe("dd HH:mm:ss");
    // 14 Nov to 14 Dec, one year: month and day.
    expect(dated(30)).toBe("MM-dd HH:mm:ss");
    // Into January: the year too.
    expect(dated(60)).toBe("yyyy-MM-dd HH:mm:ss");
    // The user's own fields, order and separators; never the weekday.
    expect(dated(3, "EEE dd MMM yyyy 'at' HH:mm:ss")).toBe("dd HH:mm:ss");
    expect(dated(30, "EEE dd MMM yyyy 'at' HH:mm:ss")).toBe("dd MMM HH:mm:ss");
    expect(dated(60, "MM/dd/yyyy HH:mm")).toBe("MM/dd/yyyy HH:mm:ss");
    // Literal letters stay literal.
    const quoted = dated(30, "dd 'of' MMM, HH:mm");
    expect(formatCalendarCell(base + DAY, base, quoted!, 0)).toBe("15 of Nov 22:13:20");
    // A pattern with no day field falls back to yyyy-MM-dd's.
    expect(dated(3, "HH:mm:ss.SSS")).toBe("dd HH:mm:ss");
    expect(dated(30, "MMM yyyy")).toBe("MM-dd HH:mm:ss");
  });

  it("dates the cursor on every window, as short as the ticks' date", () => {
    vi.stubEnv("TZ", "UTC");
    const cursor = (days: number) =>
      calendarWindow(base, base + days * DAY, base, PATTERN)?.cursorPattern;
    // One hour, one day: the day, and the hour the ticks drop.
    expect(calendarWindow(base, base + 60, base, PATTERN)?.cursorPattern).toMatch(/^dd HH:mm:ss/);
    expect(cursor(3)).toBe("dd HH:mm:ss");
    expect(cursor(30)).toBe("MM-dd HH:mm:ss");
    expect(cursor(60)).toBe("yyyy-MM-dd HH:mm:ss");
  });

  it("names the end dates of a window over three or more", () => {
    vi.stubEnv("TZ", "UTC");
    expect(calendarWindow(base, base + 3 * DAY, base, PATTERN)).toMatchObject({
      tickPattern: "HH:mm:ss",
      title: "Time between 2023-11-14, 2023-11-17",
    });
  });

  it("renders dates through the date part of the user's pattern", () => {
    vi.stubEnv("TZ", "UTC");
    expect(calendarWindow(base, base + 1, base, "EEE dd MMM yyyy, HH:mm:ss")?.title).toBe(
      "Time on Tue 14 Nov 2023",
    );
    // A time field inside the date run reads as a plain space.
    expect(calendarWindow(base, base + 1, base, "dd HH:mm MMM")?.title).toBe("Time on 14 Nov");
  });

  it("falls back to yyyy-MM-dd when the pattern has no date field", () => {
    vi.stubEnv("TZ", "UTC");
    expect(calendarWindow(base, base + 1, base, "HH:mm:ss.SSS")?.title).toBe(
      "Time on 2023-11-14",
    );
  });

  it("reads dates in the machine's own zone", () => {
    vi.stubEnv("TZ", "Asia/Tokyo");
    // 07:13:20 to 08:13:20 on the 15th, local.
    expect(calendarWindow(base, base + 3_600, base, PATTERN)).toMatchObject({
      tickPattern: "HH:mm:ss.S",
      title: "Time on 2023-11-15",
    });
  });

  it("has nothing to show without a wall-clock anchor", () => {
    expect(calendarWindow(base, base + 1, null, PATTERN)).toBeNull();
    expect(calendarWindow(0, 10, 0, PATTERN)).toBeNull();
  });
});

describe("hasWallClockAnchor", () => {
  it("accepts a real capture's origin and rejects the anchorless cases", () => {
    expect(hasWallClockAnchor(1_700_000_000)).toBe(true);
    expect(hasWallClockAnchor(null)).toBe(false);
    expect(hasWallClockAnchor(0)).toBe(false);
    expect(hasWallClockAnchor(0.05)).toBe(false);
  });
});

describe("formatFrameCount", () => {
  it("shows just the total before any eviction (floor at 0)", () => {
    expect(formatFrameCount(1234, 0)).toBe("1,234 frames");
  });

  it("shows retained of total once the windowed-ring floor has advanced", () => {
    // 9,412,008 appended, floor at 8,924,777 → 487,231 still retained.
    expect(formatFrameCount(9_412_008, 8_924_777)).toBe(
      "487,231 of 9,412,008 frames",
    );
  });

  it("clamps a floor at or past the total to zero retained", () => {
    // A stale floor (a Clear left it for a tick) must never go negative.
    expect(formatFrameCount(500, 600)).toBe("0 of 500 frames");
  });
});

// The unit and the `VAL_` label are elements beside the value, not part
// of this string — that separation is asserted in
// `SignalValueCell.dom.test.tsx`.
describe("formatSignalValue", () => {
  it("renders a raw bit field in hex", () => {
    // The host flags raw fields (unscaled, unitless, no VAL_ table):
    // ids, serials, bit patterns — read as a bit pattern, not a number.
    expect(formatSignalValue(0xdeadbeef, true)).toBe("0xDEADBEEF");
    // A 64-bit raw field: what made the original report unreadable.
    expect(formatSignalValue(2 ** 62, true)).toBe("0x4000000000000000");
  });

  it("puts the sign outside the hex digits of a signed raw field", () => {
    expect(formatSignalValue(-5, true)).toBe("-0x5");
  });

  it("keeps a scaled signal in decimal", () => {
    // 1000 rpm must not read as 0x3E8.
    expect(formatSignalValue(1000)).toBe("1000");
    expect(formatSignalValue(1165.25)).toBe("1165.25");
  });

  it("never renders an exact integer in scientific notation", () => {
    // Digit-exact values stay digit-exact however large, hex flag or not.
    expect(formatSignalValue(12_345_678)).toBe("12345678");
    expect(formatSignalValue(9_000_000)).toBe("9000000");
    expect(formatSignalValue(2 ** 62)).toBe("4611686018427387904");
  });

  it("still uses scientific notation for extreme non-integers", () => {
    expect(formatSignalValue(1_234_567.5)).toBe("1.235e+6");
    expect(formatSignalValue(0.0001)).toBe("1.000e-4");
  });
});
