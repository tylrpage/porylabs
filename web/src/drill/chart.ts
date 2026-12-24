// The spread of counts as a distribution chart: a smooth curve through the share of lists that play each
// count, with the right counts in their own colour. The shares are only at the whole counts, so each has its
// own dot; the curve between them is for the eye, and never goes above or below the dots beside it. This is
// where everything goes: the page (`Spread.tsx`) and the drill sheet (`scripts/drill/distribution.ts`) draw it.

import { type CountShare, shareText } from './question.ts'

const HEIGHT = 188
/** Room for the peak's number, and the answer's label over it. */
const TOP = 44
const BOTTOM = 26
const SIDE = 28
/** Between two counts, at most this wide, and the whole at most `WIDEST`. */
const STEP = 80
const WIDEST = 640
/** How far the green goes past a right count, of the way to the next: enough to see around a single one, and
 *  clearly nearer to it than to a wrong one. */
const PAST = 0.2
/** A smaller share shows its number only while its count is hovered, unless its count is right. */
const NUMBERED = 0.05
/** An Energy chart starts and ends by the counts this many lists play, so one odd list doesn't stretch it. */
const CHARTED = 0.01

/** Every count on the chart, those no list plays at 0. A card's are 0 to 4. An Energy's go one past those
 *  1% play on each side, so the curve comes down. */
export function countsShown(spread: CountShare[], upTo4: boolean): CountShare[] {
  const played = new Map(spread.map((s) => [s.count, s.share]))
  const counts = spread.filter((s) => upTo4 || s.share >= CHARTED).map((s) => s.count)
  const lowest = Math.min(...counts)
  const highest = Math.max(...counts)
  const from = upTo4 ? 0 : Math.max(lowest - 1, 0)
  const to = upTo4 ? Math.max(highest, 4) : highest + 1
  return Array.from({ length: to - from + 1 }, (_, i) => ({
    count: from + i,
    share: played.get(from + i) ?? 0,
  }))
}

/** The slope at each of these evenly spaced values that keeps the curve between its neighbours: flat at a
 *  peak or a dip, else the harmonic mean of the two sides (Fritsch and Butland). */
export function slopes(values: number[]): number[] {
  const rise = values.slice(1).map((v, i) => v - values[i])
  return values.map((_, i) => {
    if (i === 0 || i === values.length - 1) return 0
    const [a, b] = [rise[i - 1], rise[i]]
    return a * b <= 0 ? 0 : (2 * a * b) / (a + b)
  })
}

/** Where the parts of the chart go. */
export interface ChartParts {
  width: number
  height: number
  /** The axis's y. */
  base: number
  /** Between two counts. */
  step: number
  /** The first count's x. */
  side: number
  line: string
  area: string
  /** The strips of the curve and area that have the right counts' colour. */
  rights: { x: number; width: number }[]
  points: {
    count: number
    x: number
    y: number
    text: string
    /** Beside the dot on the side the curve is lower, or above a peak and at the ends, where there is no room
     *  beside. */
    textX: number
    anchor: 'start' | 'middle' | 'end'
    isRight: boolean
    /** A small share: its number shows only while its count is hovered. */
    isSmall: boolean
  }[]
  /** Every share in words. */
  label: string
}

export function chartParts(spread: CountShare[], answers: number[], upTo4: boolean): ChartParts {
  const shown = countsShown(spread, upTo4)
  const step = Math.min(STEP, (WIDEST - 2 * SIDE) / (shown.length - 1))
  const base = HEIGHT - BOTTOM
  const most = Math.max(...shown.map((s) => s.share))
  const xs = shown.map((_, i) => SIDE + i * step)
  const ys = shown.map((s) => base - (s.share / most) * (base - TOP))
  const at = (x: number, y: number) => `${x.toFixed(1)},${y.toFixed(1)}`
  const slope = slopes(ys)
  const curve = xs
    .slice(1)
    .map(
      (x, i) =>
        `C${at(xs[i] + step / 3, ys[i] + slope[i] / 3)} ${at(x - step / 3, ys[i + 1] - slope[i + 1] / 3)} ${at(x, ys[i + 1])}`,
    )
    .join('')
  const line = `M${at(xs[0], ys[0])}${curve}`
  const right = shown.flatMap((s, i) => (answers.includes(s.count) ? [i] : []))
  // Close around each right count, and all the way between two in a row.
  const past = step * PAST
  const textAt = (i: number): Pick<ChartParts['points'][0], 'textX' | 'anchor'> => {
    const inside = i > 0 && i < xs.length - 1
    if (inside && ys[i + 1] < ys[i]) return { textX: xs[i] - 6, anchor: 'end' }
    if (inside && ys[i - 1] < ys[i]) return { textX: xs[i] + 6, anchor: 'start' }
    return { textX: xs[i], anchor: 'middle' }
  }
  return {
    width: Math.round(2 * SIDE + step * (shown.length - 1)),
    height: HEIGHT,
    base,
    step,
    side: SIDE,
    line,
    area: `${line}L${at(xs[xs.length - 1], base)}L${at(xs[0], base)}Z`,
    rights: right.map((i) => ({
      x: xs[i] - past,
      width: 2 * past + (right.includes(i + 1) ? step : 0),
    })),
    points: shown.map(({ count, share }, i) => ({
      count,
      x: xs[i],
      y: ys[i],
      text: shareText(share),
      ...textAt(i),
      isRight: right.includes(i),
      isSmall: !right.includes(i) && share < NUMBERED,
    })),
    label: `Lists that play each count: ${spread.map((s) => `${s.count}: ${shareText(s.share)}`).join(', ')}`,
  }
}

/** Where the line on the count answered goes: one off the chart is at its edge, with an arrow. */
export function answerPlace({ points, side, step }: ChartParts, given: number) {
  const [first, last] = [points[0].count, points[points.length - 1].count]
  const off = given < first ? -1 : given > last ? 1 : 0
  return {
    x: side + (Math.min(Math.max(given, first), last) - first) * step + off * (side - 4),
    text: `${off < 0 ? '← ' : ''}You: ${given}${off > 0 ? ' →' : ''}`,
    anchor: (['start', 'middle', 'end'] as const)[off + 1],
  }
}
