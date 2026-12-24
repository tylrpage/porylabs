// Playing on with the engine (docs/adding-plays.md, "Playing"): what a play asks, in words, and what a tap
// or a button answers. The rules are the engine's (`Solver.playOn`).
import type { CardDb } from '../cards/db.ts'
import type { ChoiceKind } from '../game/types/ChoiceKind'
import type { NotHere } from '../game/types/NotHere'
import type { PlayOption } from '../game/types/PlayOption'
import type { PlayWaits } from '../game/types/PlayWaits'
import type { Reason } from '../game/types/Reason'
import type { TurnStage } from '../game/types/TurnStage'
import { cardName } from './steps.ts'

/** A question whose answer is cards on the table. */
export type PickAsked = Extract<PlayWaits, { for: 'pick' }>['value']
export type CardsAsked = Extract<PlayWaits, { for: 'cards' }>['value']

/** The button that goes on without an attack. */
export const ON_WORDS: Record<TurnStage, string> = {
  open: 'End turn',
  attacked: 'Go on',
  over: 'Next turn',
}

/** Why an attack can't be used. */
export function refusedText(reason: Reason): string {
  switch (reason) {
    case 'attackCostNotMet':
      return 'not enough Energy'
    case 'firstTurnGoingFirst':
      return 'no attack on the first turn, going first'
    case 'asleep':
      return 'it is Asleep'
    case 'paralyzed':
      return 'it is Paralyzed'
    case 'attackLockedOut':
      return 'an earlier attack’s text stops it this turn'
    case 'attackUnsupported':
      return 'its text isn’t supported yet'
    case 'notStated':
      return 'it asks about an earlier turn, which isn’t known'
    case 'alreadyAttacked':
      return 'already attacked this turn'
    default:
      return 'it can’t be used now'
  }
}

export function notHereText(why: NotHere, name: (player: number) => string): string {
  switch (why.kind) {
    case 'settingUp':
      return 'Plays start with the first turn'
    case 'over':
      return 'The game is over'
    case 'noPokemon': {
      const who = name(why.player)
      return `${who} ${who === 'You' ? 'need' : 'needs'} a Pokémon in play first`
    }
  }
}

const PICKS: Partial<Record<ChoiceKind, string>> = {
  retreatCost: 'Energy to discard',
  discard: 'what to discard',
  search: 'what to take',
  deckOrder: 'which goes on top of the deck next',
  benched: 'a Benched Pokémon',
  inPlay: 'a Pokémon',
  attached: 'an attached card',
  evolution: 'the Evolution card',
  opponentsBenched: 'one of the other player’s Benched Pokémon',
  promote: 'the new Active Pokémon',
  triggerOrder: 'whose Ability goes first',
  devolve: 'the card left on top',
}

/** "You: pick the new Active Pokémon", with how many when it isn't one. */
export function pickText(asked: PickAsked, name: (player: number) => string): string {
  const { min, max } = asked
  const many =
    asked.only.length > 0 || (min === 1 && max === 1)
      ? ''
      : min === max
        ? ` (${max})`
        : min === 0
          ? ` (up to ${max})`
          : ` (${min} to ${max})`
  return `${name(asked.player)}: pick ${PICKS[asked.kind] ?? 'a card'}${many}`
}

/** Whether these picks answer it. */
export function answers(asked: PickAsked, picked: number[]): boolean {
  if (picked.length < asked.min || picked.length > asked.max) return false
  const same = (set: number[]) =>
    set.length === picked.length && set.every((id) => picked.includes(id))
  return asked.only.length === 0 || asked.only.some(same)
}

/** One tap answers it: nothing else to pick, and picking none is no answer. */
export const oneTap = (asked: PickAsked) =>
  asked.min === 1 && asked.max === 1 && asked.only.length === 0

/** The option a card on the table is, or stands for. */
export const optionAt = (asked: PickAsked, ids: number[]): number | undefined =>
  ids.find(
    (id) =>
      asked.options.some((o) => o.id === id) ||
      asked.alike.some(([, others]) => others.includes(id)),
  )

/** The options as buttons: each card's name, numbered where two share one. */
export function optionNames(db: CardDb, options: PlayOption[]): { id: number; label: string }[] {
  const names = options.map((o) => cardName(db, o.card ?? null))
  return options.map(({ id }, i) => {
    const same = names.filter((n) => n === names[i]).length
    const nth = names.slice(0, i + 1).filter((n) => n === names[i]).length
    return { id, label: same > 1 ? `${names[i]} ${nth}` : names[i] }
  })
}

/** "You drew: which card?", "You took: Prize card 1 of 2". */
export function cardsText(asked: CardsAsked, got: number, name: (player: number) => string) {
  const { player, count, from } = asked
  const verb = from === 'deck' ? 'drew' : 'took'
  const card = from === 'deck' ? 'card' : 'Prize card'
  return count === 1
    ? `${name(player)} ${verb}: which ${card}?`
    : `${name(player)} ${verb}: ${card} ${Math.min(got + 1, count)} of ${count}?`
}

/** The pool without the cards named so far. */
export function left(pool: [string, number][], got: string[]): [string, number][] {
  return pool
    .map(([print, n]): [string, number] => [print, n - got.filter((g) => g === print).length])
    .filter(([, n]) => n > 0)
}
