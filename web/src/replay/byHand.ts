// The by-hand tools (docs/adding-plays.md, "The tools"): what is picked, and its words.
import type { Held } from './moving.ts'

/** The Damage tool's amounts; a minus one takes damage counters off. */
export const DAMAGE_AMOUNTS = [10, 50, 100, -10, -50] as const
export type DamageAmount = (typeof DAMAGE_AMOUNTS)[number]

/** The tool picked: what the next tap on the board does. */
export type ByHandTool =
  { tool: 'damage'; amount: DamageAmount } | { tool: 'move'; held: Held | null }

/** "+10", "−50" (a real minus sign). */
export const amountText = (amount: number) => (amount > 0 ? `+${amount}` : `−${-amount}`)
