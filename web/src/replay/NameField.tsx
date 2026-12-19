// The one field a Replay's name is edited in, on the menu bar and on a Your Replays row
// (docs/ux-guidelines.md, "A name edits the same way wherever it is edited"): focused and
// selected when it opens; Enter or leaving the field saves, Escape cancels; spaces at either
// end are trimmed, and an empty name keeps the old one.
import { useLayoutEffect, useRef, useState } from 'react'

export default function NameField({
  name,
  className,
  onRename,
  onDone,
}: {
  name: string
  className?: string
  /** Called only with a new, non-empty, trimmed name. */
  onRename(name: string): void
  /** The edit ended, saved or not. */
  onDone(): void
}) {
  const [text, setText] = useState(name)
  const input = useRef<HTMLInputElement>(null)
  // Set once the edit ends, so the blur as the field goes doesn't save again.
  const done = useRef(false)
  // Before the page shows, so a key typed at once lands in the field.
  useLayoutEffect(() => {
    input.current?.focus()
    input.current?.select()
  }, [])
  const finish = (save: boolean) => {
    if (done.current) return
    done.current = true
    const trimmed = text.trim()
    if (save && trimmed && trimmed !== name) onRename(trimmed)
    onDone()
  }
  return (
    <input
      ref={input}
      className={className}
      aria-label="Replay name"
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
}
