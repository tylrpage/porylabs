import { useState } from 'react'
import type { CardDb } from '../cards/db.ts'
import Credit from '../drill/Credit.tsx'
import { type DailyFile, dayOf, forgetHistory } from '../drill/daily.ts'
import DailyRun from '../drill/DailyRun.tsx'
import DrillDevBar, { type DevRun } from '../drill/DrillDevBar.tsx'
import DrillLoad from '../drill/DrillLoad.tsx'
import { forgetEndless } from '../drill/endless.ts'
import type { Answer } from '../drill/question.ts'
import '../drill/drill.css'

/** The file `npm run drill-dailies` or `npm run drill-upload` wrote (scripts/drill/devServer.ts). */
async function load(): Promise<DailyFile> {
  const res = await fetch('/dev-data/dailies.json')
  if (!res.ok) throw new Error('None are written yet. Run: npm run drill-dailies')
  return (await res.json()) as DailyFile
}

/** For judging the dailies, at `/dev/decklist-drilling` while developing only: any day, over and over. What is
 *  answered here is kept nowhere, so the page players get stays as it was. */
export default function DrillPage() {
  return (
    <>
      <h1>Decklist drilling: any daily</h1>
      <DrillLoad load={load}>{(file, db) => <AnyDaily file={file} db={db} />}</DrillLoad>
    </>
  )
}

function AnyDaily({ file, db }: { file: DailyFile; db: CardDb }) {
  const [run, setRun] = useState<DevRun>(() => ({ day: dayOf(Date.now()) }))
  /** Counts the times a run was started. */
  const [again, setAgain] = useState(0)
  const [answers, setAnswers] = useState<Answer[]>([])
  const daily = file.dailies.find((d) => d.day === run.day)
  const questions = run.questions ?? daily?.questions
  const start = (to: DevRun) => {
    setAnswers([])
    setRun(to)
    setAgain((n) => n + 1)
  }
  return (
    <>
      <DrillDevBar
        file={file}
        run={run}
        onRun={start}
        onStartOver={() => start(run)}
        onForget={() => {
          forgetHistory()
          forgetEndless()
        }}
      />
      {questions ? (
        <DailyRun
          key={again}
          questions={questions}
          answers={answers}
          onAnswers={setAnswers}
          daily={daily}
          days={1}
          db={db}
          decks={{ decks: run.decks ?? daily?.decks ?? file.decks }}
        />
      ) : (
        <p>There are no questions for today. Run npm run drill-dailies again.</p>
      )}
      <Credit source={daily?.source ?? file.source} />
    </>
  )
}
