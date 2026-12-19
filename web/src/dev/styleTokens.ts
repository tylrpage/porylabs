// The site's colour tokens (M6.1), derived in OKLCH from two seat hues, cyan (you) and pink
// (the opponent), a neutral accent for selection and a gold for the log's note and goal
// marks, never picked as hex. The values live in `:root` in index.css as light-dark()
// pairs; StylePage.test.tsx checks they match what this file derives, so a change starts
// here and is copied there (`tokensCss()` prints the block).

export type Theme = 'light' | 'dark'

// Porygon's own pair: a sky cyan and a salmon-leaning pink.
const CYAN = 215
const PINK = 5
const WARN = 80
const GOLD = 85
// Neutrals: pure grey, no tint (a blue tint read as the whole site being cold).
const NEUTRAL = { h: 0, c: 0 }

/** Linear sRGB of an OKLCH colour (Björn Ottosson's OKLab matrices). */
function linearRgb(l: number, c: number, h: number): [number, number, number] {
  const a = c * Math.cos((h * Math.PI) / 180)
  const b = c * Math.sin((h * Math.PI) / 180)
  const l_ = (l + 0.3963377774 * a + 0.2158037573 * b) ** 3
  const m_ = (l - 0.1055613458 * a - 0.0638541728 * b) ** 3
  const s_ = (l - 0.0894841775 * a - 1.291485548 * b) ** 3
  return [
    4.0767416621 * l_ - 3.3077115913 * m_ + 0.2309699292 * s_,
    -1.2684380046 * l_ + 2.6097574011 * m_ - 0.3413193965 * s_,
    -0.0041960863 * l_ - 0.7034186147 * m_ + 1.707614701 * s_,
  ]
}

function inGamut(l: number, c: number, h: number) {
  return linearRgb(l, c, h).every((v) => v >= -0.0001 && v <= 1.0001)
}

/** An OKLCH colour, its chroma lowered as far as sRGB needs so the hue never shifts. */
export function oklch(l: number, c: number, h: number) {
  let lo = 0
  let hi = c
  if (!inGamut(l, c, h)) {
    for (let i = 0; i < 20; i++) {
      const mid = (lo + hi) / 2
      if (inGamut(l, mid, h)) lo = mid
      else hi = mid
    }
    c = lo
  }
  const chroma = Math.round(c * 1000) / 1000
  // A grey has no hue: `none`, so color-mix() in oklch keeps the other colour's hue instead of
  // swinging round the wheel towards hue 0 (cyan mixed with grey came out purple).
  return `oklch(${l} ${chroma} ${chroma === 0 ? 'none' : h})`
}

/** The colour tokens of one theme. */
export function tokens(theme: Theme): Record<string, string> {
  const dark = theme === 'dark'
  const neutral = (l: number) => oklch(l, NEUTRAL.c, NEUTRAL.h)
  const c = 0.1
  // Pastel fills (bright, light), a line colour a step darker for outlines and borders that
  // must show on the background, and a text colour that reads on it.
  // Light mode takes more chroma: on a near-white page the same strength reads faded.
  const strong = (h: number, chroma: number) =>
    dark ? oklch(0.83, chroma, h) : oklch(0.8, chroma * 1.35, h)
  const line = (h: number, chroma: number) =>
    dark ? oklch(0.8, chroma, h) : oklch(0.68, chroma * 1.6, h)
  const text = (h: number, chroma: number) =>
    dark ? oklch(0.87, chroma * 0.9, h) : oklch(0.5, chroma * 1.6, h)
  const back = (l: number, chroma: number, h: number) =>
    oklch(Math.round((l + (dark ? -0.07 : 0.09)) * 100) / 100, chroma, h)
  return {
    '--bg': neutral(dark ? 0.17 : 0.985),
    '--surface': neutral(dark ? 0.215 : 1),
    '--mat': neutral(dark ? 0.195 : 0.96),
    '--text': neutral(dark ? 0.95 : 0.2),
    '--muted': neutral(dark ? 0.72 : 0.48),
    '--border': neutral(dark ? 0.34 : 0.89),
    // The accent marks selection, focus and the current page or tab, in grey: the seat hues
    // are the only colours, so blue always means you. Its fill is the text colour (the
    // primary button), its line a step lighter than the text, and the text on it the page's.
    '--accent': neutral(dark ? 0.92 : 0.25),
    '--accent-line': neutral(dark ? 0.7 : 0.5),
    '--accent-text': neutral(dark ? 0.95 : 0.2),
    '--on-accent': neutral(dark ? 0.17 : 0.985),
    '--tertiary': strong(PINK, c),
    '--tertiary-text': text(PINK, c),
    // Text on the pastel pink fill: dark in both themes.
    '--on-tertiary': neutral(0.2),
    // Seats are a touch stronger than the accents: they're for telling players apart.
    '--you': strong(CYAN, 0.11),
    '--you-line': line(CYAN, 0.11),
    '--you-text': text(CYAN, 0.11),
    '--opp': strong(PINK, 0.11),
    '--opp-line': line(PINK, 0.11),
    '--opp-text': text(PINK, 0.11),
    // Status in the seat hues: good is cyan, bad is pink.
    '--good': text(CYAN, 0.14),
    '--bad': text(PINK, 0.17),
    '--warn': text(WARN, 0.14),
    // The note and goal icons. A bright yellow in light mode, far lighter than a text shade,
    // which turns gold brown; an icon needs less contrast than text.
    '--mark': dark ? text(GOLD, 0.14) : oklch(0.8, 0.14, GOLD),
    // Card backs, by seat: slate blue for you, rose slate (the same darkness and strength on
    // the pink hue) for the opponent. The edge outlines the p; the rim, lighter than the
    // field, is the card's border, so its edge shows on the mat. A shade lighter in light
    // mode and darker in dark, so they sit with the page rather than stand out from it.
    '--back-you': back(0.33, 0.035, 255),
    '--back-you-edge': back(0.25, 0.03, 255),
    '--back-opp': back(0.33, 0.035, 5),
    '--back-opp-edge': back(0.25, 0.03, 5),
    '--back-you-rim': back(0.45, 0.05, 255),
    '--back-opp-rim': back(0.45, 0.05, 5),
    '--back-light': neutral(0.99),
  }
}

/** The tokens as the `:root` declarations in index.css: light-dark() where the themes differ. */
export function tokensCss(): string {
  const light = tokens('light')
  const dark = tokens('dark')
  return Object.keys(light)
    .map((name) =>
      light[name] === dark[name]
        ? `  ${name}: ${light[name]};`
        : `  ${name}: light-dark(${light[name]}, ${dark[name]});`,
    )
    .join('\n')
}
