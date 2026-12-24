// Decks reused from your Replays (docs/replay-viewer.md, "Getting in and out (M6.3)"): New
// game from a decklist offers every Saved Replay's deck, the import from PTCG Live only the
// decks that fit its log.
import { useEffect, useState } from 'react'
import type { CardDb } from '../cards/db.ts'
import { parseDecklist, type DeckLine } from '../deck/parse.ts'
import { formatDecklist } from '../deck/share.ts'
import type { LogNeed } from '../game/solver.ts'
import { listReplays, type SavedReplay } from './replays.ts'
import { recordDecklist } from './replayName.ts'

type Decklist = readonly (readonly [string, number])[]

/** A Saved Replay's deck, to fill a decklist box with. */
export interface ReplayDeck {
  /** The Saved Replay's id. */
  id: string
  /** The Saved Replay's name. */
  name: string
  decklist: Decklist
  /** The decklist as text for the box: an import's as typed, else in PTCG Live's format. */
  text: string
}

/** Each Saved Replay's deck, in the order given (most recent first, from `listReplays`). A deck
 *  some earlier Replay already has (the same cards, by print and count) is left out, and so is
 *  a Replay with no deck. */
export function replayDecks(saved: readonly SavedReplay[], db: CardDb): ReplayDeck[] {
  const decks: ReplayDeck[] = []
  const seen = new Set<string>()
  for (const replay of saved) {
    const deck = deckOf(replay, db)
    if (!deck || deck.decklist.length === 0) continue
    const key = JSON.stringify([...deck.decklist].map(([p, n]) => `${n} ${p}`).sort())
    if (seen.has(key)) continue
    seen.add(key)
    decks.push(deck)
  }
  return decks
}

function deckOf(replay: SavedReplay, db: CardDb): ReplayDeck | null {
  const { id, name, session } = replay
  if (session.kind === 'import') {
    const lines = parseDecklist(session.deck, db).lines
    return { id, name, decklist: lines.map((l) => [l.printId, l.count]), text: session.deck }
  }
  const { record } = session.replay
  // A deck typed for a set-up board is no decklist.
  if (record.start.players.some(({ deck }) => deck.typed)) return null
  const decklist = recordDecklist(record)
  const lines: DeckLine[] = []
  for (const [printId, count] of decklist) {
    const card = db.cardOfPrint(printId)
    if (!card) return null
    lines.push({ printId, count, card })
  }
  return { id, name, decklist, text: formatDecklist(lines, db) }
}

/** Whether a decklist fits a log: every card of yours the log names is in it, with at least
 *  as many copies (over all its prints) as the log shows at once. */
export function fitsLog(needs: readonly LogNeed[], decklist: Decklist, db: CardDb): boolean {
  const copies = new Map<string, number>()
  for (const [print, count] of decklist) {
    const name = db.cardOfPrint(print)?.name
    if (name) copies.set(name, (copies.get(name) ?? 0) + count)
  }
  return needs.every((n) => (copies.get(n.name) ?? 0) >= n.copies)
}

/** Every Saved Replay's deck (`replayDecks`), once they're read from this browser. */
export function useReplayDecks(db: CardDb): ReplayDeck[] {
  const [decks, setDecks] = useState<ReplayDeck[]>([])
  useEffect(() => {
    let live = true
    void listReplays().then((saved) => {
      if (live) setDecks(replayDecks(saved, db))
    })
    return () => {
      live = false
    }
  }, [db])
  return decks
}
