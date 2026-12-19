// A Replay's name from its decks (docs/replay-viewer.md, "Getting in and out (M6.3)", Names).
// Expected names are worked out by hand from the logs and decklists.
import { beforeAll, describe, expect, it } from 'vitest'
import { CardDb } from '../cards/db.ts'
import type { CardData } from '../cards/types.ts'
import { parseDecklist } from '../deck/parse.ts'
import { loadSolver, type Solver } from '../game/solver.ts'
import wasmDataUrl from '../game/wasm/porylabs_solver_bg.wasm?inline'
import cardsJson from '../../public/data/cards.json?raw'
import mabomasnowLog from '../../../solver/tests/fixtures/live/alakazam-mabomasnow.txt?raw'
import mabomasnowDeck from '../../../solver/tests/fixtures/live/alakazam-mabomasnow.deck.txt?raw'
import lucarioLog from '../../../solver/tests/fixtures/live/mlucario-ceruledge.txt?raw'
import lucarioDeck from '../../../solver/tests/fixtures/live/mlucario-ceruledge.deck.txt?raw'
import type { Session } from './session.ts'
import { mainsPictures, opponentMain, sessionMains, sessionName } from './replayName.ts'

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
  return { kind: 'replay', replay: { record: solver.newGame(db, decklist), notes: [], goals: [] } }
}

describe("A Replay's name", () => {
  it('breaks a tie in copies by attacks made: Abra attacked twice, Kadabra never', () => {
    // Yours: 4 Abra and 4 Kadabra; Abra used Teleportation Attack twice, Kadabra attacked
    // never. Abra's highest evolution in the decklist: Alakazam (Stage 2, from Kadabra).
    // Theirs, by damage dealt: Kyogre's Swirling Waves did 130; Snover's Icy Snow 30 three
    // times and Beat 10, 100 in all.
    expect(sessionName(solver, db, imported(mabomasnowLog, mabomasnowDeck), dec17)).toBe(
      'Alakazam vs Kyogre - Dec 17',
    )
  })

  it('breaks a tie in attacks by stage', () => {
    // Yours: 3 each of Solrock (listed first), Mega Lucario ex and Riolu; Solrock used Cosmic
    // Beam twice and Mega Lucario ex Mega Brave twice; Mega Lucario ex is a Stage 1.
    // Theirs, by damage dealt: Ceruledge ex's Abyssal Flames did 130 and 190, 320 in all;
    // Moltres's Fighting Wings 110 and 20 four times, 190 (it made more attacks). Nothing in
    // your decklist evolves from Mega Lucario ex.
    expect(sessionName(solver, db, imported(lucarioLog, lucarioDeck), dec17)).toBe(
      'Mega Lucario ex vs Ceruledge ex - Dec 17',
    )
  })

  it('names a new game from your decklist alone: no opponent Pokémon is seen', () => {
    // 4 Kadabra and 4 Abra, no attacks: the Stage 1 wins.
    expect(sessionName(solver, db, newGame('4 Abra MEG 54\n4 Kadabra MEG 55'), dec17)).toBe(
      'Kadabra - Dec 17',
    )
  })

  it("shows a new game's main Pokémon at its highest evolution in the decklist", () => {
    // The Alakazam deck: 4 Kadabra and 4 Abra tie, no attacks, the Stage 1 wins; Alakazam
    // evolves from Kadabra.
    expect(sessionName(solver, db, newGame(mabomasnowDeck), dec17)).toBe('Alakazam - Dec 17')
  })

  it('follows "evolves from" through the card data, so a skipped middle stage still counts', () => {
    // Abra to Alakazam by Rare Candy, no Kadabra listed: Alakazam evolves from Kadabra, and
    // Kadabra (not in the decklist) from Abra.
    expect(
      sessionName(
        solver,
        db,
        newGame('4 Abra MEG 54\n3 Alakazam MEG 56\n4 Rare Candy MEG 125'),
        dec17,
      ),
    ).toBe('Alakazam - Dec 17')
  })

  it('takes the highest stage where the line branches, then most copies, then list order', () => {
    // Applin to Flapple (Stage 1, 3 copies) or Dipplin (Stage 1) to Hydrapple ex (Stage 2, 1
    // copy): the Stage 2.
    expect(
      sessionName(
        solver,
        db,
        newGame('4 Applin TWM 17\n3 Flapple SSP 139\n1 Dipplin TWM 18\n1 Hydrapple ex SCR 14'),
        dec17,
      ),
    ).toBe('Hydrapple ex - Dec 17')
    // Charcadet to Armarouge or Ceruledge ex, both Stage 1.
    expect(
      sessionName(
        solver,
        db,
        newGame('4 Charcadet SSP 32\n1 Armarouge SSP 34\n2 Ceruledge ex SSP 36'),
        dec17,
      ),
    ).toBe('Ceruledge ex - Dec 17')
    expect(
      sessionName(
        solver,
        db,
        newGame('4 Charcadet SSP 32\n2 Armarouge SSP 34\n2 Ceruledge ex SSP 36'),
        dec17,
      ),
    ).toBe('Armarouge - Dec 17')
  })

  it('names a record with no Pokémon either side "Replay"', () => {
    expect(sessionName(solver, db, newGame('4 Ultra Ball MEG 131'), dec17)).toBe('Replay - Dec 17')
  })

  it('breaks a tie in copies, attacks and stage by list order', () => {
    expect(sessionName(solver, db, newGame('4 Dunsparce JTG 120\n4 Abra MEG 54'), dec17)).toBe(
      'Dunsparce - Dec 17',
    )
    expect(sessionName(solver, db, newGame('4 Abra MEG 54\n4 Dunsparce JTG 120'), dec17)).toBe(
      'Abra - Dec 17',
    )
  })

  it("ranks the opponent's Pokémon by damage dealt, then copies seen", () => {
    // Seen: 4 Beldum and 3 Metang (Stage 1, from Beldum), 2 Drilbur and 2 Mega Excadrill ex
    // (Stage 1, from Drilbur). Mega Excadrill ex dealt the damage: it is named though the
    // Beldum line has more copies.
    const seen: [string, number][] = [
      ['CRI-59', 4],
      ['CRI-60', 3],
      ['PBL-46', 2],
      ['PBL-65', 2],
    ]
    expect(
      opponentMain(db, seen, new Map([['Mega Excadrill ex', { made: 2, damage: 460 }]]))?.name,
    ).toBe('Mega Excadrill ex')
    // No attacks: most copies, Beldum, shown at its highest evolution seen, Metang.
    expect(opponentMain(db, seen, new Map())?.name).toBe('Metang')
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
    ).toBe('Dunsparce - Dec 17')
  })
})

describe("A Saved Replay's tile pictures", () => {
  const names = (session: Session) => {
    const { yours, theirs } = mainsPictures(sessionMains(solver, db, session))
    return [yours, theirs].map((print) => (print ? db.cardOfPrint(print)?.name : null))
  }

  it('pictures the Pokémon the name shows, yours then theirs', () => {
    // The name is "Alakazam vs Kyogre" (above).
    expect(names(imported(mabomasnowLog, mabomasnowDeck))).toEqual(['Alakazam', 'Kyogre'])
  })

  it("leaves the opponent's unknown when the record shows none of their Pokémon", () => {
    expect(names(newGame(mabomasnowDeck))).toEqual(['Alakazam', null])
  })

  it('leaves both unknown with no Pokémon in your decklist', () => {
    expect(names(newGame('4 Ultra Ball MEG 131'))).toEqual([null, null])
  })
})
