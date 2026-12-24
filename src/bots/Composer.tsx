import {
  type Ref,
  useEffect,
  useEffectEvent,
  useImperativeHandle,
  useLayoutEffect,
  useRef,
} from "react";

import { named } from "./asks";
import { edit, type Editor } from "./editor";
import { SendMark } from "./marks";

// Gives it the keyboard.
export type Box = { focus: () => void };

type ComposerProps = {
  ref: Ref<Box>;
  name: string;
  // What the empty box says in the place of whom it is to.
  hint: string | null;
  // What is written.
  draft: string;
  onDraft: (text: string) => void;
  // Whether the Bot is at work: what is written stays until it is not.
  busy: boolean;
  // Answers with whether it was sent.
  onSend: (text: string) => Promise<boolean>;
  onHeight: (height: number) => void;
  // The user goes up from the empty box.
  onUp: () => void;
};

// The box to write to a Bot in, one for each.
export function Composer({
  ref,
  name,
  hint,
  draft,
  onDraft,
  busy,
  onSend,
  onHeight,
  onUp,
}: ComposerProps) {
  const box = useRef<HTMLDivElement>(null);
  const place = useRef<HTMLDivElement>(null);
  const editor = useRef<Editor>(null);
  const sending = useRef(false);
  const label = `${named(name)}にメッセージ`;
  useImperativeHandle(ref, () => ({ focus: () => editor.current?.focus() }), []);

  const ready = draft.trim() !== "" && !busy;
  const send = async () => {
    const written = editor.current!.text();
    if (written.trim() === "" || busy || sending.current) return;
    sending.current = true;
    try {
      if ((await onSend(written)) && editor.current?.text() === written) editor.current.begin("");
    } finally {
      sending.current = false;
    }
  };
  const onEnter = useEffectEvent(() => void send());
  const onAbove = useEffectEvent(() => onUp());
  const onText = useEffectEvent((now: string) => {
    if (now !== draft) onDraft(now);
  });

  useEffect(() => {
    const made = edit(place.current!, { label, onText, onSend: onEnter, onUp: onAbove });
    editor.current = made;
    made.begin(draft);
    made.focus();
    return () => {
      made.destroy();
      editor.current = null;
    };
    // The draft is what it begins with, and comes from it after that.
    // oxlint-disable-next-line react/exhaustive-deps
  }, [label]);

  useEffect(() => editor.current?.hint(hint), [hint, label]);

  const onSize = useEffectEvent(() => onHeight(box.current!.offsetHeight));
  useLayoutEffect(() => {
    onSize();
    const observer = new ResizeObserver(() => onSize());
    observer.observe(box.current!);
    return () => observer.disconnect();
  }, []);

  return (
    <div className="composer" ref={box}>
      <div className="written" ref={place}>
        {draft === "" && (
          <span className="placeholder" aria-hidden="true">
            {hint ?? label}
          </span>
        )}
      </div>
      <div className="controls">
        <button
          type="button"
          className="send"
          aria-label="送信"
          disabled={!ready}
          // The box keeps the keyboard.
          onMouseDown={(event) => event.preventDefault()}
          onClick={() => void send()}
        >
          <SendMark />
        </button>
      </div>
    </div>
  );
}
