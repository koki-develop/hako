import { type RefObject, useLayoutEffect, useRef } from "react";

import "./caret.css";

type Props = {
  // The input whose cursor it is.
  of: RefObject<HTMLInputElement | null>;
  // What is typed there, which the cursor follows.
  text: string;
  // Whether the history is over the launcher.
  shown: boolean | undefined;
};

// The cursor of the launcher's input while the clipboard history is over the launcher:
// WebKit draws none in a window without the keyboard, and what is pasted goes where it
// was. It is drawn after a copy of the text before it, which is not seen, so that it
// stands where the input has that text end. Text that is selected stays marked in the
// input, and no cursor is drawn then.
export function Caret({ of: inputRef, text, shown }: Props) {
  const lineRef = useRef<HTMLDivElement>(null);
  const beforeRef = useRef<HTMLSpanElement>(null);
  const afterRef = useRef<HTMLSpanElement>(null);

  useLayoutEffect(() => {
    const [input, line] = [inputRef.current, lineRef.current];
    if (!input || !line || !beforeRef.current || !afterRef.current) return;
    const at = input.selectionStart ?? text.length;
    line.hidden = input.selectionEnd !== at;
    beforeRef.current.textContent = text.slice(0, at);
    afterRef.current.textContent = text.slice(at);
    // After the text is in it, which it scrolls over as the input does.
    line.scrollLeft = input.scrollLeft;
  }, [inputRef, text, shown]);

  if (!shown) return null;
  return (
    <div ref={lineRef} className="search caret-line" aria-hidden="true">
      <span ref={beforeRef} />
      <i />
      <span ref={afterRef} />
    </div>
  );
}
