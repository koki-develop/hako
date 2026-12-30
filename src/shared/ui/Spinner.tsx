import "./spinner.css";

// Turns while something goes on.
export function Spinner({ label }: { label?: string }) {
  return (
    <svg
      className="spinner"
      viewBox="0 0 12 12"
      role={label && "img"}
      aria-label={label}
      aria-hidden={!label}
    >
      <circle cx="6" cy="6" r="4.6" />
      <path d="M6 1.4A4.6 4.6 0 0 1 10.6 6" />
    </svg>
  );
}
