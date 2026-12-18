// The menu bar over an open Study (docs/replay-viewer.md, "The menu bar (M6.3)"), in place of
// the site header: the logo (home), the Study's name (renames in place), File, View (all-seeing
// records only), Report, and a ☰ with the site's nav and the theme picker.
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
import { Link } from 'react-router'
import SiteNav from '../components/SiteNav.tsx'
import ThemeSelect from '../components/ThemeSelect.tsx'
import type { Viewer as Seen } from '../game/types/Viewer'
import Dialog from './Dialog.tsx'
import type { Session } from './session.ts'
import { exportFileName, writeStudyFile } from './studyFile.ts'

// Split off with the import zones it shows.
const NewDialog = lazy(() => import('./NewDialog.tsx'))

/** What the bar offers for the Study open under it; with no Study, only the logo and ☰. */
export interface StudyMenus {
  name: string
  onRename(name: string): void
  onDelete(): void
  /** A finished import: back to its questions. */
  changeAnswers?: () => void
  /** What File ▸ Export writes (a finished import as the Study it made). */
  exportSession?: () => Session
  /** An all-seeing record: whose view the board shows. */
  view?: { value: Seen; onChange(view: Seen): void }
  /** Opens the report dialog for what's open. */
  report?: () => void
  /** Shown after the menus (the record's problems). */
  extra?: ReactNode
}

/** Downloads the Study file of this name and session. */
function download(name: string, session: Session) {
  const blob = new Blob([writeStudyFile(name, session)], { type: 'application/json' })
  const url = URL.createObjectURL(blob)
  const link = document.createElement('a')
  link.href = url
  link.download = exportFileName(name)
  link.click()
  setTimeout(() => URL.revokeObjectURL(url), 0)
}

export default function MenuBar({ study }: { study?: StudyMenus }) {
  const [renaming, setRenaming] = useState(false)
  const [newOpen, setNewOpen] = useState(false)
  const [deleting, setDeleting] = useState(false)
  const file: MenuItem[] = study
    ? [
        { label: 'New…', onSelect: () => setNewOpen(true) },
        { label: 'Rename', onSelect: () => setRenaming(true) },
        ...(study.exportSession
          ? [
              {
                label: 'Export',
                onSelect: () => download(study.name, study.exportSession!()),
              },
            ]
          : []),
        ...(study.changeAnswers
          ? [{ label: 'Change answers', onSelect: study.changeAnswers }]
          : []),
        { label: 'Delete…', onSelect: () => setDeleting(true) },
      ]
    : []
  const view = study?.view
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
    <header className="menu-bar">
      <Link to="/" className="brand">
        porytools
      </Link>
      {study && (
        <>
          <StudyName
            name={study.name}
            editing={renaming}
            onEdit={setRenaming}
            onRename={study.onRename}
          />
          <div className="menu-bar-menus">
            <Menu label="File" items={file} />
            {view && <Menu label="View" items={views} />}
            {study.report && (
              <button type="button" className="menu-button" onClick={study.report}>
                Report
              </button>
            )}
            {study.extra}
          </div>
        </>
      )}
      <SiteMenu />
      {newOpen && (
        <Suspense fallback={null}>
          <NewDialog onClose={() => setNewOpen(false)} />
        </Suspense>
      )}
      {deleting && study && (
        <Dialog label="Delete this Study?" className="confirm" onClose={() => setDeleting(false)}>
          <h2>Delete this Study?</h2>
          <p>&ldquo;{study.name}&rdquo; and its goals and notes go from this browser.</p>
          <div className="paste-actions">
            <button type="button" onClick={() => setDeleting(false)}>
              Cancel
            </button>
            <button type="button" className="primary" onClick={study.onDelete}>
              Delete
            </button>
          </div>
        </Dialog>
      )}
    </header>
  )
}

/** The Study's name; a click (or File ▸ Rename) edits it in place. Enter or leaving the
 *  field saves, Escape cancels; an empty name keeps the old one. */
function StudyName({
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
  const [text, setText] = useState(name)
  const button = useRef<HTMLButtonElement>(null)
  const input = useRef<HTMLInputElement>(null)
  // Set once the edit ends, so the blur as the field goes doesn't save again.
  const done = useRef(false)
  useEffect(() => {
    if (!editing) return
    done.current = false
    input.current?.focus()
    input.current?.select()
  }, [editing])
  const finish = (save: boolean) => {
    if (done.current) return
    done.current = true
    const trimmed = text.trim()
    if (save && trimmed && trimmed !== name) onRename(trimmed)
    onEdit(false)
    // Back on the name, as after any popup closes.
    setTimeout(() => button.current?.focus())
  }
  if (editing)
    return (
      <input
        ref={input}
        className="study-title"
        aria-label="Study name"
        value={text}
        onChange={(e) => setText(e.target.value)}
        onBlur={() => finish(true)}
        onKeyDown={(e) => {
          if (e.key === 'Enter') finish(true)
          else if (e.key === 'Escape') {
            e.preventDefault()
            finish(false)
          }
        }}
      />
    )
  return (
    <button
      ref={button}
      type="button"
      className="study-title"
      title="Rename"
      onClick={() => {
        setText(name)
        onEdit(true)
      }}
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

/** A menu button and its menu (WAI-ARIA menu button): Enter, Space or the arrows open it on
 *  the first (Up: last) item; the arrows, Home and End move; Enter picks; Escape closes it
 *  back to its button; Tab or a click elsewhere closes it. */
function Menu({ label, items }: { label: string; items: MenuItem[] }) {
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
        className="menu-button"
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
          {items.map((item) => (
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
          ))}
        </ul>
      )}
    </div>
  )
}

/** The ☰ at the bar's right end: the site's nav and the theme picker. Escape or a click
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
        className="menu-button"
        aria-label="Site menu"
        aria-expanded={open}
        aria-controls={open ? id : undefined}
        onClick={() => setOpen((o) => !o)}
      >
        ☰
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
          <ThemeSelect />
        </div>
      )}
    </div>
  )
}
