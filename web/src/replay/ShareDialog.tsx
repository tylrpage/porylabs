// File ▸ Share link… (docs/replay-viewer.md, "Share links (M6.5)"): says what gets sent, and
// Create link uploads the Replay file and shows the link with Copy. A Replay whose content
// this browser already shared, unchanged since, shows that link at once and uploads nothing.
// A dialog, not a copy straight to the clipboard: Safari refuses a clipboard write that waits
// on a network request.
import { useEffect, useId, useState } from 'react'
import Dialog from './Dialog.tsx'
import './share.css'
import {
  createShare,
  madeLinkFor,
  shareUrl,
  turnWords,
  type ShareError,
  type ShareLink,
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
  /** The node the board shows and its turn, when the Replay has a record past its start. */
  position: { node: number; turn: string } | null
}

type Making = 'idle' | 'making' | ShareError

export default function ShareDialog({ from, onClose }: { from: ShareFrom; onClose(): void }) {
  const [link, setLink] = useState<ShareLink | null>(() =>
    madeLinkFor(from.shares, from.fingerprint),
  )
  const [making, setMaking] = useState<Making>('idle')
  const [atPosition, setAtPosition] = useState(false)
  const [copied, setCopied] = useState(false)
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
    setLink(made)
    setMaking('idle')
    from.onShared(made)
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
    try {
      await navigator.clipboard.writeText(url)
      setCopied(true)
    } catch {
      // No clipboard: the field is selected, to copy by hand.
      const field = document.getElementById(fieldId)
      if (field instanceof HTMLInputElement) field.select()
    }
  }

  return (
    <Dialog label={SHARE_TITLE} className="paste share" onClose={onClose}>
      <h2>{SHARE_TITLE}</h2>
      <p className="small">
        Share link uploads a copy of this Replay to porylabs: its game, goals and notes, and an
        import&apos;s log (both usernames replaced), deck and answers. Anyone with the link can open
        a copy. Editing this Replay afterwards doesn&apos;t change it.
      </p>
      {url && (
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
          </div>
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
    </Dialog>
  )
}
