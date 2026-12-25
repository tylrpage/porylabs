// The deck of a board set up with no decklist (docs/adding-plays.md, "Set-up boards"): the cards that matter
// and how many it holds. The rest are blank cards.
import { useState } from 'react'
import type { State } from '../game/solver.ts'
import type { Placed } from '../game/types/Placed'
import { useViewer, type ListItem } from './context.ts'
import Dialog from './Dialog.tsx'
import { typedDeck } from './setUp.ts'
import { CardSearch, Sections } from './ShownDialog.tsx'

export default function TypedDeckDialog({
  state,
  placed,
  player,
  problem,
  onType,
  onClose,
}: {
  state: State
  placed: readonly Placed[]
  player: number
  /** Why the last change wasn't made. */
  problem: string | null
  /** `size`: how many cards it has from now on; none: as it was. */
  onType(cards: [string, number][], size?: number): void
  onClose(): void
}) {
  const { db } = useViewer()
  const { cards, size, placed: known, fills } = typedDeck(state, player)
  const named = cards.reduce((n, [, count]) => n + count, known)
  // What is in the box while it isn't a size the deck can have.
  const [typing, setTyping] = useState<string | null>(null)
  const change = (print: string, by: 1 | -1) => () => {
    const others = cards.some(([p]) => p === print) ? cards : [...cards, [print, 0] as const]
    const next = others
      .map(([p, n]): [string, number] => [p, p === print ? n + by : n])
      .filter(([, n]) => n > 0)
    setTyping(null)
    // One more than fits makes a deck whose size was set larger.
    onType(next, !fills && named + by > size ? named + by : undefined)
  }
  const onBoard = new Set(placed.filter((p) => p.player === player).map((p) => p.card))
  const prints = [...new Set([...cards.map(([print]) => print), ...onBoard])]
  return (
    <Dialog label="Your deck" className="card-list" onClose={onClose}>
      <h2>Your deck</h2>
      {problem && <p className="problem error">{problem}</p>}
      <label className="deck-size">
        Cards in it
        <input
          type="number"
          inputMode="numeric"
          min={named}
          max={60}
          value={typing ?? size}
          onChange={(e) => {
            const { value } = e.target
            const n = Number(value)
            const fits = value !== '' && Number.isInteger(n) && n >= named && n <= 60
            setTyping(fits ? null : value)
            if (fits) onType(cards, n)
          }}
          onBlur={() => setTyping(null)}
        />
      </label>
      <p className="muted">
        {named} named, {size - named} blank. A blank card can be drawn or discarded, and does
        nothing.
        {fills &&
          ' Until you set how many are in it, it comes to 60 cards with your Prizes and your cards on the board.'}
      </p>
      {cards.length > 0 && (
        <Sections
          sections={[
            {
              label: 'In it: tap one to take it out',
              items: cards.map(([print, count]) => ({ print, count, pick: change(print, -1) })),
            },
          ]}
        />
      )}
      <section aria-label="Add a card">
        <h3>Add a card that matters</h3>
        <CardSearch
          first={{
            label: 'Another copy',
            items: prints.flatMap((print): ListItem[] =>
              print !== undefined && db.cardOfPrint(print)
                ? [{ print, count: 1, pick: change(print, 1) }]
                : [],
            ),
          }}
          pick={(print) => change(print, 1)()}
        />
      </section>
    </Dialog>
  )
}
