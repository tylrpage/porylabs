import { useEffect, useMemo, useState } from 'react'
import type { CardDb } from '../cards/db.ts'
import { useCardDb } from '../cards/useCardDb.ts'
import {
  type DailyFile,
  dayOf,
  daysInARow,
  readHistory,
  saveHistory,
  withAnswers,
} from '../drill/daily.ts'
import DailyRun from '../drill/DailyRun.tsx'
import DrillDevBar, { type DevRun } from '../drill/DrillDevBar.tsx'
import type { Answer } from '../drill/question.ts'
import { sourceText } from '../drill/source.ts'
import '../drill/drill.css'

type FileState =
  | { status: 'loading' }
  | { status: 'ready'; file: DailyFile }
  | { status: 'error'; message: string }

/** The dailies, from the file `npm run drill-dailies` wrote. Only the dev server has it (vite.config.ts). */
async function loadDailies(): Promise<DailyFile> {
  const res = await fetch('/dev-data/dailies.json')
  if (!res.ok) throw new Error('No dailies yet. Run: npm run drill-dailies')
  return (await res.json()) as DailyFile
}

/** Where players practise reading a deck from a few of its cards (docs/decklist-drilling.md): the daily, for
 *  now. The page and its nav link are there while developing only. */
export default function DecklistDrilling() {
  const cards = useCardDb()
  const [state, setState] = useState<FileState>({ status: 'loading' })
  const [tries, setTries] = useState(0)
  useEffect(() => {
    let live = true
    loadDailies().then(
      (file) => live && setState({ status: 'ready', file }),
      (e: unknown) => live && setState({ status: 'error', message: (e as Error).message }),
    )
    return () => {
      live = false
    }
  }, [tries])
  const error =
    cards.status === 'error' ? cards.message : state.status === 'error' ? state.message : undefined
  return (
    <>
      <h1>Decklist drilling</h1>
      {error !== undefined ? (
        <>
          <p role="alert">Couldn&apos;t load today&apos;s questions. {error}</p>
          <button
            type="button"
            onClick={() => {
              setState({ status: 'loading' })
              setTries((n) => n + 1)
            }}
          >
            Try again
          </button>
        </>
      ) : cards.status === 'ready' && state.status === 'ready' ? (
        <DailyPage file={state.file} db={cards.db} />
      ) : (
        <p className="muted">Loading…</p>
      )}
    </>
  )
}

function DailyPage({ file, db }: { file: DailyFile; db: CardDb }) {
  // The day the page was opened: a daily started before midnight can be finished after it.
  const [today] = useState(() => dayOf(Date.now()))
  const [run, setRun] = useState<DevRun>({ day: today })
  /** Counts the times a run was started over. */
  const [again, setAgain] = useState(0)
  const [history, setHistory] = useState(readHistory)
  // Answers to samples are kept nowhere else.
  const [tried, setTried] = useState<Answer[]>([])
  const daily = file.dailies.find((d) => d.day === run.day)
  const questions = run.questions ?? daily?.questions
  const answers = run.questions
    ? tried
    : history.current && history.current.day === run.day
      ? history.current.answers
      : []
  const decks = useMemo(() => ({ decks: file.decks, icons: file.icons }), [file])

  const setAnswers = (given: Answer[]) => {
    if (run.questions || !daily) return setTried(given)
    const now = withAnswers(history, daily, given)
    setHistory(now)
    saveHistory(now)
  }
  const start = (to: DevRun) => {
    setTried([])
    setRun(to)
    setAgain((n) => n + 1)
  }
  return (
    <>
      <DrillDevBar
        file={file}
        run={run}
        onRun={start}
        onStartOver={() => {
          setAnswers([])
          setAgain((n) => n + 1)
        }}
      />
      {questions ? (
        <DailyRun
          key={again}
          questions={questions}
          answers={answers}
          onAnswers={setAnswers}
          daily={run.questions ? undefined : daily}
          days={daysInARow(history, run.day ?? today)}
          db={db}
          decks={decks}
        />
      ) : (
        <p>There are no questions for today. Run npm run drill-dailies again.</p>
      )}
      <p className="muted small drill-source">{sourceText(file.source)}</p>
    </>
  )
}
