// The spread of counts as a distribution chart: a smooth curve through the share of lists that play each
// count, with the right counts in green and a line where the player answered. The shares are only at the whole counts, so each has its own dot;
// the curve between them is for the eye, and never goes above or below the dots beside it.

import { type CountShare, percent } from './counts.ts'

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

/** The chart, as SVG. The line where the player answered is hidden until `PLACE_ANSWER` puts it there. */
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
  // Green close around each right count, and all the way between two in a row.
  const past = step * PAST
  const green = right.map((i) => {
    const wide = 2 * past + (right.includes(i + 1) ? step : 0)
    return `<rect x="${(xs[i] - past).toFixed(1)}" y="0" width="${wide.toFixed(1)}" height="${HEIGHT}"/>`
  })
  /** Beside the dot on the side the curve is lower, or above a peak and at the ends, where there is no room beside. */
  const numberAt = (i: number) => {
    if (i === 0 || i === xs.length - 1) return `x="${xs[i].toFixed(1)}"`
    const [before, after] = [ys[i - 1], ys[i + 1]]
    if (after < ys[i]) return `x="${(xs[i] - 6).toFixed(1)}" style="text-anchor:end"`
    if (before < ys[i]) return `x="${(xs[i] + 6).toFixed(1)}" style="text-anchor:start"`
    return `x="${xs[i].toFixed(1)}"`
  }
  const points = shown.map(({ count, share }, i) => {
    const isRight = right.includes(i)
    const hovered = isRight || share >= NUMBERED ? '' : ' class="hovered"'
    const number = `<text${hovered} ${numberAt(i)} y="${(ys[i] - 10).toFixed(1)}">${shareText(share)}</text>`
    const kind = isRight ? ' class="right"' : ''
    return `<g${kind}><rect x="${(xs[i] - step / 2).toFixed(1)}" y="0" width="${step.toFixed(1)}" height="${HEIGHT}"/><circle cx="${xs[i].toFixed(1)}" cy="${ys[i].toFixed(1)}" r="4.5"/>${number}<text class="count" x="${xs[i].toFixed(1)}" y="${HEIGHT - 7}">${count}</text></g>`
  })
  const label = `Lists that play each count: ${spread.map((s) => `${s.count}: ${shareText(s.share)}`).join(', ')}`
  return `<svg class="spread" viewBox="0 0 ${width} ${HEIGHT}" width="${width}" height="${HEIGHT}" role="img" aria-label="${label}">
<clipPath id="${id}">${green.join('')}</clipPath>
<path class="area" d="${area}"/><path class="area right" d="${area}" clip-path="url(#${id})"/>
<path class="axis" d="M0,${base}H${width}"/>
<path class="line" d="${line}"/><path class="line right" d="${line}" clip-path="url(#${id})"/>
<g class="yours" data-first="${shown[0].count}" data-last="${shown[shown.length - 1].count}" data-side="${SIDE}" data-step="${step}" hidden><path d="M0,18V${base}"/><text y="13"></text></g>
${points.join('\n')}
</svg>`
}

/** For the page's script: puts the line on the count answered. One off the chart is at its edge, with an arrow. */
export const PLACE_ANSWER = `
const placeAnswer = (chart, given, right) => {
  const yours = chart.querySelector('.yours')
  const [first, last, side, step] = ['first', 'last', 'side', 'step'].map((k) => Number(yours.dataset[k]))
  const off = given < first ? -1 : given > last ? 1 : 0
  const x = side + (Math.min(Math.max(given, first), last) - first) * step + off * (side - 4)
  const text = yours.querySelector('text')
  text.textContent = (off < 0 ? '← ' : '') + 'You: ' + given + (off > 0 ? ' →' : '')
  text.style.textAnchor = ['start', 'middle', 'end'][off + 1]
  yours.setAttribute('transform', 'translate(' + x + ')')
  yours.classList.add(right ? 'correct' : 'wrong')
  yours.removeAttribute('hidden')
}
`

export const CHART_STYLE = `
.spread { display: block; max-width: 100%; height: auto; margin: .5rem 0; }
.spread path { fill: none; } .spread .axis { stroke: #ccc; }
.spread .line { stroke: #257de0; stroke-width: 2; stroke-linecap: round; stroke-linejoin: round; } .spread .line.right { stroke: #1b7a34; }
.spread .area { fill: #257de0; opacity: .1; } .spread .area.right { fill: #1b7a34; opacity: .2; }
.spread circle { fill: #257de0; stroke: #fff; stroke-width: 2; } .spread .right circle { fill: #1b7a34; }
.spread .yours[hidden] { display: none; } .spread .yours path { stroke-width: 2; stroke-dasharray: 5 4; } .spread .yours text { font-weight: bold; }
.spread .yours.correct path { stroke: #1b7a34; } .spread .yours.wrong path { stroke: #b3261e; }
.spread g rect { fill: transparent; } .spread g:hover circle { r: 6.5px; }
.spread .hovered { visibility: hidden; } .spread g:hover .hovered { visibility: visible; }
.spread text { font-size: 13px; fill: #222; text-anchor: middle; paint-order: stroke; stroke: #fff; stroke-width: 4px; pointer-events: none; } .spread .count { fill: #666; }
.spread .yours.correct text { fill: #1b7a34; } .spread .yours.wrong text { fill: #b3261e; }
.spread .right text { font-weight: bold; fill: #222; }`
