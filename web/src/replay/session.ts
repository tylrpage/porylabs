// What a Saved Replay holds (replays.ts): a Replay (a pasted record or Replay code), or a Live
// log import (in progress; finished, it is a Replay too). docs/live-import.md, Sessions.
import type { Answer } from '../game/types/Answer'
import type { PlayedPrints } from '../game/types/PlayedPrints'
import type { GameRecord } from '../game/solver.ts'
import type { Added, Anchor } from './reanchor.ts'
import type { Replay, ReplayGoal, ReplayNote } from './replay.ts'

export type Session =
  | { kind: 'replay'; replay: Replay }
  | {
      kind: 'import'
      log: string
      /** Your decklist as typed. */
      deck: string
      /** Your prizes as filled in: ones you didn't take. */
      prizes: string[]
      /** One per opponent's prints question, in the order asked. */
      played: PlayedPrints[]
      /** One per card question, in the order asked. */
      answers: Answer[]
      /** Where the import is: the intro (before the first question, skipped when there is
       *  none), the opponent's prints questions, the card questions, the prize question
       *  (last), or done (the record opens in the normal viewer). */
      stage: ImportStage
      /** The Replay's notes, once the import is done. */
      notes?: ReplayNote[]
      /** The Replay's goals, once the import is done. */
      goals?: ReplayGoal[]
      /** Set once the player adds to the finished import's record: the record shown from then on.
       *  Change answers moves what they added into the rebuilt one. */
      added?: Added
      /** Set by Change answers: where each note and goal (in the same order) sat in the
       *  record then, so finishing moves them to the same actions of the rebuilt record. */
      anchors?: { notes: (Anchor | null)[]; goals: (Anchor | null)[] }
      /** What finishing was last warned would be deleted: finishing again with the same
       *  loss goes ahead. */
      held?: { notes: string[]; goals: string[]; byHand?: number; plays?: number; names?: number }
      /** The prints or card question shown: answers before it are fixed for the importer. */
      at: number
    }

export type ImportStage = 'intro' | 'prints' | 'questions' | 'prizes' | 'done'

/** An import session as saved before the stages: the prize question came first. */
interface OldImport {
  onPrizes?: boolean
  done?: boolean
}

/** Fills in what older saves lack: prizes (before the prize question), the prints
 *  answers, and the stage (old saves had `onPrizes` and `done`; the prize question came
 *  first, so one shown there goes to the first question now). */
export function migrate(session: Session): Session {
  // Before Replays, a record was kept as its JSON text.
  const saved = session as Session | { kind: 'record'; json: string }
  if (saved.kind === 'record')
    return {
      kind: 'replay',
      replay: { record: JSON.parse(saved.json) as GameRecord, notes: [], goals: [] },
    }
  if (session.kind === 'replay') {
    // Saved before notes, before goals.
    session.replay.notes ??= []
    session.replay.goals ??= []
    return session
  }
  const old = session as Session & OldImport
  session.prizes ??= []
  session.played ??= []
  if (!session.stage) {
    session.stage = old.done ? 'done' : 'questions'
    if (old.onPrizes) session.at = 0
  }
  delete old.onPrizes
  delete old.done
  return session
}

/** The log with both usernames replaced (You → "Player", the opponent → "Opponent"). */
export function anonymizeLog(log: string): string {
  return anonymizer(log)(log)
}

/** Text from the log as the player reads it: without the Live IDs an export "with Pokémon IDs"
 *  puts before each card's name ("(sv6_14) Grookey" → "Grookey"; the importer's
 *  `strip_ids`). */
export function withoutLiveIds(text: string): string {
  return text.replace(/\([a-z0-9-]+_[A-Za-z0-9_]+\) /g, '')
}

/** Replaces the log's two usernames in any text from it (a line, a message about a line):
 *  yours with `you`, the opponent's with `opponent`. Files and reports use the defaults; the
 *  UI says You / Opponent. */
export function anonymizer(
  log: string,
  you = 'Player',
  opponent = 'Opponent',
): (text: string) => string {
  const lines = log.split(/\r?\n/)
  const names: [string, string][] = []
  lines.forEach((line, i) => {
    const m = /^(.+) drew 7 cards for the opening hand\.$/.exec(line.trim())
    if (!m) return
    // Your opening hand is listed ("• …" two lines on); the opponent's isn't.
    const yours = lines[i + 2]?.trim().startsWith('•') ?? false
    names.push([m[1], yours ? you : opponent])
  })
  // Longest first, so a name inside the other one isn't replaced half-way.
  names.sort((a, b) => b[0].length - a[0].length)
  return (text) => names.reduce((t, [name, as]) => t.split(name).join(as), text)
}
