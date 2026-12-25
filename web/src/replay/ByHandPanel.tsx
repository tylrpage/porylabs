// The panel under the board that adds to the record (docs/adding-plays.md, "The layout"): the
// by-hand tools. Three rows, one height whatever they show, so the board never changes size.
import type { ReactNode } from 'react'
import type { Pokemon } from '../game/types/Pokemon'
import type { Loc } from '../game/types/Loc'
import { CONDITIONS } from '../game/replay.ts'
import type { ConditionKind } from '../game/types/ConditionKind'
import {
  amountText,
  CONDITION_KINDS,
  DAMAGE_AMOUNTS,
  hasCondition,
  type ByHandTool,
} from './byHand.ts'
import { DECK_PLACES, type Held, type Onto } from './moving.ts'

/** What the next tap does, over the board, with Cancel. Always there while By hand is open, so
 *  picking a tool doesn't move the board. */
export function ByHandBar({
  tool,
  heldName,
  said,
  onCancel,
}: {
  tool: ByHandTool | null
  /** The name of the picked-up card, or of the Active Pokémon the Conditions tool is for. */
  heldName: string | null
  /** Why the last tap changed nothing, or what it did that the board doesn't show. */
  said: string | null
  onCancel(): void
}) {
  const next =
    tool === null
      ? 'Pick a tool'
      : tool.tool === 'damage'
        ? `${amountText(tool.amount)} damage: tap a Pokémon`
        : tool.tool === 'conditions'
          ? heldName
            ? `Special Conditions: ${heldName}`
            : 'Special Conditions: no Active Pokémon'
          : tool.tool === 'place'
            ? 'Set up: tap a place to put cards there'
            : tool.held === null
              ? 'Move: tap a card or a pile'
              : `${heldName}: ${tool.held.askDeck ? 'where in the deck?' : 'tap where it goes'}`
  return (
    <div className="by-hand-bar">
      <output>
        <ByHandTag /> {said ?? next}
      </output>
      {tool && (
        <button type="button" onClick={onCancel}>
          Cancel
        </button>
      )}
    </div>
  )
}

/** Marks a change by hand: dashed, as every by-hand button and outline is, and always in words. */
export function ByHandTag() {
  return <span className="by-hand-tag">By hand</span>
}

const ONTO: [Onto, string][] = [
  ['switch', 'Switch'],
  ['stack', 'Evolve'],
  ['attached', 'Attach'],
]

export default function ByHandPanel({
  tool,
  onTool,
  onMove,
  onCardsOn,
  onLook,
  onName,
  active,
  onCondition,
  conditionsFor,
  onUndo,
  onSetUp,
  remove,
  placing,
}: {
  tool: ByHandTool | null
  onTool(tool: ByHandTool | null): void
  /** Moves what's held there. */
  onMove(to: Loc): void
  /** Lists the held Pokémon's cards, to take one off it. */
  onCardsOn(): void
  /** Opens the held card's close-up. */
  onLook(): void
  /** Asks which card the held one is. */
  onName?(): void
  /** The Active Pokémon the Conditions tool is for. */
  active: Pokemon | null
  /** Puts a Special Condition on it, or takes it off. */
  onCondition(kind: ConditionKind, on: boolean): void
  /** The player whose Active the Conditions tool starts with. */
  conditionsFor: number
  /** Takes back the last change; none when there is none on the line shown. */
  onUndo?: () => void
  /** Starts a set-up board from the position shown; none where there is none to start. */
  onSetUp?: () => void
  /** Removes the branch or board shown (`RemoveButton`). */
  remove?: ReactNode
  /** A set-up board's Place tool: the spots with no place to tap, or why it is off. */
  placing?: { spots: { label: string; open(): void }[] } | { off(): void }
}) {
  const toggle = (pressed: boolean, label: ReactNode, onClick: () => void, key?: number) => (
    <button key={key} type="button" className="by-hand" aria-pressed={pressed} onClick={onClick}>
      {label}
    </button>
  )
  const held = tool?.tool === 'move' ? tool.held : null
  const hold = (h: Partial<Held>) => held && onTool({ tool: 'move', held: { ...held, ...h } })
  const action = (label: string, onClick: () => void) => (
    <button key={label} type="button" className="by-hand" onClick={onClick}>
      {label}
    </button>
  )
  return (
    <section className="by-hand-panel" aria-label="By hand">
      <div className="by-hand-row">
        <button type="button" disabled={!onUndo} onClick={onUndo}>
          Undo
        </button>
        {onSetUp && (
          <button type="button" onClick={onSetUp}>
            Set up from here
          </button>
        )}
        {remove}
      </div>
      <fieldset className="by-hand-row" aria-label="Tools">
        {placing &&
          toggle(tool?.tool === 'place', 'Place', () =>
            'off' in placing
              ? placing.off()
              : onTool(tool?.tool === 'place' ? null : { tool: 'place' }),
          )}
        {toggle(tool?.tool === 'move', 'Move', () =>
          onTool(tool?.tool === 'move' ? null : { tool: 'move', held: null }),
        )}
        {toggle(tool?.tool === 'damage', 'Damage', () =>
          onTool(tool?.tool === 'damage' ? null : { tool: 'damage', amount: DAMAGE_AMOUNTS[0] }),
        )}
        {toggle(tool?.tool === 'conditions', 'Conditions', () =>
          onTool(
            tool?.tool === 'conditions' ? null : { tool: 'conditions', player: conditionsFor },
          ),
        )}
      </fieldset>
      <fieldset
        className="by-hand-row"
        aria-label={
          tool?.tool === 'move'
            ? held?.askDeck
              ? 'Where in the deck'
              : 'Held card'
            : tool?.tool === 'conditions'
              ? 'Special Conditions'
              : tool?.tool === 'place'
                ? 'More places'
                : 'Amount'
        }
      >
        {held?.askDeck && DECK_PLACES.map(({ label, to }) => action(label, () => onMove(to)))}
        {held && !held.askDeck && (
          <>
            {ONTO.filter(([onto]) => onto !== 'switch' || held.taken.from === 'pokemon').map(
              ([onto, label], i) => toggle(held.onto === onto, label, () => hold({ onto }), i),
            )}
            {held.taken.from === 'pokemon' && action('Cards on it', onCardsOn)}
            {held.print !== null && action('Look', onLook)}
            {held.print === null && held.alike.length > 0 && onName && action('Name it', onName)}
            {/* A full Bench leaves no room to tap. The Lost Zone isn't offered: nothing in Standard uses it. */}
            {action('Bench', () => onMove({ zone: 'bench' }))}
          </>
        )}
        {tool?.tool === 'place' &&
          placing &&
          'spots' in placing &&
          placing.spots.map(({ label, open }) => action(label, open))}
        {tool?.tool === 'conditions' &&
          active &&
          CONDITION_KINDS.map((kind, i) => {
            const on = hasCondition(active, kind)
            return toggle(on, CONDITIONS[kind], () => onCondition(kind, !on), i)
          })}
        {tool?.tool === 'damage' &&
          DAMAGE_AMOUNTS.map((amount) =>
            toggle(
              tool.amount === amount,
              amountText(amount),
              () => onTool({ ...tool, amount }),
              amount,
            ),
          )}
      </fieldset>
    </section>
  )
}
