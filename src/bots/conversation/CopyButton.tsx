import { useEffect, useState } from "react";

import { PushButton } from "../../shared/ui/buttons";
import { DoneMark } from "../../shared/ui/DoneMark";
import { copyText } from "../backend";
import { CopyMark } from "../marks/marks";

// How long the button says that it copied, in milliseconds.
const SAID = 2000;

export function CopyButton({ text, label }: { text: string; label: string }) {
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
        className="copy"
        data-copied={copied > 0}
        aria-label={label}
        onClick={async () => {
          if (await copyText(text)) setCopied((copied) => copied + 1);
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
