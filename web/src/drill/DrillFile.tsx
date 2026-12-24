import type { ReactNode } from 'react'
import type { CardDb } from '../cards/db.ts'
import { useCardDb } from '../cards/useCardDb.ts'
import { datesText, type Source } from './source.ts'
import { useDrillFile } from './useDrillFile.ts'

/** What a file of questions is for, once it and the cards are loaded, with where the questions come from
 *  below. The page's `main` holds it directly (drill.css). */
export default function DrillFile<T extends { source: Source }>({
  name,
  children,
}: {
  name: Parameters<typeof useDrillFile>[0]
  children: (file: T, db: CardDb) => ReactNode
}) {
  const cards = useCardDb()
  const questions = useDrillFile<T>(name)
  const error =
    cards.status === 'error'
      ? cards.message
      : questions.status === 'error'
        ? questions.message
        : undefined
  if (error !== undefined)
    return (
      <>
        <p role="alert">Couldn&apos;t load the questions. {error}</p>
        <button type="button" onClick={questions.retry}>
          Try again
        </button>
      </>
    )
  if (cards.status !== 'ready' || questions.status !== 'ready')
    return <p className="muted">Loading…</p>
  return (
    <>
      {children(questions.file, cards.db)}
      <Credit source={questions.file.source} />
    </>
  )
}

/** Where the questions come from, with the credit to Limitless (owner, 2026-12-24). */
function Credit({ source }: { source: Source }) {
  return (
    <p className="muted small drill-source">
      Based on {source.lists.toLocaleString('en-US')} decklists from {source.tournaments} online
      tournaments on <a href="https://play.limitlesstcg.com">Limitless</a>, {datesText(source)}.
      porylabs isn&apos;t affiliated with or endorsed by Limitless.
    </p>
  )
}
