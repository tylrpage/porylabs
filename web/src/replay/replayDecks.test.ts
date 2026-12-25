// Decks reused from your Replays (docs/replay-viewer.md, "Getting in and out (M6.3)"): the
// fits-the-log check on real PTCG Live logs and their decklists, and each Saved Replay's deck.
import { beforeAll, describe, expect, it } from 'vitest'
import { CardDb } from '../cards/db.ts'
import type { CardData } from '../cards/types.ts'
import { parseDecklist } from '../deck/parse.ts'
import { loadSolver, type Solver } from '../game/solver.ts'
import wasmDataUrl from '../game/wasm/porylabs_solver_bg.wasm?inline'
import cardsJson from '../../public/data/cards.json?raw'
import fleadLog from '../../../solver/tests/fixtures/live/flead-nszoro.txt?raw'
import fleadDeck from '../../../solver/tests/fixtures/live/flead-nszoro.deck.txt?raw'
import rayquazaLog from '../../../solver/tests/fixtures/live/alakazam-mrayquaza.txt?raw'
import rayquazaDeck from '../../../solver/tests/fixtures/live/alakazam-mrayquaza.deck.txt?raw'
import lucarioLog from '../../../solver/tests/fixtures/live/mlucario-ceruledge.txt?raw'
import lucarioDeck from '../../../solver/tests/fixtures/live/mlucario-ceruledge.deck.txt?raw'
import type { Session } from './session.ts'
import { newSavedReplay } from './replays.ts'
import { fitsLog, replayDecks } from './replayDecks.ts'

let solver: Solver
let db: CardDb
beforeAll(async () => {
  const bytes = Uint8Array.from(atob(wasmDataUrl.slice(wasmDataUrl.indexOf(',') + 1)), (c) =>
    c.charCodeAt(0),
  )
  solver = await loadSolver(bytes)
  db = new CardDb(JSON.parse(cardsJson) as CardData)
})

const decklist = (text: string) =>
  parseDecklist(text, db).lines.map((l) => [l.printId, l.count] as [string, number])

/** The decklist text with one line changed (or removed, for an empty `to`). */
function edited(text: string, line: string, to: string) {
  expect(text).toContain(line)
  return text.replace(`${line}\n`, to ? `${to}\n` : '')
}

const fits = (log: string, deck: string) => fitsLog(solver.logNeeds(log, db), decklist(deck), db)

describe('fits the log', () => {
  it("the game's own decklist fits its log", () => {
    expect(fits(fleadLog, fleadDeck)).toBe(true)
    expect(fits(rayquazaLog, rayquazaDeck)).toBe(true)
    expect(fits(lucarioLog, lucarioDeck)).toBe(true)
  })

  it("a copy short doesn't fit", () => {
    // flead-nszoro: your Dipplin Knocked Out (line 165), a Dipplin drawn with Poké Pad and
    // evolved (189), a Dipplin taken as a prize (214): three at once, and the list has 3.
    expect(fits(fleadLog, edited(fleadDeck, '3 Dipplin PRE 10', '2 Dipplin PRE 10'))).toBe(false)
  })

  it("a card missing doesn't fit", () => {
    // flead-nszoro: you play Ultra Ball on your first turn (line 21).
    expect(fits(fleadLog, edited(fleadDeck, '2 Ultra Ball SVI 196', ''))).toBe(false)
    // Another game's deck: none of its Pokémon.
    expect(fits(fleadLog, rayquazaDeck)).toBe(false)
    expect(fits(rayquazaLog, fleadDeck)).toBe(false)
  })

  it('a card the log never names is free to change', () => {
    // flead-nszoro never shows your Shaymin.
    expect(fits(fleadLog, edited(fleadDeck, '1 Shaymin DRI 10', ''))).toBe(true)
  })
})

describe("a Saved Replay's deck", () => {
  const imported = (deck: string): Session => ({
    kind: 'import',
    log: fleadLog,
    deck,
    prizes: [],
    played: [],
    answers: [],
    stage: 'intro',
    at: 0,
  })

  it("is an import's decklist as typed, or a Replay's record's, in the order given", () => {
    const game = solver.newGame(db, decklist(rayquazaDeck))
    const saved = [
      newSavedReplay(
        { kind: 'replay', replay: { record: game, notes: [], goals: [] } },
        'New game',
      ),
      newSavedReplay(imported(fleadDeck), 'Import'),
    ]
    const decks = replayDecks(saved, db)
    expect(decks.map((d) => d.name)).toEqual(['New game', 'Import'])
    expect(decks[1].text).toBe(fleadDeck)
    // The record's deck as PTCG Live writes a list: the same cards back when parsed.
    expect(decklist(decks[0].text).sort()).toEqual(decklist(rayquazaDeck).sort())
    expect([...decks[0].decklist].sort()).toEqual(decklist(rayquazaDeck).sort())
  })

  it("is none for a board set up with no decklist, but a board's with one is that list", () => {
    const board = (list: [string, number][]) => {
      const replay = { record: solver.newBoard(db, list), notes: [], goals: [] }
      return newSavedReplay({ kind: 'replay', replay }, list.length ? 'Listed' : 'Typed')
    }
    const decks = replayDecks([board([]), board(decklist(fleadDeck))], db)
    expect(decks.map((d) => d.name)).toEqual(['Listed'])
  })

  it('is listed once when Replays share it, under the first', () => {
    const saved = [
      newSavedReplay(imported(fleadDeck), 'Later'),
      newSavedReplay(imported(fleadDeck), 'Earlier'),
      newSavedReplay(imported(''), 'No deck'),
    ]
    expect(replayDecks(saved, db).map((d) => d.name)).toEqual(['Later'])
  })
})
