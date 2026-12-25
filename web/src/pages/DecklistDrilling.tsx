import { useCallback, useState } from 'react'
import { NavLink } from 'react-router'
import type { CardDb } from '../cards/db.ts'
import Credit from '../drill/Credit.tsx'
import {
  dayOf,
  daysInARow,
  readHistory,
  saveHistory,
  type ServedDaily,
  withAnswers,
} from '../drill/daily.ts'
import DailyRun from '../drill/DailyRun.tsx'
import DrillLoad from '../drill/DrillLoad.tsx'
import { NOTHING_YET, readEndless, saveEndless, withDailyAnswer } from '../drill/endless.ts'
import EndlessRun from '../drill/EndlessRun.tsx'
import type { Answer } from '../drill/question.ts'
import { fetchDaily } from '../drill/served.ts'
import '../drill/drill.css'

/** Where players practise reading a deck from a few of its cards (docs/decklist-drilling.md): the daily, and
 *  endless beside it. Until Limitless agrees, nothing links to it and search engines are asked to leave it out
 *  (here and in public/_headers; owner, 2026-12-24). */
export default function DecklistDrilling({ mode }: { mode: 'daily' | 'endless' }) {
  return (
    <>
      <meta name="robots" content="noindex" />
      <h1>Decklist drilling</h1>
      <nav className="site-nav drill-modes" aria-label="Decklist drilling">
        <NavLink to="/decklist-drilling" end>
          Daily
        </NavLink>
        <NavLink to="/decklist-drilling/endless">Endless</NavLink>
      </nav>
      {mode === 'daily' ? (
        <Today key="daily" />
      ) : (
        <DrillLoad key="endless" load={nothing}>
          {(_, db) => <EndlessRun db={db} />}
        </DrillLoad>
      )}
    </>
  )
}

/** Endless asks for its own questions, as it goes. */
const nothing = async () => null

function Today() {
  // The day the page was opened: a daily started before midnight can be finished after it.
  const [today] = useState(() => dayOf(Date.now()))
  const load = useCallback(() => fetchDaily(today), [today])
  return (
    <DrillLoad load={load}>
      {(daily, db) =>
        daily ? (
          <PlayDaily daily={daily} db={db} />
        ) : (
          <p>There&apos;s no daily for today. Endless has questions.</p>
        )
      }
    </DrillLoad>
  )
}

function PlayDaily({ daily, db }: { daily: ServedDaily; db: CardDb }) {
  const { day: today } = daily
  const [history, setHistory] = useState(readHistory)
  const { current } = history
  const answers = current?.day === today ? current.answers : []
  const setAnswers = (given: Answer[]) => {
    const now = withAnswers(history, daily, given)
    setHistory(now)
    saveHistory(now)
    const last = given.length - 1
    const endless = readEndless() ?? NOTHING_YET
    saveEndless(withDailyAnswer(endless, daily.questions[last], given[last], Date.now()))
  }
  return (
    <>
      <DailyRun
        questions={daily.questions}
        answers={answers}
        onAnswers={setAnswers}
        daily={daily}
        days={daysInARow(history, today)}
        db={db}
        decks={daily}
      />
      <Credit source={daily.source} />
    </>
  )
}
