// Writes the dailies: the same few drill questions for everyone on a date, in a fixed shape that gets
// harder (docs/decklist-drilling.md, "The daily"). Each is written knowing those before it, so no question
// comes back within two weeks. `drill-dailies.ts` writes them to a file for the dev site, and `drill-upload.ts`
// uploads them too.

import type { CardDb } from '../../src/cards/db.ts'
import { type Daily, type DailyFile, dayAfter } from '../../src/drill/daily.ts'
import { ALL_STADIUMS, type Drill } from '../../src/drill/question.ts'
import type { ArchetypeIcons, SavedTournament } from '../decklists/standings.ts'
import { factArchetype } from './facts.ts'
import { type Askable, pick, questionWriter, seeded, type Sort } from './questions.ts'
import { isImportant } from './important.ts'
import { fieldsOf, parts, thingKey } from './set.ts'

/** The most played decks, by their places: a pair has one of these */
const POPULAR = { from: 1, to: 8 }
/** and one of these. */
const LESS_POPULAR = { from: 9, to: 20 }
const ANY = { from: 1, to: Infinity }
type Band = typeof ANY

/** What a place in the daily can ask: one of these sorts, each as likely as its weight. */
interface Place {
  weights: Partial<Record<Sort, number>>
  /** Of a mulligan, which can be of any difficulty. */
  isHarder?: true
}
/** Two places with one popular deck and one less popular, in any order. */
interface Pair {
  pair: Place
  /** The easier question is first, or else they are in any order. */
  byHardness?: true
  /** The two are of different sorts, or else only a mulligan can't be there twice. */
  differ?: true
}

/** The shape of a daily (owner, 2026-12-24): change it here to try another length. */
const SHAPE: { name: string; asks: Place | Pair }[] = [
  // The tech is the easiest (owner, 2026-12-24).
  { name: 'Tech', asks: { weights: { 'might-play': 1 } } },
  { name: 'Easy deck', asks: { weights: { easy: 1 } } },
  {
    name: 'Medium or hard deck',
    // A mulligan is in about half of the dailies.
    asks: {
      pair: { weights: { medium: 3, hard: 3, mulligan: 2 }, isHarder: true },
      byHardness: true,
    },
  },
  { name: 'Count', asks: { pair: { weights: { count: 4, energy: 2, fact: 3 } }, differ: true } },
]
/** No question comes back within this many days: no archetype by the same clue, no count or tech at all. */
export const NO_REPEAT_DAYS = 14
/** Nor a deck in the same place within this many. */
const NO_DECK_DAYS = 3
/** Lists tried for one thing before another is picked, */
const TRIES = 25
/** and things tried for one place before the daily is given up. */
const PICKS = 200

/** What a question leaves for the dailies after it. */
export interface Lesson {
  /** The deck it is about, all Dragapult builds as one. */
  deck: string
  /** What doesn't come back within two weeks. */
  lesson: string
}

interface Written extends Lesson {
  drill: Drill
  sort: Sort
  /** Of a typed "Which deck is this?", 0 to 1. */
  hardness: number
}

export interface WrittenDaily extends Daily {
  /** Of each question, in order. For the writer only: the page never gets them. */
  lessons: Lesson[]
}

export function dailyWriter(tournaments: SavedTournament[], db: CardDb, icons?: ArchetypeIcons) {
  const { archetypes, decks, askables } = questionWriter(tournaments, db, icons)
  /** Counts only of cards that matter to the other player (owner, 2026-12-24), or of a Pokémon or Energy, or whether this
   *  variation of the deck plays a card at all. */
  const matters = ({ sort, card, isAbsent }: Askable) => {
    if (isAbsent) return true
    if ((sort !== 'count' && sort !== 'fact') || card === ALL_STADIUMS) return true
    const [counted] = db.cardsByName(card!)
    if (counted?.kind === 'pokemon') return true
    if (sort === 'fact' && counted?.kind === 'energy' && counted.basic) return true
    return isImportant(card!, db)
  }
  const all = askables().filter((a) => a.lists.length && matters(a))
  const played = new Map(archetypes.map((a) => [a.name, a.played]))
  const deckOf = (a: Askable) => factArchetype(a.archetype)
  const weight = new Map<string, number>()
  for (const [name, n] of played)
    weight.set(factArchetype(name), (weight.get(factArchetype(name)) ?? 0) + n)
  const canAsk = new Set(all.map(deckOf))
  const ranks = [...weight.keys()]
    .filter((deck) => canAsk.has(deck))
    .sort((a, b) => weight.get(b)! - weight.get(a)! || (a < b ? -1 : 1))

  const write = (askable: Askable, random: () => number, taken: Set<string>) => {
    for (let i = 0; i < TRIES; i++) {
      const asked = askable.ask(
        pick(askable.lists, () => 1, random),
        random,
      )
      if (!asked) continue
      const drill: Drill = { ...fieldsOf(askable), question: parts(asked, decks).question }
      const lesson = [thingKey(drill), ...('clue' in asked ? asked.clue.toSorted() : [])].join('|')
      if (taken.has(lesson)) continue
      const hardness = ('hardness' in asked && asked.hardness) || 0
      return { drill, sort: askable.sort, deck: deckOf(askable), hardness, lesson }
    }
    return undefined
  }

  /** One question of these sorts about one of these decks, each as likely as it is played. */
  const writeOne = (
    sort: Sort,
    isHarder: boolean,
    among: string[],
    random: () => number,
    taken: Set<string>,
  ): Written | undefined => {
    const fits = all.filter(
      (a) => a.sort === sort && !(isHarder && a.difficulty === 'easy') && among.includes(deckOf(a)),
    )
    // As often a card the deck plays as one it doesn't, whatever each deck has more of: else 0 would be the best guess.
    const isAbsent = random() < 0.5
    const wanted = fits.filter((a) => !!a.isAbsent === isAbsent)
    return (
      writeAmong(wanted, random, taken) ??
      writeAmong(
        fits.filter((a) => !wanted.includes(a)),
        random,
        taken,
      )
    )
  }

  const writeAmong = (
    fits: Askable[],
    random: () => number,
    taken: Set<string>,
  ): Written | undefined => {
    const byDeck = Map.groupBy(fits, deckOf)
    for (let i = 0; i < PICKS && byDeck.size; i++) {
      const deck = pick([...byDeck.keys()], (d) => weight.get(d)!, random)
      // Each build as often as it is played, and each deck fact as likely, however much it lets be asked.
      const builds = [...Map.groupBy(byDeck.get(deck)!, (a) => a.archetype)]
      const [, ofBuild] = pick(builds, ([name]) => played.get(name) ?? 1, random)
      const abouts = [...Map.groupBy(ofBuild, (a) => a.about).values()]
      const askable = pick(
        pick(abouts, () => 1, random),
        () => 1,
        random,
      )
      const written = write(askable, random, taken)
      if (written) return written
      const left = byDeck.get(deck)!.filter((a) => a !== askable)
      if (left.length) byDeck.set(deck, left)
      else byDeck.delete(deck)
    }
    return undefined
  }

  /** The place's sorts in the order to try them, a likelier one sooner. */
  const sortsFrom = (weights: Place['weights'], random: () => number, not?: Sort): Sort[] => {
    const left = (Object.keys(weights) as Sort[]).filter((s) => s !== not)
    const sorts: Sort[] = []
    while (left.length) {
      const sort = pick(left, (s) => weights[s]!, random)
      sorts.push(sort)
      left.splice(left.indexOf(sort), 1)
    }
    return sorts
  }

  /** The questions of one day, `before` being what the days before it left, the last first. */
  const writeDay = (before: Lesson[][], random: () => number): Written[] => {
    const taken = new Set(
      before.slice(0, NO_REPEAT_DAYS - 1).flatMap((day) => day.map((w) => w.lesson)),
    )
    const today: Written[] = []
    /** The place's question, of the first of its sorts that these decks can be asked. */
    const add = (place: Place, band: Band, places: number[], other?: Written, not?: Sort) => {
      const used = new Set([...today, ...(other ? [other] : [])].map((w) => w.deck))
      const lately = new Set(
        before.slice(0, NO_DECK_DAYS).flatMap((day) => places.flatMap((p) => day[p]?.deck ?? [])),
      )
      const among = ranks.slice(band.from - 1, band.to).filter((d) => !used.has(d))
      const rested = among.filter((d) => !lately.has(d))
      for (const sort of sortsFrom(place.weights, random, not)) {
        const written =
          writeOne(sort, !!place.isHarder, rested, random, taken) ??
          writeOne(sort, !!place.isHarder, among, random, taken)
        if (written) return written
      }
      throw new Error(`Nothing left to ask for a daily about: ${among.join(', ')}`)
    }
    for (const { asks } of SHAPE) {
      const at = today.length
      if (!('pair' in asks)) {
        today.push(add(asks, ANY, [at]))
        continue
      }
      const { pair, byHardness, differ } = asks
      const popular = add(pair, POPULAR, [at, at + 1])
      const not = differ || popular.sort === 'mulligan' ? popular.sort : undefined
      const less = add(pair, LESS_POPULAR, [at, at + 1], popular, not)
      const two = [popular, less]
      if (byHardness ? less.hardness < popular.hardness : random() < 0.5) two.reverse()
      today.push(...two)
    }
    return today
  }

  /** Dailies for `days` dates from `first`, but for those in `kept`: what the dailies that are to stay as they
   *  are left, by date, those before `first` too. The same lists and seed give the same ones. */
  const writeDailies = (
    first: string,
    days: number,
    seed: number,
    kept: ReadonlyMap<string, Lesson[]> = new Map(),
  ): WrittenDaily[] => {
    const random = seeded(seed)
    const before = Array.from(
      { length: NO_REPEAT_DAYS },
      (_, i) => kept.get(dayAfter(first, -1 - i)) ?? [],
    )
    const written: WrittenDaily[] = []
    for (let i = 0; i < days; i++) {
      const day = dayAfter(first, i)
      let lessons = kept.get(day)
      if (!lessons) {
        const today = writeDay(before, random)
        lessons = today.map(({ deck, lesson }) => ({ deck, lesson }))
        written.push({ day, questions: today.map((w) => w.drill), lessons })
      }
      before.unshift(lessons)
    }
    return written
  }

  /** A question about every deck for each place, the most played deck first. */
  const writeSamples = (seed: number): DailyFile['samples'] => {
    const random = seeded(seed)
    return SHAPE.map(({ name, asks }) => {
      const place = 'pair' in asks ? asks.pair : asks
      const questions = ranks.flatMap((deck) => {
        for (const sort of sortsFrom(place.weights, random)) {
          const written = writeOne(sort, !!place.isHarder, [deck], random, new Set())
          if (written) return [written.drill]
        }
        return []
      })
      return { name, questions }
    })
  }
  return { ranks, decks, writeDailies, writeSamples }
}
