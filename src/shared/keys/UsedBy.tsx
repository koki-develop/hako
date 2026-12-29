import type { InUse } from "../page/backend";
import { usedBy, usedByInWords } from "./actions";
import { Spoken } from "./Spoken";

import "./used-by.css";

// Says why the keys that were pressed did not become the hotkey, in one line where it has room.
export function UsedBy({ inUse }: { inUse: InUse }) {
  const [before, by, after] = usedBy(inUse);
  return (
    <Spoken className="used-by" words={usedByInWords(inUse)}>
      <span>{before}</span>
      <span className="used-by-what">
        <span className="used-by-name">{by}</span>
        <span>{after}</span>
      </span>
    </Spoken>
  );
}
