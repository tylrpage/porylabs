// Report (docs/replay-viewer.md, "Report (M6.3)"; docs/ux-guidelines.md, "Reporting is one
// place"): the one dialog every report button opens. A "What kind?" dropdown and a "What went
// wrong?" box, then what the report attaches, said in words, and Download report.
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
  type ReportKind,
} from './report.ts'
import type { GoalGoing, StudyGoal } from './study.ts'
import type { GoalRun } from './useGoalRuns.ts'

/** What a report can attach where it was opened. */
export interface ReportFrom {
  /** The node on the board, its turn and the game; none where no board shows. */
  at?: ReportInput['at']
  /** An import's part, when it's an import. */
  import?: ReportImport
  /** Every goal in the Study, with its words and its run (none if not run this visit). */
  goals: { goal: StudyGoal; words: string; run: GoalRun | undefined }[]
  /** The id of the goal open at this node, if one is. */
  open: number | null
  /** At a setup node, whether the player went first or second (for a goal's horizon there). */
  going: GoalGoing | null
  /** The card data with support (names a line's cards), once loaded. */
  db: CardDb | null
  solver: Solver
  /** The card-support data version. */
  cardSupport: string
}

const KINDS: { value: ReportKind; label: string }[] = [
  { value: 'bug', label: 'Bug' },
  { value: 'suggestion', label: 'Suggestion' },
  { value: 'other', label: 'Other' },
]

export default function ReportDialog({ from, onClose }: { from: ReportFrom; onClose(): void }) {
  const [kind, setKind] = useState<ReportKind>('bug')
  const [text, setText] = useState('')
  const download = () => {
    const goals = from.goals.map(({ goal, words, run }) =>
      goalReport({
        goal,
        goalText: goalText(goal, words, goal.node === from.at?.node ? from.going : null),
        run,
        db: from.db,
        solver: from.solver,
      }),
    )
    const open = from.goals.findIndex((g) => g.goal.id === from.open)
    downloadJson(
      reportFileName(new Date()),
      reportJson({
        kind,
        text,
        at: from.at,
        import: from.import,
        goals,
        open: open < 0 ? null : open,
        site: __COMMIT__,
        cardSupport: from.cardSupport,
      }),
    )
  }
  return (
    <Dialog label="Report a problem" className="paste report" onClose={onClose}>
      <h2>Report a problem</h2>
      <label className="report-kind small">
        What kind?{' '}
        <select value={kind} onChange={(e) => setKind(e.target.value as ReportKind)}>
          {KINDS.map((k) => (
            <option key={k.value} value={k.value}>
              {k.label}
            </option>
          ))}
        </select>
      </label>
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
        {from.goals.length > 0 && <li>Every goal in this Study, and the one you have open</li>}
        <li>The site&apos;s version</li>
      </ul>
      <p className="muted small">Nothing else is attached. Send the file to the site owner.</p>
      <div className="paste-actions">
        <button type="button" className="primary" onClick={download}>
          Download report
        </button>
      </div>
    </Dialog>
  )
}
