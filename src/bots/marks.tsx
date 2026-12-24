// The small pictures of the window.

const BOTS = [
  { color: "#f5a400", path: "M5 5h7a7 7 0 0 1 7 7v7h-7a7 7 0 0 1-7-7z" },
  { color: "#3f74f0", path: "M4.5 11.5a7.5 7.5 0 0 1 15 0zM4.5 20a7.5 7.5 0 0 1 15 0z" },
  {
    color: "#1f9d6b",
    path: "M12 3.5a8.5 8.5 0 1 0 0 17 8.5 8.5 0 0 0 0-17zm0 5a3.5 3.5 0 1 1 0 7 3.5 3.5 0 0 1 0-7z",
  },
  { color: "#e878a0", path: "M4 19.5 11.5 4.5v15zM12.5 19.5 20 4.5v15z" },
  { color: "#e8590c", path: "M12 4a8 8 0 0 1 8 8h-8v8a8 8 0 0 1 0-16z" },
  { color: "#0c98b4", path: "M4.5 4.5h7v7h-7zM12.500 12.500h7v7h-7z" },
];

// The mark of a Bot, by its number.
export function BotMark({ mark, small }: { mark: number; small?: boolean }) {
  const { color, path } = BOTS[mark % BOTS.length];
  return (
    <span className="bot-mark" data-small={small} style={{ background: color }} aria-hidden="true">
      <svg viewBox="0 0 24 24">
        <path fillRule="evenodd" d={path} />
      </svg>
    </span>
  );
}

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

export function RestMark({ label }: { label: string }) {
  return (
    <svg className="rest" viewBox="0 0 12 12" role="img" aria-label={label}>
      <path d="M4 2.500v7M8 2.500v7" strokeWidth="1.8" />
    </svg>
  );
}

export function SendMark() {
  return (
    <svg viewBox="0 0 16 16" aria-hidden="true">
      <path d="M8 13V3.5M3.8 7.5 8 3.3l4.2 4.2" strokeWidth="2" />
    </svg>
  );
}

export function StopMark() {
  return (
    <svg viewBox="0 0 16 16" aria-hidden="true">
      <rect x="3.2" y="3.2" width="9.6" height="9.6" rx="2" fill="currentColor" stroke="none" />
    </svg>
  );
}

// `corner-left-down` of Lucide.
export function BackMark() {
  return (
    <svg viewBox="0 0 24 24" aria-hidden="true">
      <path d="m14 15-5 5-5-5M20 4h-7a4 4 0 0 0-4 4v12" strokeWidth="2.1" />
    </svg>
  );
}

export function PlusMark() {
  return (
    <svg viewBox="0 0 16 16" aria-hidden="true">
      <path d="M8 3v10M3 8h10" strokeWidth="1.8" />
    </svg>
  );
}

export function CrossMark() {
  return (
    <svg viewBox="0 0 16 16" aria-hidden="true">
      <path d="m4 4 8 8M12 4l-8 8" strokeWidth="1.5" />
    </svg>
  );
}

export function AddMark() {
  return (
    <svg viewBox="0 0 16 16" aria-hidden="true">
      <path d="M8 3v10M3 8h10" strokeWidth="1.5" />
    </svg>
  );
}

export function FoldMark() {
  return (
    <svg viewBox="0 0 10 10" aria-hidden="true">
      <path d="m2.4 3.8 2.6 2.6 2.6-2.6" strokeWidth="1.5" />
    </svg>
  );
}

export function CopyMark() {
  return (
    <svg viewBox="0 0 16 16" aria-hidden="true">
      <g strokeWidth="1.4">
        <rect x="5.6" y="5.6" width="7.9" height="7.9" rx="1.8" />
        <path d="M3.6 10.4A1.6 1.6 0 0 1 2.5 8.900V4.100a1.600 1.600 0 0 1 1.600-1.600h4.800a1.600 1.600 0 0 1 1.500 1.100" />
      </g>
    </svg>
  );
}

export function DoneMark() {
  return (
    <svg viewBox="0 0 12 12" aria-hidden="true">
      <path d="m2.200 6.400 2.600 2.600 5-5.800" strokeWidth="1.6" />
    </svg>
  );
}

export function AlertMark() {
  return (
    <svg viewBox="0 0 16 16" aria-hidden="true">
      <g strokeWidth="1.4">
        <circle cx="8" cy="8" r="6.3" />
        <path d="M8 4.9v3.7M8 11v.1" />
      </g>
    </svg>
  );
}

export function Chevron() {
  return (
    <svg viewBox="0 0 10 10" aria-hidden="true">
      <path d="m2.4 3.8 2.6 2.6 2.6-2.6" strokeWidth="1.5" />
    </svg>
  );
}

export function FileMark() {
  return (
    <svg viewBox="0 0 16 16" aria-hidden="true">
      <path
        strokeWidth="1.3"
        d="M9.2 1.9H4.7a1.3 1.3 0 0 0-1.3 1.3v9.6a1.3 1.3 0 0 0 1.3 1.3h6.6a1.3 1.3 0 0 0 1.3-1.3V5.3zM9.2 1.9v3.4h3.4"
      />
    </svg>
  );
}

export function FolderMark() {
  return (
    <svg viewBox="0 0 16 16" aria-hidden="true">
      <path
        strokeWidth="1.3"
        d="M1.9 4.3a1.2 1.2 0 0 1 1.2-1.2H6l1.5 1.7h5.4a1.2 1.2 0 0 1 1.2 1.2v5.8a1.2 1.2 0 0 1-1.2 1.2H3.1a1.2 1.2 0 0 1-1.2-1.2z"
      />
    </svg>
  );
}
