import { usedBy, usedByInWords } from "./actions";
import type { InUse } from "./backend";
import { Spoken } from "./Spoken";

import "./used-by.css";

// Says in one line why the keys that were pressed did not become the hotkey.
export function UsedBy({ inUse }: { inUse: InUse }) {
  const [before, by, after] = usedBy(inUse);
  return (
    <Spoken className="used-by" words={usedByInWords(inUse)}>
      <span>{before}</span>
      <span className={inUse.app === null ? undefined : "used-by-name"}>{by}</span>
      <span>{after}</span>
    </Spoken>
  );
}
