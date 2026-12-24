// The log: every action of the line shown, oldest first under turn headers, after the start
// entry. Tapping an entry jumps there; its changes open behind a chevron (automatically for
// the current action).
import { useLayoutEffect, useRef, useState, type ReactNode } from 'react'
import { unsupportedLabel } from '../cards/support.ts'
import { ByHandTag } from './ByHandPanel.tsx'
import { PlayTag } from './PlayPanel.tsx'
import CardFace from './CardFace.tsx'
import { useViewer } from './context.ts'
import { cardName, partsText, type Described, type LogStep } from './steps.ts'
import { Player, Text } from './Text.tsx'
import Icon from './Icons.tsx'
import { noteGlimpse, type NoteAt } from './replay.ts'
import UnsupportedMark from './UnsupportedMark.tsx'

interface Entry {
  /** The entry's node, or null for the start. */
  node: NoteAt
  /** Its position: 0 is the start, k is after steps[k - 1]. */
  pos: number
  jumpLabel: string
  thumb: ReactNode
  text: ReactNode
  changes: Described[]
}

export default function Log({
  steps,
  at,
  start,
  onJump,
  onBranch,
  noteNodes,
  onNote,
  goalNodes,
  onGoals,
  lineStart,
}: {
  steps: LogStep[]
  /** Current position: 0 is the start, k is after steps[k - 1]. */
  at: number
  /** The start entry: "Start of the game", or "New game from your decklist". */
  start: string
  onJump: (pos: number) => void
  onBranch: (node: number) => void
  /** The nodes that have a note. The log never shows a note's text: it is read and written
   *  in the note bar. */
  noteNodes?: Map<NoteAt, string>
  /** The Note button: jump to the entry and unfold the note bar. */
  onNote?: (pos: number) => void
  /** The nodes that have goals, with the goals in words. */
  goalNodes?: Map<NoteAt, string>
  /** The goal icon: jump to the node and open Analysis. */
  onGoals?: (node: NoteAt) => void
  /** A line of a goal's tree shown: where it leaves the record, and its label. */
  lineStart?: { pos: number; label: string }
}) {
  const v = useViewer()
  // Entries opened or closed by hand; the rest follow "open when current".
  const [toggled, setToggled] = useState<Map<NoteAt, boolean>>(new Map())

  // Keep the current action in view (scrolling the log, not the page), with two entries
  // of context above and below it when the log has them.
  const list = useRef<HTMLOListElement>(null)
  useLayoutEffect(() => {
    const box = list.current
    if (!box) return
    const entries = [...box.querySelectorAll<HTMLElement>('.log-entry')]
    const i = entries.findIndex((e) => e.getAttribute('aria-current') === 'step')
    if (i < 0) return
    const above = entries[Math.max(0, i - 2)]
    const below = entries[Math.min(entries.length - 1, i + 2)]
    const b = box.getBoundingClientRect()
    const r = entries[i].getBoundingClientRect()
    const top = above.getBoundingClientRect().top
    const bottom = below.getBoundingClientRect().bottom
    let delta = 0
    if (top < b.top) delta = top - b.top
    else if (bottom > b.bottom) delta = Math.min(bottom - b.bottom, top - b.top)
    // A log too short for the padding still shows the current entry, top first.
    delta = Math.min(Math.max(delta, r.bottom - b.bottom), r.top - b.top)
    if (delta) box.scrollTop += delta
  }, [at, steps])

  /** One entry: the jump button over it all, the thumbnail and text, its Note and goal
   *  buttons, then the chevron with the changes inside. */
  const entry = ({ node, pos, jumpLabel, thumb, text, changes }: Entry) => {
    const current = pos === at
    const open = toggled.get(node) ?? current
    const note = noteNodes?.has(node) ?? false
    return (
      <div
        className={`log-entry${current ? ' current' : ''}${pos > at ? ' later' : ''}`}
        aria-current={current ? 'step' : undefined}
      >
        {/* Covers the whole entry; the card names and buttons sit above it. */}
        <button
          type="button"
          className="log-jump"
          aria-label={jumpLabel}
          onClick={() => onJump(pos)}
        />
        {thumb}
        <span className="log-text">{text}</span>
        {/* At the entry's left edge, over the card and the gap beside the log, to stand out. */}
        {note && onNote && (
          <button type="button" className="log-note" aria-label="Note" onClick={() => onNote(pos)}>
            <Icon name="note" />
            {/* The timeline's tip, on hover or focus. */}
            <span className="log-note-tip cut floating" aria-hidden="true">
              Note: {noteGlimpse(noteNodes?.get(node) ?? '')}
            </span>
          </button>
        )}
        {goalNodes?.has(node) && onGoals && (
          <span className="log-note-icon">
            <button
              type="button"
              className="log-icon-button"
              aria-label={`Has a goal: ${goalNodes.get(node)}. Show it`}
              onClick={() => onGoals(node)}
            >
              <Icon name="goal" />
            </button>
          </span>
        )}
        {changes.length > 0 && (
          <button
            type="button"
            className="log-chevron"
            aria-expanded={open}
            aria-label={open ? 'Hide the changes' : 'Show the changes'}
            onClick={() => setToggled((m) => new Map(m).set(node, !open))}
          >
            {open ? '▾' : '▸'}
          </button>
        )}
        {open && changes.length > 0 && (
          <ul className="log-changes">
            {changes.map((c, j) => (
              <li key={j}>
                <Text parts={c.text} />
              </li>
            ))}
          </ul>
        )}
      </div>
    )
  }

  return (
    <ol className="log" ref={list}>
      {/* The start is part of setup. */}
      <li className="log-item">
        <h3 className="log-turn turn-none">Setup</h3>
        {entry({
          node: null,
          pos: 0,
          jumpLabel: start,
          thumb: <span className="log-thumb none" />,
          text: start,
          changes: [],
        })}
      </li>
      {steps.map((s, i) => {
        const pos = i + 1
        const header = i === 0 ? s.turn !== 0 : steps[i - 1].turnText !== s.turnText
        const side = s.turnOwner === null ? 'none' : v.side(s.turnOwner)
        return (
          <li key={s.node} className="log-item">
            {header && <h3 className={`log-turn turn-${side}`}>{s.turnText}</h3>}
            {lineStart?.pos === pos && <p className="log-branch log-line">↳ {lineStart.label}</p>}
            {s.branches.map((b) => (
              <button
                key={b.node}
                type="button"
                className="log-branch"
                onClick={() => onBranch(b.node)}
              >
                ↳ {b.label}
              </button>
            ))}
            {entry({
              node: s.node,
              pos,
              jumpLabel: `Go to action ${pos}: ${s.actor !== null ? `${v.name(s.actor)}: ` : ''}${s.byHand ? 'By hand: ' : ''}${s.play ? 'Play: ' : ''}${partsText(v.db, s.text)}`,
              thumb: s.main ? (
                <button
                  type="button"
                  className="log-thumb"
                  aria-label={`Close-up: ${cardName(v.db, s.main.print)}${unsupportedLabel(v.db, s.main.print)}`}
                  onClick={() => v.show({ kind: 'closeUp', print: s.main!.print })}
                >
                  <CardFace db={v.db} print={s.main.print} />
                  <UnsupportedMark db={v.db} print={s.main.print} />
                </button>
              ) : (
                <span className="log-thumb none" />
              ),
              text: (
                <>
                  {s.actor !== null && (
                    <>
                      <Player player={s.actor} />:{' '}
                    </>
                  )}
                  {s.play && (
                    <>
                      <PlayTag />{' '}
                    </>
                  )}
                  {s.byHand && (
                    <>
                      <ByHandTag />{' '}
                    </>
                  )}
                  <Text parts={s.text} />
                </>
              ),
              changes: s.changes,
            })}
          </li>
        )
      })}
    </ol>
  )
}
