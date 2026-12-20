// Playback icons as inline SVG, not emoji or symbol characters: those draw differently per
// device (iOS turns some into colour emoji). They take the text colour and size, and the
// buttons' aria-label names them.

const paths = {
  prevTurn: 'M2.5 3h2v10h-2zM13.5 3v10L9 8zM9 3v10L4.5 8z',
  prev: 'M11 3v10L5 8z',
  next: 'M5 3v10l6-5z',
  // A page with two lines of text cut out (wound the other way, so they're holes), the top
  // one longer: every note's icon (the note bar, the log's Note button).
  note: 'M3 2h10v8.5L9.5 14H3zM9 14v-4h4zM5 4.8v1.3h6V4.8zM5 7.8v1.3h4.2V7.8z',
  goal: 'M3 2h1.5v12H3zM5 2.5h8l-2 3 2 3H5z',
  // A waving flag on a pole, unlike the goal's notched pennant: the menu bar's Report.
  report:
    'M3 1.5h1.5v13H3zM5.5 2.5c2-1 3.5 1 5.5 0c.8-.4 1.5-.5 2-.5v6.5c-.5 0-1.2.1-2 .5c-2 1-3.5-1-5.5 0z',
  // A small downward triangle: a menu bar menu's button (File, View), so it reads as a dropdown.
  caret: 'M4 6h8l-4 5z',
  // Three bars: the menu bar's site menu (the ☰).
  menu: 'M2 3.25h12v1.5H2zM2 7.25h12v1.5H2zM2 11.25h12v1.5H2z',
  nextTurn: 'M11.5 3h2v10h-2zM2.5 3v10L7 8zM7 3v10l4.5-5z',
  // A question mark: the dot here, the hook stroked (below). An import question's place.
  question: 'M6.8 13.2a1.2 1.2 0 1 0 2.4 0a1.2 1.2 0 1 0-2.4 0z',
  // A big disc with eight short rays (stroked, below), and a crescent: the theme toggle's light and dark.
  sun: 'M4.7 8a3.3 3.3 0 1 0 6.6 0a3.3 3.3 0 1 0-6.6 0z',
  moon: 'M9.5 2.2A6 6 0 1 0 13.6 10.2A5.3 5.3 0 0 1 9.5 2.2z',
}

/** Icons drawn partly as a stroke, over their filled path. */
const strokes: Partial<Record<keyof typeof paths, { d: string; width: number }>> = {
  question: { d: 'M5.2 5.6a2.8 2.8 0 1 1 3.9 2.6c-.7.3-1.1.9-1.1 1.6v.4', width: 2.2 },
  sun: {
    d: 'M13.5 8h.9M11.89 11.89l.64.64M8 13.5v.9M4.11 11.89l-.64.64M2.5 8h-.9M4.11 4.11l-.64-.64M8 2.5v-.9M11.89 4.11l.64-.64',
    width: 1.3,
  },
}

export type IconName = keyof typeof paths

/** Decorative unless given a `label`, which names it for screen readers. */
export default function Icon({ name, label }: { name: IconName; label?: string }) {
  return (
    <svg
      className="icon"
      viewBox="0 0 16 16"
      role={label ? 'img' : undefined}
      aria-label={label}
      aria-hidden={label ? undefined : true}
      focusable="false"
    >
      <path d={paths[name]} fill="currentColor" />
      {strokes[name] && (
        <path
          d={strokes[name].d}
          fill="none"
          stroke="currentColor"
          strokeWidth={strokes[name].width}
          strokeLinecap="round"
        />
      )}
    </svg>
  )
}
