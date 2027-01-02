import { type Ref, useCallback, useEffect, useRef, useState } from "react";

import { whenStill } from "../../shared/motion/motion";
import { keepKeyboard } from "../../shared/page/keepKeyboard";
import { PushButton } from "../../shared/ui/buttons";
import { CopyButton } from "../../shared/ui/CopyButton";
import { HeldUp } from "../../shared/ui/Underway";
import { copyTranslation, goOnTranslating, type Sight } from "../backend";
import { LANGUAGES } from "../languages";
import { Target } from "../Target";
import { useFade } from "../useFade";
import { useTranslation } from "../useTranslation";
import { cardSized, closeCard, onCloseMenu, takeKeyboard } from "./backend";

const leaves = () => {};

// The card beside the text that is selected in another app: its translation, what that is in, and
// a button to copy it.
export function Card() {
  const { there } = useTranslation();
  useEscape();
  useSelecting();
  if (there === null) return null;
  return <Shown sight={there.sight} />;
}

function Shown({ sight }: { sight: Sight }) {
  const { shown, translating, heldUp, trouble, target } = sight;
  const fades = useFade(shown?.text);
  const { card, onMenu, isUp } = useSized();
  if (trouble) return <Failed card={card} {...trouble} />;
  return (
    <div ref={card} className="card">
      <div
        ref={fades}
        className="text"
        // The card does not get lower as the first words take the place of the lines.
        data-few={translating !== null && !isShort(translating)}
        role="region"
        aria-label="訳文"
        tabIndex={shown ? 0 : -1}
      >
        {shown ? (
          <>
            <div className="result" lang={LANGUAGES[shown.into].tag}>
              {shown.text}
            </div>
            {shown.pays && <p className="pays">{shown.pays}</p>}
          </>
        ) : heldUp ? (
          <HeldUp {...heldUp} />
        ) : (
          <Lines isOne={isShort(translating ?? "")} />
        )}
      </div>
      <div className="foot">
        <Target language={target} onLeave={leaves} isUp={isUp} onChange={onMenu} />
        <CopyButton
          label="訳文をコピー"
          copy={copyTranslation}
          isDisabled={!shown?.isWhole}
          onMouseDown={keepKeyboard}
        />
      </div>
    </div>
  );
}

// Escape closes the menu, and the card when none is open.
function useEscape() {
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      // The menu has it first.
      if (event.key === "Escape" && !event.defaultPrevented) void closeCard();
    };
    // As it does when the window loses the keyboard.
    const stop = onCloseMenu(() => window.dispatchEvent(new Event("blur")));
    window.addEventListener("keydown", onKeyDown);
    return () => {
      window.removeEventListener("keydown", onKeyDown);
      void stop.then((stop) => stop());
    };
  }, []);
}

// The keys go to the app behind, and would copy what is selected there.
function useSelecting() {
  useEffect(() => {
    const onMouseUp = () => {
      if (getSelection()?.isCollapsed === false) void takeKeyboard();
    };
    window.addEventListener("mouseup", onMouseUp);
    return () => window.removeEventListener("mouseup", onMouseUp);
  }, []);
}

// Whether the translation of a text is likely to fit in one line. It takes about as much room in
// Japanese as in English, whose letters are half as wide.
function isShort(text: string) {
  const halves = Array.from(text, (letter) => (letter.charCodeAt(0) < 0x80 ? 1 : 2));
  const width = (halves.reduce<number>((sum, one) => sum + one, 0) / 2) * LETTER;
  return !text.trim().includes("\n") && width < (innerWidth - 2 * ROOM) * 0.8;
}

// As in the sheet: `--text-body` and `--room`.
const LETTER = 15;
const ROOM = 16;

// Where the translation is going to be.
function Lines({ isOne }: { isOne: boolean }) {
  return (
    <div className="lines" role="status" aria-label="翻訳中">
      <i />
      {!isOne && <i />}
    </div>
  );
}

type FailedProps = NonNullable<Sight["trouble"]> & { card: Ref<HTMLDivElement> };

function Failed({ card, says, goesOn }: FailedProps) {
  return (
    <div ref={card} className="card failure">
      <p className="failed" role="alert">
        {says}
      </p>
      {goesOn && (
        <PushButton
          className="grey"
          onMouseDown={keepKeyboard}
          onClick={() => void goOnTranslating()}
        >
          {goesOn}
        </PushButton>
      )}
    </div>
  );
}

// Has the window be as large as the card, with the menu that is open over it. Gives the ref for
// the card, what looks again once the menu opened or closed, and whether that opens upward.
function useSized() {
  const shown = useRef<HTMLDivElement>(null);
  const last = useRef("");
  const [isUp, setIsUp] = useState(false);

  const fit = useCallback(() => {
    const el = shown.current;
    if (!el) return;
    const size = { width: el.offsetWidth, height: el.offsetHeight, ...pastOf(el) };
    const now = JSON.stringify(size);
    if (now === last.current) return;
    last.current = now;
    cardSized(size).then(
      (hasRoomBelow) => setIsUp(!hasRoomBelow),
      () => {},
    );
  }, []);
  // What says why there is no translation is another element.
  const card = useCallback(
    (el: HTMLDivElement | null) => {
      shown.current = el;
      if (!el) return;
      fit();
      const resized = new ResizeObserver(fit);
      resized.observe(el);
      return () => resized.disconnect();
    },
    [fit],
  );
  // The menu is elsewhere then.
  useEffect(fit, [fit, isUp]);
  // A menu that closed is still seen going.
  const onMenu = useCallback(() => {
    fit();
    void whenStill().then(() => {
      // It has its shadow once it is all there, which Rust draws as it hears of the size.
      if (shown.current?.querySelector(".menu")) last.current = "";
      fit();
    });
  }, [fit]);
  return { card, onMenu, isUp };
}

// The line around a menu. Its shadow is that of the window.
const EDGE = 1;

function pastOf(card: HTMLElement) {
  const menu = card.querySelector<HTMLElement>(".menu");
  if (!menu) return { above: 0, below: 0, hasMenu: false };
  // Where it is once it opened, as it gets larger until then.
  const around = menu.offsetParent!.getBoundingClientRect().top - card.getBoundingClientRect().top;
  const top = around + menu.offsetTop;
  const bottom = top + menu.offsetHeight;
  const past = (by: number) => (by > 0 ? by + EDGE : 0);
  return { above: past(-top), below: past(bottom - card.offsetHeight), hasMenu: true };
}
