// Replay files (docs/replay-viewer.md, "Getting in and out (M6.3)"): File ▸ Export writes one,
// Open a file (or a drop on Your Replays) reads it back as a new Saved Replay. Plain versioned
// JSON: the name and the Replay (record, goals, notes), or an import still at its questions
// (its log anonymized, deck and answers). A finished import's file is the Replay it made plus
// its import, so the Replay opened from it still offers Change answers. A bare game record
// opens too, as a Replay with nothing else. An import the player added to says how many of the
// record's nodes are its own (`import.imported`): its record is kept, not made again. The Replay codes of before (lz-string) aren't read.
import type { GameRecord } from '../game/solver.ts'
import type { Anchor } from './reanchor.ts'
import { anonymizeLog, type ImportStage, type Session } from './session.ts'
import { readGoals, readNotes, type ReplayGoal } from './replay.ts'

const FORMAT = 'porylabs-replay'
/** Files from before the rename to porylabs. */
const LEGACY_FORMAT = 'porytools-replay'
const isRecordFormat = (format: unknown) =>
  format === 'porylabs-game' || format === 'porytools-game'
/** Version 1 was the Replay code's JSON; files start at 2. */
export const FIRST_VERSION = 2

/** One step of the chain: a file's JSON at one version, brought to the next. It returns the
 *  file as the next version writes it; the chain sets `version` itself. */
export type ReplayFileStep = (file: Record<string, unknown>) => Record<string, unknown>

/** The chain that brings an older file up to the current version (docs/replay-viewer.md,
 *  "Old links keep opening"): `STEPS[i]` brings version `2 + i` to `3 + i`, so the current
 *  version is one past the last step. A format change appends its step here. */
const STEPS: readonly ReplayFileStep[] = [
  // 2 → 3: changes by hand (a record's `byHand` actions, an import's `imported`). A version 2
  // file has none, so nothing in it changes.
  (file) => file,
  // 3 → 4: names given to unknown cards (a record's `nameCard` changes). A version 3 file has none.
  (file) => file,
  // 4 → 5: a set-up board's own decks (a `setUp` action's `start`). A version 4 file has none: its boards
  // start with the record's.
  (file) => file,
]
const VERSION = FIRST_VERSION + STEPS.length

export type ReadFile = { name: string | null; session: Session } | { error: string }

type Import = Extract<Session, { kind: 'import' }>

const storedGoals = (goals: ReplayGoal[]) => goals.map(({ id: _id, ...goal }) => goal)

/** The Replay file for this Saved Replay's name and session, as text. A finished import
 *  passes the record it made too: the file holds that Replay and the import. */
export function writeReplayFile(name: string, session: Session, made?: GameRecord): string {
  return JSON.stringify(replayFileValue(name, session, made), null, 1)
}

/** The Replay file's JSON value. */
export function replayFileValue(name: string, session: Session, made?: GameRecord): object {
  const head = { format: FORMAT, version: VERSION, name }
  if (session.kind === 'replay') {
    const { record, notes, goals } = session.replay
    return { ...head, record, notes, goals: storedGoals(goals) }
  }
  const { log, deck, prizes, played, answers, stage, at, notes, goals, anchors, added } = session
  const own = added && { imported: added.imported }
  if (stage === 'done' && made)
    return {
      ...head,
      record: added?.record ?? made,
      notes: notes ?? [],
      goals: storedGoals(goals ?? []),
      import: { log: anonymizeLog(log), deck, prizes, played, answers, stage, at, ...own },
    }
  return {
    ...head,
    ...(added && { record: added.record }),
    import: {
      log: anonymizeLog(log),
      deck,
      prizes,
      played,
      answers,
      stage,
      at,
      ...(notes && { notes }),
      ...(goals && { goals: storedGoals(goals) }),
      ...(anchors && { anchors }),
      ...own,
    },
  }
}

/** `<Replay name>.porylabs.json`, without the characters a file name can't hold. */
export function exportFileName(name: string): string {
  return `${name.replace(/[\\/:*?"<>|]/g, '-')}.porylabs.json`
}

const NOT_FILE: ReadFile = { error: 'This isn’t a porylabs Replay file.' }
const damaged = (why: string) => `This Replay file is damaged: ${why}`
const UNREADABLE_GOALS = {
  error: 'This Replay has goals this version of porylabs can’t read, so it can’t be opened here.',
}

/** A Replay file's text read back, or why it can't be opened. A file of an older version
 *  runs each step from its version up to the current one first; tests supply their own. */
export function readReplayFile(text: string, steps: readonly ReplayFileStep[] = STEPS): ReadFile {
  let value: Record<string, unknown> | null
  try {
    value = JSON.parse(text.replace(/^﻿/, ''))
  } catch {
    return NOT_FILE
  }
  if (typeof value !== 'object' || value === null || Array.isArray(value)) return NOT_FILE
  if (isRecordFormat(value.format))
    return {
      name: null,
      session: { kind: 'replay', replay: { record: value as GameRecord, notes: [], goals: [] } },
    }
  if (
    (value.format !== FORMAT && value.format !== LEGACY_FORMAT) ||
    typeof value.version !== 'number'
  )
    return NOT_FILE
  const current = FIRST_VERSION + steps.length
  if (value.version > current)
    return {
      error: 'This Replay file is from a newer version of porylabs and can’t be opened here.',
    }
  if (!Number.isInteger(value.version) || value.version < FIRST_VERSION) return NOT_FILE
  for (let v = value.version; v < current; v++)
    value = { ...steps[v - FIRST_VERSION](value), version: v + 1 }
  const name = typeof value.name === 'string' && value.name.trim() ? value.name.trim() : null
  const record = value.record as GameRecord | undefined
  const hasRecord = isRecordFormat(record?.format)
  if (value.import !== undefined) {
    const session = readImport(value.import)
    if (typeof session === 'string') return { error: session }
    const { imported } = value.import as { imported?: unknown }
    if (imported !== undefined) {
      if (!hasRecord || !isCount(imported) || !(imported <= record!.nodes?.length))
        return { error: damaged('its import can’t be read.') }
      session.added = { record: record!, imported }
    }
    // A finished import: its notes and goals are the Replay's, beside the record it made.
    if (session.stage === 'done' && hasRecord) {
      const goals = readGoals(value.goals)
      if (goals === null) return UNREADABLE_GOALS
      return { name, session: { ...session, notes: readNotes(value.notes), goals } }
    }
    return { name, session }
  }
  if (!hasRecord) return { error: damaged('it holds no game record.') }
  const goals = readGoals(value.goals)
  if (goals === null) return UNREADABLE_GOALS
  return {
    name,
    session: { kind: 'replay', replay: { record, notes: readNotes(value.notes), goals } },
  }
}

const STAGES: readonly ImportStage[] = ['intro', 'prints', 'questions', 'prizes', 'done']
const isCount = (v: unknown): v is number => Number.isInteger(v) && (v as number) >= 0
const isText = (v: unknown): v is string => typeof v === 'string'
const isList = (v: unknown): v is unknown[] => Array.isArray(v)
const isObject = (v: unknown): v is Record<string, unknown> =>
  typeof v === 'object' && v !== null && !Array.isArray(v)

/** An import at its questions, or why it can't be read. The answers are checked for their
 *  shape only: the importer says what it can't use, as it does for an import saved here. */
function readImport(value: unknown): Import | string {
  const broken = damaged('its import can’t be read.')
  if (!isObject(value)) return broken
  const { log, deck, prizes, played, answers, stage, at } = value
  if (!isText(log) || !isText(deck) || !isList(prizes) || !prizes.every(isText)) return broken
  if (!isList(played) || !played.every((p) => isObject(p) && isText(p.name) && isList(p.prints)))
    return broken
  if (!isList(answers) || !answers.every((a) => isObject(a) && 'key' in a && 'pick' in a))
    return broken
  if (!STAGES.includes(stage as ImportStage)) return broken
  if (!Number.isInteger(at) || (at as number) < 0) return broken
  const session: Import = {
    kind: 'import',
    log,
    deck,
    prizes,
    played: played as Import['played'],
    answers: answers as Import['answers'],
    stage: stage as ImportStage,
    at: at as number,
  }
  if (value.notes !== undefined) session.notes = readNotes(value.notes)
  if (value.goals !== undefined) {
    const goals = readGoals(value.goals)
    if (goals === null) return UNREADABLE_GOALS.error
    session.goals = goals
  }
  if (value.anchors !== undefined) {
    const anchors = readAnchors(value.anchors)
    if (!anchors) return broken
    session.anchors = anchors
  }
  return session
}

function readAnchors(value: unknown): Import['anchors'] | null {
  if (!isObject(value)) return null
  const list = (v: unknown): (Anchor | null)[] | null => {
    if (!isList(v)) return null
    const read = v.map((a) =>
      a === null
        ? null
        : isObject(a) &&
            Number.isInteger(a.turn) &&
            isText(a.sig) &&
            Number.isInteger(a.nth) &&
            Number.isInteger(a.same)
          ? ({ turn: a.turn, sig: a.sig, nth: a.nth, same: a.same } as Anchor)
          : undefined,
    )
    return read.includes(undefined) ? null : (read as (Anchor | null)[])
  }
  const notes = list(value.notes)
  const goals = list(value.goals)
  return notes && goals ? { notes, goals } : null
}
