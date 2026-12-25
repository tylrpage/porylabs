// A Saved Replay's name, made once when the Replay is made (docs/replay-viewer.md, "Getting in
// and out (M6.3)", Names): your deck's main Pokémon at its highest evolution, "vs" the
// opponent's when the record shows any, and the date. After that only Rename changes it.
// The same two Pokémon are the pictures on its tile in Your Replays.
import type { CardDb } from '../cards/db.ts'
import type { PokemonCard, Stage } from '../cards/types.ts'
import { parseDecklist } from '../deck/parse.ts'
import { lineThrough } from '../game/replay.ts'
import type { GameRecord, Solver } from '../game/solver.ts'
import type { Session } from './session.ts'
import type { ReplayPictures } from './replays.ts'
import { startDeck } from './setUp.ts'

type Decklist = readonly (readonly [string, number])[]

const STAGE_RANK: Record<Stage, number> = { Basic: 0, 'Stage 1': 1, 'Stage 2': 2 }

interface Candidate {
  name: string
  /** The print shown for it: the one with most copies, then listed first. */
  print: string
  printCopies: number
  copies: number
  attacks: number
  /** Damage its attacks did to the other side's Pokémon (damage counters placed, × 10). */
  damage: number
  stage: number
  /** The name it evolves from (the card data's "evolves from"), if any. */
  from?: string
  /** Where it is listed: lower first. */
  order: number
}

/** A side's main Pokémon at its highest evolution: its name, and the print to picture. */
export interface MainPokemon {
  name: string
  print: string
}

/** Both sides' main Pokémon; the opponent's is null when the record shows none. */
export interface Mains {
  yours: MainPokemon | null
  theirs: MainPokemon | null
}

/** The main Pokémon: most copies, then most attacks made, then highest stage, then listed
 *  first; for the opponent, most damage dealt before all of these. Null when there is none. */
function mainPokemon(candidates: Candidate[], db: CardDb, damageFirst = false): MainPokemon | null {
  const best = [...candidates].sort(
    (a, b) =>
      (damageFirst ? b.damage - a.damage : 0) ||
      b.copies - a.copies ||
      b.attacks - a.attacks ||
      b.stage - a.stage ||
      a.order - b.order,
  )[0]
  return best ? highestEvolution(best.name, candidates, db) : null
}

/** The opponent's main Pokémon from their prints seen (in play order) and their attacks per
 *  Pokémon name: most damage dealt first, since the copies one game shows say little about
 *  their deck. */
export function opponentMain(db: CardDb, seen: Decklist, attacks: Attacks): MainPokemon | null {
  return mainPokemon(byName(db, seen, attacks), db, true)
}

/** What the name shows for this main Pokémon: the highest-stage candidate that evolves from
 *  it, directly or through any Pokémon in the card data (so a stage skipped by Rare Candy,
 *  not in the list, still counts), by the card data's "evolves from"; where the line
 *  branches, then most copies, then listed first. The Pokémon itself when none does. */
function highestEvolution(main: string, candidates: Candidate[], db: CardDb): MainPokemon {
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
  const shown = best ?? byName.get(main)!
  return { name: shown.name, print: shown.print }
}

/** Per Pokémon name, its copies over these prints (in the given order) and its highest
 *  stage. Prints that aren't Pokémon are left out. */
function byName(db: CardDb, prints: Decklist, attacks: Attacks): Candidate[] {
  const out = new Map<string, Candidate>()
  for (const [print, count] of prints) {
    const card = db.cardOfPrint(print)
    if (card?.kind !== 'pokemon') continue
    const seen = out.get(card.name)
    const { stage: printed, evolvesFrom } = card as PokemonCard
    const stage = STAGE_RANK[printed]
    if (seen) {
      seen.copies += count
      if (count > seen.printCopies) {
        seen.print = print
        seen.printCopies = count
      }
      seen.stage = Math.max(seen.stage, stage)
    } else
      out.set(card.name, {
        name: card.name,
        print,
        printCopies: count,
        copies: count,
        attacks: attacks.get(card.name)?.made ?? 0,
        damage: attacks.get(card.name)?.damage ?? 0,
        stage,
        from: evolvesFrom,
        order: out.size,
      })
  }
  return [...out.values()]
}

/** A side's attacks per Pokémon name: how many it made and the damage they dealt. */
type Attacks = Map<string, { made: number; damage: number }>

/** Attacks each player made on the record's main line, per Pokémon name: the attacking
 *  Pokémon's top card in the state just before the attack, as the engine folds it. An
 *  attack's damage is the damage counters it added to the other side's Pokémon, from the
 *  state before the attack to the state after it (before any Knock Out), × 10. */
function attacksMade(solver: Solver, db: CardDb, record: GameRecord, line: number[]) {
  const made: Attacks[] = [new Map(), new Map()]
  line.forEach((node, i) => {
    const action = record.nodes[node].action
    if (action.type !== 'attack' || i === 0) return
    const before = solver.fold(record, line[i - 1])
    const side = before.players[action.player]
    const pokemon = [side.active, ...side.bench].find((p) => p?.stack.includes(action.pokemon))
    const top = pokemon?.stack[pokemon.stack.length - 1]
    const print = top === undefined ? null : before.cards[top]?.card
    const name = print ? db.cardOfPrint(print)?.name : undefined
    if (!name) return
    const after = solver.fold(record, node)
    const inPlay = (s: typeof before, player: number) => {
      const p = s.players[player]
      return [p.active, ...p.bench].filter((q) => q !== null && q !== undefined)
    }
    const countersBefore = new Map(
      inPlay(before, 1 - action.player).map((q) => [q.stack[0], q.counters]),
    )
    const damage = inPlay(after, 1 - action.player).reduce(
      (sum, q) => sum + 10 * Math.max(0, q.counters - (countersBefore.get(q.stack[0]) ?? 0)),
      0,
    )
    const seen = made[action.player].get(name) ?? { made: 0, damage: 0 }
    made[action.player].set(name, { made: seen.made + 1, damage: seen.damage + damage })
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
 * Both sides' main Pokémon in this record, with your decklist. Each side's main Pokémon is
 * at its highest evolution among your decklist's Pokémon, or among the opponent's seen in
 * the record. You are the record's viewpoint (Player 1 in an all-seeing record). Your copies
 * are your decklist's; the opponent's, the most of each print seen at one node of the main
 * line (replay knowledge, Seen this game).
 */
export function replayMains(
  solver: Solver,
  db: CardDb,
  record: GameRecord,
  decklist: Decklist,
): Mains {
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
  const theirs = opponentMain(
    db,
    [...seen].sort((a, b) => rank(a[0]) - rank(b[0])),
    attacks[opponent],
  )
  return { yours, theirs }
}

/** The name from both sides' main Pokémon: "Dragapult ex vs Gardevoir ex - Dec 17", or
 *  "Dragapult ex - Dec 17" when the record shows none of the opponent's Pokémon. */
export function mainsName({ yours, theirs }: Mains, date: Date): string {
  const pokemon = [yours, theirs]
    .filter((m) => m !== null)
    .map((m) => m.name)
    .join(' vs ')
  return `${pokemon || 'Replay'} - ${shortDate(date)}`
}

/** The decklist you gave the record: none for a board whose deck was typed. */
export function recordDecklist(record: GameRecord): Decklist {
  const you = record.viewpoint === 'all' ? 0 : record.viewpoint
  return record.players[you]?.decklist ?? []
}

/** What your deck started as on the record's main line; nothing where that isn't known. */
function mainLineDeck(solver: Solver, record: GameRecord): Decklist {
  const you = record.viewpoint === 'all' ? 0 : record.viewpoint
  const line = lineThrough(record)
  return startDeck(solver.fold(record, line[line.length - 1]), you).contents ?? []
}

/** Both sides' main Pokémon in this session. An import is read from what its log imports
 *  with no answers yet (the importer's current picks); one that can't be imported, from
 *  your decklist alone. */
export function sessionMains(solver: Solver, db: CardDb, session: Session): Mains {
  if (session.kind === 'replay')
    return replayMains(
      solver,
      db,
      session.replay.record,
      mainLineDeck(solver, session.replay.record),
    )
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
    return replayMains(solver, db, record, decklist)
  } catch {
    return { yours: mainPokemon(byName(db, decklist, new Map()), db), theirs: null }
  }
}

/** The prints pictured on a Saved Replay's tile: each side's main Pokémon, or null. */
export function mainsPictures({ yours, theirs }: Mains): ReplayPictures {
  return { yours: yours?.print ?? null, theirs: theirs?.print ?? null }
}

/** The name of a Saved Replay made now from this session (`sessionMains`). */
export function sessionName(solver: Solver, db: CardDb, session: Session, date: Date): string {
  return mainsName(sessionMains(solver, db, session), date)
}
