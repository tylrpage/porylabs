import { useEffect, useState } from 'react'
import type { CardDb } from '../cards/db.ts'
import Credit from './Credit.tsx'
import { CantLoad } from './DrillLoad.tsx'
import DrillQuestion from './DrillQuestion.tsx'
import {
  askFor,
  dueQuestion,
  type EndlessAsk,
  type EndlessBatch,
  type EndlessHistory,
  type Filter,
  NO_STOCK,
  NOTHING_YET,
  readEndless,
  saveEndless,
  type SetInfo,
  type Stock,
  withAnswer,
  withBatch,
  withoutGone,
} from './endless.ts'
import type { Answer, Difficulty, Drill } from './question.ts'
import { fetchEndless } from './served.ts'
import { useTopOfEach } from './useTopOfEach.ts'

const DIFFICULTIES: { value: Difficulty; label: string }[] = [
  { value: 'easy', label: 'Easy' },
  { value: 'medium', label: 'Medium' },
  { value: 'hard', label: 'Hard' },
  { value: 'very hard', label: 'Very hard (counts)' },
]

interface Run {
  history: EndlessHistory
  stock: Stock
  /** Counts the questions asked since the page was opened. */
  at: number
  /** The question asked, with the set it is from. None when the set has nothing for the filter. */
  open?: { drill: Drill; info: SetInfo }
  answer?: Answer
  /** New ones asked since the last that came back. */
  sinceRepeat: number
  /** Set while the next question is wanted and there is none yet. The last one stays in view. */
  isWaiting?: true
  /** What the server is being asked for. */
  asking?: EndlessAsk
  /** Why the last thing asked for didn't come. Only told when there is no question left. */
  error?: string
}

/** Asks for what is short, unless something is on its way. */
function withAsk(run: Run, now: number): Run {
  if (run.asking) return run
  const asking = askFor(run.stock, run.history, run.open?.drill, now)
  return asking ? { ...run, asking, error: undefined } : run
}

/** On to the next question: a thing missed that is due, or a new one. Players aren't told which (owner). */
function next(run: Run, now: number): Run {
  const { stock, history, sinceRepeat } = run
  const due = dueQuestion(stock, history, sinceRepeat, now)
  const drill = due ?? stock.queue[0]
  if (!drill) return withAsk({ ...run, isWaiting: true }, now)
  return withAsk(
    {
      ...run,
      stock: due ? stock : { ...stock, queue: stock.queue.slice(1) },
      at: run.at + 1,
      open: { drill, info: stock.info! },
      answer: undefined,
      sinceRepeat: due ? 0 : sinceRepeat + 1,
      isWaiting: undefined,
    },
    now,
  )
}

/** The run once the server answered `ask`. */
function arrived(run: Run, ask: EndlessAsk, batch: EndlessBatch, now: number): Run {
  const stock = withBatch(run.stock, ask, batch)
  const history = withoutGone(run.history, stock, now)
  const got: Run = { ...run, stock, history, asking: undefined }
  // The deck kept to has left the set.
  const { deck } = history.filter
  if (deck !== undefined && !batch.toAsk.includes(deck))
    return next({ ...got, history: { ...history, filter: {} } }, now)
  if (run.isWaiting) {
    const on = next({ ...got, asking: ask.more ? ask : undefined }, now)
    if (!on.isWaiting) return { ...on, asking: on.asking === ask ? undefined : on.asking }
    // Asked for new ones, and there are none.
    if (ask.more)
      return { ...got, at: run.at + 1, open: undefined, answer: undefined, isWaiting: undefined }
    return on
  }
  // Not again for new ones: a filter can have only a few.
  return ask.more ? got : withAsk(got, now)
}

/** The totals and the things missed as they are saved now: another tab can have added to them. */
const savedOr = (history: EndlessHistory): EndlessHistory => readEndless() ?? history

/** One drill question after another, for as long as the player likes. */
export default function EndlessRun({ db }: { db: CardDb }) {
  const [run, setRun] = useState<Run>(() =>
    next(
      { history: readEndless() ?? NOTHING_YET, stock: NO_STOCK, at: 0, sinceRepeat: 0 },
      Date.now(),
    ),
  )
  const { history, open, answer, asking, isWaiting, error } = run
  const { info } = run.stock
  const { filter } = history
  const top = useTopOfEach(run.at)

  useEffect(() => {
    if (!asking) return
    let live = true
    fetchEndless(asking).then(
      (batch) => {
        if (!live) return
        const saved = savedOr(NOTHING_YET)
        const left = withoutGone(saved, withBatch(NO_STOCK, asking, batch), Date.now())
        if (left.misses.length < saved.misses.length) saveEndless(left)
        setRun((r) => arrived(r, asking, batch, Date.now()))
      },
      (e: unknown) =>
        live && setRun((r) => ({ ...r, asking: undefined, error: (e as Error).message })),
    )
    return () => {
      live = false
    }
  }, [asking])

  const save = (now: EndlessHistory) => {
    saveEndless(now)
    return now
  }
  // A question left open doesn't count.
  const keepTo = (to: Filter) => {
    const kept = save({ ...savedOr(history), filter: to })
    setRun((r) =>
      next(
        {
          ...r,
          history: kept,
          stock: { ...r.stock, queue: [] },
          asking: undefined,
          error: undefined,
        },
        Date.now(),
      ),
    )
  }
  const onAnswer = (drill: Drill, given: Answer) => {
    const now = Date.now()
    const kept = save(withAnswer({ ...savedOr(history), filter }, drill, given, now))
    setRun((r) => withAsk({ ...r, history: kept, answer: given }, now))
  }
  const goOn = () => setRun((r) => next(r, Date.now()))

  const cantLoad = isWaiting && error !== undefined && !asking
  if (!info)
    return cantLoad ? (
      <CantLoad message={error} onRetry={goOn} />
    ) : (
      <p className="muted">Loading…</p>
    )
  return (
    <>
      <div className="drill-run" ref={top}>
        <div className="drill-bar">
          <select
            aria-label="Decks"
            value={filter.deck ?? ''}
            onChange={(e) => keepTo(e.target.value ? { deck: e.target.value } : {})}
          >
            <option value="">All decks</option>
            {info.toAsk.map((deck) => (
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
        {cantLoad ? (
          <CantLoad message={error} onRetry={goOn} />
        ) : open ? (
          <div inert={isWaiting} aria-busy={isWaiting}>
            <DrillQuestion
              key={run.at}
              drill={open.drill}
              db={db}
              decks={open.info}
              answer={answer}
              onAnswer={(given) => onAnswer(open.drill, given)}
              next={
                <button type="button" className="primary" onClick={goOn}>
                  Next
                </button>
              }
            />
          </div>
        ) : isWaiting ? (
          <p className="muted">Loading…</p>
        ) : (
          <p>There are no questions like that today. Pick another difficulty.</p>
        )}
      </div>
      <Credit source={info.source} />
    </>
  )
}
