import "./back.css";

// The button before the input of a screen the user chose in the items, which goes back to
// them. Escape does the same, which the screen sees to.
export function Back({ onClick }: { onClick: () => void }) {
  return (
    <button type="button" className="back" tabIndex={-1} aria-label="戻る" onClick={onClick}>
      <svg viewBox="0 0 28 28" aria-hidden="true">
        <path d="M16.9 7.6 10.6 14l6.3 6.4" />
      </svg>
    </button>
  );
}
