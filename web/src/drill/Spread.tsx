import { useId } from 'react'
import { answerPlace, chartParts } from './chart.ts'
import { type AskedQuestion, isRight, isUpTo4, type QuestionType } from './question.ts'

/** The lists that play each count, as a distribution chart, with a line where the player answered. */
export default function Spread({
  type,
  question,
  given,
}: {
  type: QuestionType
  question: AskedQuestion
  given: number
}) {
  const clip = useId()
  const chart = chartParts(
    question.spread!,
    question.answers as number[],
    isUpTo4({ type, question }),
  )
  const { width, height, base, step, line, area, rights, points } = chart
  const yours = answerPlace(chart, given)
  return (
    <svg
      className="drill-spread"
      viewBox={`0 0 ${width} ${height}`}
      width={width}
      height={height}
      role="img"
      aria-label={`${chart.label}. You: ${given}`}
    >
      <clipPath id={clip}>
        {rights.map((r) => (
          <rect key={r.x} x={r.x} y="0" width={r.width} height={height} />
        ))}
      </clipPath>
      <path className="area" d={area} />
      <path className="area right" d={area} clipPath={`url(#${clip})`} />
      <path className="axis" d={`M0,${base}H${width}`} />
      <path className="line" d={line} />
      <path className="line right" d={line} clipPath={`url(#${clip})`} />
      <g
        className={isRight({ question }, given) ? 'yours right' : 'yours wrong'}
        transform={`translate(${yours.x})`}
      >
        <path d={`M0,18V${base}`} />
        <text y="13" textAnchor={yours.anchor}>
          {yours.text}
        </text>
      </g>
      {points.map((p) => (
        <g key={p.count} className={p.isRight ? 'point right' : 'point'}>
          <rect x={p.x - step / 2} y="0" width={step} height={height} />
          <circle cx={p.x} cy={p.y} r="4.5" />
          <text
            className={p.isSmall ? 'small-share' : undefined}
            x={p.textX}
            y={p.y - 10}
            textAnchor={p.anchor}
          >
            {p.text}
          </text>
          <text className="count" x={p.x} y={height - 7}>
            {p.count}
          </text>
        </g>
      ))}
    </svg>
  )
}
