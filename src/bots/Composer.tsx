import { useEffect, useEffectEvent, useLayoutEffect, useRef } from "react";

import { edit, type Editor } from "./editor";
import { SendMark } from "./marks";

type ComposerProps = {
  name: string;
  // What is written.
  draft: string;
  onDraft: (text: string) => void;
  // Whether the Bot is at work: what is written stays until it is not.
  busy: boolean;
  // Answers with whether it was sent.
  onSend: (text: string) => Promise<boolean>;
  onHeight: (height: number) => void;
};

// The box to write to a Bot in, one for each.
export function Composer({ name, draft, onDraft, busy, onSend, onHeight }: ComposerProps) {
  const box = useRef<HTMLDivElement>(null);
  const place = useRef<HTMLDivElement>(null);
  const editor = useRef<Editor>(null);
  const sending = useRef(false);
  // A space goes only between Japanese and what is not.
  const label = `${name}${/[!-~]$/.test(name) ? " " : ""}にメッセージ`;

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
  const onText = useEffectEvent((now: string) => {
    if (now !== draft) onDraft(now);
  });

  useEffect(() => {
    const made = edit(place.current!, { label, onText, onSend: onEnter });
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
            {label}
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
