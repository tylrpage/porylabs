// The panel under the board that adds to the record (docs/adding-plays.md, "The layout"): the
// by-hand tools. Three rows, one height whatever they show, so the board never changes size.
import type { ReactNode } from 'react'
import type { Loc } from '../game/types/Loc'
import { amountText, DAMAGE_AMOUNTS, type ByHandTool } from './byHand.ts'
import { DECK_PLACES, type Held, type Onto } from './moving.ts'

/** What the next tap does, over the board, with Cancel. Always there while By hand is open, so
 *  picking a tool doesn't move the board. */
export function ByHandBar({
  tool,
  heldName,
  problem,
  onCancel,
}: {
  tool: ByHandTool | null
  /** The picked-up card's name. */
  heldName: string | null
  /** Why the last tap changed nothing. */
  problem: string | null
  onCancel(): void
}) {
  const next =
    tool === null
      ? 'Pick a tool'
      : tool.tool === 'damage'
        ? `${amountText(tool.amount)} damage: tap a Pokémon`
        : tool.held === null
          ? 'Move: tap a card or a pile'
          : `${heldName}: ${tool.held.askDeck ? 'where in the deck?' : 'tap where it goes'}`
  return (
    <div className="by-hand-bar">
      <output>
        <ByHandTag /> {problem ?? next}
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
  onUndo,
}: {
  tool: ByHandTool | null
  onTool(tool: ByHandTool | null): void
  /** Moves what's held there. */
  onMove(to: Loc): void
  /** Lists the held Pokémon's cards, to take one off it. */
  onCardsOn(): void
  /** Opens the held card's close-up. */
  onLook(): void
  /** Takes back the last change; none when there is none on the line shown. */
  onUndo?: () => void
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
      </div>
      <fieldset className="by-hand-row" aria-label="Tools">
        {toggle(tool?.tool === 'move', 'Move', () =>
          onTool(tool?.tool === 'move' ? null : { tool: 'move', held: null }),
        )}
        {toggle(tool?.tool === 'damage', 'Damage', () =>
          onTool(tool?.tool === 'damage' ? null : { tool: 'damage', amount: DAMAGE_AMOUNTS[0] }),
        )}
      </fieldset>
      <fieldset
        className="by-hand-row"
        aria-label={
          tool?.tool === 'move' ? (held?.askDeck ? 'Where in the deck' : 'Held card') : 'Amount'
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
            {/* Not on the board while empty, and a full Bench leaves no room to tap. */}
            {action('Lost Zone', () => onMove({ zone: 'lostZone' }))}
            {action('Bench', () => onMove({ zone: 'bench' }))}
          </>
        )}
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
