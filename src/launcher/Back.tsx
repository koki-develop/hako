import "./back.css";

type Props = {
  // Whether assistive technology is told of it.
  visible: boolean;
  onClick: () => void;
};

// The button before the input of a screen the user chose in the items, which goes back to
// them. Escape does the same, which the screen sees to.
export function Back({ visible, onClick }: Props) {
  return (
    <button
      type="button"
      className="back"
      tabIndex={-1}
      aria-label="戻る"
      aria-hidden={!visible}
      onClick={onClick}
    >
      <svg viewBox="0 0 28 28" aria-hidden="true">
        <path d="M16.9 7.6 10.6 14l6.3 6.4" />
      </svg>
    </button>
  );
}
