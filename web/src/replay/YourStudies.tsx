// Your Studies (docs/replay-viewer.md, "Getting in and out (M6.3)"): every Saved Study, most
// recently opened first, each a cut tile that opens it, with New and Open a file above them.
// A Study file dropped on the list opens too.
import { Fragment, lazy, Suspense, useEffect, useRef, useState, type DragEvent } from 'react'
import { Link, useNavigate } from 'react-router'
import {
  deleteStudy,
  listStudies,
  newSavedStudy,
  plainName,
  saveNewStudy,
  saveStudy,
  type SavedStudy,
} from './studies.ts'
import NameField from './NameField.tsx'
import CardFace, { CardBack } from './CardFace.tsx'
import { useCardDb } from '../cards/useCardDb.ts'
import type { CardDb } from '../cards/db.ts'
import { readStudyFile } from './studyFile.ts'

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

/** Opens Study files: one opens as a new Saved Study at its own address (unsaved when the
 *  storage refuses it); several are each saved as a new Saved Study and the list stays,
 *  showing them. A file that can't be read is named with why; the others still open. */
function useOpenFiles(onSaved: (saved: SavedStudy[]) => void) {
  const navigate = useNavigate()
  const [problem, setProblem] = useState<string | null>(null)
  const open = async (files: File[]) => {
    setProblem(null)
    const problems: string[] = []
    const read: SavedStudy[] = []
    for (const file of files) {
      const opened = readStudyFile(await file.text())
      if ('error' in opened) problems.push(`Couldn’t open ${file.name}. ${opened.error}`)
      // A bare game record has no name of its own.
      else read.push(newSavedStudy(opened.session, opened.name ?? plainName(new Date())))
    }
    if (problems.length > 0) setProblem(problems.join(' '))
    if (files.length === 1 && read.length === 1) {
      await saveNewStudy(read[0])
      return void navigate(`/replay/${read[0].id}`)
    }
    // Several: each saved, none opened. One the storage refuses isn't kept anywhere.
    const saved: SavedStudy[] = []
    for (const study of read) {
      const result = await saveStudy(study)
      if (result === 'saved') saved.push(study)
      else problems.push(`Couldn’t save ${study.name}: ${NOT_KEPT[result]}`)
    }
    if (problems.length > 0) setProblem(problems.join(' '))
    onSaved(saved)
  }
  return { open, problem }
}

const NOT_KEPT = {
  full: 'this browser’s storage for porytools is full. Delete a Study you don’t need.',
  unavailable:
    'this browser isn’t keeping data for porytools (a private window, or site data blocked).',
}

/** Each side's main Pokémon, yours then the opponent's, in its seat's colour; a card back
 *  where it isn't known, and until the card data loads. Only a look: the name says it. */
function Pictures({ saved, db }: { saved: SavedStudy; db: CardDb | null }) {
  const sides = [
    ['side-a', saved.pictures?.yours ?? null],
    ['side-b', saved.pictures?.theirs ?? null],
  ] as const
  return (
    <span className="study-pictures" aria-hidden="true">
      {sides.map(([side, print], i) => (
        <Fragment key={side}>
          {i > 0 && <span className="study-vs">vs</span>}
          <span className={side}>{db ? <CardFace db={db} print={print} /> : <CardBack />}</span>
        </Fragment>
      ))}
    </span>
  )
}

const hasFiles = (e: DragEvent) => e.dataTransfer.types.includes('Files')

export default function YourStudies() {
  const cards = useCardDb()
  const db = cards.status === 'ready' ? cards.db : null
  const [newOpen, setNewOpen] = useState(false)
  const [list, setList] = useState<SavedStudy[] | null>(null)
  // Several files opened at once: listed first, most recent first.
  const file = useOpenFiles((saved) => setList((l) => [...saved.toReversed(), ...(l ?? [])]))
  const picker = useRef<HTMLInputElement>(null)
  const [dropping, setDropping] = useState(false)
  const [deleting, setDeleting] = useState<string | null>(null)
  // The row whose name is in its field, and the last row renamed (focus goes back to its
  // Rename when the field closes).
  const [renaming, setRenaming] = useState<string | null>(null)
  const [renamed, setRenamed] = useState<string | null>(null)
  const renameButton = useRef<HTMLButtonElement>(null)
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
    const next = { ...saved, name }
    setList((l) => l && l.map((s) => (s.id === saved.id ? next : s)))
    void saveStudy(next)
  }
  return (
    // oxlint-disable-next-line jsx-a11y/no-noninteractive-element-interactions -- a dropped file is a shortcut for Open a file
    <section
      className={dropping ? 'your-studies dropping' : 'your-studies'}
      aria-label="Your Studies"
      onDragOver={(e) => {
        if (!hasFiles(e)) return
        e.preventDefault()
        e.dataTransfer.dropEffect = 'copy'
        setDropping(true)
      }}
      onDragLeave={(e) => {
        if (!e.currentTarget.contains(e.relatedTarget as Node | null)) setDropping(false)
      }}
      onDrop={(e) => {
        if (!hasFiles(e)) return
        e.preventDefault()
        setDropping(false)
        const dropped = [...e.dataTransfer.files]
        if (dropped.length > 0) void file.open(dropped)
      }}
    >
      <div className="your-studies-bar">
        <button
          type="button"
          className={list?.length === 0 ? 'primary' : undefined}
          onClick={() => setNewOpen(true)}
        >
          New
        </button>
        <button type="button" onClick={() => picker.current?.click()}>
          Open a file
        </button>
        <input
          ref={picker}
          type="file"
          accept=".json,application/json"
          aria-label="Study file"
          multiple
          hidden
          onChange={(e) => {
            const picked = [...(e.target.files ?? [])]
            e.target.value = ''
            if (picked.length > 0) void file.open(picked)
          }}
        />
      </div>
      {file.problem && (
        <p className="problem error" role="alert">
          {file.problem}
        </p>
      )}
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
              <li key={s.id} className="study-row cut" aria-label={s.name}>
                <Pictures saved={s} db={db} />
                <div className="study-main">
                  {renaming === s.id ? (
                    <NameField
                      name={s.name}
                      className="study-rename"
                      onRename={(name) => rename(s, name)}
                      onDone={() => {
                        setRenaming(null)
                        // Back on the row's Rename, as after any popup closes.
                        setTimeout(() => renameButton.current?.focus())
                      }}
                    />
                  ) : (
                    <span className="study-title">
                      <Link to={`/replay/${s.id}`} className="study-name" title={s.name}>
                        {s.name}
                      </Link>
                      {importing && <span className="study-importing">{importing}</span>}
                    </span>
                  )}
                  <span className="muted small">Opened {when(s.opened)}</span>
                </div>
                {renaming === s.id ? null : deleting === s.id ? (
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
                      ref={renamed === s.id ? renameButton : undefined}
                      onClick={() => {
                        setDeleting(null)
                        setRenaming(s.id)
                        setRenamed(s.id)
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
