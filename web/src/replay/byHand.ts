// The by-hand tools (docs/adding-plays.md, "The tools"): what is picked, and its words.
import type { ConditionKind } from '../game/types/ConditionKind'
import type { Pokemon } from '../game/types/Pokemon'
import type { Held } from './moving.ts'

/** The Damage tool's amounts; a minus one takes damage counters off. */
export const DAMAGE_AMOUNTS = [10, 50, 100, -10, -50] as const
export type DamageAmount = (typeof DAMAGE_AMOUNTS)[number]

/** The tool picked: what the next tap on the board does. */
export type ByHandTool =
  | { tool: 'damage'; amount: DamageAmount }
  | { tool: 'move'; held: Held | null }
  /** For this player's Active Pokémon. */
  | { tool: 'conditions'; player: number }
  /** Placing the cards of a set-up board (`setUp.ts`), until something is added after it. */
  | { tool: 'place' }

/** The Special Conditions, in the rulebook's order. */
export const CONDITION_KINDS = [
  'asleep',
  'burned',
  'confused',
  'paralyzed',
  'poisoned',
] as const satisfies ConditionKind[]

export const hasCondition = (mon: Pokemon, kind: ConditionKind) =>
  kind === 'poisoned' || kind === 'burned' ? mon.conditions[kind] : mon.conditions.rotation === kind

/** "+10", "−50" (a real minus sign). */
export const amountText = (amount: number) => (amount > 0 ? `+${amount}` : `−${-amount}`)
