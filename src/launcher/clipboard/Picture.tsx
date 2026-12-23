import { type CSSProperties, useState } from "react";

type Props = { address: string | null; className: string; style?: CSSProperties };

// An image that was copied, in a frame that has its size from the start. The frame
// has a mark while there is no picture for it, which is so until one is made, and
// for good when none can be.
export function Picture({ address, className, style }: Props) {
  const [failed, setFailed] = useState<string>();
  const isThere = address !== null && address !== failed;
  return (
    <span
      className={isThere ? className : `${className} without-picture`}
      style={style}
      role="img"
      aria-label="画像"
    >
      {isThere ? (
        <img
          src={address}
          alt=""
          draggable={false}
          decoding="sync"
          onError={() => setFailed(address)}
        />
      ) : (
        <svg viewBox="0 0 24 24" aria-hidden="true">
          <rect x="3" y="4.5" width="18" height="15" rx="2.5" />
          <circle cx="8.3" cy="9.3" r="1.5" />
          <path d="M3.4 17l5-4.6 3.6 3.2 3.7-3.6 5 4.6" />
        </svg>
      )}
    </span>
  );
}
