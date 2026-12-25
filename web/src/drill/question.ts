// A drill question as the page gets it, and the lines it is explained with (docs/decklist-drilling.md).
// `scripts/drill/` writes them; the site only asks them.

import type { CardDb } from '../cards/db.ts'

export const TYPES = ['archetype', 'mulligan', 'count', 'energy', 'fact', 'tech'] as const
export type QuestionType = (typeof TYPES)[number]

/** How hard "Which deck is this?" can be (docs/decklist-drilling.md, "Difficulty"). */
export const ARCHETYPE_DIFFICULTIES = ['easy', 'medium', 'hard'] as const
export type ArchetypeDifficulty = (typeof ARCHETYPE_DIFFICULTIES)[number]
/** Every count question is very hard, a cut above the rest (owner, 2026-12-22). */
export type Difficulty = ArchetypeDifficulty | 'very hard'

/** What a question about all Energy together is about, where others have a card's name. */
export const ALL_ENERGY = 'Energy'

/** And one about all Stadiums together. */
export const ALL_STADIUMS = 'Stadiums'

export interface CountShare {
  count: number
  /** 0 to 1, of the archetype's lists. */
  share: number
}

/**
 * The cards that don't fit a deck, by their places among the cards shown, then the shares of lists that
 * play them, in percent: the deck's own and the right one's, for each card in turn, or once for two or
 * three cards when it plays them but rarely together.
 */
export type Misfits = [places: number[], shares: number[]]

/** What a question is about. A miss brings back the same thing with other cards shown. */
export interface Thing {
  type: QuestionType
  /** Limitless's name, or "Dragapult" where a fact or tech is about every Dragapult build. */
  archetype: string
  /** The card counted, or a tech question's right choice: its name, or a kind's print where a deck
   *  fact is about one. `ALL_ENERGY` for all Energy, `ALL_STADIUMS` for all Stadiums. Null where the archetype is asked for. */
  card: string | null
  /** The card shown that a deck fact starts from, named the same way. */
  otherCard: string | null
}

/** What the page needs to ask, score and explain a question. */
export interface AskedQuestion {
  /** By print, for their pictures: look them up with `CardDb.cardOfPrint`. */
  cards: { print: string; count: number }[]
  /** Every right one: archetypes, counts, or the one choice by name. */
  answers: string[] | number[]
  why: string
  /** Something else about the count, shown apart from the why, since the answer doesn't rest on it. */
  funFact?: string
  /** How well the cards fit each choice of an archetype question, or each right answer where it has no
   *  choices, from 0 to 1: shown on them once answered. */
  odds?: number[]
  /** Why each of an archetype question's choices is wrong, or each of the set's `decks` where it has no
   *  choices: `misfitLine` writes it. Null for a right answer. */
  misfits?: (Misfits | null)[]
  /** An easy archetype question's four, by name, */
  choices?: string[] | { print: string; name: string }[]
  /** The share of the archetype's lists that play each of a tech question's choices, in their order: shown on
   *  them once answered. */
  shares?: number[]
  /** A print of each kind counted. None for all Energy or Stadiums. */
  kinds?: string[]
  /** Set when only the kind in `kinds` is counted. */
  oneKind?: true
  /** What the question calls the deck, where the cards are to say which variant it is. */
  named?: string
  /** The share of the archetype's lists that play each count, for the chart once answered. */
  spread?: CountShare[]
}

/** One to ask, and what it is about. */
export interface Drill extends Thing {
  difficulty: Difficulty
  question: AskedQuestion
}

/** An archetype or a card by name, or a count. */
export type Answer = string | number

export const isRight = ({ question }: Pick<Drill, 'question'>, answer: Answer): boolean =>
  (question.answers as Answer[]).includes(answer)

export const percent = (x: number): string => `${Math.round(100 * x)}%`

/** A share too small to round to 1% says so, and none at all is 0%. */
export const shareText = (share: number) =>
  share > 0 && share < 0.005 ? 'under 1%' : percent(share)

/** "3", "15 or 16", "6, 7 or 8". */
export const countsText = (counts: number[]): string =>
  counts.length === 1 ? `${counts[0]}` : `${counts.slice(0, -1).join(', ')} or ${counts.at(-1)}`

/** The name of a card a question is about, which can be saved as a kind's print. */
const nameOf = (card: string, db: CardDb) => db.cardOfPrint(card)?.name ?? card

/** "How many Dunsparce, of either kind, does this Mega Lucario deck play?" */
export function asksText(drill: Drill, db: CardDb): string {
  const { type, archetype, card, otherCard, question } = drill
  // A mulligan isn't mentioned: with fewer than 7 cards shown, it only confuses (owner, 2026-12-24).
  if (type === 'archetype' || type === 'mulligan') return 'Which deck is this?'
  if (type === 'tech')
    return otherCard
      ? `Which of these is this ${archetype} deck likely to play?`
      : `Which of these do some ${archetype} decks play?`
  const kinds = question.kinds?.length ?? 0
  const which = question.oneKind
    ? ' of this kind'
    : kinds > 2
      ? ', of any kind,'
      : kinds > 1
        ? ', of either kind,'
        : ''
  const what = card === ALL_ENERGY ? 'Energy in total' : `${nameOf(card!, db)}${which}`
  return `How many ${what} does this ${question.named ?? archetype} deck play?`
}

/** What the chart of counts is of. The card a deck fact starts from is only said here, once answered. */
export const spreadText = ({ type, otherCard }: Thing, db: CardDb): string =>
  `Lists ${type === 'fact' && otherCard ? `with ${nameOf(otherCard, db)} ` : ''}that play each count`

/** Whether a count is picked from 0 to 4, rather than typed. */
export const isUpTo4 = ({ type, question }: Pick<Drill, 'type' | 'question'>): boolean =>
  type !== 'energy' && Math.max(...(question.answers as number[])) <= 4

/** The line under the why. `names` are of the cards shown, in their order, and `right` is the likeliest
 *  right answer. */
export function misfitText(
  picked: string,
  right: string,
  names: string[],
  [places, shares]: Misfits,
): string {
  const share = (percent: number) => (percent ? shareText(percent / 100) : 'none')
  const cards = places.map((i) => names[i])
  const [theirs, ours] = shares
  const start = `Not ${picked}: ${share(theirs)} of its lists play`
  const against = `(${shareText(ours / 100)} of ${right} lists do)`
  if (shares.length === 2) {
    const played =
      cards.length === 1
        ? cards[0]
        : cards.length === 2
          ? `both ${cards.join(' and ')}`
          : `${cards.slice(0, -1).join(', ')} and ${cards.at(-1)} together`
    return `${start} ${played} ${against}.`
  }
  const more = cards
    .slice(1)
    .map(
      (card, i) =>
        `${share(shares[2 * i + 2])} play ${card} (${shareText(shares[2 * i + 3] / 100)})`,
    )
  const last = more.pop()!
  return `${[`${start} ${cards[0]} ${against}`, ...more].join(', ')}, and ${last}.`
}

/** The line under the why when this deck was picked. Undefined for a right one, and for other questions.
 *  `decks` is every name that can be picked where a question has no choices. */
export function misfitLine(
  { decks }: { decks: string[] },
  { question }: Pick<Drill, 'question'>,
  picked: string,
  db: CardDb,
): string | undefined {
  const picks = (question.choices as string[] | undefined) ?? decks
  const misfits = question.misfits?.[picks.indexOf(picked)]
  if (!misfits) return undefined
  return misfitText(
    picked,
    String(question.answers[0]),
    question.cards.map((c) => db.cardOfPrint(c.print)!.name),
    misfits,
  )
}
