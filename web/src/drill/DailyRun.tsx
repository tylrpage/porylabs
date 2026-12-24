import { useLayoutEffect, useRef, useState } from 'react'
import type { CardDb } from '../cards/db.ts'
import { copyText } from '../components/clipboard.ts'
import { useNow } from '../replay/useNow.ts'
import { type Daily, dayOf, scoreOf, shareText, untilMidnight } from './daily.ts'
import DrillQuestion, { type Decks } from './DrillQuestion.tsx'
import Mark from './Mark.tsx'
import { type Answer, type Drill, isRight } from './question.ts'

/**
 * A fixed run of drill questions, one at a time, then the result. `answers` are those given so far, in
 * order. Without a `daily` it is only being tried out, so the result has nothing to share.
 */
export default function DailyRun({
  questions,
  answers,
  onAnswers,
  daily,
  days,
  db,
  decks,
}: {
  questions: Drill[]
  answers: Answer[]
  onAnswers: (answers: Answer[]) => void
  daily?: Daily
  /** Days finished in a row. */
  days: number
  db: CardDb
  decks: Decks
}) {
  // The question shown: the first one not answered, until Next leaves the one just answered. Past the last
  // is the result.
  const [at, setAt] = useState(answers.length)
  const top = useRef<HTMLDivElement>(null)
  const isFirst = useRef(true)
  useLayoutEffect(() => {
    // Each question starts at its cards, wherever the last one's why was read.
    if (!isFirst.current) top.current?.scrollIntoView?.({ block: 'start' })
    isFirst.current = false
  }, [at])
  const isDone = answers.length === questions.length
  const next = () => setAt(isDone ? questions.length : at + 1)
  return (
    <div className="drill-run" ref={top}>
      <ol className="drill-squares" aria-label="Questions">
        {questions.map((q, i) => {
          const isAnswered = i < answers.length
          const right = isAnswered && isRight(q, answers[i])
          const className = isAnswered ? (right ? 'right' : 'wrong') : ''
          return (
            <li key={i} aria-current={i === at ? 'step' : undefined}>
              {isDone ? (
                <button
                  type="button"
                  className={className}
                  aria-label={`Question ${i + 1}: ${right ? 'Right' : 'Wrong'}`}
                  onClick={() => setAt(i)}
                >
                  <Mark right={right} />
                </button>
              ) : (
                <span className={`cut ${className}`}>
                  {isAnswered ? (
                    <Mark right={right} />
                  ) : (
                    <span className="visually-hidden">Question {i + 1}</span>
                  )}
                </span>
              )}
            </li>
          )
        })}
      </ol>
      {at < questions.length ? (
        <DrillQuestion
          key={at}
          drill={questions[at]}
          db={db}
          decks={decks}
          answer={answers[at]}
          onAnswer={(answer) => onAnswers([...answers, answer])}
          next={
            <button type="button" className="primary" onClick={next}>
              {isDone ? 'See your result' : 'Next'}
            </button>
          }
        />
      ) : (
        <Result questions={questions} answers={answers} daily={daily} days={days} />
      )}
    </div>
  )
}

function Result({
  questions,
  answers,
  daily,
  days,
}: {
  questions: Drill[]
  answers: Answer[]
  daily?: Daily
  days: number
}) {
  const { right, of } = scoreOf(questions, answers)
  return (
    <section className="drill-end">
      <h2>
        {right} of {of} right
      </h2>
      {daily && (
        <>
          <p>
            <strong>{days}</strong> {days === 1 ? 'day' : 'days'} in a row
          </p>
          <CopyResult text={shareText(daily, answers)} />
          <NextDaily day={daily.day} />
        </>
      )}
      <p className="muted small">Pick a square to see that question again.</p>
    </section>
  )
}

function CopyResult({ text }: { text: string }) {
  const [copied, setCopied] = useState<boolean>()
  const box = useRef<HTMLTextAreaElement>(null)
  useLayoutEffect(() => {
    if (copied === false) box.current?.select()
  }, [copied])
  return (
    <>
      <button
        type="button"
        className="primary"
        onClick={async () => setCopied(await copyText(text))}
      >
        {copied ? 'Copied' : 'Copy result'}
      </button>
      {copied === false && (
        <>
          <p role="alert">
            Your browser didn&apos;t let porylabs copy the result. It&apos;s selected, so you can
            copy it yourself.
          </p>
          <textarea ref={box} aria-label="Your result" readOnly rows={3} value={text} />
        </>
      )}
    </>
  )
}

/** The wait for the next daily. Its midnight can pass with the page open. */
function NextDaily({ day }: { day: string }) {
  const now = useNow()
  return dayOf(now) > day ? (
    <button type="button" onClick={() => window.location.reload()}>
      Play today&apos;s
    </button>
  ) : (
    <p className="muted">Next one in {untilMidnight(now)}</p>
  )
}
