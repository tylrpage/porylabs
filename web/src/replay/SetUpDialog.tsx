// What is at a tapped place of a set-up board, and the cards to put there (docs/adding-plays.md,
// "Set-up boards"). It stays open while cards are picked, but for a spot that holds one.
import { BLANK } from '../cards/ids.ts'
import { nextCardId } from '../game/replay.ts'
import type { GameRecord } from '../game/solver.ts'
import type { Placed } from '../game/types/Placed'
import { useViewer, type ListItem, type ListSection } from './context.ts'
import Dialog from './Dialog.tsx'
import {
  blankFits,
  canType,
  fits,
  isTyped,
  leftToPlace,
  placedAt,
  put,
  spotName,
  spotOwner,
  switchSpot,
  takeOff,
  shownPrint,
  type PlaceSpot,
} from './setUp.ts'
import { CardSearch, Sections } from './ShownDialog.tsx'
import { cardName } from './steps.ts'

/** The most Prize cards a player has. */
const PRIZES = 6

export default function SetUpDialog({
  record,
  placed,
  spot,
  you,
  problem,
  onPlace,
  onClose,
}: {
  record: GameRecord
  placed: Placed[]
  spot: PlaceSpot
  /** The player whose decklist it is. */
  you: number
  /** Why the last pick wasn't placed. */
  problem: string | null
  onPlace(placed: Placed[]): void
  onClose(): void
}) {
  const { db } = useViewer()
  const here = placedAt(placed, spot)
  const pokemon = spot.at === 'pokemon' ? here.find((p) => p.id === spot.id) : undefined
  const title =
    spot.at === 'pokemon' ? cardName(db, topOf(here)?.card ?? null) : spotName(spot, you)
  const owner = spotOwner(placed, spot)
  const one = spot.at === 'stadium' || (spot.at === 'pile' && spot.zone === 'active')
  const full = one && here.length > 0
  const pick = (player: number, print: string | null) => () => {
    onPlace(put(db, placed, spot, player, print, nextCardId(record)))
    if (one) onClose()
  }
  const off: ListItem[] = grouped(here.filter((p) => p !== pokemon)).map(({ card, ids }) => ({
    print: card,
    count: ids.length,
    pick: () => onPlace(takeOff(placed, ids[ids.length - 1])),
  }))
  // With no decklist yours are any cards, until the deck can't change.
  const typing = canType(record, you)
  const yours: ListSection = {
    label: `From your ${isTyped(record, you) ? 'deck' : 'decklist'}: tap one to put it here`,
    items: leftToPlace(db, record, placed, you, spot).map(([print, count]) => ({
      print,
      count,
      pick: pick(you, print),
    })),
    note: undefined,
  }
  if (yours.items.length === 0) yours.note = 'No card left that goes here.'
  // The Prize cards, and what the opponent holds, can be cards nobody has seen.
  const unknown = spot.at === 'pile' &&
    ((spot.zone === 'prizes' && here.length < PRIZES) ||
      (spot.zone === 'hand' && spot.player !== you)) && (
      <button type="button" onClick={pick(spot.player, null)}>
        {spot.zone === 'prizes' ? 'Add an unknown Prize card' : 'Add an unknown card'}
      </button>
    )
  /** The cards already on that side that go here, to add another copy. */
  const again = (theirs: boolean): ListSection => ({
    label: `Already on ${theirs ? 'their' : 'your'} side`,
    items: [...new Set(placed.filter((p) => (p.player !== you) === theirs).map((p) => p.card))]
      .filter((print) => print !== undefined)
      .filter((print) => {
        // A game's cards may be older than the card data.
        const card = db.cardOfPrint(print)
        return card && fits(card, spot)
      })
      .map((print) => ({ print, count: 1, pick: pick(theirs ? 1 - you : you, print) })),
  })
  return (
    <Dialog label={title} className="card-list" onClose={onClose}>
      <h2>{title}</h2>
      {problem && <p className="problem error">{problem}</p>}
      {pokemon && (
        <div className="set-up-actions">
          <button
            type="button"
            onClick={() => {
              onPlace(switchSpot(placed, pokemon.id))
              onClose()
            }}
          >
            {pokemon.to.zone === 'active' ? 'Move to the Bench' : 'Make it Active'}
          </button>
          <button
            type="button"
            onClick={() => {
              onPlace(takeOff(placed, pokemon.id))
              onClose()
            }}
          >
            Take it off the board
          </button>
        </div>
      )}
      {off.length > 0 && (
        <Sections
          sections={[
            { label: `${pokemon ? 'On it' : 'Here'}: tap one to take it off`, items: off },
          ]}
        />
      )}
      {unknown}
      {blankFits(record, placed, you, spot) && (
        <button type="button" onClick={pick(you, BLANK)}>
          Add a blank card
        </button>
      )}
      {!full && owner !== 1 - you && !typing && <Sections sections={[yours]} />}
      {!full && owner !== 1 - you && typing && (
        <section aria-label="Your card">
          <h3>{owner === null ? 'Yours: any Standard card' : 'Any Standard card'}</h3>
          <CardSearch
            first={again(false)}
            among={(card) => fits(card, spot)}
            pick={(print) => pick(you, print)()}
          />
        </section>
      )}
      {!full && owner !== you && (
        <section aria-label="Any card">
          <h3>{owner === null ? "The opponent's: any Standard card" : 'Any Standard card'}</h3>
          <CardSearch
            first={again(true)}
            among={(card) => fits(card, spot)}
            pick={(print) => pick(1 - you, print)()}
          />
        </section>
      )}
    </Dialog>
  )
}

/** The Pokémon's top card: its last Evolution, else its own. */
const topOf = (cards: Placed[]) =>
  cards.findLast((p) => p.to.zone === 'stack') ?? cards.find((p) => !('on' in p.to))

/** Same cards together, the unknown ones last. */
function grouped(cards: Placed[]): { card: string | null; ids: number[] }[] {
  const by = new Map<string | null, number[]>()
  for (const p of cards) by.set(shownPrint(p), [...(by.get(shownPrint(p)) ?? []), p.id])
  return [...by]
    .map(([card, ids]) => ({ card, ids }))
    .sort((a, b) => Number(a.card === null) - Number(b.card === null))
}
