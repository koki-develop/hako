import { type RefObject, useEffect, useEffectEvent, useRef, useState } from "react";

import type { Part } from "../backend";
import type { Editor } from "./editor";
import type { Draft } from "./parts";

type AttachedProps = {
  editor: RefObject<Editor | null>;
  draft: Draft;
  // Where what is attached is drawn, once the box is there.
  places: HTMLElement[];
  // What there is in the place of what was loading, by its key.
  found: Record<string, Part[]>;
  // The question that the user sees.
  question: string | null;
  // Sends what is written, once nothing is loading. It answers only the question that was
  // there when that was asked for.
  onSend: (answers: boolean) => void;
};

// Puts what the user attached into the box in the place of what was loading, but never in
// the middle of a conversion, which that would break off.
export function useAttached({ editor, draft, places, found, question, onSend }: AttachedProps) {
  const [composing, setComposing] = useState(false);
  // The same as it is now, for what is asked for in between.
  const converts = useRef(false);
  const late = useRef<(() => void)[]>([]);
  // What is to be sent once nothing is loading, unless the user writes until then.
  const sends = useRef<{ answered: string | null }>(null);
  const loads = useRef(false);

  // Also after ⌘Z, which can bring back what was loading then.
  const onFound = useEffectEvent(() => {
    const loading = draft.filter((part) => part.type === "loading");
    if (!loading.some(({ key }) => found[key])) return;
    loads.current = true;
    editor.current!.load(found);
    loads.current = false;
    // The user would not notice that something is missing.
    if (loading.some(({ key }) => found[key]?.length === 0)) sends.current = null;
    if (!sends.current || !loading.every(({ key }) => found[key])) return;
    const { answered } = sends.current;
    onSend(answered !== null && answered === question);
  });
  useEffect(() => {
    // It sends what the box has by then.
    // react-doctor-disable-next-line react-doctor/no-pass-data-to-parent
    if (!composing && places.length > 0) onFound();
  }, [places, found, composing]);

  return {
    composing,
    onConverting(now: boolean) {
      converts.current = now;
      setComposing(now);
      if (now) return;
      for (const act of late.current.splice(0)) act();
    },
    // Does it now, or once the conversion is over.
    unlessConverting(act: () => void) {
      if (converts.current) late.current.push(act);
      else act();
    },
    // What there is to send now. When something is loading, it is sent once that is there.
    ready(written: Draft, answers: boolean): Part[] | null {
      const parts = written.filter((part) => part.type !== "loading");
      sends.current =
        parts.length < written.length ? { answered: answers ? question : null } : null;
      return sends.current ? null : parts;
    },
    // Whether a change is of the user.
    isWritten() {
      if (!loads.current) sends.current = null;
      return !loads.current;
    },
  };
}
