import { useState } from 'react'
import { nameKey } from '../cards/db.ts'
import type { Card } from '../cards/types.ts'
import { supportNote, unsupportedLabel } from '../cards/support.ts'
import UnsupportedMark from './UnsupportedMark.tsx'
import CardFace from './CardFace.tsx'
import { useViewer, type ListSection, type Shown } from './context.ts'
import Dialog from './Dialog.tsx'
import { cardName } from './steps.ts'

/** A close-up of one card (its high-res image), or a list of a pile's cards. */
export default function ShownDialog({ shown, onClose }: { shown: Shown; onClose: () => void }) {
  const { db } = useViewer()
  if (shown.kind === 'closeUp') {
    const name = cardName(db, shown.print)
    const note = supportNote(db, shown.print)
    return (
      <Dialog
        label={shown.print ? name : 'Unknown card'}
        className="closeup"
        // An option's button sits at the top, in line with the ✕.
        head={
          !shown.confirm ? null : shown.confirm.confirmed ? (
            <p className="picked-note">Your pick</p>
          ) : (
            <button type="button" className="primary" onClick={shown.confirm.onConfirm}>
              {shown.confirm.label ?? 'Confirm'}
            </button>
          )
        }
        onClose={onClose}
      >
        <div className="closeup-card">
          <CardFace db={db} print={shown.print} alt={name} large />
        </div>
        {shown.print === null && <p className="closeup-status">Unknown card</p>}
        {shown.note && <p className="closeup-status">{shown.note}</p>}
        {note && <p className="closeup-status">{note}</p>}
        <Sections sections={shown.sections ?? []} />
      </Dialog>
    )
  }
  if (shown.kind === 'anyCard') return <AnyCard shown={shown} onClose={onClose} />
  return (
    <Dialog label={shown.title} className="card-list" onClose={onClose}>
      <h2>{shown.title}</h2>
      {shown.problem && <p className="problem error">{shown.problem}</p>}
      <Sections sections={shown.sections} />
    </Dialog>
  )
}

/** The most cards listed at once: more is a name to type further. */
const MOST_LISTED = 40

/** Every Standard card, to pick one. */
function AnyCard({
  shown,
  onClose,
}: {
  shown: Extract<Shown, { kind: 'anyCard' }>
  onClose: () => void
}) {
  return (
    <Dialog label={shown.title} className="card-list" onClose={onClose}>
      <h2>{shown.title}</h2>
      {shown.problem && <p className="problem error">{shown.problem}</p>}
      <CardSearch first={shown.first} pick={shown.pick} />
    </Dialog>
  )
}

/** Every Standard card by name, picked by its picture (cards may share a name but not a text):
 *  `first` until something is typed. */
export function CardSearch({
  first,
  among = () => true,
  pick,
}: {
  first: ListSection
  /** Only the cards it holds for. */
  among?(card: Card): boolean
  pick(print: string): void
}) {
  const { db } = useViewer()
  const [typed, setTyped] = useState('')
  const key = nameKey(typed)
  const found = key ? db.cards.filter((c) => nameKey(c.name).includes(key) && among(c)) : []
  // Names that start with it first, each half newest first.
  const starts = (id: string) => nameKey(db.card(id)!.name).startsWith(key)
  const ids = db.newestFirst(found.map((c) => c.id)).sort((a, b) => +starts(b) - +starts(a))
  const section: ListSection = key
    ? {
        items: ids
          .slice(0, MOST_LISTED)
          .map((id) => ({ print: id, count: 1, pick: () => pick(id) })),
        note:
          ids.length === 0
            ? 'No Standard card has that in its name.'
            : ids.length > MOST_LISTED
              ? `${ids.length - MOST_LISTED} more: type more of the name.`
              : undefined,
      }
    : first
  return (
    <>
      <input
        type="search"
        aria-label="Card name"
        placeholder="Card name"
        value={typed}
        onChange={(e) => setTyped(e.target.value)}
      />
      {(key || section.items.length > 0) && <Sections sections={[section]} />}
    </>
  )
}

/** Groups of cards, each opening its close-up or picked by a tap. */
export function Sections({ sections }: { sections: ListSection[] }) {
  const { db, show } = useViewer()
  return sections.map((s, i) => (
    <section key={i} className="list-section">
      {s.label && <h3>{s.label}</h3>}
      {s.lines?.map((line) => (
        <p key={line} className="list-line muted">
          {line}
        </p>
      ))}
      {s.items.length > 0 && (
        <ul className="list-cards">
          {s.items.map((item, j) => {
            const name = item.print === null ? 'Unknown' : cardName(db, item.print)
            return (
              <li key={j}>
                <button
                  type="button"
                  aria-label={`${item.count > 1 ? `${item.count} × ` : ''}${name}${unsupportedLabel(db, item.print)}`}
                  disabled={item.print === null && !item.pick}
                  onClick={item.pick ?? (() => show({ kind: 'closeUp', print: item.print }))}
                >
                  <CardFace db={db} print={item.print} />
                  <UnsupportedMark db={db} print={item.print} />
                  <span className="list-name">
                    {item.count > 1 && <strong>{item.count} × </strong>}
                    {name}
                  </span>
                </button>
              </li>
            )
          })}
        </ul>
      )}
      {s.note && <p className="muted">{s.note}</p>}
      {s.items.length === 0 && !s.note && <p className="muted">None</p>}
    </section>
  ))
}
