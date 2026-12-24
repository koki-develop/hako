import { type RefObject, useEffect, useEffectEvent, useState } from "react";

import { hasFiles } from "./editor";

// How long nothing is dragged over it before it is taken to be gone, in milliseconds. A
// drag leaves each thing on its way, and says nothing of where it goes.
const GONE = 100;

// What takes a text that is dropped by itself.
const WRITTEN_IN = "input, textarea, [contenteditable=true]";

// Lets the user drop files anywhere in this place, if there is one now. WebKit would open what is dropped
// anywhere else, also a link. Answers with whether files are over the place.
export function useDrop(
  place: RefObject<Element | null> | null,
  onDrop: (event: DragEvent) => void,
) {
  const [isOver, setIsOver] = useState(false);
  const drop = useEffectEvent(onDrop);

  useEffect(() => {
    let timer: ReturnType<typeof setTimeout> | undefined;
    const isIn = ({ target }: DragEvent) => place?.current?.contains(target as Node) ?? false;
    // What is no file is only for what takes it by itself.
    const isWrittenIn = ({ target }: DragEvent) => (target as Element).closest(WRITTEN_IN) !== null;
    const onOver = (event: DragEvent) => {
      const ofFiles = hasFiles(event.dataTransfer);
      if (!ofFiles && isWrittenIn(event)) return;
      event.preventDefault();
      event.dataTransfer!.dropEffect = ofFiles && isIn(event) ? "copy" : "none";
      if (!ofFiles) return;
      clearTimeout(timer);
      setIsOver(isIn(event));
    };
    const onLeave = () => {
      clearTimeout(timer);
      timer = setTimeout(() => setIsOver(false), GONE);
    };
    // It comes even where nothing can be dropped.
    const onEnd = (event: DragEvent) => {
      const ofFiles = hasFiles(event.dataTransfer);
      if (ofFiles || !isWrittenIn(event)) event.preventDefault();
      if (!ofFiles) return;
      clearTimeout(timer);
      setIsOver(false);
      if (isIn(event)) drop(event);
    };
    document.addEventListener("dragenter", onOver);
    document.addEventListener("dragover", onOver);
    document.addEventListener("dragleave", onLeave);
    document.addEventListener("drop", onEnd);
    return () => {
      clearTimeout(timer);
      document.removeEventListener("dragenter", onOver);
      document.removeEventListener("dragover", onOver);
      document.removeEventListener("dragleave", onLeave);
      document.removeEventListener("drop", onEnd);
    };
  }, [place]);

  return isOver;
}
