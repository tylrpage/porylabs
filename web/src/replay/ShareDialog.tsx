// File ▸ Share link… (docs/replay-viewer.md, "Share links (M6.5)"): says what gets sent, and
// Create link uploads the Replay file and shows the link with Copy. A Replay whose content
// this browser already shared, unchanged since, shows that link at once and uploads nothing.
// Stop sharing (asked first, in the dialog) deletes a link this browser made; Earlier links,
// folded, lists the others it made, each with its own Stop sharing.
// A dialog, not a copy straight to the clipboard: Safari refuses a clipboard write that waits
// on a network request.
import { useEffect, useId, useState, type ReactNode } from 'react'
import { copyText, COPY_REFUSED } from '../components/clipboard.ts'
import Dialog from './Dialog.tsx'
import './share.css'
import {
  createShare,
  madeLinkFor,
  madeLinks,
  shareUrl,
  stopShare,
  STOP_FAILED,
  turnWords,
  type ShareError,
  type ShareLink,
  type StopError,
} from './share.ts'

export const SHARE_TITLE = 'Share link'

/** Why Create link failed, said to the player. */
const FAILED: Record<ShareError, string> = {
  offline: "Couldn't reach porylabs: you may be offline.",
  tooMany: 'Too many links made in the last minute. Try again shortly.',
  tooBig: 'This Replay is too big to share. Export it instead.',
  failed: "The link couldn't be made. Try again shortly.",
}

/** How long Copy says "Copied" (ms). */
const COPIED_FOR = 2000

export interface ShareFrom {
  /** The Replay file, as File ▸ Export writes it. */
  file: string
  /** Its content's fingerprint (share.ts). */
  fingerprint: string
  /** The links this Saved Replay holds. */
  shares: readonly ShareLink[]
  /** Keeps a link just made with the Saved Replay. */
  onShared(link: ShareLink): void
  /** Forgets a link stopped (and its token) from the Saved Replay. */
  onStopped(id: string): void
  /** The node the board shows and its turn, when the Replay has a record past its start. */
  position: { node: number; turn: string } | null
}

type Making = 'idle' | 'making' | ShareError

export default function ShareDialog({ from, onClose }: { from: ShareFrom; onClose(): void }) {
  // The Saved Replay's links, as this dialog made and stopped them.
  const [shares, setShares] = useState<readonly ShareLink[]>(from.shares)
  const link = madeLinkFor(shares, from.fingerprint)
  const earlier = madeLinks(shares)
    .filter((s) => s !== link)
    .sort((a, b) => b.when - a.when)
  const [making, setMaking] = useState<Making>('idle')
  const [atPosition, setAtPosition] = useState(false)
  const [copied, setCopied] = useState(false)
  const [copyRefused, setCopyRefused] = useState(false)
  const fieldId = useId()
  useEffect(() => {
    if (!copied) return
    const timer = window.setTimeout(() => setCopied(false), COPIED_FOR)
    return () => window.clearTimeout(timer)
  }, [copied])

  const create = async () => {
    setMaking('making')
    const result = await createShare(from.file)
    if ('error' in result) return setMaking(result.error)
    const made: ShareLink = {
      id: result.id,
      fingerprint: from.fingerprint,
      when: Date.now(),
      token: result.token,
    }
    setShares((all) => [...all, made])
    setMaking('idle')
    from.onShared(made)
  }
  const stopped = (id: string) => {
    setShares((all) => all.filter((s) => s.id !== id))
    setAtPosition(false)
    from.onStopped(id)
  }
  const url =
    link &&
    shareUrl(
      window.location.origin,
      link.id,
      atPosition && from.position ? from.position.node : null,
    )
  const copy = async () => {
    if (!url) return
    const done = await copyText(url)
    setCopied(done)
    setCopyRefused(!done)
    if (done) return
    const field = document.getElementById(fieldId)
    if (field instanceof HTMLInputElement) field.select()
  }

  return (
    <Dialog label={SHARE_TITLE} className="paste share" onClose={onClose}>
      <h2>{SHARE_TITLE}</h2>
      <p className="small">
        Share link uploads a copy of this Replay to porylabs&apos; database: the game, goals, notes,
        decklist, and an import&apos;s log (with usernames replaced). Anyone with the link can open
        a copy. Editing this Replay afterwards doesn&apos;t change the link&apos;s copy.
      </p>
      {url && link && (
        <Stopping link={link} onStopped={stopped}>
          {(stopButton) => (
            <>
              <div className="share-link">
                <label htmlFor={fieldId} className="visually-hidden">
                  Link
                </label>
                <input
                  id={fieldId}
                  type="text"
                  readOnly
                  value={url}
                  onFocus={(e) => e.currentTarget.select()}
                />
                <button type="button" className="primary" onClick={() => void copy()}>
                  {copied ? 'Copied' : 'Copy'}
                </button>
                {stopButton}
              </div>
              {copyRefused && (
                <p className="problem error small" role="alert">
                  {COPY_REFUSED}
                </p>
              )}
              {from.position && (
                <label className="small share-at">
                  <input
                    type="checkbox"
                    checked={atPosition}
                    onChange={(e) => setAtPosition(e.target.checked)}
                  />{' '}
                  Open at this position ({turnWords(from.position.turn)})
                </label>
              )}
            </>
          )}
        </Stopping>
      )}
      {making !== 'idle' && making !== 'making' && (
        <p className="problem error small" role="alert">
          {FAILED[making]}
        </p>
      )}
      {!link && (
        <div className="paste-actions">
          <button
            type="button"
            className="primary"
            onClick={() => void create()}
            disabled={making === 'making'}
          >
            {making === 'making' ? 'Creating…' : 'Create link'}
          </button>
        </div>
      )}
      {earlier.length > 0 && (
        <details className="share-earlier small">
          <summary>Earlier links to this Replay ({earlier.length})</summary>
          <ul>
            {earlier.map((s) => (
              <li key={s.id}>
                <Stopping link={s} onStopped={stopped}>
                  {(stopButton) => (
                    <div className="share-earlier-link">
                      <span className="share-earlier-url">
                        {shareUrl(window.location.origin, s.id, null)}
                      </span>
                      <span className="muted">Made {madeWhen(s.when)}</span>
                      {stopButton}
                    </div>
                  )}
                </Stopping>
              </li>
            ))}
          </ul>
        </details>
      )}
    </Dialog>
  )
}

/** When a link was made, as Your Replays says when a Replay was opened. */
const madeWhen = (ms: number) =>
  new Date(ms).toLocaleString(undefined, {
    month: 'short',
    day: 'numeric',
    hour: 'numeric',
    minute: '2-digit',
  })

type Stop = 'idle' | 'asking' | 'stopping' | StopError

/** A link's Stop sharing: the button (placed by `children`), then, under it, the question
 *  it asks first and why a stop failed. */
function Stopping({
  link,
  onStopped,
  children,
}: {
  link: ShareLink
  onStopped(id: string): void
  children(stopButton: ReactNode): ReactNode
}) {
  const [stop, setStop] = useState<Stop>('idle')
  const legendId = useId()
  const doStop = async () => {
    setStop('stopping')
    const result = await stopShare(link)
    if (result === 'stopped') return onStopped(link.id)
    setStop(result.error)
  }
  const button = (
    <button type="button" onClick={() => setStop('asking')} disabled={stop === 'stopping'}>
      {stop === 'stopping' ? 'Stopping…' : 'Stop sharing'}
    </button>
  )
  return (
    <>
      {children(button)}
      {stop === 'asking' && (
        <fieldset className="share-stop" aria-labelledby={legendId}>
          <legend id={legendId}>Stop sharing this link?</legend>
          <p className="small">
            Anyone who opens this link will get &apos;not found&apos;. Copies already opened stay
            theirs.
          </p>
          <div className="paste-actions">
            <button type="button" onClick={() => setStop('idle')}>
              Cancel
            </button>
            <button type="button" className="danger" onClick={() => void doStop()}>
              Stop sharing
            </button>
          </div>
        </fieldset>
      )}
      {(stop === 'offline' || stop === 'failed') && (
        <p className="problem error small" role="alert">
          {STOP_FAILED[stop]}
        </p>
      )}
    </>
  )
}
