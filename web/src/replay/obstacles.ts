// What stands in the way of analysing a position (`engine::obstacles`, docs/adding-plays.md, "When analysis
// is off"), in words, and where on the board each one points.
import type { CardDb } from '../cards/db.ts'
import type { State } from '../game/solver.ts'
import type { Obstacle } from '../game/types/Obstacle'
import { findPokemon, possessive, whose as whoseOf } from '../game/replay.ts'
import { plural } from './context.ts'
import { cardName } from './steps.ts'

/** Where on the board something is: cards, or a place with none to point at. */
export interface Pointed {
  cards: number[]
  /** A player's deck. */
  deck?: number
  /** A player's empty Active Spot. */
  active?: number
}

/** An obstacle as the Calculate tab says it. */
export interface ObstacleView {
  text: string
  /** The places to jump to, each with its button's text. */
  places: { label: string; place: Pointed }[]
}

/** The obstacle in words. `name`: a player's name on the page ("You", "Opponent"). */
export function obstacleView(
  db: CardDb,
  state: State,
  name: (player: number) => string,
  { what, player, cards, mightChange, stops }: Obstacle,
): ObstacleView {
  const who = name(player)
  const whose = whoseOf(who)
  const nameOf = (id: number) => {
    const mon = findPokemon(state, id)
    return cardName(db, state.cards[mon ? mon.stack[mon.stack.length - 1] : id]?.card ?? null)
  }
  const might = [...new Set(mightChange.map(nameOf))].join(' or ')
  /** What an unread card could do about a limit. */
  const maybe = (does: string) =>
    might && ` ${might} might ${does}, but porylabs doesn’t read it yet.`
  const deck: Pointed = { cards: [], deck: player }
  const inDeck = cards.length > 0 ? { cards } : deck

  const [text, place] = ((): [string, Pointed] => {
    switch (what.kind) {
      case 'handNotKnown':
        return [
          `${plural(cards.length, 'card')} in ${whose} hand ${cards.length === 1 ? 'isn’t' : 'aren’t'} named, so the odds don’t know what ${cards.length === 1 ? 'it is' : 'they are'}. Name ${cards.length === 1 ? 'it' : 'them'} with Move, under By hand.`,
          { cards },
        ]
      case 'deckNotKnown':
        return [`${possessive(who)} deck isn’t known: Calculate needs the decklist.`, deck]
      case 'tooManyCopies':
        return [
          `${what.count} copies of ${what.name} in ${whose} deck; a deck may have only ${what.limit}.`,
          inDeck,
        ]
      case 'tooManyAceSpecs':
        return [
          `${what.count} ACE SPEC cards in ${whose} deck; a deck may have only ${what.limit}.`,
          inDeck,
        ]
      case 'benchTooBig':
        return [
          `${what.count} Pokémon on ${whose} Bench; only ${what.limit} fit.${maybe('allow more')}`,
          { cards },
        ]
      case 'tooManyTools':
        return [
          `${what.count} Pokémon Tools on ${whose} ${nameOf(cards[0])}; only ${what.limit} fits.${maybe('allow more')}`,
          { cards },
        ]
      case 'noHpLeft':
        return [
          `${possessive(who)} ${nameOf(cards[0])} has no HP left: ${what.damage} damage on ${what.hp} HP.${maybe('give it more HP')}${stops ? '' : ' The odds take it as Knocked Out.'}`,
          { cards },
        ]
      case 'noPokemon':
        return [
          `${who} ${who === 'You' ? 'have' : 'has'} no Pokémon in play, so the game is over.`,
          { cards: [], active: player },
        ]
    }
  })()
  return {
    text,
    places: [
      { label: 'Show on the board', place },
      ...mightChange.map((id) => ({ label: `Show ${nameOf(id)}`, place: { cards: [id] } })),
    ],
  }
}
