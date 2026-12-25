// What a set-up board says besides the table (docs/adding-plays.md, "Set-up boards"): whose turn it is, whether it is
// that player's first, and on your turn two dropdowns for what already happened this turn and last turn. Which cards'
// texts each answers is Rust's (`game::queries`).
import { BOARD_FACTS, type BoardFact } from '../game/replay.ts'
import type { BoardFacts } from '../game/types/BoardFacts'
import type { Placed } from '../game/types/Placed'
import { useViewer, type ListItem } from './context.ts'
import Dialog from './Dialog.tsx'
import { couldBe } from './setUp.ts'
import { Sections } from './ShownDialog.tsx'

const ASKED: Record<BoardFact, { which: string; none: string }> = {
  supporterPlayed: {
    which: 'Which Supporter did you play this turn?',
    none: 'No Supporter is in your discard pile. Place it there first.',
  },
  knockedOut: {
    which: 'Which of your Pokémon was Knocked Out last turn, by damage from an attack?',
    none: 'No Pokémon is in your discard pile. Place it there first.',
  },
}

/** Always there on a set-up board while By hand is open, so nothing it says moves the board. */
export function BoardFactsRow({
  facts,
  nameOf,
  off,
  onState,
  onPick,
}: {
  facts: BoardFacts
  /** The name of a card in the discard pile. */
  nameOf(id: number): string
  /** The position shown is another one of the board's line. */
  off: boolean
  onState(facts: BoardFacts): void
  /** Asks which card it was. */
  onPick(fact: BoardFact): void
}) {
  const { firstTurn, opponentsTurn } = facts
  const asked: BoardFact[] = opponentsTurn
    ? []
    : firstTurn === 'first'
      ? ['supporterPlayed']
      : ['supporterPlayed', 'knockedOut']
  return (
    <div className="board-facts">
      <div className="board-turn">
        <select
          aria-label="Whose turn"
          disabled={off}
          value={opponentsTurn ? 'theirs' : 'yours'}
          onChange={(e) =>
            // What happened on your turn and the one before is said by playing on from theirs.
            onState({ firstTurn, ...(e.target.value === 'theirs' && { opponentsTurn: true }) })
          }
        >
          <option value="yours">Your turn</option>
          <option value="theirs">Opponent’s turn</option>
        </select>
        <div className="first-turn">
          <label>
            <input
              type="checkbox"
              disabled={off}
              checked={firstTurn !== undefined}
              onChange={(e) =>
                onState({ ...facts, firstTurn: e.target.checked ? 'second' : undefined })
              }
            />{' '}
            {opponentsTurn ? 'This is their first turn' : 'This is my first turn'}
          </label>
          {firstTurn && (
            <select
              aria-label="Going"
              disabled={off}
              value={firstTurn}
              onChange={(e) =>
                onState(
                  e.target.value === 'first'
                    ? // No turn came before it, so nothing was Knocked Out in one.
                      { ...facts, firstTurn: 'first', knockedOut: undefined }
                    : { ...facts, firstTurn: 'second' },
                )
              }
            >
              <option value="second">Going second</option>
              <option value="first">Going first</option>
            </select>
          )}
        </div>
      </div>
      {opponentsTurn && (
        <p className="their-turn">
          Use Play for their attack, or to end their turn. Then ask for odds on yours.
        </p>
      )}
      {asked.map((fact) => {
        const said = facts[fact]
        return (
          <label key={fact}>
            <span>{BOARD_FACTS[fact]}</span>
            <select
              disabled={off}
              value={!said ? 'no' : said.card === undefined ? 'yes' : 'card'}
              onChange={(e) => {
                const { value } = e.target
                if (value === 'pick') onPick(fact)
                else if (value !== 'card')
                  onState({ ...facts, [fact]: value === 'no' ? undefined : {} })
              }}
            >
              <option value="no">No</option>
              <option value="yes">Yes</option>
              {said?.card !== undefined && <option value="card">Yes, {nameOf(said.card)}</option>}
              <option value="pick">Yes, this card…</option>
            </select>
          </label>
        )
      })}
    </div>
  )
}

export function WhichCardDialog({
  fact,
  placed,
  player,
  onPick,
  onClose,
}: {
  fact: BoardFact
  placed: readonly Placed[]
  player: number
  onPick(id: number): void
  onClose(): void
}) {
  const { db } = useViewer()
  const { which, none } = ASKED[fact]
  const items = couldBe(db, placed, player, fact).map(([print, id]): ListItem => ({
    print,
    count: 1,
    pick: () => onPick(id),
  }))
  return (
    <Dialog label={which} className="card-list" onClose={onClose}>
      <h2>{which}</h2>
      <Sections
        sections={[
          { label: 'In your discard pile', items, note: items.length === 0 ? none : undefined },
        ]}
      />
    </Dialog>
  )
}
