// The spread of counts as a distribution chart: a smooth curve through the share of lists that play each
// count, with the right counts in green. The shares are only at the whole counts, so each has its own dot;
// the curve between them is for the eye, and never goes above or below the dots beside it.

import { type CountShare, percent } from './counts.ts'

const HEIGHT = 170
const TOP = 26
const BOTTOM = 26
const SIDE = 28
/** Between two counts, at most this wide, and the whole at most `WIDEST`. */
const STEP = 80
const WIDEST = 640
/** A smaller share has no number on it unless its count is right: hovering its dot says it. */
const NUMBERED = 0.05
/** An Energy chart starts and ends by the counts this many lists play, so one odd list doesn't stretch it. */
const CHARTED = 0.01

/** A share too small to round to 1% says so, and none at all is 0%. */
export const shareText = (share: number) =>
  share > 0 && share < 0.005 ? 'under 1%' : percent(share)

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

/** The chart, as SVG. */
export function distributionChart(
  spread: CountShare[],
  answers: number[],
  upTo4: boolean,
  id: string,
): string {
  const shown = countsShown(spread, upTo4)
  const step = Math.min(STEP, (WIDEST - 2 * SIDE) / (shown.length - 1))
  const width = Math.round(2 * SIDE + step * (shown.length - 1))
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
  const area = `${line}L${at(xs[xs.length - 1], base)}L${at(xs[0], base)}Z`
  const right = shown.flatMap((s, i) => (answers.includes(s.count) ? [i] : []))
  const from = xs[right[0]] - step / 2
  const wide = right.length * step
  /** Beside the dot on the side the curve is lower, or above a peak. */
  const numberAt = (i: number) => {
    const [before, after] = [ys[i - 1] ?? base, ys[i + 1] ?? base]
    if (after < ys[i]) return `x="${(xs[i] - 6).toFixed(1)}" style="text-anchor:end"`
    if (before < ys[i]) return `x="${(xs[i] + 6).toFixed(1)}" style="text-anchor:start"`
    return `x="${xs[i].toFixed(1)}"`
  }
  const points = shown.map(({ count, share }, i) => {
    const isRight = right.includes(i)
    const number =
      isRight || share >= NUMBERED
        ? `<text ${numberAt(i)} y="${(ys[i] - 10).toFixed(1)}">${shareText(share)}</text>`
        : ''
    const kind = isRight ? ' class="right"' : ''
    return `<g${kind}><title>${count}: ${shareText(share)} of lists</title><rect x="${(xs[i] - step / 2).toFixed(1)}" y="0" width="${step.toFixed(1)}" height="${HEIGHT}"/><circle cx="${xs[i].toFixed(1)}" cy="${ys[i].toFixed(1)}" r="4.5"/>${number}<text class="count" x="${xs[i].toFixed(1)}" y="${HEIGHT - 7}">${count}</text></g>`
  })
  const label = `Lists that play each count: ${spread.map((s) => `${s.count}: ${shareText(s.share)}`).join(', ')}`
  return `<svg class="spread" viewBox="0 0 ${width} ${HEIGHT}" width="${width}" height="${HEIGHT}" role="img" aria-label="${label}">
<clipPath id="${id}"><rect x="${from.toFixed(1)}" y="0" width="${wide.toFixed(1)}" height="${HEIGHT}"/></clipPath>
<path class="area" d="${area}"/><path class="area right" d="${area}" clip-path="url(#${id})"/>
<path class="axis" d="M0,${base}H${width}"/>
<path class="line" d="${line}"/><path class="line right" d="${line}" clip-path="url(#${id})"/>
${points.join('\n')}
</svg>`
}

export const CHART_STYLE = `
.spread { display: block; max-width: 100%; height: auto; margin: .5rem 0; }
.spread path { fill: none; } .spread .axis { stroke: #ccc; }
.spread .line { stroke: #257de0; stroke-width: 2; stroke-linecap: round; stroke-linejoin: round; } .spread .line.right { stroke: #1b7a34; }
.spread .area { fill: #257de0; opacity: .1; } .spread .area.right { fill: #1b7a34; opacity: .2; }
.spread circle { fill: #257de0; stroke: #fff; stroke-width: 2; } .spread .right circle { fill: #1b7a34; }
.spread g rect { fill: transparent; } .spread g:hover circle { r: 6.5px; }
.spread text { font-size: 13px; fill: #222; text-anchor: middle; } .spread .count { fill: #666; }
.spread .right text { font-weight: bold; fill: #222; }`
