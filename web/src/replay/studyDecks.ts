// Decks reused from your Studies (docs/replay-viewer.md, "Getting in and out (M6.3)"): New
// game from a decklist offers every Saved Study's deck, the import from PTCG Live only the
// decks that fit its log.
import { useEffect, useState } from 'react'
import type { CardDb } from '../cards/db.ts'
import { parseDecklist, type DeckLine } from '../deck/parse.ts'
import { formatDecklist } from '../deck/share.ts'
import type { LogNeed } from '../game/solver.ts'
import { listStudies, type SavedStudy } from './studies.ts'
import { recordDecklist } from './studyName.ts'

type Decklist = readonly (readonly [string, number])[]

/** A Saved Study's deck, to fill a decklist box with. */
export interface StudyDeck {
  /** The Saved Study's id. */
  id: string
  /** The Saved Study's name. */
  name: string
  decklist: Decklist
  /** The decklist as text for the box: an import's as typed, else in PTCG Live's format. */
  text: string
}

/** Each Saved Study's deck, in the order given (most recent first, from `listStudies`). A deck
 *  some earlier Study already has (the same cards, by print and count) is left out, and so is
 *  a Study with no deck. */
export function studyDecks(saved: readonly SavedStudy[], db: CardDb): StudyDeck[] {
  const decks: StudyDeck[] = []
  const seen = new Set<string>()
  for (const study of saved) {
    const deck = deckOf(study, db)
    if (!deck || deck.decklist.length === 0) continue
    const key = JSON.stringify([...deck.decklist].map(([p, n]) => `${n} ${p}`).sort())
    if (seen.has(key)) continue
    seen.add(key)
    decks.push(deck)
  }
  return decks
}

function deckOf(study: SavedStudy, db: CardDb): StudyDeck | null {
  const { id, name, session } = study
  if (session.kind === 'import') {
    const lines = parseDecklist(session.deck, db).lines
    return { id, name, decklist: lines.map((l) => [l.printId, l.count]), text: session.deck }
  }
  const decklist = recordDecklist(session.study.record)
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

/** Every Saved Study's deck (`studyDecks`), once they're read from this browser. */
export function useStudyDecks(db: CardDb): StudyDeck[] {
  const [decks, setDecks] = useState<StudyDeck[]>([])
  useEffect(() => {
    let live = true
    void listStudies().then((saved) => {
      if (live) setDecks(studyDecks(saved, db))
    })
    return () => {
      live = false
    }
  }, [db])
  return decks
}
