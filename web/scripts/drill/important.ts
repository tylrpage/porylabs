// The cards a daily asks how many of (owner, 2026-12-24): those that change what an opponent can do to you by
// surprise, so knowing how many are left matters. Not plain search and draw. Any Pokémon is asked about too. Any Stadium is one too. No ACE SPEC:
// a deck plays one at most. Look through it when a set comes out.

import type { CardDb } from '../../src/cards/db.ts'

/** Get to an attack sooner: evolve faster, or more Energy in a turn. */
const ATTACK = [
  'Rare Candy',
  'Crispin',
  'Energy Switch',
  'Wondrous Patch',
  'Glass Trumpet',
  "Rosa's Encouragement",
  "N's PP Up",
  "Janine's Secret Art",
  'Ignition Energy',
]
/** Bring up a Benched Pokémon. */
const GUST = ["Boss's Orders", "Team Rocket's Giovanni"]
/** Get the Active Pokémon out. */
const SWITCH = ['Switch', 'Air Balloon', 'Kieran']
/** Get cards back from the discard pile. */
const RECOVERY = [
  'Night Stretcher',
  "Lana's Aid",
  'Sacred Ash',
  'Energy Recycler',
  'Energy Retrieval',
]
/** Disrupt the hand or the Energy in play. */
const DISRUPTION = [
  'Judge',
  'Special Red Card',
  "Xerosic's Machinations",
  'Eri',
  "Team Rocket's Archer",
  'Crushing Hammer',
  'Blowtorch',
]
/** More damage than the attack says, or healing. */
const DAMAGE_AND_HEALING = [
  "Black Belt's Training",
  'Premium Power Pro',
  'Brave Bangle',
  'Binding Mochi',
  "Gladion's Final Battle",
  "Wally's Compassion",
  'Jumbo Ice Cream',
  'Tasty Rice Ball',
]

export const IMPORTANT = new Set([
  ...ATTACK,
  ...GUST,
  ...SWITCH,
  ...RECOVERY,
  ...DISRUPTION,
  ...DAMAGE_AND_HEALING,
])

/** Whether a daily asks how many of this card, by name. */
export const isImportant = (name: string, db: CardDb): boolean =>
  IMPORTANT.has(name) ||
  db.cardsByName(name).some((c) => c.kind === 'trainer' && c.trainer === 'Stadium' && !c.aceSpec)
