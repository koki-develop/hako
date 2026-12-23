import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";

import { isOption, probe } from "./probe";
import { LIST_SIZES } from "./sizes";

// PROBE, not for merge.
const TEXT = "見つかりません";

export function NothingFound({ shown, query }: { shown: boolean; query: string }) {
  const [said, setSaid] = useState("");
  useEffect(() => {
    if (!shown) return;
    const { way } = probe;
    const timer = setTimeout(
      () => {
        if (way >= 5) void invoke("probe_say", { how: way });
        else setSaid(query);
      },
      way === 0 || way === 5 ? 0 : 1400,
    );
    return () => {
      clearTimeout(timer);
      setSaid("");
    };
  }, [shown, query]);

  const { way } = probe;
  const says = shown && said !== "";
  return (
    <>
      {shown &&
        (isOption() ? (
          <div id="hits" role="listbox" aria-label="候補">
            <div
              id="nothing"
              className="nothing-found"
              style={LIST_SIZES}
              role="option"
              aria-selected={way === 4}
              aria-disabled="true"
            >
              {TEXT}
            </div>
          </div>
        ) : (
          <p className="nothing-found" style={LIST_SIZES} aria-hidden="true">
            {TEXT}
          </p>
        ))}
      <div className="probe-said">
        <div role="status">{says && way < 2 && TEXT}</div>
        <div aria-live="assertive">{says && way === 2 && TEXT}</div>
      </div>
    </>
  );
}
