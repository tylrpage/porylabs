import { type ReactNode, useEffect, useState } from 'react'
import type { CardDb } from '../cards/db.ts'
import { useCardDb } from '../cards/useCardDb.ts'

type Loaded<T> =
  { status: 'loading' } | { status: 'ready'; made: T } | { status: 'error'; message: string }

/** What `load` gives, and `retry` for when it couldn't. `load` stays the same function between renders. */
function useLoaded<T>(load: () => Promise<T>): Loaded<T> & { retry: () => void } {
  const [state, setState] = useState<Loaded<T>>({ status: 'loading' })
  const [tries, setTries] = useState(0)
  useEffect(() => {
    let live = true
    load().then(
      (made) => live && setState({ status: 'ready', made }),
      (e: unknown) => live && setState({ status: 'error', message: (e as Error).message }),
    )
    return () => {
      live = false
    }
  }, [load, tries])
  const retry = () => {
    setState({ status: 'loading' })
    setTries((n) => n + 1)
  }
  return { ...state, retry }
}

/** What some drill questions are for, once they and the cards are loaded. The page's `main` holds it directly
 *  (drill.css). */
export default function DrillLoad<T>({
  load,
  children,
}: {
  load: () => Promise<T>
  children: (made: T, db: CardDb) => ReactNode
}) {
  const cards = useCardDb()
  const questions = useLoaded(load)
  if (cards.status === 'error') return <CantLoad message={cards.message} />
  if (questions.status === 'error')
    return <CantLoad message={questions.message} onRetry={questions.retry} />
  if (cards.status !== 'ready' || questions.status !== 'ready')
    return <p className="muted">Loading…</p>
  return children(questions.made, cards.db)
}

export function CantLoad({ message, onRetry }: { message: string; onRetry?: () => void }) {
  return (
    <>
      <p role="alert">{message}</p>
      <button type="button" onClick={onRetry ?? (() => window.location.reload())}>
        Try again
      </button>
    </>
  )
}
