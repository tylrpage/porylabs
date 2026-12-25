import { useState } from 'react'
import type { DailyFile } from './daily.ts'
import type { Drill } from './question.ts'

/** A daily by its day, or other questions to try out. */
export interface DevRun {
  day?: string
  name?: string
  questions?: Drill[]
  /** The names to pick from, where they aren't the file's. */
  decks?: string[]
}

const about = ({ type, difficulty, card, otherCard }: Drill) =>
  type === 'archetype' || type === 'mulligan'
    ? `${difficulty}${type === 'mulligan' ? ' mulligan' : ''}`
    : `${type}: ${card}${otherCard ? ` with ${otherCard}` : ''}`

/** For judging the dailies, while developing only: any day or sample to play, and the deck behind every question. */
export default function DrillDevBar({
  file,
  run,
  onRun,
  onStartOver,
  onForget,
}: {
  file: DailyFile
  run: DevRun
  onRun: (run: DevRun) => void
  onStartOver: () => void
  /** Clears what the page players get has saved in this browser. */
  onForget: () => void
}) {
  const [forgot, setForgot] = useState(false)
  /** Its place among the most played decks, 1 the most. A build of Dragapult has Dragapult's. */
  const rankOf = (archetype: string) =>
    file.ranks.indexOf(archetype) + 1 || file.ranks.indexOf('Dragapult') + 1 || '?'
  const cell = (q: Drill, i: number, name: string, decks: string[]) => (
    <td key={i}>
      <button type="button" onClick={() => onRun({ name, questions: [q], decks })}>
        #{rankOf(q.archetype)} {q.archetype}
        <small>{about(q)}</small>
      </button>
    </td>
  )
  return (
    <aside className="drill-dev" aria-label="For developing">
      <div className="drill-dev-row">
        <span className="muted small">Dev only</span>
        <select
          aria-label="Questions to play"
          value={run.day ?? run.name}
          onChange={(e) => {
            const sample = file.samples.find((s) => s.name === e.target.value)
            onRun(sample ?? { day: e.target.value })
          }}
        >
          <optgroup label="Dailies">
            {file.dailies.map(({ day }) => (
              <option key={day}>{day}</option>
            ))}
          </optgroup>
          <optgroup label="One of every deck">
            {file.samples.map(({ name }) => (
              <option key={name}>{name}</option>
            ))}
          </optgroup>
          {run.name && !file.samples.some((s) => s.name === run.name) && (
            <option>{run.name}</option>
          )}
        </select>
        <button type="button" onClick={onStartOver}>
          Start over
        </button>
        <button
          type="button"
          onClick={() => {
            onForget()
            setForgot(true)
          }}
        >
          {forgot ? 'Real page reset' : 'Reset the real page'}
        </button>
      </div>
      <details>
        <summary>Every question (says the decks)</summary>
        <p className="muted small">#1 is the most played deck. Pick a question to play it alone.</p>
        <div className="table-scroll">
          <table>
            <tbody>
              {file.dailies.map(({ day, questions, decks }) => (
                <tr key={day}>
                  <th scope="row">{day.slice(5)}</th>
                  {questions.map((q, i) => cell(q, i, `${day}, question ${i + 1}`, decks))}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </details>
    </aside>
  )
}
