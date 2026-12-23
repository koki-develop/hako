import { useEffect, useRef, useState } from "react";

import { type Clips, readClip, type WholeClip } from "../backend";
import { type Listed, selectedClip } from "./clips";

// The whole of a clip, once it is read, or null when it is not there any more.
type Read = { id: number; clip: WholeClip | null };

// What the page has of the history before it turns to it: the list, and the whole
// of the latest. The history can have changed since, when there were more `changes` of
// it than before these were asked for. The page was asked to turn at `turnedAt`.
export type First = {
  clips: Clips;
  read: Read | undefined;
  changes: number;
  turnedAt: number;
};

// The whole of the selected clip, with what the text finds in it marked. It is read
// again when the history changes, as an image can have its picture then.
export function useWhole(listed: Listed, first: First): WholeClip | undefined {
  const [read, setRead] = useState(first.read);
  const { query, answer } = listed;
  const id = selectedClip(listed)?.id;
  // The answer that the page came with the latest of.
  const cameWith = useRef(first.read && first.clips);

  useEffect(() => {
    if (id === undefined) return;
    if (cameWith.current === answer && id === first.read?.id) return;
    cameWith.current = undefined;
    let left = false;
    void readClip(id, query).then((clip) => {
      if (!left) setRead({ id, clip });
    });
    return () => {
      left = true;
    };
  }, [id, query, answer, first]);

  // The one read before is not shown for the one selected now.
  return read?.id === id ? (read?.clip ?? undefined) : undefined;
}
