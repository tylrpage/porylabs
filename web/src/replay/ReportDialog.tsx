// Report (docs/replay-viewer.md, "Report (M6.3)"; docs/ux-guidelines.md, "Reporting is one
// place"): the one dialog every report button opens. A "What kind?" dropdown and a "What went
// wrong?" box, then what the report sends, said in words, then Send report, with Download
// report as the smaller fallback for offline or a failed send.
import { useState } from 'react'
import type { CardDb } from '../cards/db.ts'
import type { Solver } from '../game/solver.ts'
import Dialog from './Dialog.tsx'
import './report.css'
import { downloadJson } from './download.ts'
import { goalText } from './goals.ts'
import {
  goalReport,
  reportFileName,
  reportJson,
  type ReportImport,
  type ReportInput,
  type ReportKind,
  sendReport,
  type SendResult,
} from './report.ts'
import type { GoalGoing, ReplayGoal } from './replay.ts'
import type { GoalRun } from './useGoalRuns.ts'

/** What a report can attach where it was opened. */
export interface ReportFrom {
  /** The node on the board, its turn and the game; none where no board shows. */
  at?: ReportInput['at']
  /** An import's part, when it's an import. */
  import?: ReportImport
  /** Every goal in the Replay, with its words and its run (none if not run this visit). */
  goals: { goal: ReplayGoal; words: string; run: GoalRun | undefined }[]
  /** The id of the goal open at this node, if one is. */
  open: number | null
  /** At a setup node, whether the player went first or second (for a goal's horizon there). */
  going: GoalGoing | null
  /** The card data with support (names a line's cards), once loaded. */
  db: CardDb | null
  /** Needed only for goals; the About page's report has none and loads no solver. */
  solver?: Solver
  /** The card-support data version. */
  cardSupport: string
}

const KINDS: { value: ReportKind; label: string }[] = [
  { value: 'bug', label: 'Bug' },
  { value: 'suggestion', label: 'Suggestion' },
  { value: 'other', label: 'Other' },
]

export const TITLE = 'Report a problem or share feedback'

/** The text box's prompt: a bug went wrong, anything else is on your mind. */
const PROMPT: Record<ReportKind, string> = {
  bug: 'What went wrong?',
  suggestion: "What's on your mind?",
  other: "What's on your mind?",
}

/** Why a send failed, said to the player; Download report is the way out. */
const FAILED: Record<Exclude<SendResult, 'sent'>, string> = {
  tooBig: 'This report is too big to send.',
  tooMany: 'Too many reports from you in the last minute.',
  failed: "The report couldn't be sent.",
  offline: "Couldn't reach porylabs: you may be offline.",
}

type Sending = 'idle' | 'sending' | SendResult

export default function ReportDialog({ from, onClose }: { from: ReportFrom; onClose(): void }) {
  const [kind, setKind] = useState<ReportKind>('bug')
  const [text, setText] = useState('')
  const [sending, setSending] = useState<Sending>('idle')
  const prompt = PROMPT[kind]
  const json = () => {
    const solver = from.solver
    const goals = !solver
      ? []
      : from.goals.map(({ goal, words, run }) =>
          goalReport({
            goal,
            goalText: goalText(goal, words, goal.node === from.at?.node ? from.going : null),
            run,
            db: from.db,
            solver,
          }),
        )
    const open = from.goals.findIndex((g) => g.goal.id === from.open)
    return reportJson({
      kind,
      text,
      at: from.at,
      import: from.import,
      goals,
      open: open < 0 ? null : open,
      site: __COMMIT__,
      cardSupport: from.cardSupport,
    })
  }
  const download = () => downloadJson(reportFileName(new Date()), json())
  const send = async () => {
    setSending('sending')
    setSending(await sendReport(json()))
  }
  return (
    <Dialog label={TITLE} className="paste report" onClose={onClose}>
      <h2>{TITLE}</h2>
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
        aria-label={prompt}
        placeholder={prompt}
        value={text}
        onChange={(e) => setText(e.target.value)}
        rows={5}
      />
      <p className="small">
        Send report sends what you write and these to porylabs&apos; reports database, kept so the
        site&apos;s owner can fix the problem:
      </p>
      <ul className="report-attaches small">
        {(from.at || from.import?.question) && (
          <li>
            {from.at && <>The game and the node you&apos;re on ({from.at.turn})</>}
            {from.at && from.import?.question && ', and '}
            {from.import?.question && (
              <>
                {from.at ? 'the' : 'The'} question you&apos;re on ({from.import.question})
              </>
            )}
          </li>
        )}
        {from.import && <li>The import&apos;s log, with both usernames replaced</li>}
        {from.import && (
          <li>
            Your decklist and your answers so far
            {from.import.stop ? ', and where the import stopped' : ''}
            {from.import.skipped.length > 0 ? ', and the lines it skipped' : ''}
          </li>
        )}
        {from.goals.length > 0 && <li>Every goal in this Replay, and the one you have open</li>}
        <li>The site&apos;s version</li>
      </ul>
      <p className="muted small">Nothing else is sent.</p>
      {sending === 'sent' && <output className="ok small">Report sent. Thank you!</output>}
      {sending !== 'idle' && sending !== 'sending' && sending !== 'sent' && (
        <p className="problem error small" role="alert">
          {FAILED[sending]} Download it instead and send the file to the site owner.
        </p>
      )}
      <div className="paste-actions">
        <button type="button" onClick={download}>
          Download report
        </button>
        {sending !== 'sent' && (
          <button
            type="button"
            className="primary"
            onClick={() => void send()}
            disabled={sending === 'sending'}
          >
            {sending === 'sending' ? 'Sending…' : 'Send report'}
          </button>
        )}
      </div>
    </Dialog>
  )
}
