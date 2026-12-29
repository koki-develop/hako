import { useCallback, useEffect, useRef, useState } from "react";

import type { Question } from "../backend";
import type { Talk } from "../conversation/talk";
import { NEW } from "./asks";

// How long the user stops writing before a question shows, in milliseconds. One that came
// in between could be answered with what was meant for something else.
const STOPPED = 1000;

type Asked = {
  // Whether the Bot waits for an answer, also before the question shows.
  asks: boolean;
  question: Question | null;
  // Whether what the user sends now is meant for it.
  isMeant: () => boolean;
  // Whether the user is to say what is to be different in it, which is a plan.
  isRevised: boolean;
  onRevise: (id: string) => void;
  // The user wrote.
  onWrite: () => void;
};

// The question that the open Bot waits for an answer to.
export function useQuestion(talk: Talk | null): Asked {
  const asked = talk?.state.type === "asks" ? talk.state.value : null;
  const [shown, setShown] = useState("");
  const [written, setWritten] = useState(0);
  const [revised, setRevised] = useState("");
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

  // One that the user said something is to be different in was read already, maybe in the
  // conversation of the Bot whose worker asks.
  const isRevised = id !== undefined && id === revised;
  const question = isRevised || id === shown ? asked : null;
  const since = useRef(Infinity);
  const isThere = question !== null;
  useEffect(() => {
    if (isThere) since.current = isRevised ? -Infinity : performance.now();
    else since.current = Infinity;
  }, [isThere, isRevised, id]);
  const isMeant = useCallback(() => performance.now() - since.current >= NEW, []);

  const onWrite = useCallback(() => {
    last.current = performance.now();
    setWritten((written) => written + 1);
  }, []);

  return { asks: asked !== null, question, isMeant, isRevised, onRevise: setRevised, onWrite };
}
