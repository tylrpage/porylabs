// The Rust solver core (../solver), compiled to WASM by `npm run wasm`. Records and
// states cross as JSON; their types are generated from the Rust ones (./types, by ts-rs).
import type { CardDb } from '../cards/db.ts'
import type { Card } from '../cards/types.ts'
import type { ImportJob, ImportReply } from './importWorker.ts'
import init, * as wasm from './wasm/porylabs_solver.js'
import type { Change } from './types/Change'
import type { ImportInput } from './types/ImportInput'
import type { ImportResult } from './types/ImportResult'
import type { Knowledge } from './types/Knowledge'
import type { Loc } from './types/Loc'
import type { LogNeed } from './types/LogNeed'
import type { BoardFacts } from './types/BoardFacts'
import type { Placed } from './types/Placed'
import type { Played } from './types/Played'
import type { PlayMove } from './types/PlayMove'
import type { PrizeQuestion } from './types/PrizeQuestion'
import type { Record as GameRecord } from './types/Record'
import type { RecordError } from './types/RecordError'
import type { State } from './types/State'
import type { Taken } from './types/Taken'
import type { Obstacle } from './types/Obstacle'
import type { Unstated } from './types/Unstated'

export type {
  GameRecord,
  ImportInput,
  ImportResult,
  Knowledge,
  LogNeed,
  PrizeQuestion,
  RecordError,
  State,
}

export interface Solver {
  /** The state at `node` (default: the end of the main line). Throws on a bad record. */
  fold(record: GameRecord, node?: number): State
  /** What `viewer` knew at `node` (default: the start): replay knowledge
   *  (docs/replay-viewer.md, Knowledge). `'both'`: Both players, each side as its owner knew
   *  it (an all-seeing record only). One viewer: their opponent's side has the opponent's
   *  deck list. Throws for another player's record. */
  knowledge(record: GameRecord, node: number | undefined, viewer: 0 | 1 | 'both'): Knowledge
  /** The Pokémon in play (by bottom card) that used their Ability this turn. */
  abilitiesUsed(state: State): number[]
  /** Every consistency error, on all branches. */
  check(record: GameRecord): RecordError[]
  /** The record with these changes made by hand at `node` (undefined: the start), as its new last
   *  node: at the end of a line they extend it, anywhere else they start a branch
   *  (docs/adding-plays.md). Throws, saying why, when they can't be made or change nothing. */
  addByHand(record: GameRecord, node: number | undefined, changes: Change[]): GameRecord
  /** The same for moving a card or a whole Pokémon to `to`, always on its owner's side. Throws,
   *  saying why, when the table can't hold it there. */
  moveByHand(record: GameRecord, node: number | undefined, taken: Taken, to: Loc): GameRecord
  /** Where playing on with the engine from `node` (undefined: the start) stands after these moves: what it
   *  asks next, and once the play is over its nodes, to go after the record's last one
   *  (docs/adding-plays.md, "Playing"). `cards`: the record's `analysisCards`. Throws when the engine
   *  refuses a move. */
  playOn(record: GameRecord, node: number | undefined, moves: PlayMove[], cards: string): Played
  /** The record with one of `cards` (which nobody can tell apart) named `print` from `node` on. It
   *  adds no node (docs/adding-plays.md, "Built: naming a card"). Throws, saying why, when it can't
   *  be that card. */
  nameCard(record: GameRecord, node: number | undefined, cards: number[], print: string): GameRecord
  /** The record without the last name given at `node`. Throws when a later change needs it. */
  unnameCard(record: GameRecord, node: number): GameRecord
  /** An all-seeing record as `player` sees it. */
  project(record: GameRecord, player: 0 | 1): GameRecord
  /** Node 0 of a new game from your decklist (`[print, count][]`) against the passive
   *  opponent, as you see it (docs/solver.md, One flow). */
  newGame(db: CardDb, decklist: readonly (readonly [string, number])[]): GameRecord
  /** A board to set up from your decklist, for your turn: nothing placed but the unknown Prize cards
   *  and the opponent's placeholder Pokémon (docs/adding-plays.md, "Set-up boards"). With an empty decklist
   *  the deck is blank cards, to type into (`typeDeck`). */
  newBoard(db: CardDb, decklist: readonly (readonly [string, number])[]): GameRecord
  /** The record with a board to set up for `player`'s turn as its new last node, a line of its own,
   *  filled with the table at `node` as they knew it. The turn starts afresh. Throws, saying why, when
   *  it can't be. */
  setUpFrom(record: GameRecord, node: number, player: number): GameRecord
  /** The cards placed on the set-up board at node `board`; null for any other node, and once something
   *  was added after the placing. */
  placedCards(record: GameRecord, board: number): Placed[] | null
  /** The record with these cards placed on its set-up board at node `board` and no others. Throws,
   *  saying why, when the table or a deck can't hold them. */
  placeCards(record: GameRecord, board: number, placed: Placed[]): GameRecord
  /** The record with damage counters and Special Conditions changed on the Pokémon of its set-up board at
   *  node `board`, the placeholder too, as part of the placing. Throws, saying why, when it can't be. */
  changePlaced(record: GameRecord, board: number, changes: Change[]): GameRecord
  /** The record with a card or a whole Pokémon moved on its set-up board at node `board`, as part of the
   *  placing. Throws, saying why, when the table can't hold it there. */
  movePlaced(record: GameRecord, board: number, taken: Taken, to: Loc): GameRecord
  /** The record with the deck of its set-up board at node `board`, started with an empty decklist, typed:
   *  `size` cards, `cards` among them and the rest blank. Throws, saying why, when it can't be. */
  typeDeck(record: GameRecord, board: number, cards: [string, number][], size: number): GameRecord
  /** The record with its set-up board at node `board` stating these facts of the turn and the last one, and
   *  no others. Throws, saying why, when a card they name isn't in the discard pile. */
  stateFacts(record: GameRecord, board: number, facts: BoardFacts): GameRecord
  /** What the cards' texts ask at `node` that the record doesn't say. `cards`: the record's
   *  `analysisCards`. */
  unstated(record: GameRecord, node: number | undefined, cards: string): Unstated[]
  /** What stands in the way of analysing the position at `node` for `asker`'s goals, what stops it
   *  first. `cards`: the record's `analysisCards`. */
  obstacles(record: GameRecord, node: number | undefined, asker: number, cards: string): Obstacle[]
  /** Whether pasted text looks like a PTCG Live log. */
  isLiveLog(text: string): boolean
  /** Imports a PTCG Live log with your decklist and answers (docs/live-import.md). */
  importLive(log: string, db: CardDb, input: ImportInput): ImportResult
  /** Your prizes for an import: the ones taken, and what each unknown one could be. */
  prizeQuestion(log: string, db: CardDb, input: ImportInput): PrizeQuestion
  /** What your decklist needs to fit a PTCG Live log: every card of yours the log names,
   *  with the most copies of it the log shows at once (docs/replay-viewer.md, Getting in and
   *  out). */
  logNeeds(log: string, db: CardDb): LogNeed[]
}

/** The card data the importer needs, as JSON: every card named in the log or the decklist.
 *  Remembered for the last log and list, since every step of an import asks again. */
let lastCards: { db: CardDb; log: string; deck: string; json: string } | undefined
function importCards(log: string, db: CardDb, input: ImportInput): string {
  const deck = JSON.stringify(input.decklist)
  if (lastCards?.db === db && lastCards.log === log && lastCards.deck === deck)
    return lastCards.json
  const json = importData(db, input.decklist, log)
  lastCards = { db, log, deck, json }
  return json
}

/** `cardDataFor` with the sets, whose IDs read the Live IDs of a log Live exported with
 *  them (docs/live-import.md, Live IDs). */
function importData(
  db: CardDb,
  decklist: readonly (readonly [string, number])[],
  log: string,
): string {
  return JSON.stringify({ sets: db.data.sets, cards: cardDataFor(db, decklist, log) })
}

/** The card data the WASM gets for a decklist (and a log's text, for an import): every card
 *  in the list or named in the text, plus the Pokémon each of them evolves from, all the way
 *  down. The engine needs those: Rare Candy checks a Stage 2 against the Stage 1 between it
 *  and the Basic, and a deck can run Rare Candy with no Stage 1. */
export function cardDataFor(
  db: CardDb,
  decklist: readonly (readonly [string, number])[],
  text: string,
): Card[] {
  const listed = new Set(decklist.map(([print]) => db.cardOfPrint(print)?.id))
  const picked = new Set(db.cards.filter((c) => listed.has(c.id) || text.includes(c.name)))
  const names = new Set([...picked].map((c) => c.name))
  for (const card of picked) {
    const from = card.kind === 'pokemon' ? card.evolvesFrom : undefined
    if (from && !names.has(from)) {
      names.add(from)
      for (const c of db.cards) if (c.name === from) picked.add(c)
    }
  }
  return db.cards.filter((c) => picked.has(c))
}

/** `record` with the last node of `edited` (as JSON) added. The nodes there were stay the same
 *  objects, so the page needn't fold them again. */
const withNew = (record: GameRecord, edited: string): GameRecord => ({
  ...record,
  nodes: [...record.nodes, (JSON.parse(edited) as GameRecord).nodes[record.nodes.length]],
})

/** `record` with its node `node` as `edited` (as JSON) has it, the others the same objects. */
const withChanged = (record: GameRecord, node: number, edited: string): GameRecord => {
  const nodes = [...record.nodes]
  nodes[node] = (JSON.parse(edited) as GameRecord).nodes[node]
  return { ...record, nodes }
}

/** `record` with the placing of its set-up board `board` as `edited` (as JSON) has it. A typed deck's start
 *  changes too: it lists the cards on the board. */
const withPlaced = (record: GameRecord, board: number, edited: string): GameRecord =>
  record.start.players.some(({ deck }) => deck.typed)
    ? (JSON.parse(edited) as GameRecord)
    : withChanged(record, board, edited)

const solver: Solver = {
  fold: (record, node) => JSON.parse(wasm.fold(JSON.stringify(record), node)) as State,
  knowledge: (record, node, viewer) =>
    JSON.parse(
      wasm.knowledge(JSON.stringify(record), node, viewer === 'both' ? undefined : viewer),
    ) as Knowledge,
  abilitiesUsed: (state) => JSON.parse(wasm.abilities_used(JSON.stringify(state))) as number[],
  check: (record) => JSON.parse(wasm.check(JSON.stringify(record))) as RecordError[],
  addByHand: (record, node, changes) =>
    withNew(record, wasm.add_by_hand(JSON.stringify(record), node, JSON.stringify(changes))),
  moveByHand: (record, node, taken, to) =>
    withNew(
      record,
      wasm.move_by_hand(JSON.stringify(record), node, JSON.stringify(taken), JSON.stringify(to)),
    ),
  playOn: (record, node, moves, cards) =>
    JSON.parse(wasm.play_on(JSON.stringify(record), node, JSON.stringify(moves), cards)) as Played,
  nameCard: (record, node, cards, print) =>
    // The start has no card to name: Rust says so.
    withChanged(
      record,
      node ?? 0,
      wasm.name_card(JSON.stringify(record), node, JSON.stringify(cards), print),
    ),
  unnameCard: (record, node) =>
    withChanged(record, node, wasm.unname_card(JSON.stringify(record), node)),
  project: (record, player) =>
    JSON.parse(wasm.project(JSON.stringify(record), player)) as GameRecord,
  newGame: (db, decklist) =>
    JSON.parse(
      wasm.new_game(JSON.stringify(cardDataFor(db, decklist, '')), JSON.stringify(decklist)),
    ) as GameRecord,
  newBoard: (db, decklist) =>
    JSON.parse(
      wasm.new_board(JSON.stringify(cardDataFor(db, decklist, '')), JSON.stringify(decklist)),
    ) as GameRecord,
  setUpFrom: (record, node, player) =>
    withNew(record, wasm.set_up_from(JSON.stringify(record), node, player)),
  placedCards: (record, board) =>
    JSON.parse(wasm.placed_cards(JSON.stringify(record), board)) as Placed[] | null,
  placeCards: (record, board, placed) =>
    withPlaced(
      record,
      board,
      wasm.place_cards(JSON.stringify(record), board, JSON.stringify(placed)),
    ),
  changePlaced: (record, board, changes) =>
    withChanged(
      record,
      board,
      wasm.change_placed(JSON.stringify(record), board, JSON.stringify(changes)),
    ),
  movePlaced: (record, board, taken, to) =>
    withPlaced(
      record,
      board,
      wasm.move_placed(JSON.stringify(record), board, JSON.stringify(taken), JSON.stringify(to)),
    ),
  typeDeck: (record, board, cards, size) =>
    JSON.parse(
      wasm.type_deck(JSON.stringify(record), board, JSON.stringify(cards), size),
    ) as GameRecord,
  stateFacts: (record, board, facts) =>
    withChanged(
      record,
      board,
      wasm.state_facts(JSON.stringify(record), board, JSON.stringify(facts)),
    ),
  unstated: (record, node, cards) =>
    JSON.parse(wasm.unstated(JSON.stringify(record), node, cards)) as Unstated[],
  obstacles: (record, node, asker, cards) =>
    JSON.parse(wasm.obstacles(JSON.stringify(record), node, asker, cards)) as Obstacle[],
  isLiveLog: (text) => wasm.is_live_log(text),
  importLive: (log, db, input) =>
    JSON.parse(
      wasm.import_live(log, importCards(log, db, input), JSON.stringify(input)),
    ) as ImportResult,
  prizeQuestion: (log, db, input) =>
    JSON.parse(
      wasm.prize_question(log, importCards(log, db, input), JSON.stringify(input)),
    ) as PrizeQuestion,
  logNeeds: (log, db) => JSON.parse(wasm.log_needs(log, importData(db, [], log))) as LogNeed[],
}

/**
 * Runs the Live log import (`importLive`, `prizeQuestion`) off the main thread, in a Web
 * Worker with its own copy of the WASM solver, so a long import never freezes the page.
 * Where there's no Worker (tests under jsdom) it has `sync` instead: the same calls on the
 * main thread, which the page then makes while rendering.
 */
export interface ImportRunner {
  importLive(log: string, db: CardDb, input: ImportInput): Promise<ImportResult>
  prizeQuestion(log: string, db: CardDb, input: ImportInput): Promise<PrizeQuestion>
  logNeeds(log: string, db: CardDb): Promise<LogNeed[]>
  sync?: Pick<Solver, 'importLive' | 'prizeQuestion' | 'logNeeds'>
}

let runner: ImportRunner | undefined

/** The import runner (one worker for the whole site, started on first use). */
export function importRunner(solver: Solver): ImportRunner {
  if (runner) return runner
  if (typeof Worker === 'undefined') {
    runner = {
      importLive: async (log, db, input) => solver.importLive(log, db, input),
      prizeQuestion: async (log, db, input) => solver.prizeQuestion(log, db, input),
      logNeeds: async (log, db) => solver.logNeeds(log, db),
      sync: solver,
    }
    return runner
  }
  const worker = new Worker(new URL('./importWorker.ts', import.meta.url), { type: 'module' })
  const waiting = new Map<number, { resolve(json: string): void; reject(e: Error): void }>()
  let next = 0
  worker.onmessage = ({ data }: MessageEvent<ImportReply>) => {
    const job = waiting.get(data.id)
    waiting.delete(data.id)
    if ('json' in data) job?.resolve(data.json)
    else job?.reject(new Error(data.error))
  }
  worker.onerror = (e) => {
    for (const job of waiting.values()) job.reject(new Error(e.message || 'The import failed'))
    waiting.clear()
  }
  const call = (fn: ImportJob['fn'], log: string, db: CardDb, input?: ImportInput) =>
    new Promise<string>((resolve, reject) => {
      const id = next++
      waiting.set(id, { resolve, reject })
      const job: ImportJob = {
        id,
        fn,
        log,
        cards: input ? importCards(log, db, input) : JSON.stringify(cardDataFor(db, [], log)),
        input: input ? JSON.stringify(input) : '',
      }
      worker.postMessage(job)
    })
  runner = {
    importLive: async (log, db, input) =>
      JSON.parse(await call('importLive', log, db, input)) as ImportResult,
    prizeQuestion: async (log, db, input) =>
      JSON.parse(await call('prizeQuestion', log, db, input)) as PrizeQuestion,
    logNeeds: async (log, db) => JSON.parse(await call('logNeeds', log, db)) as LogNeed[],
  }
  return runner
}

let loading: Promise<Solver> | undefined

/**
 * Loads the WASM module once. In the browser it fetches the `.wasm` file Vite bundles; tests
 * pass the file's bytes instead.
 */
export function loadSolver(bytes?: BufferSource): Promise<Solver> {
  loading ??= init(bytes ? { module_or_path: bytes } : undefined).then(() => solver)
  return loading
}
