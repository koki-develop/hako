import { useEffect, useLayoutEffect, useRef } from "react";

import { trimCaret } from "./caret";

// A copy of what is written in the field right before it, out of sight. It makes the field as
// high as that is, and tells where in it the caret is, which the field itself does not.
export function FieldCopy({ text }: { text: string }) {
  const copy = useRef<HTMLSpanElement>(null);
  const caret = useRef<ReturnType<typeof trimCaret>>(null);
  useEffect(() => {
    const field = copy.current!.previousElementSibling as HTMLTextAreaElement;
    const made = trimCaret(field.parentElement!, () => {
      const { value, selectionStart: at, selectionEnd } = field;
      if (document.activeElement !== field || at !== selectionEnd) return null;
      const above = value.slice(0, at).split("\n");
      const line = copy.current?.children[above.length - 1];
      return line ? [line.firstChild!, above[above.length - 1].length] : null;
    });
    caret.current = made;
    return made.stop;
  }, []);
  useLayoutEffect(() => caret.current?.look(), [text]);
  return (
    <span ref={copy} aria-hidden="true">
      {text.split(/\r\n?|\n/).map((line, at) => (
        // The space gives one with nothing in it a place too.
        // react-doctor-disable-next-line react-doctor/no-array-index-as-key
        <span key={at}>{`${line} `}</span>
      ))}
    </span>
  );
}
