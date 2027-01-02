import { type MouseEvent, type Ref, useEffect, useState } from "react";

import { PushButton } from "./buttons";
import { DoneMark } from "./DoneMark";

import "./copy.css";

// How long the button says that it copied, in milliseconds.
const SAID = 2000;

type CopyButtonProps = {
  ref?: Ref<HTMLButtonElement>;
  label: string;
  // Answers with whether it is copied.
  copy: () => Promise<boolean>;
  // There is nothing to copy yet.
  isDisabled?: boolean;
  onMouseDown?: (event: MouseEvent) => void;
};

export function CopyButton({ ref, label, copy, isDisabled, onMouseDown }: CopyButtonProps) {
  // Counts up with each time, so that another press says it for as long again.
  const [copied, setCopied] = useState(0);
  useEffect(() => {
    if (copied === 0) return;
    const timer = setTimeout(() => setCopied(0), SAID);
    return () => clearTimeout(timer);
  }, [copied]);

  return (
    <>
      <PushButton
        ref={ref}
        className="copy"
        data-copied={copied > 0}
        aria-label={label}
        aria-disabled={isDisabled || undefined}
        onMouseDown={onMouseDown}
        onClick={async () => {
          if (!isDisabled && (await copy())) setCopied((copied) => copied + 1);
        }}
      >
        {copied > 0 ? <DoneMark /> : <CopyMark />}
      </PushButton>
      <span className="heard" role="status">
        {copied > 0 && "コピーしました"}
      </span>
    </>
  );
}

function CopyMark() {
  return (
    <svg viewBox="0 0 16 16" aria-hidden="true">
      <g strokeWidth="1.4">
        <rect x="5.6" y="5.6" width="7.9" height="7.9" rx="1.8" />
        <path d="M3.6 10.4A1.6 1.6 0 0 1 2.5 8.900V4.100a1.600 1.600 0 0 1 1.600-1.600h4.800a1.600 1.600 0 0 1 1.500 1.100" />
      </g>
    </svg>
  );
}
