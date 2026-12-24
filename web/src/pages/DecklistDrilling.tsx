import { useState } from 'react'
import { NavLink } from 'react-router'
import type { CardDb } from '../cards/db.ts'
import {
  type DailyFile,
  dayOf,
  daysInARow,
  readHistory,
  saveHistory,
  withAnswers,
} from '../drill/daily.ts'
import DailyRun from '../drill/DailyRun.tsx'
import DrillFile from '../drill/DrillFile.tsx'
import {
  type EndlessFile,
  NOTHING_YET,
  readEndless,
  saveEndless,
  withDailyAnswer,
} from '../drill/endless.ts'
import EndlessRun from '../drill/EndlessRun.tsx'
import type { Answer } from '../drill/question.ts'
import '../drill/drill.css'

/** Where players practise reading a deck from a few of its cards (docs/decklist-drilling.md): the daily, and
 *  endless beside it. The page is there while developing only, and linked from nowhere until Limitless agrees (owner, 2026-12-24). */
export default function DecklistDrilling({ mode }: { mode: 'daily' | 'endless' }) {
  return (
    <>
      <h1>Decklist drilling</h1>
      <nav className="site-nav drill-modes" aria-label="Decklist drilling">
        <NavLink to="/decklist-drilling" end>
          Daily
        </NavLink>
        <NavLink to="/decklist-drilling/endless">Endless</NavLink>
      </nav>
      {mode === 'daily' ? (
        <DrillFile<DailyFile> key="daily" name="dailies">
          {(file, db) => <Today file={file} db={db} />}
        </DrillFile>
      ) : (
        <DrillFile<EndlessFile> key="endless" name="drill-set">
          {(file, db) => <EndlessRun file={file} db={db} />}
        </DrillFile>
      )}
    </>
  )
}

function Today({ file, db }: { file: DailyFile; db: CardDb }) {
  // The day the page was opened: a daily started before midnight can be finished after it.
  const [today] = useState(() => dayOf(Date.now()))
  const [history, setHistory] = useState(readHistory)
  const daily = file.dailies.find((d) => d.day === today)
  if (!daily) return <p>There are no questions for today. Run npm run drill-dailies again.</p>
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
    <DailyRun
      questions={daily.questions}
      answers={answers}
      onAnswers={setAnswers}
      daily={daily}
      days={daysInARow(history, today)}
      db={db}
      decks={file}
    />
  )
}
