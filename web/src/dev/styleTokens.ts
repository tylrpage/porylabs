// The style tile's candidate tokens (M6.1, /dev/style): every colour is derived in OKLCH
// from two hues, cyan (you) and pink (the opponent), so the choices on the tile change a
// few numbers rather than hand-picked hex values. Once the owner picks, the winners move to
// `:root` in index.css and this file keeps only what the tile still needs to show them.

export type Theme = 'light' | 'dark'

export const choices = {
  accent: ['cyan', 'pink'],
  neutrals: ['cool', 'warm', 'grey'],
  status: ['seat', 'classic'],
  corners: ['round', 'cut', 'slant'],
  font: ['chakra', 'oxanium', 'saira', 'grotesk', 'system'],
  highlight: ['outline', 'glow', 'brackets'],
  back: [
    'monogram',
    'mono-slate',
    'mono-indigo',
    'mono-teal',
    'mono-charcoal',
    'mono-seat-rose',
    'mono-seat-plum',
    'split',
    'seat-plain',
    'seat-stripes',
    'seat-frame',
  ],
  pOutline: ['dark', 'light', 'none'],
} as const

export type Choices = { [K in keyof typeof choices]: (typeof choices)[K][number] }

export const defaults: Choices = {
  accent: 'cyan',
  neutrals: 'cool',
  status: 'seat',
  corners: 'cut',
  font: 'chakra',
  highlight: 'outline',
  back: 'mono-seat-rose',
  pOutline: 'dark',
}

export const labels: { [K in keyof Choices]: string } = {
  accent: 'Accent',
  neutrals: 'Neutrals',
  status: 'Status colours',
  corners: 'Corners',
  font: 'Display font',
  highlight: 'Card highlight',
  back: 'Card back',
  pOutline: 'Outline round the p',
}

export const optionLabels: Record<string, string> = {
  cyan: 'Cyan (pink tertiary)',
  pink: 'Pink (cyan tertiary)',
  cool: 'Cool grey',
  warm: 'Warm grey',
  grey: 'Plain grey',
  seat: 'Seat hues (cyan good, pink bad)',
  classic: 'Blue good, red bad',
  round: 'Round (today)',
  cut: 'Cut pair of corners',
  slant: 'Slants on a few elements',
  chakra: 'Chakra Petch',
  oxanium: 'Oxanium',
  saira: 'Saira Semi Condensed',
  grotesk: 'Space Grotesk',
  system: 'System font (today)',
  outline: 'Outline',
  glow: 'Glow',
  brackets: 'Corner brackets',
  monogram: 'Monogram p, cool grey',
  'mono-slate': 'Monogram p, deep slate blue',
  'mono-indigo': 'Monogram p, dusky indigo',
  'mono-teal': 'Monogram p, dark teal grey',
  'mono-charcoal': 'Monogram p, charcoal',
  'mono-seat-rose': 'Monogram p, slate blue / rose slate by seat',
  'mono-seat-plum': 'Monogram p, slate blue / plum by seat',
  dark: 'Dark, the border colour',
  light: 'Light',
  none: 'None',
  split: 'Split cyan and pink',
  'seat-plain': 'By seat, plain',
  'seat-stripes': 'By seat, stripes',
  'seat-frame': 'By seat, framed',
}

export const fontFamilies: Record<Choices['font'], string> = {
  chakra: "'Chakra Petch', system-ui, sans-serif",
  oxanium: "'Oxanium Variable', system-ui, sans-serif",
  saira: "'Saira Semi Condensed', system-ui, sans-serif",
  grotesk: "'Space Grotesk Variable', system-ui, sans-serif",
  system: "system-ui, -apple-system, 'Segoe UI', Roboto, sans-serif",
}

// Porygon's own pair: a sky cyan and a salmon-leaning pink.
const CYAN = 215
const PINK = 5
const BLUE = 250
const RED = 25

const neutralTint = {
  cool: { h: 235, c: 0.012 },
  warm: { h: 60, c: 0.008 },
  grey: { h: 0, c: 0 },
}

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
  return `oklch(${l} ${Math.round(c * 1000) / 1000} ${h})`
}

/** The CSS custom properties for one theme under the given choices. */
export function tokens(theme: Theme, pick: Choices): Record<string, string> {
  const dark = theme === 'dark'
  const n = neutralTint[pick.neutrals]
  const neutral = (l: number) => oklch(l, n.c, n.h)
  const c = 0.1
  const [main, other] = pick.accent === 'cyan' ? [CYAN, PINK] : [PINK, CYAN]
  // Pastel fills (bright, light), a line colour a step darker for outlines and borders that
  // must show on the background, and a text colour that reads on it.
  const strong = (h: number, chroma: number) =>
    dark ? oklch(0.83, chroma, h) : oklch(0.8, chroma, h)
  const line = (h: number, chroma: number) =>
    dark ? oklch(0.8, chroma, h) : oklch(0.68, chroma * 1.2, h)
  const text = (h: number, chroma: number) =>
    dark ? oklch(0.87, chroma * 0.9, h) : oklch(0.5, chroma * 1.2, h)
  const [good, bad] = pick.status === 'seat' ? [CYAN, PINK] : [BLUE, RED]
  return {
    '--bg': neutral(dark ? 0.17 : 0.985),
    '--surface': neutral(dark ? 0.215 : 1),
    '--mat': neutral(dark ? 0.195 : 0.96),
    '--text': neutral(dark ? 0.95 : 0.2),
    '--muted': neutral(dark ? 0.72 : 0.48),
    '--border': neutral(dark ? 0.34 : 0.89),
    '--accent': strong(main, c),
    '--accent-line': line(main, c),
    '--accent-text': text(main, c),
    // Pastel fills are light in both themes, so the text on them is dark in both.
    '--on-accent': neutral(0.2),
    '--tertiary': strong(other, c),
    '--tertiary-text': text(other, c),
    // Seats are a touch stronger than the accents: they.re for telling players apart.
    '--you': strong(CYAN, 0.11),
    '--you-line': line(CYAN, 0.11),
    '--you-text': text(CYAN, 0.11),
    '--opp': strong(PINK, 0.11),
    '--opp-line': line(PINK, 0.11),
    '--opp-text': text(PINK, 0.11),
    '--good': text(good, 0.14),
    '--bad': text(bad, 0.17),
    '--warn': text(80, 0.14),
    // The monogram card back: a cool grey field, darker in dark mode so it doesn't glow.
    '--back': neutral(dark ? 0.36 : 0.48),
    '--back-edge': neutral(dark ? 0.27 : 0.36),
    '--back-light': neutral(0.99),
    '--display': fontFamilies[pick.font],
  }
}
