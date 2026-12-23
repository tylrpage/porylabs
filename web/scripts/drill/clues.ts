// Why an archetype question's answer is right: the fewest cards shown that rule out the other decks, in a
// sentence (docs/decklist-drilling.md, "What the first questions settle").

import { ENOUGH_ENTRIES } from './model.ts'

export interface Clue {
  /** As the page writes it. */
  name: string
  /** As the lists write it. */
  listName: string
}

/** Cards settle it when the right decks hold this much of the lists that play them all, with every deck
 *  as likely as any other. */
const SETTLED = 0.9
/** Each right deck plays them all in this share of its lists. */
const PLAYED = 0.05
/** More cards than this together are no clue anyone could use. */
const MOST_CLUES = 3
/** A deck a card could also be from plays it in this share of its lists. */
const USUAL = 0.25
/** More decks than this are "many". */
const NAMED = 2

const percent = (x: number) => `${Math.round(100 * x)}%`
const all = (names: string[]) =>
  names.length < 2 ? names.join('') : `${names.slice(0, -1).join(', ')} and ${names.at(-1)}`

interface Lists {
  archetype: string
  right: boolean
  entries: number
  /** How much it counts for: less with few entries, as in the odds. */
  weight: number
  /** How many lists play each set of the cards shown, a bit for each card. */
  sets: Map<number, number>
}

/** The share of the archetype's lists that play every card of the set. */
function share({ sets, entries }: Lists, set: number): number {
  let playing = 0
  for (const [has, n] of sets) if ((has & set) === set) playing += n
  return playing / entries
}

/**
 * The why for these cards and the cards it names, or undefined when no few of them settle it. `right` are the right answers, likeliest first, and `choices` the archetypes
 * offered, if any: the others then need not be ruled out. `lists` has the copies of every list played.
 */
export function clueText(
  cards: Clue[],
  right: string[],
  choices: string[] | undefined,
  lists: Map<string, { counts: Record<string, number> }[]>,
): { why: string; clue: string[] } | undefined {
  const decks: Lists[] = [...lists]
    .filter(([name]) => right.includes(name) || !choices || choices.includes(name))
    .map(([archetype, entries]) => {
      const sets = new Map<number, number>()
      for (const { counts } of entries) {
        const has = cards.reduce((set, c, i) => (counts[c.listName] ? set | (1 << i) : set), 0)
        sets.set(has, (sets.get(has) ?? 0) + 1)
      }
      return {
        archetype,
        right: right.includes(archetype),
        entries: entries.length,
        weight: Math.min(entries.length / ENOUGH_ENTRIES, 1),
        sets,
      }
    })
  const inside = decks.filter((d) => d.right)
  const outside = decks.filter((d) => !d.right)
  const held = (of: Lists[], set: number) =>
    of.reduce((sum, d) => sum + d.weight * share(d, set), 0)

  const ofSize = (size: number) =>
    Array.from({ length: 1 << cards.length }, (_, set) => set)
      .filter((set) => set.toString(2).replaceAll('0', '').length === size)
      .map((set) => {
        const own = held(inside, set)
        const others = held(outside, set)
        return { set, own, others, fit: own ? own / (own + others) : 0 }
      })
  for (let size = 1; size <= Math.min(MOST_CLUES, cards.length); size++) {
    const settling = ofSize(size)
      .filter(({ set, fit }) => fit >= SETTLED && inside.every((d) => share(d, set) >= PLAYED))
      .sort((a, b) => b.fit * b.own - a.fit * a.own)
    if (settling.length) return sentences(settling[0].set, settling[0].others > 0)
  }
  return undefined

  function sentences(set: number, nearly: boolean): { why: string; clue: string[] } {
    const clue = cards.flatMap(({ name }, i) => (set & (1 << i) ? [{ name, bit: 1 << i }] : []))
    const names = all(clue.map((c) => c.name))
    const one = right.length === 1
    const total = inside.reduce((n, d) => n + d.entries, 0)
    const often = inside.reduce((n, d) => n + share(d, set) * d.entries, 0) / total
    const only = `${all(right)} ${one ? 'is' : 'are'} ${nearly ? 'nearly ' : ''}the only ${one ? 'deck that plays' : 'decks that play'}`
    const played =
      clue.length === 1 ? names : clue.length === 2 ? `both ${names}` : `${names} together`
    const main = `${choices ? 'Of these choices, ' : ''}${only} ${played} (${percent(often)} of ${one ? 'its' : 'their'} lists).`
    const found = clue.map((c) => c.name)
    if (clue.length === 1) return { why: main, clue: found }
    const many: string[] = []
    const alone = clue.flatMap(({ name, bit }) => {
      const usual = outside
        .filter((d) => d.entries >= ENOUGH_ENTRIES)
        .map((d) => ({ archetype: d.archetype, plays: share(d, bit) }))
        .filter((d) => d.plays >= USUAL)
        .sort((a, b) => b.plays - a.plays)
        .map((d) => d.archetype)
      if (usual.length > NAMED) many.push(name)
      return usual.length && usual.length <= NAMED ? [`${name} could be ${usual.join(' or ')}`] : []
    })
    if (many.length) alone.push(`${all(many)} could be many decks`)
    return { why: alone.length ? `${main} Alone, ${all(alone)}.` : main, clue: found }
  }
}
