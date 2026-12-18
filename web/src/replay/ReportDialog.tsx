// Report (docs/replay-viewer.md, "Report (M6.3)"; docs/ux-guidelines.md, "Reporting is one
// place"): the one dialog every report button opens, preset for where it was pressed. A
// "What went wrong?" box, then what the report attaches, said in words, a checkbox per goal at
// this node, and Download report.
import { useState } from 'react'
import type { CardDb } from '../cards/db.ts'
import type { Solver } from '../game/solver.ts'
import Dialog from './Dialog.tsx'
import { downloadJson } from './download.ts'
import { goalText } from './goals.ts'
import {
  goalReport,
  reportFileName,
  reportJson,
  type ReportImport,
  type ReportInput,
} from './report.ts'
import type { GoalGoing, StudyGoal } from './study.ts'
import type { GoalRun } from './useGoalRuns.ts'

/** What a report can attach where it was opened. */
export interface ReportFrom {
  /** The node on the board, its turn and the game; none where no board shows. */
  at?: ReportInput['at']
  /** An import's part, when it's an import. */
  import?: ReportImport
  /** The goals at this node, with their words and runs. */
  goals: { goal: StudyGoal; words: string; run: GoalRun | undefined }[]
  /** At a setup node, whether the player went first or second (for a goal's horizon). */
  going: GoalGoing | null
  /** The card data with support (names a line's cards), once loaded. */
  db: CardDb | null
  solver: Solver
  /** The card-support data version. */
  cardSupport: string
}

/** Where the dialog was opened from: a goal card ticks its goal. */
export interface ReportPreset {
  goal?: number
}

export default function ReportDialog({
  from,
  preset,
  onClose,
}: {
  from: ReportFrom
  preset: ReportPreset
  onClose(): void
}) {
  const [text, setText] = useState('')
  const goals = from.goals.map(({ goal, words, run }) => ({
    id: goal.id,
    goal,
    run,
    text: goalText(goal, words, from.going),
  }))
  const [ticked, setTicked] = useState<ReadonlySet<number>>(
    () => new Set(preset.goal === undefined ? [] : [preset.goal]),
  )
  const toggle = (id: number) =>
    setTicked((t) => {
      const next = new Set(t)
      if (next.has(id)) next.delete(id)
      else next.add(id)
      return next
    })
  const download = () =>
    downloadJson(
      reportFileName(new Date()),
      reportJson({
        text,
        at: from.at,
        import: from.import,
        goals: goals
          .filter((g) => ticked.has(g.id))
          .map(({ goal, text: goalText, run }) =>
            goalReport({ goal, goalText, run, db: from.db, solver: from.solver }),
          ),
        site: __COMMIT__,
        cardSupport: from.cardSupport,
      }),
    )
  return (
    <Dialog label="Report a problem" className="paste report" onClose={onClose}>
      <h2>Report a problem</h2>
      <textarea
        className="decklist-input"
        aria-label="What went wrong?"
        placeholder="What went wrong?"
        value={text}
        onChange={(e) => setText(e.target.value)}
        rows={5}
      />
      <p className="small">The report attaches:</p>
      <ul className="report-attaches small">
        {from.at && <li>The game and the node you&apos;re on ({from.at.turn})</li>}
        {from.import && <li>The import&apos;s log, with both usernames replaced</li>}
        {from.import && (
          <li>
            Your decklist and your answers so far
            {from.import.stop ? ', and where the import stopped' : ''}
          </li>
        )}
        <li>The site&apos;s version</li>
      </ul>
      {goals.length > 0 && (
        <fieldset className="report-goals small">
          <legend>Goals at this node, with their results</legend>
          {goals.map((g) => (
            <label key={g.id}>
              <input type="checkbox" checked={ticked.has(g.id)} onChange={() => toggle(g.id)} />{' '}
              {g.run?.status.kind === 'failed' ? `${g.text}, with its error` : g.text}
            </label>
          ))}
        </fieldset>
      )}
      <p className="muted small">Nothing else is attached. Send the file to the site owner.</p>
      <div className="paste-actions">
        <button type="button" className="primary" onClick={download}>
          Download report
        </button>
      </div>
    </Dialog>
  )
}
