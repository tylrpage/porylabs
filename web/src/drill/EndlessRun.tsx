import { useState } from 'react'
import type { CardDb } from '../cards/db.ts'
import DrillQuestion from './DrillQuestion.tsx'
import {
  decksToAsk,
  dueQuestion,
  type EndlessFile,
  type EndlessHistory,
  type Filter,
  matches,
  newQuestions,
  NOTHING_YET,
  readEndless,
  saveEndless,
  withAnswer,
  withoutGone,
} from './endless.ts'
import type { Answer, Difficulty, Drill } from './question.ts'
import { useTopOfEach } from './useTopOfEach.ts'

const DIFFICULTIES: { value: Difficulty; label: string }[] = [
  { value: 'easy', label: 'Easy' },
  { value: 'medium', label: 'Medium' },
  { value: 'hard', label: 'Hard' },
  { value: 'very hard', label: 'Very hard (counts)' },
]

interface Asked {
  /** Counts the questions asked since the page was opened. */
  at: number
  drill?: Drill
  /** New questions to ask after it. */
  queue: Drill[]
  /** New ones asked since the last that came back. */
  sinceRepeat: number
}

/** The question after this one: a thing missed that is due, or a new one. Players aren't told which (owner). */
function after(asked: Omit<Asked, 'drill'>, file: EndlessFile, history: EndlessHistory): Asked {
  const at = asked.at + 1
  const due = dueQuestion(file, history, asked.sinceRepeat, Date.now())
  if (due) return { at, drill: due, queue: asked.queue, sinceRepeat: 0 }
  const queue = asked.queue.length
    ? asked.queue
    : newQuestions(file, history.filter, history.recent, Math.random)
  return { at, drill: queue[0], queue: queue.slice(1), sinceRepeat: asked.sinceRepeat + 1 }
}

/** The saved filter, or none when today's questions have nothing for it. */
const usable = (filter: Filter, file: EndlessFile): Filter =>
  file.questions.some((q) => matches(q, filter)) ? filter : {}

/** One drill question after another, for as long as the player likes. */
export default function EndlessRun({ file, db }: { file: EndlessFile; db: CardDb }) {
  const [history, setHistory] = useState<EndlessHistory>(() => {
    const saved = withoutGone(readEndless() ?? NOTHING_YET, file, Date.now())
    return { ...saved, filter: usable(saved.filter, file) }
  })
  const [asked, setAsked] = useState(() =>
    after({ at: 0, queue: [], sinceRepeat: 0 }, file, history),
  )
  const [answer, setAnswer] = useState<Answer>()
  const top = useTopOfEach(asked.at)
  const { filter } = history

  /** Changes what is saved now: another tab can have added to it. */
  const save = (change: (saved: EndlessHistory) => EndlessHistory) => {
    const now = change({ ...(readEndless() ?? history), filter })
    setHistory(now)
    saveEndless(now)
    return now
  }
  const ask = (from: Omit<Asked, 'drill'>, now: EndlessHistory) => {
    setAnswer(undefined)
    setAsked(after(from, file, now))
  }
  // A question left open doesn't count.
  const keepTo = (to: Filter) =>
    ask(
      { ...asked, queue: [] },
      save((saved) => ({ ...saved, filter: to })),
    )
  const { drill } = asked
  return (
    <div className="drill-run" ref={top}>
      <div className="drill-bar">
        <select
          aria-label="Decks"
          value={filter.deck ?? ''}
          onChange={(e) => keepTo(e.target.value ? { deck: e.target.value } : {})}
        >
          <option value="">All decks</option>
          {decksToAsk(file).map((deck) => (
            <option key={deck}>{deck}</option>
          ))}
        </select>
        {/* About one deck, nearly every question is as hard. */}
        {filter.deck === undefined && (
          <select
            aria-label="Difficulty"
            value={filter.difficulty ?? ''}
            onChange={(e) =>
              keepTo(e.target.value ? { difficulty: e.target.value as Difficulty } : {})
            }
          >
            <option value="">Any difficulty</option>
            {DIFFICULTIES.map(({ value, label }) => (
              <option key={value} value={value}>
                {label}
              </option>
            ))}
          </select>
        )}
        <dl className="drill-score">
          {(
            [
              ['Right', history.right],
              ['Answered', history.answered],
              ['Streak', history.streak],
            ] as const
          ).map(([name, n]) => (
            <div key={name}>
              <dt>{name}</dt>
              <dd>{n.toLocaleString('en-US')}</dd>
            </div>
          ))}
        </dl>
      </div>
      {drill ? (
        <DrillQuestion
          key={asked.at}
          drill={drill}
          db={db}
          decks={file}
          answer={answer}
          onAnswer={(given) => {
            setAnswer(given)
            save((saved) => withAnswer(saved, drill, given, Date.now()))
          }}
          next={
            <button type="button" className="primary" onClick={() => ask(asked, history)}>
              Next
            </button>
          }
        />
      ) : (
        <p>There are no questions like that today. Pick another difficulty.</p>
      )}
    </div>
  )
}
