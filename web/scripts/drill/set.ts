// The set of drill questions the site serves for a day (docs/decklist-drilling.md, "The server"):
// about 5 for every thing that can be asked, each with the fields it is found by, and mixed batches
// ready to hand out. Refused when there is too little in it, and the last one then stays. For now
// it is a file (`drill-set.ts` writes it). Fields are copied one by one, so nothing else about a list gets in.

import { renameSync, writeFileSync } from 'node:fs'
import type { CardDb } from '../../src/cards/db.ts'
import type { ArchetypeIcons, SavedTournament } from '../decklists/standings.ts'
import { ALL_ENERGY, type CountShare } from './counts.ts'
import { type Evidence, factArchetype } from './facts.ts'
import type { ArchetypeOdds } from './model.ts'
import {
  ACE_SPEC_RULE,
  type Askable,
  type Difficulty,
  type DrillQuestion,
  pick,
  questionWriter,
  RULE_SHARE,
  seeded,
  type Sort,
  SORTS,
} from './questions.ts'

export const TYPES = ['archetype', 'count', 'energy', 'fact', 'tech'] as const
export type QuestionType = (typeof TYPES)[number]

/** What a question is about. A miss brings back the same thing with other cards shown. */
export interface Thing {
  type: QuestionType
  /** Limitless's name, or "Dragapult" where a fact or tech is about every Dragapult build. */
  archetype: string
  /** The card counted, or a tech question's right choice: its name, or a kind's print where a deck
   *  fact is about one. `ALL_ENERGY` for all Energy. Null for an archetype question. */
  card: string | null
  /** The card shown that a deck fact or the rule on ACE SPECs starts from, named the same way. */
  otherCard: string | null
}

/** What the page needs to ask, score and explain a question. */
export interface AskedQuestion {
  /** By print, for their pictures: look them up with `CardDb.cardOfPrint`. */
  cards: { print: string; count: number }[]
  /** Every right one: archetypes, counts, or the one choice by name. */
  answers: string[] | number[]
  why: string
  /** How well the cards fit each choice of an archetype question, or each right answer where it has no
   *  choices, from 0 to 1: shown on them once answered. */
  odds?: number[]
  /** An easy archetype question's four, by name, */
  choices?: string[] | { print: string; name: string }[]
  /** A print of each kind counted. None for all Energy. */
  kinds?: string[]
  /** Set when only the kind in `kinds` is counted. */
  oneKind?: true
}

/** Without how many lists the archetype has in all, which would hint at its share of the field. */
type SetEvidence = Omit<Evidence, 'of'>

/** How a question was made, for the developer view only. */
export interface HowMade {
  /** Every archetype at 1% or more from the cards shown. */
  odds?: ArchetypeOdds[]
  /** The share of the archetype's lists that play each count, */
  spread?: CountShare[]
  /** or each choice, in the order of `choices`. */
  shares?: number[]
  /** What the deck fact rests on. */
  evidence?: { older: SetEvidence; newer: SetEvidence }
}

export interface SetQuestion extends Thing {
  difficulty: Difficulty
  question: AskedQuestion
  made: HowMade
}

export interface DrillSet {
  /** The day it was written, in UTC, YYYY-MM-DD. */
  day: string
  questions: SetQuestion[]
  /** Mixed drilling: each is 20 places in `questions`, in the order to ask them. */
  batches: number[][]
}

export interface SetReport {
  /** Each archetype's questions of each type, by name. */
  archetypes: { archetype: string; made: Record<QuestionType, number> }[]
  things: number
  /** Things with fewer than 5 questions, an archetype's by difficulty. */
  short: (Thing & { difficulty: Difficulty; made: number })[]
  /** Things not asked: no well-known list can show them, */
  noList: number
  /** or they would teach the rule on ACE SPECs too often. */
  tooManyRules: number
  batches: number
}

interface SetOptions {
  /** Limitless's icons for each archetype, whose Pokémon give it away. */
  icons?: ArchetypeIcons
  day: string
  seed: number
  /** A set with less is refused. */
  least?: { questions: number; archetypes: number }
}

/** Questions for each thing, and for each difficulty of an archetype. */
const EACH = 5
/** Lists tried for one of those before it is left short, */
const TRIES = 120
/** or before it is given up when none of them made a question. */
const FIRST_TRIES = 25
/** About half of what 2026-12-21's lists gave: less means something went wrong. */
const LEAST = { questions: 2000, archetypes: 15 }
const BATCHES = 100
/** How many of each sort a mixed batch of 20 has. */
const BATCH: Record<Sort, number> = {
  easy: 3,
  medium: 3,
  hard: 2,
  count: 4,
  energy: 2,
  fact: 3,
  'goes-with': 1,
  'might-play': 2,
}

const typeOf = (sort: Sort): QuestionType =>
  sort === 'easy' || sort === 'medium' || sort === 'hard'
    ? 'archetype'
    : sort === 'goes-with' || sort === 'might-play'
      ? 'tech'
      : sort

const evidenceOf = (evidence: { older: Evidence; newer: Evidence } | undefined) => {
  const without = ({ lists, share, all }: Evidence): SetEvidence => ({ lists, share, all })
  return (
    evidence && { evidence: { older: without(evidence.older), newer: without(evidence.newer) } }
  )
}

const DIFFICULTY: Record<Sort, Difficulty> = {
  easy: 'easy',
  medium: 'medium',
  hard: 'hard',
  count: 'easy',
  energy: 'easy',
  fact: 'hard',
  'goes-with': 'hard',
  'might-play': 'medium',
}

/** What an askable's questions are found by. */
const fieldsOf = ({ sort, archetype, card, otherCard }: Askable) => ({
  type: typeOf(sort),
  archetype,
  card,
  otherCard,
  difficulty: DIFFICULTY[sort],
})

/** The question and how it was made, apart. */
function parts(q: DrillQuestion): Pick<SetQuestion, 'question' | 'made'> {
  const cards = q.cards.map(({ print, count }) => ({ print, count }))
  const { why } = q
  if (q.type === 'archetype')
    return {
      question: {
        cards,
        ...(q.choices && { choices: q.choices }),
        answers: q.answers.map((a) => a.archetype),
        odds: (q.choices ?? q.answers.map((a) => a.archetype)).map(
          (name) => Math.round(100 * (q.odds.find((o) => o.archetype === name)?.odds ?? 0)) / 100,
        ),
        why,
      },
      made: { odds: q.odds },
    }
  if (q.type === 'tech')
    return {
      question: {
        cards,
        choices: q.choices.map(({ print, name }) => ({ print, name })),
        answers: [q.answer],
        why,
      },
      made: { shares: q.choices.map((c) => c.share), ...evidenceOf(q.evidence) },
    }
  const { kinds, answers, oneKind } = q
  return {
    question: { cards, kinds, ...(oneKind && { oneKind }), answers, why },
    made: { spread: q.spread, ...evidenceOf(q.evidence) },
  }
}

const thingKey = (t: Thing) => [t.type, t.archetype, t.card, t.otherCard].join('|')

/** An askable, and its questions' places in the set. */
interface Asked {
  askable: Askable
  thing: string
  places: number[]
}

/** Tries for an archetype question with a clue of its own, before one with the same clue will do. */
const CLUE_TRIES = 12

/** Up to `EACH` questions with different cards shown, and different clues while there are any. */
function askEach(askable: Askable, random: () => number): SetQuestion[] {
  const { lists, ask } = askable
  const byCards = new Map<string, SetQuestion>()
  const sameClue = new Map<string, SetQuestion>()
  const clues = new Set<string>()
  for (let tries = 0; tries < TRIES && byCards.size < EACH; tries++) {
    if (tries >= CLUE_TRIES && byCards.size + sameClue.size >= EACH) break
    if (tries >= FIRST_TRIES && !byCards.size) break
    const question = ask(
      pick(lists, () => 1, random),
      random,
    )
    if (!question) continue
    const cards = question.cards
      .map((c) => c.print)
      .sort()
      .join()
    if (byCards.has(cards)) continue
    const clue = question.type === 'archetype' ? question.clue.toSorted().join() : cards
    const into = clues.has(clue) ? sameClue : byCards
    into.set(cards, { ...fieldsOf(askable), ...parts(question) })
    clues.add(clue)
  }
  return [...byCards.values(), ...sameClue.values()].slice(0, EACH)
}

/**
 * Mixed batches. Each archetype is owed its share of the questions so far, and a question goes to
 * one that is owed the most likely: the sorts fewest archetypes have are given out first, and the
 * others make up for them. All Dragapult builds share one part, since some questions are about them
 * all. Undefined when there isn't enough for a batch without asking a question twice.
 */
function mix(
  asked: Asked[],
  played: Map<string, number>,
  random: () => number,
): number[][] | undefined {
  const groupOf = (a: Asked) => factArchetype(a.askable.archetype)
  const bySort = Map.groupBy(asked, (a) => a.askable.sort)
  const pools = SORTS.map((sort) => {
    // A sort nothing can be asked of gives its places to the rest of its type.
    const pool = bySort.get(sort) ?? asked.filter((a) => typeOf(a.askable.sort) === typeOf(sort))
    return { count: BATCH[sort], pool, groups: new Set(pool.map(groupOf)).size }
  }).sort((a, b) => a.groups - b.groups)

  const weights = new Map<string, number>()
  for (const [archetype, n] of played) {
    const group = factArchetype(archetype)
    weights.set(group, (weights.get(group) ?? 0) + n)
  }
  const total = [...weights.values()].reduce((a, b) => a + b, 0)
  const given = new Map<string, number>()
  const uses = new Map<unknown, number>()
  const add = (key: unknown) => uses.set(key, (uses.get(key) ?? 0) + 1)
  /** One of those used least so far. */
  const freshest = <T>(items: T[], key: (item: T) => unknown): T => {
    const used = (item: T) => uses.get(key(item)) ?? 0
    const least = Math.min(...items.map(used))
    return pick(
      items.filter((i) => used(i) === least),
      () => 1,
      random,
    )
  }
  const isRule = (a: Asked) => a.askable.about === ACE_SPEC_RULE
  let facts = 0
  let rules = 0

  const batches: number[][] = []
  const size = Object.values(BATCH).reduce((a, b) => a + b, 0)
  for (let b = 1; b <= BATCHES; b++) {
    const batch = new Set<number>()
    const inBatch = new Set<string>()
    const owed = (group: string) =>
      (weights.get(group)! / total) * size * b - (given.get(group) ?? 0)
    for (const { count, pool } of pools)
      for (let i = 0; i < count; i++) {
        const isFree = (a: Asked) => a.places.some((p) => !batch.has(p))
        const allowed = pool.filter(
          (a) => isFree(a) && (!isRule(a) || rules + 1 <= RULE_SHARE * (facts + 1)),
        )
        const unseen = allowed.filter((a) => !inBatch.has(a.thing))
        const choices = Map.groupBy(unseen.length ? unseen : allowed, groupOf)
        if (!choices.size) return undefined
        const groups = [...choices.keys()]
        const most = Math.max(...groups.map(owed))
        const group =
          most > 0
            ? pick(groups, (g) => Math.max(owed(g), 0), random)
            : groups.find((g) => owed(g) === most)!
        const builds = [...Map.groupBy(choices.get(group)!, (a) => a.askable.archetype)]
        const [, ofBuild] = pick(builds, ([name]) => played.get(name) ?? 1, random)
        // Each deck fact as likely, however many pairs of its cards can be asked about.
        const { about } = freshest(ofBuild, (a) => a.askable.about).askable
        const chosen = freshest(
          ofBuild.filter((a) => a.askable.about === about),
          (a) => a,
        )
        const place = freshest(
          chosen.places.filter((p) => !batch.has(p)),
          (p) => p,
        )
        for (const key of [about, chosen, place]) add(key)
        if (chosen.askable.sort === 'fact') facts++
        if (isRule(chosen)) rules++
        given.set(group, (given.get(group) ?? 0) + 1)
        inBatch.add(chosen.thing)
        batch.add(place)
      }
    batches.push(shuffled([...batch], random))
  }
  return batches
}

const shuffled = <T>(items: T[], random: () => number): T[] =>
  items
    .map((item) => ({ item, order: random() }))
    .sort((a, b) => a.order - b.order)
    .map(({ item }) => item)

/** The day's set, or why these lists don't make one. The same lists and seed give the same set. */
export function buildSet(
  tournaments: SavedTournament[],
  db: CardDb,
  { day, seed, least = LEAST, icons }: SetOptions,
): { set: DrillSet; report: SetReport } | { refused: string } {
  const random = seeded(seed)
  const { archetypes, askables } = questionWriter(tournaments, db, icons)
  const all = askables()
  const withList = all.filter((a) => a.lists.length)
  const isRule = (a: Askable) => a.about === ACE_SPEC_RULE
  const questions: SetQuestion[] = []
  const asked: Asked[] = []
  const short: SetReport['short'] = []
  const add = (askable: Askable, made: SetQuestion[]) => {
    if (made.length < EACH) short.push({ ...fieldsOf(askable), made: made.length })
    if (!made.length) return
    const places = made.map((_, i) => questions.length + i)
    asked.push({ askable, thing: thingKey(made[0]), places })
    questions.push(...made)
  }
  for (const a of withList.filter((a) => !isRule(a))) add(a, askEach(a, random))
  // The rule is one thing to learn, however many pairs of ACE SPECs there are.
  let facts = questions.filter((q) => q.type === 'fact').length
  let ruleQuestions = 0
  let tooManyRules = 0
  for (const a of shuffled(withList.filter(isRule), random)) {
    const made = askEach(a, random)
    if (ruleQuestions + made.length > RULE_SHARE * (facts + made.length)) {
      tooManyRules++
      continue
    }
    add(a, made)
    ruleQuestions += made.length
    facts += made.length
  }

  const having = new Set(questions.filter((q) => q.type === 'archetype').map((q) => q.archetype))
  if (having.size < least.archetypes)
    return {
      refused: `Too few archetypes: ${having.size}, and a set needs ${least.archetypes}.`,
    }
  if (questions.length < least.questions)
    return {
      refused: `Too few questions: ${questions.length}, and a set needs ${least.questions}.`,
    }
  const missing = TYPES.filter((type) => !questions.some((q) => q.type === type))
  if (missing.length) return { refused: `No questions of these types: ${missing.join(', ')}.` }
  const played = new Map(archetypes.map((a) => [a.name, a.played]))
  const batches = mix(asked, played, random)
  if (!batches) return { refused: 'Too few questions to fill a mixed batch without a repeat.' }

  const names = [...new Set(questions.map((q) => q.archetype))].sort()
  const count = (archetype: string, type: QuestionType) =>
    questions.filter((q) => q.archetype === archetype && q.type === type).length
  return {
    set: { day, questions, batches },
    report: {
      archetypes: names.map((archetype) => ({
        archetype,
        made: Object.fromEntries(TYPES.map((t) => [t, count(archetype, t)])) as Record<
          QuestionType,
          number
        >,
      })),
      things: new Set(asked.map((a) => a.thing)).size,
      short,
      noList: all.length - withList.length,
      tooManyRules,
      batches: batches.length,
    },
  }
}

/** Builds the set and saves it in `file`, or leaves the file as it is if the set is refused. */
export function writeSet(
  file: string,
  tournaments: SavedTournament[],
  db: CardDb,
  options: SetOptions,
): { report: SetReport; bytes: number } | { refused: string } {
  const built = buildSet(tournaments, db, options)
  if ('refused' in built) return built
  const text = `${JSON.stringify(built.set)}\n`
  // Beside the file first, so a crash midway leaves the last set.
  writeFileSync(`${file}.tmp`, text)
  renameSync(`${file}.tmp`, file)
  return { report: built.report, bytes: Buffer.byteLength(text) }
}

const countsLine = (made: Record<QuestionType, number>) =>
  TYPES.map((t) => `${t} ${made[t]}`).join(', ')

/** "Crustle: how many Judge (1)". */
function shortLine({ type, archetype, card, otherCard, difficulty, made }: SetReport['short'][0]) {
  const beside = otherCard ? ` with ${otherCard}` : ''
  const asks =
    type === 'archetype'
      ? `which deck, ${difficulty}`
      : type === 'tech'
        ? `likely to play ${card}${beside}`
        : `how many ${card === ALL_ENERGY ? 'Energy in all' : card}${beside}`
  return `${archetype}: ${asks} (${made})`
}

/** What was written, for whoever ran it to read. */
export function reportText(report: SetReport): string {
  const { archetypes, things, short, noList, tooManyRules, batches } = report
  const total = (type: QuestionType) => archetypes.reduce((n, a) => n + a.made[type], 0)
  const totals = Object.fromEntries(TYPES.map((t) => [t, total(t)])) as Record<QuestionType, number>
  const all = Object.values(totals).reduce((a, b) => a + b, 0)
  return [
    'Questions of each archetype:',
    ...archetypes.map((a) => `  ${a.archetype}: ${countsLine(a.made)}`),
    `With fewer than ${EACH} questions: ${short.length}`,
    ...short.map((s) => `  ${shortLine(s)}`),
    `Not asked: ${noList} that no well-known list can show, and ${tooManyRules} more on the rule of one ACE SPEC per deck.`,
    `${all} questions about ${things} things: ${countsLine(totals)}.`,
    `${batches} mixed batches.`,
  ].join('\n')
}
