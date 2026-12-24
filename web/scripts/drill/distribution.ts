// The drill sheet's drawing of the distribution chart (`src/drill/chart.ts`), with the right counts in green
// and a line where the player answered.

import { chartParts, countsShown, slopes } from '../../src/drill/chart.ts'
import { type CountShare, shareText } from '../../src/drill/question.ts'

export { countsShown, shareText, slopes }

/** The chart, as SVG. The line where the player answered is hidden until `PLACE_ANSWER` puts it there. */
export function distributionChart(
  spread: CountShare[],
  answers: number[],
  upTo4: boolean,
  id: string,
): string {
  const chart = chartParts(spread, answers, upTo4)
  const { width, height, base, step, side, line, area, points } = chart
  const px = (n: number) => n.toFixed(1)
  const green = chart.rights.map(
    (r) => `<rect x="${px(r.x)}" y="0" width="${px(r.width)}" height="${height}"/>`,
  )
  const drawn = points.map((p) => {
    const hovered = p.isSmall ? ' class="hovered"' : ''
    const style = p.anchor === 'middle' ? '' : ` style="text-anchor:${p.anchor}"`
    const number = `<text${hovered} x="${px(p.textX)}"${style} y="${px(p.y - 10)}">${p.text}</text>`
    return `<g${p.isRight ? ' class="right"' : ''}><rect x="${px(p.x - step / 2)}" y="0" width="${px(step)}" height="${height}"/><circle cx="${px(p.x)}" cy="${px(p.y)}" r="4.5"/>${number}<text class="count" x="${px(p.x)}" y="${height - 7}">${p.count}</text></g>`
  })
  return `<svg class="spread" viewBox="0 0 ${width} ${height}" width="${width}" height="${height}" role="img" aria-label="${chart.label}">
<clipPath id="${id}">${green.join('')}</clipPath>
<path class="area" d="${area}"/><path class="area right" d="${area}" clip-path="url(#${id})"/>
<path class="axis" d="M0,${base}H${width}"/>
<path class="line" d="${line}"/><path class="line right" d="${line}" clip-path="url(#${id})"/>
<g class="yours" data-first="${points[0].count}" data-last="${points[points.length - 1].count}" data-side="${side}" data-step="${step}" hidden><path d="M0,18V${base}"/><text y="13"></text></g>
${drawn.join('\n')}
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
