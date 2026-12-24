// A play being made on the board (docs/adding-plays.md, "Playing"): the moves said so far at one position,
// what the engine asks next, and the taps that answer. Nothing goes into the record until the play is over.
import { useMemo, useState } from 'react'
import { findPokemon } from '../game/replay.ts'
import type { GameRecord, Solver, State } from '../game/solver.ts'
import type { Command } from '../game/types/Command'
import type { Node } from '../game/types/Node'
import type { Played } from '../game/types/Played'
import type { PlayMove } from '../game/types/PlayMove'
import type { BoardTap, Shown } from './context.ts'
import { answers, cardsText, left, oneTap, optionAt, type CardsAsked } from './playing.ts'
import type { NoteAt } from './replay.ts'

interface Going {
  record: GameRecord
  node: NoteAt
  moves: PlayMove[]
  /** Going on from after an attack or the end of a turn, which needs no move. */
  started: boolean
  /** Cards picked so far for the question asked. */
  picked: number[]
  /** Cards named so far for a draw. */
  got: string[]
  /** The Pokémon tapped, by its bottom card. */
  tapped: number | null
  /** Why the last tap or answer did nothing. */
  said: string | null
}

export interface Playing {
  played: Played | null
  going: Going
  /** A play has begun: Cancel drops it. */
  begun: boolean
  attack(attack: number): void
  /** Ends the turn, or goes on from where it was left. */
  goOn(): void
  say(move: PlayMove): void
  pick(id: number): void
  /** Answers with what's picked. */
  done(): void
  /** Opens the list a draw or a Prize card is named from. */
  nameCards(asked: CardsAsked): void
  cancel(): void
  tap: BoardTap | null
}

export function usePlaying({
  on,
  solver,
  record,
  node,
  state,
  cards,
  name,
  show,
  closeShown,
  onPlay,
}: {
  on: boolean
  solver: Solver
  record: GameRecord
  node: NoteAt
  state: State | undefined
  /** The record's `analysisCards`. */
  cards: string
  name(player: number): string
  show(shown: Shown): void
  closeShown(): void
  /** The play is over: its actions go into the record. */
  onPlay(nodes: Node[]): void
}): Playing {
  const fresh: Going = {
    record,
    node,
    moves: [],
    started: false,
    picked: [],
    got: [],
    tapped: null,
    said: null,
  }
  const [kept, setGoing] = useState<Going>(fresh)
  // A play belongs to the position it was begun at.
  const going = kept.record === record && kept.node === node ? kept : fresh
  const { moves } = going
  const played = useMemo(() => {
    if (!on) return null
    try {
      return solver.playOn(record, node ?? undefined, moves, cards)
    } catch (e) {
      const why = (e as Error).message
      return { stage: 'open', waits: { for: 'stuck', value: { why } } } satisfies Played
    }
  }, [on, solver, record, node, moves, cards])
  const begun = going.started || moves.length > 0

  const nameCards = (asked: CardsAsked, at: Going = going) => {
    const next = (print: string) => {
      closeShown()
      const got = [...at.got, print]
      if (got.length === asked.count)
        return say({ kind: 'outcome', value: { kind: 'cards', value: got } }, at)
      const after = { ...at, got, said: null }
      setGoing(after)
      nameCards(asked, after)
    }
    show({
      kind: 'list',
      title: cardsText(asked, at.got.length, name),
      sections: [
        {
          items: left(asked.pool, at.got).map(([print, count]) => ({
            print,
            count,
            pick: () => next(print),
          })),
        },
      ],
    })
  }

  const say = (move: PlayMove, at: Going = going) => {
    const after = { ...at, moves: [...at.moves, move], picked: [], got: [], said: null }
    let now: Played
    try {
      now = solver.playOn(record, node ?? undefined, after.moves, cards)
    } catch (e) {
      console.error('The engine refused an answer', e)
      return setGoing({ ...at, picked: [], got: [], said: 'It can’t be that: pick again' })
    }
    if (now.nodes) {
      setGoing(fresh)
      return onPlay(now.nodes)
    }
    setGoing(after)
    if (now.waits.for === 'cards') nameCards(now.waits.value, after)
  }

  const command = (value: Command) => say({ kind: 'command', value })
  const goOn = () => {
    if (!played) return
    if (played.stage === 'open') return command({ command: 'endTurn' })
    if (played.nodes) return onPlay(played.nodes)
    const after = { ...going, started: true, said: null }
    setGoing(after)
    if (played.waits.for === 'cards') nameCards(played.waits.value, after)
  }

  const pick = (id: number) => {
    if (played?.waits.for !== 'pick') return
    const asked = played.waits.value
    if (oneTap(asked)) return answer([id])
    const picked = going.picked.includes(id)
      ? going.picked.filter((p) => p !== id)
      : [...going.picked, id]
    if (picked.length > asked.max)
      return setGoing({ ...going, said: `No more than ${asked.max}: tap one again to leave it` })
    setGoing({ ...going, picked, said: null })
  }
  const answer = (ids: number[]) =>
    say({ kind: 'picks', value: ids.map((value) => ({ kind: 'card', value })) })

  const waits = played?.waits
  const askedHere = begun || played?.stage === 'open'
  let tap: BoardTap | null = null
  if (state && waits?.for === 'turn' && !begun && played?.stage === 'open') {
    const { player, pokemon } = waits.value
    tap = {
      look: 'play',
      takes: (place) => place.at === 'pokemon',
      text: (place) => (place.at === 'pokemon' && place.id === pokemon ? 'its attacks' : null),
      marks: (place) => place.at === 'pokemon' && place.id === pokemon,
      use: (place) => {
        if (place.at !== 'pokemon') return
        const theirs = state.players[player]
        const own = [theirs.active, ...theirs.bench].some((mon) => mon?.stack[0] === place.id)
        const said =
          place.id === pokemon
            ? null
            : own
              ? 'Only the Active Pokémon attacks'
              : `It’s ${name(player) === 'You' ? 'your' : `${name(player)}’s`} turn`
        setGoing({ ...going, tapped: place.id, said })
      },
      held: new Set(going.tapped === null ? [] : [going.tapped]),
    }
  } else if (state && waits?.for === 'pick' && askedHere) {
    const asked = waits.value
    const at = (place: Parameters<BoardTap['takes']>[0]) =>
      place.at === 'pokemon'
        ? optionAt(asked, findPokemon(state, place.id)?.stack ?? [place.id])
        : place.at === 'card'
          ? optionAt(asked, [place.id])
          : undefined
    tap = {
      look: 'play',
      takes: (place) => at(place) !== undefined,
      text: () => 'pick it',
      marks: () => true,
      use: (place) => {
        const id = at(place)
        if (id !== undefined) pick(id)
      },
      held: new Set(going.picked),
    }
  }
  return {
    played,
    going,
    begun,
    attack: (attack) => command({ command: 'attack', attack }),
    goOn,
    say,
    pick,
    done: () => answer(going.picked),
    nameCards,
    cancel: () => {
      closeShown()
      setGoing(fresh)
    },
    tap,
  }
}

/** Whether what's picked answers the question asked. */
export const canAnswer = (p: Playing) =>
  p.played?.waits.for === 'pick' && answers(p.played.waits.value, p.going.picked)
