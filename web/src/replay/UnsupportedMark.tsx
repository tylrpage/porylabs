import type { CardDb } from '../cards/db.ts'
import { isUnsupported, supportNote } from '../cards/support.ts'

/**
 * Marks an unsupported card on the board and in the log: a circle with a slash in the card's
 * top left corner, drawn as SVG (docs/ux-guidelines.md, Icons). The button around the card
 * says "unsupported" in its label. Which parts have no effect shows on hover, and in the
 * close-up, which touch screens and keyboards reach too. Only
 * while the Analysis tab or sheet is open (the board gets the support data only then).
 */
export default function UnsupportedMark({ db, print }: { db: CardDb; print: string | null }) {
  if (!isUnsupported(db, print)) return null
  return <UnsupportedIcon title={supportNote(db, print) ?? undefined} />
}

/** The mark alone, decorative: on a card, and inline in the Analysis tab's disclaimer. */
export function UnsupportedIcon({ title }: { title?: string }) {
  return (
    <span className="unsupported-mark" title={title} aria-hidden="true">
      <svg viewBox="0 0 16 16" focusable="false">
        <circle cx="8" cy="8" r="5.5" fill="none" stroke="currentColor" strokeWidth="2" />
        <path d="M4.2 11.8l7.6-7.6" stroke="currentColor" strokeWidth="2" />
      </svg>
    </span>
  )
}
