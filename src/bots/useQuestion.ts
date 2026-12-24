import { useCallback, useEffect, useRef, useState } from "react";

import { NEW } from "./asks";
import type { Question } from "./backend";
import type { Talk } from "./talk";

// How long the user stops writing before a question shows, in milliseconds. One that came
// in between could be answered with what was meant for something else.
const STOPPED = 1000;

type Asked = {
  // Whether the Bot waits for an answer, also before the question shows.
  asks: boolean;
  question: Question | null;
  // Whether what the user sends now is meant for it.
  isMeant: () => boolean;
  // The user wrote, and this is what there is now.
  onWrite: (text: string) => void;
};

// The question that the open Bot waits for an answer to.
export function useQuestion(talk: Talk | null): Asked {
  const asked = talk?.state.type === "asks" ? talk.state.value : null;
  const [shown, setShown] = useState("");
  const [written, setWritten] = useState(0);
  const last = useRef(-Infinity);

  const id = asked?.id;
  useEffect(() => {
    if (id === undefined) return;
    const left = last.current + STOPPED - performance.now();
    if (left <= 0) {
      setShown(id);
      return;
    }
    const timer = setTimeout(() => setShown(id), left);
    return () => clearTimeout(timer);
  }, [id, written]);

  const question = id === shown ? asked : null;
  const since = useRef(Infinity);
  const isThere = question !== null;
  useEffect(() => {
    since.current = isThere ? performance.now() : Infinity;
  }, [isThere, id]);
  const isMeant = useCallback(() => performance.now() - since.current >= NEW, []);

  const onWrite = useCallback((text: string) => {
    // It also empties itself, once what was in it is sent.
    if (text === "") return;
    last.current = performance.now();
    setWritten((written) => written + 1);
  }, []);

  return { asks: asked !== null, question, isMeant, onWrite };
}
