import { useCallback, useEffect, useRef, useState } from "react";

import { followTranslation, type Sight, writeToTranslate } from "./backend";

// The text and what comes of it, as Rust has them. Null until then, and when it cannot be had,
// which Rust records.
export function useTranslation() {
  const [there, setThere] = useState<{ text: string; sight: Sight } | null>(null);
  // Counts the changes of the text: what Rust says of the last is what counts.
  const written = useRef(0);

  useEffect(() => {
    let isOver = false;
    const change = (to: (sight: Sight) => Sight) => {
      if (!isOver) setThere((there) => there && { ...there, sight: to(there.sight) });
    };
    void followTranslation((told) => {
      if (told.type === "sight") change(() => told.value);
      else {
        change((sight) => {
          const { shown } = sight;
          return shown ? { ...sight, shown: { ...shown, text: shown.text + told.value } } : sight;
        });
      }
    }).then(
      (begin) => {
        if (!isOver) setThere(begin);
      },
      () => {},
    );
    return () => {
      isOver = true;
    };
  }, []);

  const write = useCallback(async (text: string) => {
    setThere((there) => there && { ...there, text });
    const turn = ++written.current;
    const target = await writeToTranslate(text).catch(() => null);
    if (target === null || turn !== written.current) return;
    setThere((there) => there && { ...there, sight: { ...there.sight, target } });
  }, []);

  return { there, write };
}
