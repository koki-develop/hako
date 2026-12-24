import { useEffect, useLayoutEffect, useRef, useState } from "react";

import { Clipboard } from "../clipboard/Clipboard";
import { oncePictured, readFirst } from "../clipboard/first";
import type { First } from "../clipboard/useWhole";
import {
  closeOver,
  onOverClipsChanged,
  onOverClosed,
  onOverOpen,
  onOverShown,
  overOpened,
  overReady,
} from "./backend";

// The history as it was asked for, with the number of that time.
type Asked = { round: number; first: First };

// The clipboard history over the launcher, in a window of its own. Rust asks for it: the
// page reads what it shows first and says so, and Rust shows the window once that is
// drawn. What the user takes goes into the input of the launcher under it. Nothing of
// the history stays in the page once it closed.
export function Over() {
  const [asked, setAsked] = useState<Asked>();
  const [visible, setVisible] = useState(false);
  const rootRef = useRef<HTMLDivElement>(null);
  // The latest time asked for, or 0 once it closed. An earlier one that is read is dropped.
  const latest = useRef(0);
  // How often the history has changed. It is counted here, so that no change is missed
  // while it is read.
  const [changes, setChanges] = useState(0);
  const changed = useRef(0);

  useEffect(() => {
    async function open(round: number) {
      latest.current = round;
      const first = await readFirst(round, changed.current);
      if (latest.current === round) setAsked({ round, first });
    }

    let stopped = false;
    const listening = Promise.all([
      onOverOpen((round) => void open(round)),
      onOverShown(() => setVisible(true)),
      onOverClosed(() => {
        latest.current = 0;
        setVisible(false);
        setAsked(undefined);
      }),
      onOverClipsChanged(() => setChanges(++changed.current)),
    ]);
    void listening.then(() => {
      if (!stopped) void overReady();
    });
    return () => {
      stopped = true;
      void listening.then((stops) => stops.forEach((stop) => stop()));
    };
  }, []);

  // The page has the history now.
  const round = asked?.round;
  useLayoutEffect(() => {
    const root = rootRef.current;
    if (root && round !== undefined) oncePictured(root, () => void overOpened(round));
  }, [round]);

  return (
    <div ref={rootRef}>
      {asked && (
        <Clipboard
          key={asked.round}
          first={asked.first}
          changes={changes}
          visible={visible}
          onEscape={() => void closeOver()}
          into="launcher"
        />
      )}
    </div>
  );
}
