// The model decklist drilling's questions rest on (ADR 0016): every distinct real list is a
// candidate, weighted by how recently and how often it was played, and the cards shown raise or
// lower it. An archetype's odds are the share its candidates hold. Cards count by name, all
// kinds and prints together. Local and in the job only: never a public lookup (ADR 0016).

import { countsByName, type SavedTournament } from '../decklists/standings.ts'

// Settled by the accuracy test (tools/deck-reading/accuracy.mjs, 2026-12-21).
/** A play counts half for every this many days it is older than the newest tournament. */
const HALF_LIFE_DAYS = 7
/** What a copy shown that the list doesn't play does to its weight, as a natural log. */
const MISS = -3

const DAY = 864e5

/** An archetype is asked about from this many entries. */
export const ENOUGH_ENTRIES = 60
/** What was played this recently sets how often an archetype comes up, and tests its deck facts. */
export const RECENT_DAYS = 14

/** Limitless's name for the decks it doesn't sort: no archetype, so never asked or offered. */
const UNSORTED = 'Other'

/** Whether Limitless named the deck. The model and the questions leave out the rest. */
export const isArchetype = (name: string | null): name is string =>
  name !== null && name !== UNSORTED

/** One distinct list, whoever played it. */
export interface Candidate {
  /** Copies of each name. */
  counts: Record<string, number>
  /** Its weight before any card is shown, under each archetype name it was played as. */
  weights: Map<string, number>
}

export interface ArchetypeOdds {
  archetype: string
  /** 0 to 1; all archetypes' add up to 1. */
  odds: number
}

/** The date of the newest tournament, which ages are counted from. */
export const newestDate = (tournaments: SavedTournament[]): number =>
  tournaments.reduce((newest, t) => Math.max(newest, Date.parse(t.date)), 0)

/** The same text for two lists with the same copies of every name. */
export const listKey = (counts: Record<string, number>): string =>
  Object.keys(counts)
    .sort()
    .map((name) => `${counts[name]} ${name}`)
    .join('|')

export function candidates(tournaments: SavedTournament[]): Candidate[] {
  const newest = newestDate(tournaments)
  const byKey = new Map<string, Candidate>()
  for (const { date, lists } of tournaments) {
    const weight = 2 ** (-(newest - Date.parse(date)) / DAY / HALF_LIFE_DAYS)
    for (const { archetype, cards } of lists) {
      if (!isArchetype(archetype)) continue
      const counts = countsByName(cards)
      const key = listKey(counts)
      const candidate = byKey.get(key) ?? { counts, weights: new Map<string, number>() }
      candidate.weights.set(archetype, (candidate.weights.get(archetype) ?? 0) + weight)
      byKey.set(key, candidate)
    }
  }
  return [...byKey.values()]
}

/**
 * The candidates with every archetype as likely as any other before a card is shown, so that only the
 * cards tell them apart (owner, 2026-12-22: drilling teaches the cards that differ, not which deck is
 * popular). One with fewer than `ENOUGH_ENTRIES` entries counts for that much less. Within an
 * archetype, its lists keep their weights.
 */
export function evenly(candidates: Candidate[], entries: Map<string, number>): Candidate[] {
  const totals = new Map<string, number>()
  for (const { weights } of candidates)
    for (const [archetype, w] of weights) totals.set(archetype, (totals.get(archetype) ?? 0) + w)
  const share = (archetype: string) =>
    Math.min((entries.get(archetype) ?? 0) / ENOUGH_ENTRIES, 1) / totals.get(archetype)!
  return candidates.map(({ counts, weights }) => ({
    counts,
    weights: new Map([...weights].map(([archetype, w]) => [archetype, w * share(archetype)])),
  }))
}

/** How many ways n of c copies can be the ones shown. */
function choose(c: number, n: number): number {
  let ways = 1
  for (let i = 0; i < n; i++) ways = (ways * (c - i)) / (i + 1)
  return ways
}

const likelihoodsKnown = new WeakMap<Candidate[], Map<string, Float64Array>>()

/** How likely each candidate is to show this many of the card. Kept, since questions ask it of the same
 *  few cards over and over. */
function likelihoodsOf(candidates: Candidate[], name: string, n: number): Float64Array {
  const known = likelihoodsKnown.get(candidates) ?? new Map<string, Float64Array>()
  likelihoodsKnown.set(candidates, known)
  const key = `${n} ${name}`
  let made = known.get(key)
  if (!made) {
    made = Float64Array.from(candidates, ({ counts }) => {
      const plays = counts[name] ?? 0
      const have = Math.min(n, plays)
      return choose(plays, have) * Math.exp((n - have) * MISS)
    })
    known.set(key, made)
  }
  return made
}

/** Every archetype's odds given the cards shown, likeliest first. */
export function archetypeOdds(
  candidates: Candidate[],
  shown: { name: string; count: number }[],
): ArchetypeOdds[] {
  const seen = Object.entries(countsByName(shown.map((s) => ({ ...s, print: '' }))))
  const totals = new Map<string, number>()
  let total = 0
  const likelihoods = seen.map(([name, n]) => likelihoodsOf(candidates, name, n))
  for (const [i, { weights }] of candidates.entries()) {
    let likelihood = 1
    for (const of of likelihoods) likelihood *= of[i]
    for (const [archetype, weight] of weights) {
      totals.set(archetype, (totals.get(archetype) ?? 0) + weight * likelihood)
      total += weight * likelihood
    }
  }
  return [...totals]
    .map(([archetype, t]) => ({ archetype, odds: t / total }))
    .sort((a, b) => b.odds - a.odds || (a.archetype < b.archetype ? -1 : 1))
}

/** The right answers together hold this much of the odds. */
const HELD = 0.8
/** Any archetype at these odds is right too. */
const REASONABLE = 0.1
const ROUNDING = 1e-9

/**
 * The archetypes that are reasonable from the cards shown: the fewest that together hold 80% of
 * the odds, plus any other at 10% or more. Takes the odds likeliest first, and keeps the order.
 */
export function rightAnswers(odds: ArchetypeOdds[]): ArchetypeOdds[] {
  let held = 0
  return odds.filter((o) => {
    const right = held < HELD - ROUNDING || o.odds >= REASONABLE - ROUNDING
    held += o.odds
    return right
  })
}
