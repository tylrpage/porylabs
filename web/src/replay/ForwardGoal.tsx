// Dev only (docs/replay-viewer.md, "The forward search, dev only"): a goal's choice of solver, and
// a forward search's run and answer on its card. The page passes none of it on the live site.
import { useState } from 'react'
import type { ForwardCap } from '../game/forward.ts'
import { percent, wholePercent } from '../odds/format.ts'
import type { GoalHorizon } from './replay.ts'
import { forwardCap, type SolverChoice } from './solverChoice.ts'
import { elapsed } from './timeLeft.ts'
import { useNow } from './useNow.ts'
import type { RunStatus } from './useGoalRuns.ts'

/** The choice on a goal's card. */
export function SolverSelect({
  choice,
  horizon,
  onChange,
}: {
  choice: SolverChoice
  horizon: GoalHorizon
  onChange(choice: SolverChoice): void
}) {
  const forward = forwardCap(choice, horizon) !== undefined
  // The cap as typed: it counts once the field is left (or Enter), so a run doesn't restart at
  // every digit.
  const [typed, setTyped] = useState<string | null>(null)
  const commit = () => {
    const seconds = Number(typed)
    setTyped(null)
    if (seconds > 0 && Number.isFinite(seconds) && seconds !== choice.seconds)
      onChange({ ...choice, seconds })
  }
  return (
    <div className="condition">
      <select
        aria-label="Solver"
        value={forward ? 'forward' : 'site'}
        disabled={horizon !== 'thisTurn'}
        onChange={(e) => onChange({ ...choice, solver: e.target.value as SolverChoice['solver'] })}
      >
        <option value="site">Site&apos;s solver</option>
        <option value="forward">Forward search</option>
      </select>
      {forward && (
        <>
          <label>
            Cap{' '}
            <input
              type="number"
              className="forward-cap"
              aria-label="Cap in seconds"
              min={1}
              value={typed ?? choice.seconds}
              disabled={choice.noCap}
              onChange={(e) => setTyped(e.target.value)}
              onBlur={commit}
              onKeyDown={(e) => {
                if (e.key === 'Enter') commit()
              }}
            />{' '}
            s
          </label>
          <label>
            <input
              type="checkbox"
              checked={choice.noCap}
              onChange={(e) => onChange({ ...choice, noCap: e.target.checked })}
            />{' '}
            No cap
          </label>
        </>
      )}
    </div>
  )
}

/** A floor in words, rounded down so it never claims more than was found: "at least 12.3%". */
function atLeast(odds: number): string {
  // The small amount keeps 0.29, a hair under 29% as a float, at 29%.
  const down = Math.floor(odds * 1000 + 1e-6) / 1000
  return `at least ${percent(down).replace('.0%', '%')}`
}

/** A forward search running: the time so far, until the cap if it has one, and the best odds so
 *  far. With no cap there is no estimate: how many passes are left can't be known. */
export function ForwardRunning({
  status,
  cap,
  onCancel,
}: {
  status: Extract<RunStatus, { kind: 'running' }>
  cap: ForwardCap
  onCancel(): void
}) {
  const taken = Math.max(0, useNow() - status.since)
  // Whole seconds, so that the two times add up to the cap.
  const left = cap.seconds === null ? null : cap.seconds - Math.floor(taken / 1000)
  return (
    <>
      <p className="goal-status">
        Finding odds… <span className="muted">{elapsed(taken)}</span>{' '}
        {left !== null && (
          <span className="muted time-left">· {elapsed(left * 1000)} until the cap</span>
        )}{' '}
        <button type="button" onClick={onCancel}>
          Cancel
        </button>
      </p>
      {status.floor && <p className="goal-odds">{atLeast(status.floor.odds)}</p>}
    </>
  )
}

const ENDED = {
  whole: null,
  cap: 'Stopped at the cap',
  cancelled: 'Cancelled',
  outOfMemory: 'Out of memory',
} as const

/** A forward search ended: its odds, how it ended, and what it took. */
export function ForwardEnded({
  status,
  onRerun,
}: {
  status: Extract<RunStatus, { kind: 'forward' }>
  onRerun(): void
}) {
  const { ended, best, toldApart, ms } = status
  return (
    <>
      <p className="goal-odds-label muted small">Forward search</p>
      {best && (
        <p className="goal-odds">
          {ended === 'whole' ? wholePercent(best.odds) : atLeast(best.odds)}
        </p>
      )}
      {ENDED[ended] && (
        <p className="goal-status">
          <span className="muted">{ENDED[ended]}</span>{' '}
          {ended === 'cancelled' && (
            <button type="button" onClick={onRerun}>
              Find odds
            </button>
          )}
        </p>
      )}
      <p className="muted small">
        {best && `${best.positions.toLocaleString('en-US')} positions · `}
        {elapsed(ms)}
      </p>
      {toldApart === null
        ? best && (
            <p className="muted small">
              Ended early: whether cards were told apart too late isn&apos;t known
            </p>
          )
        : toldApart.length > 0 && (
            <p className="problem" role="alert">
              The odds may be wrong: cards counted as alike at a draw were told apart later (
              {toldApart.join(', ')})
            </p>
          )}
    </>
  )
}
