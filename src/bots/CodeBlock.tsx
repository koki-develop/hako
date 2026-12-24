import { useEffect, useState } from "react";

import { copyCode } from "./backend";
import { CopyMark, DoneMark } from "./marks";

// How long the button says that it copied, in milliseconds.
const SAID = 2000;

export function CodeBlock({ text }: { text: string }) {
  // Counts up with each time, so that another press says it for as long again.
  const [copied, setCopied] = useState(0);
  useEffect(() => {
    if (copied === 0) return;
    const timer = setTimeout(() => setCopied(0), SAID);
    return () => clearTimeout(timer);
  }, [copied]);

  return (
    <figure className="code">
      <pre>
        <code>{text}</code>
      </pre>
      <button
        type="button"
        className="copy"
        data-copied={copied > 0}
        aria-label="コードをコピー"
        onClick={async () => {
          if (await copyCode(text)) setCopied((copied) => copied + 1);
        }}
      >
        {copied > 0 ? <DoneMark /> : <CopyMark />}
      </button>
      <span className="heard" role="status">
        {copied > 0 && "コピーしました"}
      </span>
    </figure>
  );
}
