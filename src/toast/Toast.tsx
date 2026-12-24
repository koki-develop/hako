import { useEffect } from "react";

import { toastReady } from "./backend";

// The notice that something was copied. Rust shows it and takes it away: the page only draws.
export function Toast() {
  useEffect(() => {
    void toastReady();
  }, []);

  return (
    <div className="toast">
      <svg viewBox="0 0 16 16" aria-hidden="true">
        <path d="M3 8.6L6.3 12L13 4.4" />
      </svg>
      コピーしました
    </div>
  );
}
