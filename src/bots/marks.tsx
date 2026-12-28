// The small pictures of the window.

import type { Ref } from "react";

import { BOT_MARKS } from "./botMarks";

type BotMarkProps = { mark: number; small?: boolean; ref?: Ref<SVGSVGElement> };

// The mark of a Bot, by its number. One from before there were this many has a mark too.
export function BotMark({ mark, small, ref }: BotMarkProps) {
  const { kind, shapes } = BOT_MARKS[mark % BOT_MARKS.length];
  return (
    <svg
      ref={ref}
      className="bot-mark"
      data-kind={kind}
      data-small={small}
      viewBox="0 0 96 96"
      aria-hidden="true"
    >
      {shapes}
    </svg>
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

// Waits for an answer: someone speaks to the user, from the name on its left.
export function AskMark({ label }: { label: string }) {
  return (
    <svg className="asks" viewBox="0 0 18 18" role="img" aria-label={label}>
      <path
        className="bubble"
        d="M5.600 1h6.800A4.600 4.600 0 0 1 17 5.600v4.300a4.600 4.600 0 0 1-4.600 4.600H8.300L4.900 17.200a.7.7 0 0 1-1.150-.55V14.100A4.600 4.600 0 0 1 1 9.900V5.600A4.600 4.600 0 0 1 5.600 1z"
      />
      <path
        d="M7.050 5.900A2 2 0 1 1 9.900 7.700c-.65.35-.9.700-.9 1.300M9 11.500v.1"
        strokeWidth="1.8"
      />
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

export function DownMark() {
  return (
    <svg viewBox="0 0 16 16" aria-hidden="true">
      <path d="M8 3v9.5M3.8 8.5 8 12.7l4.2-4.2" strokeWidth="2" />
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

// `settings` of Lucide.
export function GearMark() {
  return (
    <svg viewBox="0 0 24 24" aria-hidden="true">
      <g strokeWidth="1.9">
        <path d="M9.671 4.136a2.34 2.34 0 0 1 4.659 0 2.34 2.34 0 0 0 3.319 1.915 2.34 2.34 0 0 1 2.33 4.033 2.34 2.34 0 0 0 0 3.831 2.34 2.34 0 0 1-2.33 4.033 2.34 2.34 0 0 0-3.319 1.915 2.34 2.34 0 0 1-4.659 0 2.34 2.34 0 0 0-3.32-1.915 2.34 2.34 0 0 1-2.33-4.033 2.34 2.34 0 0 0 0-3.831A2.34 2.34 0 0 1 6.35 6.051a2.34 2.34 0 0 0 3.319-1.915" />
        <circle cx="12" cy="12" r="3" />
      </g>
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
