// The panel under the board that adds to the record (docs/adding-plays.md, "The layout"): the
// by-hand tools. Three rows, one height whatever they show, so the board never changes size.
import type { ReactNode } from 'react'
import { amountText, DAMAGE_AMOUNTS, type ByHandTool } from './byHand.ts'

/** What the next tap does, over the board, with Cancel. Always there while By hand is open, so
 *  picking a tool doesn't move the board. */
export function ByHandBar({
  tool,
  problem,
  onCancel,
}: {
  tool: ByHandTool | null
  /** Why the last tap changed nothing. */
  problem: string | null
  onCancel(): void
}) {
  return (
    <div className="by-hand-bar">
      <output>
        <ByHandTag />{' '}
        {problem ?? (tool ? `${amountText(tool.amount)} damage: tap a Pokémon` : 'Pick a tool')}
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

export default function ByHandPanel({
  tool,
  onTool,
  onUndo,
}: {
  tool: ByHandTool | null
  onTool(tool: ByHandTool | null): void
  /** Takes back the last change; none when there is none on the line shown. */
  onUndo?: () => void
}) {
  const toggle = (pressed: boolean, label: ReactNode, onClick: () => void, key?: number) => (
    <button key={key} type="button" className="by-hand" aria-pressed={pressed} onClick={onClick}>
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
        {toggle(tool?.tool === 'damage', 'Damage', () =>
          onTool(tool ? null : { tool: 'damage', amount: DAMAGE_AMOUNTS[0] }),
        )}
      </fieldset>
      <fieldset className="by-hand-row" aria-label="Amount">
        {tool &&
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
