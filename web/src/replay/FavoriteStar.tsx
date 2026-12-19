// The star left of a Your Replays tile's pictures, and left of the Replay's name on the menu
// bar: pressed, the Replay is a favorite, listed before the rest.
export default function FavoriteStar({
  favorite,
  onChange,
}: {
  favorite: boolean
  onChange(favorite: boolean): void
}) {
  return (
    <button
      type="button"
      className={favorite ? 'favorite-star on' : 'favorite-star'}
      aria-label="Favorite"
      aria-pressed={favorite}
      title={favorite ? 'Favorite (click to unstar)' : 'Make a favorite'}
      onClick={() => onChange(!favorite)}
    >
      {/* One shape for every state, so it never changes size; only its fill does. */}
      <svg viewBox="0 0 24 24" aria-hidden="true">
        <path d="M12 2.5l2.94 5.96 6.58.96-4.76 4.64 1.12 6.55L12 17.52l-5.88 3.09 1.12-6.55L2.48 9.42l6.58-.96z" />
      </svg>
    </button>
  )
}
