// A Study's name from its decks (docs/replay-viewer.md, "Getting in and out (M6.3)", Names).
// Expected names are worked out by hand from the logs and decklists.
import { beforeAll, describe, expect, it } from 'vitest'
import { CardDb } from '../cards/db.ts'
import type { CardData } from '../cards/types.ts'
import { parseDecklist } from '../deck/parse.ts'
import { loadSolver, type Solver } from '../game/solver.ts'
import wasmDataUrl from '../game/wasm/porytools_solver_bg.wasm?inline'
import cardsJson from '../../public/data/cards.json?raw'
import mabomasnowLog from '../../../solver/tests/fixtures/live/alakazam-mabomasnow.txt?raw'
import mabomasnowDeck from '../../../solver/tests/fixtures/live/alakazam-mabomasnow.deck.txt?raw'
import lucarioLog from '../../../solver/tests/fixtures/live/mlucario-ceruledge.txt?raw'
import lucarioDeck from '../../../solver/tests/fixtures/live/mlucario-ceruledge.deck.txt?raw'
import type { Session } from './session.ts'
import { sessionName } from './studyName.ts'

let solver: Solver
let db: CardDb
beforeAll(async () => {
  const bytes = Uint8Array.from(atob(wasmDataUrl.slice(wasmDataUrl.indexOf(',') + 1)), (c) =>
    c.charCodeAt(0),
  )
  solver = await loadSolver(bytes)
  db = new CardDb(JSON.parse(cardsJson) as CardData)
})

const dec17 = new Date(2026, 11, 17)
const imported = (log: string, deck: string): Session => ({
  kind: 'import',
  log,
  deck,
  prizes: [],
  played: [],
  answers: [],
  stage: 'intro',
  at: 0,
})
const newGame = (deck: string): Session => {
  const decklist = parseDecklist(deck, db).lines.map(
    (l) => [l.printId, l.count] as [string, number],
  )
  return { kind: 'study', study: { record: solver.newGame(db, decklist), notes: [], goals: [] } }
}

describe("A Study's name", () => {
  it('breaks a tie in copies by attacks made: Abra attacked twice, Kadabra never', () => {
    // Yours: 4 Abra and 4 Kadabra; Abra used Teleportation Attack twice, Kadabra attacked
    // never. Theirs: Snover three times at the end (one Knocked Out, the Active, one played
    // to the Bench), Mega Abomasnow ex twice (the mulligan), Kyogre once.
    expect(sessionName(solver, db, imported(mabomasnowLog, mabomasnowDeck), dec17)).toBe(
      'Abra vs Snover · Dec 17',
    )
  })

  it('breaks a tie in attacks by stage', () => {
    // Yours: 3 each of Solrock (listed first), Mega Lucario ex and Riolu; Solrock used Cosmic
    // Beam twice and Mega Lucario ex Mega Brave twice; Mega Lucario ex is a Stage 1.
    // Theirs: Charcadet four times at the end (two in the discard under Knocked Out Ceruledge
    // ex, one under the Ceruledge ex on the Bench, one found with Ultra Ball), Ceruledge ex
    // three.
    expect(sessionName(solver, db, imported(lucarioLog, lucarioDeck), dec17)).toBe(
      'Mega Lucario ex vs Charcadet · Dec 17',
    )
  })

  it('names a new game from your decklist alone: no opponent Pokémon is seen', () => {
    // 4 Kadabra and 4 Abra, no attacks: the Stage 1 wins.
    expect(sessionName(solver, db, newGame('4 Abra MEG 54\n4 Kadabra MEG 55'), dec17)).toBe(
      'Kadabra · Dec 17',
    )
  })

  it('breaks a tie in copies, attacks and stage by list order', () => {
    expect(sessionName(solver, db, newGame('4 Dunsparce JTG 120\n4 Abra MEG 54'), dec17)).toBe(
      'Dunsparce · Dec 17',
    )
    expect(sessionName(solver, db, newGame('4 Abra MEG 54\n4 Dunsparce JTG 120'), dec17)).toBe(
      'Abra · Dec 17',
    )
  })

  it('counts copies of one name over its prints', () => {
    // 2 + 2 Dunsparce outnumber 3 Abra.
    expect(
      sessionName(
        solver,
        db,
        newGame('3 Abra MEG 54\n2 Dunsparce JTG 120\n2 Dunsparce TEF 128'),
        dec17,
      ),
    ).toBe('Dunsparce · Dec 17')
  })
})
