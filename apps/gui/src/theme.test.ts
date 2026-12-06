import { describe, expect, it } from "vitest";

import css from "./index.css?raw";
import { THEMES, TOKEN_MIRROR } from "./theme";

/// Where each theme's token block ends in `index.css`. A block runs from
/// the end of the previous one to its own marker comment, so a `--x`
/// declared in an ordinary rule further down the file can't be mistaken
/// for a token declaration.
const BLOCK_END: Record<string, string> = {
  dark: "/* === end theme tokens === */",
  light: "/* === end light theme tokens === */",
  lighthk: "/* === end lighthk theme tokens === */",
  realdark: "/* === end realdark theme tokens === */",
  llama: "/* === end llama theme tokens === */",
};

/// Custom properties one theme's block declares, by name.
function cssTokens(themeName: string): Map<string, string> {
  const marker = BLOCK_END[themeName];
  const end = css.indexOf(marker);
  expect(end, `no ${themeName} token block in index.css`).toBeGreaterThan(-1);
  // The dark block starts at the top of the file; every later block
  // starts where its predecessor's marker left off.
  const names = Object.keys(BLOCK_END);
  const prev = names[names.indexOf(themeName) - 1];
  const start = prev == null ? 0 : css.indexOf(BLOCK_END[prev]);
  const block = css.slice(start, end);
  const tokens = new Map<string, string>();
  for (const m of block.matchAll(/^\s*(--[a-z0-9-]+):\s*([^;]+);/gm)) {
    tokens.set(m[1], m[2].trim());
  }
  return tokens;
}

/// Roles whose value is the same under every theme, and why. They are
/// all colors that sit on a *solid* of their own — a filled badge, a
/// selected row's accent fill, a focus ring drawn over both — so the
/// surface underneath them doesn't change with the theme and neither
/// should they.
const THEME_INDEPENDENT = [
  "--text-on-accent",
  "--text-on-solid",
  "--accent-selected-bg",
  "--danger-badge",
  "--border-search-focus",
];

/// The blocks that override `:root` — every theme but dark, which is
/// what `:root` itself declares.
const OVERRIDES = Object.keys(BLOCK_END).filter((n) => n !== "dark");

describe("the stylesheet's theme blocks", () => {
  // A theme is a set of *values* for one fixed set of roles. A block
  // that omits a token silently falls back to the dark value it
  // overrides — a dark remnant no rule and no grep would show — and one
  // that invents a token names a role nothing reads.
  it.each(OVERRIDES)("%s declares the same roles as dark, in the same order", (name) => {
    const dark = [...cssTokens("dark").keys()];
    expect(dark.length).toBeGreaterThan(100);
    expect([...cssTokens(name).keys()]).toEqual(dark);
  });

  // Anything else carried over from dark is a remnant, not a decision.
  it.each(OVERRIDES)(
    "%s re-values every role except the ones that are theme-independent",
    (name) => {
      const dark = cssTokens("dark");
      for (const [token, value] of cssTokens(name)) {
        if (THEME_INDEPENDENT.includes(token)) {
          expect(value, `${token} claims to be theme-independent`).toBe(dark.get(token));
          continue;
        }
        expect(value, `${token} is unchanged from dark`).not.toBe(dark.get(token));
      }
    },
  );
});

describe("TOKEN_MIRROR", () => {
  it("names tokens index.css actually declares", () => {
    const tokens = cssTokens("dark");
    expect(tokens.size).toBeGreaterThan(100);
    for (const token of Object.values(TOKEN_MIRROR)) {
      expect(tokens.has(token), `index.css declares no ${token}`).toBe(true);
    }
  });

  // Every theme, against its own block: the mirror is a per-theme
  // promise, so a light value that drifts from `:root[data-theme=light]`
  // fails here exactly as a dark one does.
  it.each(Object.keys(THEMES))(
    "agrees with the %s stylesheet block, so the two color sources can't drift",
    (name) => {
      const tokens = cssTokens(name);
      for (const [key, token] of Object.entries(TOKEN_MIRROR)) {
        const ts = THEMES[name as keyof typeof THEMES][key as keyof typeof TOKEN_MIRROR];
        expect(ts, `theme.${name}.${key} vs ${token}`).toBe(tokens.get(token));
      }
    },
  );
});

describe("themes", () => {
  it("carry slot-matched wheels of the same shape", () => {
    const themes = Object.values(THEMES);
    for (const t of themes) {
      expect(t.signalWheel.length, `${t.name} signal wheel`).toBe(16);
      expect(t.busWheel.length, `${t.name} bus wheel`).toBe(8);
      for (const c of [...t.signalWheel, ...t.busWheel]) {
        expect(c, `${t.name} wheel entry`).toMatch(/^#[0-9a-f]{6}$/);
      }
      expect(new Set(t.signalWheel).size).toBe(t.signalWheel.length);
      expect(new Set(t.busWheel).size).toBe(t.busWheel.length);
    }
  });

  it("each say how solid the lane-label box behind their tile labels is", () => {
    // A number per theme rather than a branch on the name (ADR 0026),
    // same idiom as `laneLabelShadowPasses`: the dark theme's labels read
    // against the tile itself and its box paints nothing, the light
    // themes label on a solid plate. A theme added without a value here
    // would draw a box nobody chose.
    for (const t of Object.values(THEMES)) {
      expect(t.laneLabelBoxOpacity, t.name).toBeGreaterThanOrEqual(0);
      expect(t.laneLabelBoxOpacity, t.name).toBeLessThanOrEqual(1);
    }
    expect(THEMES.dark.laneLabelBoxOpacity).toBe(0);
    expect(THEMES.light.laneLabelBoxOpacity).toBe(1);
    expect(THEMES.lighthk.laneLabelBoxOpacity).toBe(1);
  });

  it("ask for halo passes only where their box does not already carry the label", () => {
    // The two lane-label tokens are not independent (ADR 0026): a solid
    // box is already an opaque plate between the glyphs and the stripes,
    // so the halo is never spent over one. A theme that carried both a
    // box and a pass count would be stating a number nothing can reach —
    // which is exactly what the light themes did until this was pinned.
    for (const t of Object.values(THEMES)) {
      expect(t.laneLabelShadowPasses, t.name).toBeGreaterThanOrEqual(0);
      expect(Number.isInteger(t.laneLabelShadowPasses), t.name).toBe(true);
      if (t.laneLabelBoxOpacity === 1) {
        expect(t.laneLabelShadowPasses, `${t.name} boxed`).toBe(0);
      } else {
        expect(t.laneLabelShadowPasses, `${t.name} unboxed`).toBeGreaterThan(0);
      }
    }
    expect(THEMES.dark.laneLabelShadowPasses).toBe(2);
  });

  it("pick dockview's light chrome exactly when their background is light", () => {
    // Dockview paints its tab strip from its own theme object, so a dark
    // theme on dockview's light chrome (or the reverse) would be the one
    // panel of the window in the wrong scheme.
    const lum = (hex: string) =>
      [1, 3, 5].reduce((s, i, k) => s + [0.2126, 0.7152, 0.0722][k] * parseInt(hex.slice(i, i + 2), 16), 0) / 255;
    for (const t of Object.values(THEMES)) {
      expect(t.dockview === "light", t.name).toBe(lum(t.background) > 0.5);
    }
    // The neutral theme takes dockview's neutral chrome, not the blue one.
    expect(THEMES.realdark.dockview).toBe("dark");
  });

  it("key every theme object by its own name", () => {
    for (const [name, t] of Object.entries(THEMES)) expect(t.name).toBe(name);
  });
});
