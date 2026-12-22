// The menu bar over an open Replay (docs/replay-viewer.md, "The menu bar (M6.3)"), in place of
// the site header: the logo (home), the Replay's favorite star and name (renames in place), File
// (New | Export, Share link… | Rename, Change answers, Delete | Exit), View (all-seeing records
// only), Report, and a ☰ with the site's nav and the theme toggle.
import {
  lazy,
  Suspense,
  useEffect,
  useId,
  useRef,
  useState,
  type KeyboardEvent,
  type ReactNode,
} from 'react'
import { Link, useNavigate } from 'react-router'
import Wordmark from '../components/Wordmark.tsx'
import DiscordLink from '../components/DiscordLink.tsx'
import SiteNav from '../components/SiteNav.tsx'
import ThemeToggle from '../components/ThemeToggle.tsx'
import { useHeaderSplit } from '../components/useHeaderSplit.ts'
import ReportButton from './ReportButton.tsx'
import type { GameRecord } from '../game/solver.ts'
import type { Viewer as Seen } from '../game/types/Viewer'
import Dialog from './Dialog.tsx'
import NameField from './NameField.tsx'
import FavoriteStar from './FavoriteStar.tsx'
import Icon from './Icons.tsx'
import { downloadJson } from './download.ts'
import type { Session } from './session.ts'
import { exportFileName, writeReplayFile } from './replayFile.ts'
import ShareDialog, { type ShareFrom } from './ShareDialog.tsx'
import { contentFingerprint, madeLinks, stopOffer } from './share.ts'

// Split off with the import zones it shows.
const NewDialog = lazy(() => import('./NewDialog.tsx'))

/** What the bar offers for the Replay open under it; with no Replay, only the logo and ☰. */
export interface ReplayMenus {
  name: string
  onRename(name: string): void
  favorite: boolean
  onFavorite(favorite: boolean): void
  /** Deletes the Replay, first stopping the links this browser made when `stopLinks`; a
   *  stop that failed keeps it and answers why. */
  onDelete(stopLinks: boolean): Promise<string | null>
  /** A finished import: back to its questions. */
  changeAnswers?: () => void
  /** What File ▸ Export writes: the session, and for a finished import the record it made. */
  exportSession?: () => { session: Session; made?: GameRecord }
  /** File ▸ Share link… (beside Export, so only with `exportSession`): the Saved Replay's
   *  links, keeping a new one and forgetting a stopped one, and the position the board shows
   *  when it opens. Delete asks about the links it holds. */
  share?: Pick<ShareFrom, 'shares' | 'onShared' | 'onStopped'> & {
    position(): ShareFrom['position']
  }
  /** An all-seeing record: whose view the board shows. */
  view?: { value: Seen; onChange(view: Seen): void }
  /** Opens the report dialog for what's open. */
  report?: () => void
  /** Shown after the menus (the record's problems). */
  extra?: ReactNode
}

export default function MenuBar({ replay }: { replay?: ReplayMenus }) {
  const [renaming, setRenaming] = useState(false)
  const [newOpen, setNewOpen] = useState(false)
  const [deleting, setDeleting] = useState(false)
  const [sharing, setSharing] = useState<ShareFrom | null>(null)
  const navigate = useNavigate()
  const bar = useRef<HTMLElement>(null)
  useHeaderSplit(bar, '.replay-stage', '.replay-log')
  // Grouped as desktop File menus are: create, save out, this Replay's own, leave.
  const file: MenuEntry[] = replay
    ? [
        { label: 'New…', onSelect: () => setNewOpen(true) },
        ...(replay.exportSession
          ? [
              SEPARATOR,
              {
                label: 'Export',
                onSelect: () => {
                  const { session, made } = replay.exportSession!()
                  downloadJson(
                    exportFileName(replay.name),
                    writeReplayFile(replay.name, session, made),
                  )
                },
              },
              ...(replay.share
                ? [
                    {
                      label: 'Share link…',
                      onSelect: () => {
                        const { session, made } = replay.exportSession!()
                        const share = replay.share!
                        setSharing({
                          file: writeReplayFile(replay.name, session, made),
                          fingerprint: contentFingerprint(replay.name, session, made),
                          shares: share.shares,
                          onShared: share.onShared,
                          onStopped: share.onStopped,
                          position: share.position(),
                        })
                      },
                    },
                  ]
                : []),
            ]
          : []),
        SEPARATOR,
        { label: 'Rename', onSelect: () => setRenaming(true) },
        ...(replay.changeAnswers
          ? [{ label: 'Change answers', onSelect: replay.changeAnswers }]
          : []),
        { label: 'Delete…', onSelect: () => setDeleting(true) },
        SEPARATOR,
        { label: 'Exit', onSelect: () => void navigate('/') },
      ]
    : []
  const view = replay?.view
  const views: MenuItem[] = view
    ? (
        [
          ['all', 'Both players'],
          [0, 'Player 1'],
          [1, 'Player 2'],
        ] as const
      ).map(([value, label]) => ({
        label,
        checked: view.value === value,
        onSelect: () => view.onChange(value),
      }))
    : []

  return (
    <header className="menu-bar" ref={bar}>
      <Link to="/" className="brand">
        <Wordmark />
      </Link>
      {replay && (
        <>
          <FavoriteStar favorite={replay.favorite} onChange={replay.onFavorite} />
          <ReplayName
            name={replay.name}
            editing={renaming}
            onEdit={setRenaming}
            onRename={replay.onRename}
          />
          <div className="menu-bar-menus">
            <Menu label="File" items={file} />
            {view && <Menu label="View" items={views} />}
            {replay.extra}
          </div>
        </>
      )}
      {/* At the right end, beside the ☰. */}
      {replay?.report && <ReportButton onClick={replay.report} />}
      <SiteMenu />
      {newOpen && (
        <Suspense fallback={null}>
          <NewDialog onClose={() => setNewOpen(false)} />
        </Suspense>
      )}
      {sharing && (
        <ShareDialog key={sharing.fingerprint} from={sharing} onClose={() => setSharing(null)} />
      )}
      {deleting && replay && <DeleteDialog replay={replay} onClose={() => setDeleting(false)} />}
    </header>
  )
}

/** File ▸ Delete…'s question; with links this browser made, it offers to stop them too. */
function DeleteDialog({ replay, onClose }: { replay: ReplayMenus; onClose(): void }) {
  const made = madeLinks(replay.share?.shares).length
  const [stopLinks, setStopLinks] = useState(true)
  const [busy, setBusy] = useState(false)
  const [failed, setFailed] = useState<string | null>(null)
  const remove = async () => {
    setBusy(true)
    setFailed(null)
    const why = await replay.onDelete(made > 0 && stopLinks)
    setBusy(false)
    setFailed(why)
  }
  return (
    <Dialog label="Delete this Replay?" className="confirm" onClose={onClose}>
      <h2>Delete this Replay?</h2>
      <p>&ldquo;{replay.name}&rdquo; and its goals and notes go from this browser.</p>
      {made > 0 && (
        <label className="delete-stop">
          <input
            type="checkbox"
            checked={stopLinks}
            onChange={(e) => setStopLinks(e.target.checked)}
          />{' '}
          {stopOffer(made)}
        </label>
      )}
      {failed && (
        <p className="problem error small" role="alert">
          {failed}
        </p>
      )}
      <div className="paste-actions">
        <button type="button" onClick={onClose}>
          Cancel
        </button>
        <button type="button" className="danger" onClick={() => void remove()} disabled={busy}>
          Delete
        </button>
      </div>
    </Dialog>
  )
}

/** The Replay's name; a click (or File ▸ Rename) edits it in place, in the shared NameField. */
function ReplayName({
  name,
  editing,
  onEdit,
  onRename,
}: {
  name: string
  editing: boolean
  onEdit(editing: boolean): void
  onRename(name: string): void
}) {
  const button = useRef<HTMLButtonElement>(null)
  if (editing)
    return (
      <NameField
        name={name}
        className="replay-title"
        onRename={onRename}
        onDone={() => {
          onEdit(false)
          // Back on the name, as after any popup closes.
          setTimeout(() => button.current?.focus())
        }}
      />
    )
  return (
    <button
      ref={button}
      type="button"
      className="replay-title"
      title={`${name} (click to rename)`}
      onClick={() => onEdit(true)}
    >
      {name}
    </button>
  )
}

interface MenuItem {
  label: string
  onSelect(): void
  /** A choice of one (View's viewpoints): whether it's the one picked. */
  checked?: boolean
}

/** A line between groups of a menu's items. */
const SEPARATOR = 'separator' as const
type MenuEntry = MenuItem | typeof SEPARATOR

/** A menu button and its menu (WAI-ARIA menu button): Enter, Space or the arrows open it on
 *  the first (Up: last) item; the arrows, Home and End move; Enter picks; Escape closes it
 *  back to its button; Tab or a click elsewhere closes it. */
function Menu({ label, items }: { label: string; items: MenuEntry[] }) {
  const [open, setOpen] = useState<null | 'first' | 'last'>(null)
  const id = useId()
  const box = useRef<HTMLDivElement>(null)
  const button = useRef<HTMLButtonElement>(null)
  const list = useRef<HTMLUListElement>(null)
  const entries = () => [...(list.current?.querySelectorAll<HTMLElement>('[role^=menuitem]') ?? [])]

  useEffect(() => {
    if (!open) return
    const all = entries()
    all[open === 'first' ? 0 : all.length - 1]?.focus()
    const outside = (e: PointerEvent) => {
      if (!box.current?.contains(e.target as Node)) setOpen(null)
    }
    document.addEventListener('pointerdown', outside)
    return () => document.removeEventListener('pointerdown', outside)
  }, [open])

  const close = () => {
    setOpen(null)
    button.current?.focus()
  }
  const onMenuKey = (e: KeyboardEvent) => {
    const all = entries()
    const at = all.indexOf(document.activeElement as HTMLElement)
    const move = (to: number) => {
      e.preventDefault()
      all[(to + all.length) % all.length]?.focus()
    }
    if (e.key === 'ArrowDown') move(at + 1)
    else if (e.key === 'ArrowUp') move(at - 1)
    else if (e.key === 'Home') move(0)
    else if (e.key === 'End') move(all.length - 1)
    else if (e.key === 'Escape') {
      e.preventDefault()
      close()
    } else if (e.key === 'Tab') setOpen(null)
  }

  return (
    <div className="menu" ref={box}>
      <button
        ref={button}
        type="button"
        className="menu-button dropdown"
        aria-haspopup="menu"
        aria-expanded={open !== null}
        aria-controls={open ? id : undefined}
        onClick={() => setOpen(open ? null : 'first')}
        onKeyDown={(e) => {
          if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
            e.preventDefault()
            setOpen(e.key === 'ArrowDown' ? 'first' : 'last')
          }
        }}
      >
        {label}
        <Icon name="caret" />
      </button>
      {open && (
        <ul
          ref={list}
          id={id}
          role="menu"
          aria-label={label}
          className="menu-list cut floating"
          onKeyDown={onMenuKey}
        >
          {items.map((item, i) =>
            item === SEPARATOR ? (
              <li key={`separator-${i}`} role="none">
                <hr className="menu-separator" />
              </li>
            ) : (
              <li key={item.label} role="none">
                <button
                  type="button"
                  role={item.checked === undefined ? 'menuitem' : 'menuitemradio'}
                  aria-checked={item.checked}
                  tabIndex={-1}
                  onClick={() => {
                    close()
                    item.onSelect()
                  }}
                >
                  {item.checked === undefined ? null : (
                    <span className="menu-check" aria-hidden="true">
                      {item.checked ? '●' : ''}
                    </span>
                  )}
                  {item.label}
                </button>
              </li>
            ),
          )}
        </ul>
      )}
    </div>
  )
}

/** The ☰ at the bar's right end: the site's nav and the theme toggle. Escape or a click
 *  elsewhere closes it. */
function SiteMenu() {
  const [open, setOpen] = useState(false)
  const id = useId()
  const box = useRef<HTMLDivElement>(null)
  const button = useRef<HTMLButtonElement>(null)
  const panel = useRef<HTMLDivElement>(null)
  useEffect(() => {
    if (!open) return
    panel.current?.querySelector<HTMLElement>('a, select')?.focus()
    const outside = (e: PointerEvent) => {
      if (!box.current?.contains(e.target as Node)) setOpen(false)
    }
    document.addEventListener('pointerdown', outside)
    return () => document.removeEventListener('pointerdown', outside)
  }, [open])
  return (
    <div className="menu site-menu" ref={box}>
      <button
        ref={button}
        type="button"
        className="menu-button dropdown"
        aria-label="Site menu"
        aria-expanded={open}
        aria-controls={open ? id : undefined}
        onClick={() => setOpen((o) => !o)}
      >
        <Icon name="menu" />
      </button>
      {open && (
        // oxlint-disable-next-line jsx-a11y/no-static-element-interactions -- Escape anywhere in the panel closes it
        <div
          ref={panel}
          id={id}
          className="site-menu-panel cut floating"
          onKeyDown={(e) => {
            if (e.key !== 'Escape') return
            e.preventDefault()
            setOpen(false)
            button.current?.focus()
          }}
        >
          <SiteNav />
          <DiscordLink />
          <ThemeToggle />
        </div>
      )}
    </div>
  )
}
