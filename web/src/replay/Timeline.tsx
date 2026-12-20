// The timeline: a bar of turn segments in each player's colour, with Knock Out and branch
// markers (stacked on a node above the bar) and a draggable position line. It is a real slider for keyboard and screen readers.
import { useRef, useState, type CSSProperties, type KeyboardEvent, type PointerEvent } from 'react'
import { useViewer } from './context.ts'
import Icon from './Icons.tsx'
import type { LogStep, TurnSpan } from './steps.ts'
import { noteGlimpse, type NoteAt } from './replay.ts'

const LONG_PRESS = 450

/** The height, in rem, each kind of mark takes in a node's stack above the bar. */
const STACK_HEIGHT: Record<string, number | undefined> = {
  ko: 0.9,
  goal: 0.95,
  note: 1.09,
  question: 1.15,
}

export default function Timeline({
  steps,
  spans,
  at,
  label,
  onSeek,
  onKey,
  notes,
  goals,
  lineStart,
  question,
}: {
  steps: LogStep[]
  spans: TurnSpan[]
  at: number
  /** "Action 12 of 40, Your turn 2". */
  label: string
  onSeek: (pos: number) => void
  onKey: (e: KeyboardEvent) => void
  /** The start (null) and the nodes that have a note, with its text. */
  notes?: Map<NoteAt, string>
  /** The start (null) and main-line nodes that have goals, with the goals in words. */
  goals?: Map<NoteAt, string>
  /** A line of a goal's tree shown: where it leaves the record, and its label. */
  lineStart?: { pos: number; label: string }
  /** An import question: where the board stops for it, and what it asks. */
  question?: { pos: number; text: string }
}) {
  const v = useViewer()
  const bar = useRef<HTMLDivElement>(null)
  const dragging = useRef(false)
  const press = useRef<number | undefined>(undefined)
  const [tip, setTip] = useState<{ text: string; left: number; lift: number } | null>(null)
  const cells = steps.length + 1
  const left = (pos: number) => `${((pos + 0.5) / cells) * 100}%`

  const posAt = (x: number) => {
    const r = bar.current!.getBoundingClientRect()
    if (r.width === 0) return at
    return Math.max(0, Math.min(cells - 1, Math.floor(((x - r.left) / r.width) * cells)))
  }

  const markers: { pos: number; text: string; kind: string; side?: string; lift?: number }[] = []
  const addNode = (pos: number, node: NoteAt, ko?: LogStep['ko']) => {
    if (ko) markers.push({ pos, text: ko.text, kind: 'ko', side: v.side(ko.owner) })
    const goal = goals?.get(node)
    if (goal !== undefined) markers.push({ pos, text: `Goal: ${goal}`, kind: 'goal' })
    const note = notes?.get(node)
    if (note !== undefined) markers.push({ pos, text: `Note: ${noteGlimpse(note)}`, kind: 'note' })
  }
  addNode(0, null)
  steps.forEach((s, i) => {
    addNode(i + 1, s.node, s.ko)
    if (lineStart?.pos === i + 1)
      markers.push({ pos: i + 1, text: lineStart.label, kind: 'branch' })
    if (s.branches.length)
      markers.push({ pos: i + 1, text: s.branches.map((b) => b.label).join(', '), kind: 'branch' })
  })
  if (question) markers.push({ pos: question.pos, text: question.text, kind: 'question' })

  // Marks above the bar on one node stack up from it, in the order pushed: Knock Out,
  // goal, note, question. Each is lifted by the heights of those under it.
  const stacked = new Map<number, number>()
  for (const m of markers) {
    const h = STACK_HEIGHT[m.kind]
    if (h === undefined) continue
    m.lift = stacked.get(m.pos) ?? 0
    stacked.set(m.pos, m.lift + h)
  }

  const onDown = (e: PointerEvent<HTMLDivElement>) => {
    dragging.current = true
    e.currentTarget.setPointerCapture?.(e.pointerId)
    e.currentTarget.querySelector('input')?.focus()
    e.preventDefault()
    onSeek(posAt(e.clientX))
  }
  const onMove = (e: PointerEvent<HTMLDivElement>) => {
    if (dragging.current) onSeek(posAt(e.clientX))
  }
  const onUp = () => {
    dragging.current = false
    window.clearTimeout(press.current)
  }

  // The tip sits over the mark hovered, as high as it is lifted in its node's stack.
  const showTip = (text: string, pos: number, lift = 0) =>
    setTip({ text, left: (pos + 0.5) / cells, lift })

  return (
    <div className="timeline-wrap">
      {/* Pointer handling is on the bar; the range input under it is the slider for the
          keyboard and screen readers. */}
      <div
        ref={bar}
        className="timeline"
        onPointerDown={onDown}
        onPointerMove={onMove}
        onPointerUp={onUp}
        onPointerCancel={onUp}
      >
        <input
          type="range"
          className="tl-input"
          aria-label="Action"
          min={0}
          max={cells - 1}
          value={at}
          aria-valuetext={label}
          onChange={(e) => onSeek(Number(e.target.value))}
          onKeyDown={onKey}
        />
        {spans.map((s) => (
          <span
            key={s.from}
            className={`tl-seg turn-${s.owner === null ? 'none' : v.side(s.owner)}`}
            style={{
              left: `${(s.from / cells) * 100}%`,
              width: `${((s.to - s.from + 1) / cells) * 100}%`,
            }}
          />
        ))}
        {markers.map((m, i) => (
          <span
            key={i}
            className={`tl-mark ${m.kind}${m.side ? ` side-${m.side}` : ''}`}
            style={{ left: left(m.pos), '--lift': `${m.lift ?? 0}rem` } as CSSProperties}
            onPointerEnter={(e) => e.pointerType === 'mouse' && showTip(m.text, m.pos, m.lift)}
            onPointerLeave={(e) => e.pointerType === 'mouse' && setTip(null)}
            onPointerDown={(e) => {
              if (e.pointerType === 'mouse') return
              window.clearTimeout(press.current)
              press.current = window.setTimeout(() => {
                showTip(m.text, m.pos, m.lift)
                window.setTimeout(() => setTip(null), 1500)
              }, LONG_PRESS)
            }}
          >
            {m.kind === 'note' && <Icon name="note" />}
            {m.kind === 'question' && <Icon name="question" />}
          </span>
        ))}
        <span className="tl-handle" style={{ left: left(at) }} />
      </div>
      {tip && (
        <output
          className="tl-tip cut floating"
          style={{ left: `${tip.left * 100}%`, '--lift': `${tip.lift}rem` } as CSSProperties}
        >
          {tip.text}
        </output>
      )}
    </div>
  )
}
