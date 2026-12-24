/** Right or wrong, as a check or a cross: never by colour alone. */
export default function Mark({ right }: { right: boolean }) {
  return (
    <svg
      className={right ? 'drill-mark right' : 'drill-mark wrong'}
      viewBox="0 0 16 16"
      role="img"
      aria-label={right ? 'Right' : 'Wrong'}
    >
      <path d={right ? 'M3 8.5l3.5 3.5L13 4.5' : 'M4 4l8 8M12 4l-8 8'} />
    </svg>
  )
}
