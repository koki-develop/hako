import { useCallback, useEffect, useEffectEvent, useLayoutEffect, useRef, useState } from "react";

import { isComposing } from "../shared/keys/keys";
import { ShortcutKey } from "../shared/keys/ShortcutKey";
import { ENTER } from "../shared/keys/shortcuts";
import { windowReady } from "../shared/page/backend";
import { keepKeyboard } from "../shared/page/keepKeyboard";
import { PushButton } from "../shared/ui/buttons";
import { CopyButton } from "../shared/ui/CopyButton";
import { HeldUp, Underway } from "../shared/ui/Underway";
import {
  copyTranslation,
  goOnTranslating,
  type Sight,
  stopTranslating,
  translateText,
} from "./backend";
import { LANGUAGES } from "./languages";
import { Target } from "./Target";
import { useFade } from "./useFade";
import { useTranslation } from "./useTranslation";

// The window to translate in: what the user writes on the left, and its translation on the
// right, whose first line is always at the same place.
export function Translation() {
  const { there, write } = useTranslation();
  if (there === null) return null;
  return <Panes text={there.text} sight={there.sight} onWrite={write} />;
}

type PanesProps = { text: string; sight: Sight; onWrite: (text: string) => void };

function Panes({ text, sight, onWrite }: PanesProps) {
  const { shown, translating } = sight;
  const box = useRef<HTMLTextAreaElement>(null);
  const copy = useRef<HTMLButtonElement>(null);
  const fadesText = useFade(text);
  const write = useCallback(() => box.current!.focus({ preventScroll: true }), []);

  // What was written before is there to go on with, and goes at the first key.
  useLayoutEffect(() => {
    box.current!.focus();
    box.current!.select();
    void windowReady();
  }, []);

  const isDone = shown !== null && shown.isWhole && shown.of === text;
  const isWanted = text.trim() !== "" && !isDone && translating !== text;
  const translate = () => {
    if (isWanted) void translateText();
  };

  const onKeyDown = useEffectEvent((event: KeyboardEvent) => {
    // An open menu has taken its own.
    if (event.defaultPrevented || isComposing(event)) return;
    const { key, metaKey, shiftKey, altKey, ctrlKey } = event;
    if (altKey || ctrlKey) return;
    if (key === "Enter" && metaKey && !shiftKey) {
      if (!event.repeat) translate();
    } else if (key.toLowerCase() === "c" && metaKey && shiftKey) copy.current?.click();
    else if (key === "Escape" && !metaKey && !shiftKey && translating !== null) {
      void stopTranslating();
    } else return;
    event.preventDefault();
  });
  useEffect(() => {
    const listener = (event: KeyboardEvent) => onKeyDown(event);
    window.addEventListener("keydown", listener);
    return () => window.removeEventListener("keydown", listener);
  }, []);

  return (
    <>
      <section>
        <div className="top" data-tauri-drag-region />
        <textarea
          ref={(el) => {
            box.current = el;
            return fadesText(el);
          }}
          className="text"
          aria-label="翻訳する文"
          placeholder="翻訳する文を入力"
          spellCheck={false}
          value={text}
          onChange={({ currentTarget }) => onWrite(currentTarget.value)}
        />
        <div className="foot">
          <PushButton
            className="strong"
            aria-disabled={!isWanted}
            onMouseDown={keepKeyboard}
            onClick={translate}
          >
            翻訳
            <ShortcutKey shortcut={{ key: ENTER.key }} />
          </PushButton>
        </div>
      </section>
      <section>
        <div className="top" data-tauri-drag-region>
          <Target language={sight.target} onLeave={write} />
          {shown?.isWhole && (
            <CopyButton
              ref={copy}
              label="訳文をコピー"
              copy={copyTranslation}
              onMouseDown={keepKeyboard}
            />
          )}
        </div>
        <Result sight={sight} isOld={shown !== null && shown.of !== text} />
      </section>
    </>
  );
}

// What came of the text, or why nothing did.
function Result({ sight, isOld }: { sight: Sight; isOld: boolean }) {
  const { shown, translating, heldUp, trouble } = sight;
  const fades = useFade(shown?.text);
  const tag = shown ? LANGUAGES[shown.into].tag : undefined;
  return (
    <>
      <div
        ref={fades}
        className="text"
        role="region"
        aria-label="訳文"
        data-old={isOld}
        // For the keys that scroll.
        tabIndex={0}
      >
        {trouble && (
          <div role="alert">
            <p className="failed">{trouble.says}</p>
            {trouble.goesOn && (
              <PushButton
                className="grey"
                onMouseDown={keepKeyboard}
                onClick={() => void goOnTranslating()}
              >
                {trouble.goesOn}
              </PushButton>
            )}
          </div>
        )}
        {shown && (
          <div className="result" lang={tag}>
            {shown.text}
          </div>
        )}
        {shown?.pays && <p className="pays">{shown.pays}</p>}
        {!shown && translating !== null && (heldUp ? <HeldUp {...heldUp} /> : <Translating />)}
      </div>
      <div className="heard" role="status" lang={tag}>
        {shown?.isWhole && !isOld && shown.text}
      </div>
    </>
  );
}

// How long a spinner alone is enough, in milliseconds (DESIGN.md).
const SHORT = 3000;

function Translating() {
  const [isLong, setIsLong] = useState(false);
  useEffect(() => {
    const timer = setTimeout(() => setIsLong(true), SHORT);
    return () => clearTimeout(timer);
  }, []);
  return <Underway>{isLong && <span>翻訳中</span>}</Underway>;
}
