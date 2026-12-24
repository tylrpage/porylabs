import { useState } from 'react'
import type { CardDb } from '../cards/db.ts'
import { type DailyFile, dayOf, forgetHistory } from '../drill/daily.ts'
import DailyRun from '../drill/DailyRun.tsx'
import DrillDevBar, { type DevRun } from '../drill/DrillDevBar.tsx'
import DrillFile from '../drill/DrillFile.tsx'
import { forgetEndless } from '../drill/endless.ts'
import type { Answer } from '../drill/question.ts'
import '../drill/drill.css'

/** For judging the dailies, at `/dev/decklist-drilling` while developing only: any day, over and over. What is
 *  answered here is kept nowhere, so the page players get stays as it was. */
export default function DrillPage() {
  return (
    <>
      <h1>Decklist drilling: any daily</h1>
      <DrillFile<DailyFile> name="dailies">
        {(file, db) => <AnyDaily file={file} db={db} />}
      </DrillFile>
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
          decks={file}
        />
      ) : (
        <p>There are no questions for today. Run npm run drill-dailies again.</p>
      )}
    </>
  )
}
