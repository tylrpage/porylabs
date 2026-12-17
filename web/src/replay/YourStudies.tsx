// Your Studies, crude for now (docs/replay-viewer.md, "Getting in and out (M6.3)"): every
// Saved Study, most recently opened first, with New above the rows.
import { lazy, Suspense, useEffect, useState } from 'react'
import { Link } from 'react-router'
import { deleteStudy, listStudies, saveStudy, type SavedStudy } from './studies.ts'

// Split off, so the home page downloads the solver only when New opens.
const NewDialog = lazy(() => import('./NewDialog.tsx'))

/** Where an import at its questions is: "at the intro" or "question 4 of 9". */
function importWhere(saved: SavedStudy): string | null {
  const { session, progress } = saved
  if (session.kind !== 'import' || session.stage === 'done') return null
  if (!progress) return 'Importing'
  return progress.question === 0
    ? 'Importing, at the intro'
    : `Importing, question ${progress.question} of ${progress.of}`
}

const when = (ms: number) =>
  new Date(ms).toLocaleString(undefined, {
    month: 'short',
    day: 'numeric',
    hour: 'numeric',
    minute: '2-digit',
  })

export default function YourStudies() {
  const [newOpen, setNewOpen] = useState(false)
  const [list, setList] = useState<SavedStudy[] | null>(null)
  const [deleting, setDeleting] = useState<string | null>(null)
  const [renaming, setRenaming] = useState<{ id: string; name: string } | null>(null)
  useEffect(() => {
    let live = true
    void listStudies().then((l) => live && setList(l))
    return () => {
      live = false
    }
  }, [])
  const remove = (id: string) => {
    setDeleting(null)
    setList((l) => l && l.filter((s) => s.id !== id))
    void deleteStudy(id)
  }
  const rename = (saved: SavedStudy, name: string) => {
    setRenaming(null)
    const trimmed = name.trim()
    if (!trimmed || trimmed === saved.name) return
    const renamed = { ...saved, name: trimmed }
    setList((l) => l && l.map((s) => (s.id === saved.id ? renamed : s)))
    void saveStudy(renamed)
  }
  return (
    <section className="your-studies" aria-label="Your Studies">
      <div className="your-studies-bar">
        <button
          type="button"
          className={list?.length === 0 ? 'primary' : undefined}
          onClick={() => setNewOpen(true)}
        >
          New
        </button>
      </div>
      {newOpen && (
        <Suspense fallback={null}>
          <NewDialog onClose={() => setNewOpen(false)} />
        </Suspense>
      )}
      <p className="muted small">Kept in this browser only. Export a Study to keep a copy.</p>
      {list === null ? (
        <p className="muted">Loading…</p>
      ) : list.length === 0 ? (
        <p className="muted">No Studies yet.</p>
      ) : (
        <ul className="study-rows">
          {list.map((s) => {
            const importing = importWhere(s)
            return (
              <li key={s.id} className="study-row" aria-label={s.name}>
                {renaming?.id === s.id ? (
                  <form
                    className="study-rename"
                    onSubmit={(e) => {
                      e.preventDefault()
                      rename(s, renaming.name)
                    }}
                  >
                    <input
                      aria-label="Name"
                      value={renaming.name}
                      // oxlint-disable-next-line jsx-a11y/no-autofocus -- the field Rename opens
                      autoFocus
                      onChange={(e) => setRenaming({ id: s.id, name: e.target.value })}
                      onKeyDown={(e) => e.key === 'Escape' && setRenaming(null)}
                    />
                    <button type="submit">Save</button>
                    <button type="button" onClick={() => setRenaming(null)}>
                      Cancel
                    </button>
                  </form>
                ) : (
                  <Link to={`/replay/${s.id}`} className="study-name">
                    {s.name}
                  </Link>
                )}
                {importing && <span className="study-importing">{importing}</span>}
                <span className="muted small">Opened {when(s.opened)}</span>
                {renaming?.id === s.id ? null : deleting === s.id ? (
                  <fieldset className="study-delete">
                    <legend>Delete this Study?</legend>
                    <button type="button" onClick={() => setDeleting(null)}>
                      Cancel
                    </button>
                    <button type="button" onClick={() => remove(s.id)}>
                      Delete
                    </button>
                  </fieldset>
                ) : (
                  <>
                    <button
                      type="button"
                      onClick={() => {
                        setDeleting(null)
                        setRenaming({ id: s.id, name: s.name })
                      }}
                    >
                      Rename
                    </button>
                    <button type="button" onClick={() => setDeleting(s.id)}>
                      Delete
                    </button>
                  </>
                )}
              </li>
            )
          })}
        </ul>
      )}
    </section>
  )
}
