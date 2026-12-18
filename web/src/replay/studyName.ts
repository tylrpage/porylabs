// A Saved Study's name, made once when the Study is made (docs/replay-viewer.md, "Getting in
// and out (M6.3)", Names): your deck's main Pokémon at its highest evolution, "vs" the
// opponent's when the record shows any, and the date. After that only Rename changes it.
import type { CardDb } from '../cards/db.ts'
import type { PokemonCard, Stage } from '../cards/types.ts'
import { parseDecklist } from '../deck/parse.ts'
import { lineThrough } from '../game/replay.ts'
import type { GameRecord, Solver } from '../game/solver.ts'
import type { Session } from './session.ts'

type Decklist = readonly (readonly [string, number])[]

const STAGE_RANK: Record<Stage, number> = { Basic: 0, 'Stage 1': 1, 'Stage 2': 2 }

interface Candidate {
  name: string
  copies: number
  attacks: number
  stage: number
  /** The name it evolves from (the card data's "evolves from"), if any. */
  from?: string
  /** Where it is listed: lower first. */
  order: number
}

/** The main Pokémon: most copies, then most attacks made, then highest stage, then listed
 *  first. Null when there is none. */
function mainPokemon(candidates: Candidate[], db: CardDb): string | null {
  const best = [...candidates].sort(
    (a, b) =>
      b.copies - a.copies || b.attacks - a.attacks || b.stage - a.stage || a.order - b.order,
  )[0]
  return best ? highestEvolution(best.name, candidates, db) : null
}

/** What the name shows for this main Pokémon: the highest-stage candidate that evolves from
 *  it, directly or through any Pokémon in the card data (so a stage skipped by Rare Candy,
 *  not in the list, still counts), by the card data's "evolves from"; where the line
 *  branches, then most copies, then listed first. The Pokémon itself when none does. */
function highestEvolution(main: string, candidates: Candidate[], db: CardDb): string {
  const byName = new Map(candidates.map((c) => [c.name, c]))
  const fromInData = (name: string) =>
    db
      .cardsByName(name)
      .map((card) => (card.kind === 'pokemon' ? (card as PokemonCard).evolvesFrom : undefined))
      .find((from) => from !== undefined)
  const evolvesFromMain = (c: Candidate) => {
    const walked = new Set<string>()
    for (let from = c.from; from !== undefined && !walked.has(from);) {
      if (from === main) return true
      walked.add(from)
      from = byName.get(from)?.from ?? fromInData(from)
    }
    return false
  }
  const best = candidates
    .filter(evolvesFromMain)
    .sort((a, b) => b.stage - a.stage || b.copies - a.copies || a.order - b.order)[0]
  return best?.name ?? main
}

/** Per Pokémon name, its copies over these prints (in the given order) and its highest
 *  stage. Prints that aren't Pokémon are left out. */
function byName(db: CardDb, prints: Decklist, attacks: Map<string, number>): Candidate[] {
  const out = new Map<string, Candidate>()
  for (const [print, count] of prints) {
    const card = db.cardOfPrint(print)
    if (card?.kind !== 'pokemon') continue
    const seen = out.get(card.name)
    const { stage: printed, evolvesFrom } = card as PokemonCard
    const stage = STAGE_RANK[printed]
    if (seen) {
      seen.copies += count
      seen.stage = Math.max(seen.stage, stage)
    } else
      out.set(card.name, {
        name: card.name,
        copies: count,
        attacks: attacks.get(card.name) ?? 0,
        stage,
        from: evolvesFrom,
        order: out.size,
      })
  }
  return [...out.values()]
}

/** Attacks each player made on the record's main line, per Pokémon name: the attacking
 *  Pokémon's top card in the state just before the attack, as the engine folds it. */
function attacksMade(solver: Solver, db: CardDb, record: GameRecord, line: number[]) {
  const made = [new Map<string, number>(), new Map<string, number>()]
  line.forEach((node, i) => {
    const action = record.nodes[node].action
    if (action.type !== 'attack' || i === 0) return
    const before = solver.fold(record, line[i - 1])
    const side = before.players[action.player]
    const pokemon = [side.active, ...side.bench].find((p) => p?.stack.includes(action.pokemon))
    const top = pokemon?.stack[pokemon.stack.length - 1]
    const print = top === undefined ? null : before.cards[top]?.card
    const name = print ? db.cardOfPrint(print)?.name : undefined
    if (name) made[action.player].set(name, (made[action.player].get(name) ?? 0) + 1)
  })
  return made
}

/** The prints of the opponent's cards in the order they were first put into play on the main
 *  line (as the end state knows them), for "listed first" on their side. */
function playOrder(solver: Solver, record: GameRecord, line: number[], player: number) {
  if (line.length === 0) return []
  const end = solver.fold(record, line[line.length - 1])
  const order: string[] = []
  for (const node of line) {
    const action = record.nodes[node].action
    if ((action.type !== 'playBasic' && action.type !== 'evolve') || action.player !== player)
      continue
    const print = end.cards[action.card]?.card
    if (print && !order.includes(print)) order.push(print)
  }
  return order
}

export function shortDate(date: Date): string {
  return date.toLocaleDateString('en-US', { month: 'short', day: 'numeric' })
}

/**
 * The name of a Study made now from this record, with your decklist: "Dragapult ex vs
 * Gardevoir ex - Dec 17", or "Dragapult ex - Dec 17" when the record shows none of the
 * opponent's Pokémon. Each side's main Pokémon shows at its highest evolution among your
 * decklist's Pokémon, or among the opponent's seen in the record. You are the record's viewpoint (Player 1 in an all-seeing record). Your
 * copies are your decklist's; the opponent's, the most of each print seen at one node of the
 * main line (replay knowledge, Seen this game).
 */
export function studyName(
  solver: Solver,
  db: CardDb,
  record: GameRecord,
  decklist: Decklist,
  date: Date,
): string {
  const seenBy = record.viewpoint === 'all' ? solver.project(record, 0) : record
  const you = seenBy.viewpoint === 'all' ? 0 : seenBy.viewpoint
  const opponent = 1 - you
  const line = lineThrough(seenBy)
  const attacks = attacksMade(solver, db, seenBy, line)
  const yours = mainPokemon(byName(db, decklist, attacks[you]), db)

  const knowledge = solver.knowledge(seenBy, line[line.length - 1], you)
  const seen = knowledge.players[opponent].opponentDeck?.seenThisGame ?? []
  const order = playOrder(solver, seenBy, line, opponent)
  const rank = (print: string) => {
    const at = order.indexOf(print)
    return at < 0 ? order.length : at
  }
  const theirs = mainPokemon(
    byName(
      db,
      [...seen].sort((a, b) => rank(a[0]) - rank(b[0])),
      attacks[opponent],
    ),
    db,
  )

  const pokemon = [yours, theirs].filter((n) => n !== null).join(' vs ')
  return `${pokemon || 'Study'} - ${shortDate(date)}`
}

/** Your decklist as the record has it: your player's decklist, or your deck's contents at the
 *  start. */
export function recordDecklist(record: GameRecord): Decklist {
  const you = record.viewpoint === 'all' ? 0 : record.viewpoint
  return record.players[you]?.decklist ?? record.start.players[you]?.deck.contents ?? []
}

/** The name of a Saved Study made now from this session. An import is named from what its
 *  log imports with no answers yet (the importer's current picks); one that can't be imported
 *  is named from your decklist alone. */
export function sessionName(solver: Solver, db: CardDb, session: Session, date: Date): string {
  if (session.kind === 'study')
    return studyName(solver, db, session.study.record, recordDecklist(session.study.record), date)
  const decklist = parseDecklist(session.deck, db).lines.map(
    (l) => [l.printId, l.count] as [string, number],
  )
  try {
    const { record } = solver.importLive(session.log, db, {
      decklist,
      prizes: session.prizes,
      answers: session.answers,
      played: session.played,
    })
    return studyName(solver, db, record, decklist, date)
  } catch {
    const yours = mainPokemon(byName(db, decklist, new Map()), db)
    return `${yours ?? 'Study'} - ${shortDate(date)}`
  }
}
