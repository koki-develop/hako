import { type KeyboardEvent, type ReactNode, useRef, useState } from "react";

import { isComposing } from "../../shared/keys/keys";
import { fold } from "../../shared/motion/motion";
import { useComing } from "../../shared/motion/useComing";
import { PushButton } from "../../shared/ui/buttons";
import type { Answer, Page, Question } from "../backend";
import { AlertMark } from "../marks/marks";
import type { AskingProps } from "./Asking";
import { NEW, serverOf, wholeOf } from "./asks";
import { begin, contentOf, type Filled, isReady, isYesNo } from "./filling";
import { Form } from "./Form";
import { besideOf, go, goThrough } from "./frames";
import { useFrame } from "./useFrame";
import { WorkerLink } from "./WorkerLink";

type Shown = Extract<Question["shown"], { type: "form" | "link" }>;

// What an MCP server asks, in a frame like the questions of the Bot.
export function OfServer({ question, worker, order, onBack, ...props }: AskingProps) {
  const { sentence, shown } = question;
  const { frame, leave, press } = useFrame({ order, page: 0, onBack });
  if (shown.type !== "form" && shown.type !== "link") return null;
  const fields = shown.type === "form" ? shown.fields : [];
  // The buttons stay in sight then.
  const isLong = fields.length > 1;
  return (
    <form
      className="asking"
      data-plan={isLong}
      ref={frame}
      aria-label={worker ? `「${worker.title}」${worker.wish} ${sentence}` : wholeOf(question)}
      onKeyDown={(event) => goOn(event, onBack)}
      onSubmit={(event) => event.preventDefault()}
    >
      {/* Who asks, as a Bot whose tool it is did not write that. */}
      <p className="server">
        {worker && (
          <>
            「<WorkerLink worker={worker} press={press} />
            」のワーカーが使う{" "}
          </>
        )}
        {serverOf(question)}
      </p>
      <h2>{sentence}</h2>
      <Asked
        shown={shown}
        sentence={sentence}
        filled={props.filled ?? question.filled ?? begin(fields)}
        onFill={props.onFill}
        press={press}
        onAnswer={(answer) => {
          props.onAnswer(answer);
          leave();
        }}
        onOpenPage={props.onOpenPage}
      />
      {isLong && <div className="fade" />}
    </form>
  );
}

// Return in a field goes on to the next one, and never sends.
function goOn(event: KeyboardEvent<HTMLElement>, onBack: () => void) {
  if (isComposing(event.nativeEvent)) return;
  const { currentTarget: all, target, key, repeat } = event;
  const isInField = target instanceof HTMLInputElement;
  // One that is held down answers nothing.
  if (key === "Enter" && (isInField || repeat)) {
    event.preventDefault();
    const to = isInField && !repeat ? besideOf(target, all, 1) : undefined;
    // Who presses it twice at the end does not want to say no.
    if (to && to.dataset.row !== "no") to.focus();
  } else if (!goThrough(event, all)) go(event, onBack);
}

type AskedProps = {
  shown: Shown;
  sentence: string;
  filled: Filled;
  onFill: (filled: Filled) => void;
  // Whether a press now is for what shows, and not for what was there before.
  press: (act: () => void) => () => void;
  onAnswer: (answer: Answer) => void;
  onOpenPage: () => Promise<void>;
};

// What there is to fill in or to open, and the buttons.
function Asked({ shown, sentence, filled, onFill, ...does }: AskedProps) {
  if (shown.type === "link") return <Link shown={shown} {...does} />;
  const { fields } = shown;
  const { press, onAnswer } = does;
  const send = (filled: Filled) =>
    press(() => onAnswer({ type: "filled", value: contentOf(fields, filled) }));
  const no = press(() => onAnswer({ type: "no" }));
  if (isYesNo(fields)) {
    const [{ key }] = fields;
    const is = filled[key][0];
    return (
      <>
        <Form asks={sentence} fields={fields} filled={filled} onFill={onFill} />
        <Answers>
          <PushButton className="aside" onClick={no}>
            回答しない
          </PushButton>
          <Press
            isMain={is === "false"}
            isFirst={is === undefined}
            onPress={send({ [key]: ["false"] })}
          >
            いいえ
          </Press>
          <Press isMain={is === "true"} onPress={send({ [key]: ["true"] })}>
            はい
          </Press>
        </Answers>
      </>
    );
  }
  const ready = isReady(fields, filled);
  const isForm = fields.length > 0;
  return (
    <>
      <Form asks={sentence} fields={fields} filled={filled} onFill={onFill} />
      <Answers>
        <Press isFirst={!ready} onPress={no}>
          {isForm ? "回答しない" : "拒否"}
        </Press>
        <Press
          isMain
          disabled={!ready}
          onPress={isForm ? send(filled) : press(() => onAnswer({ type: "yes" }))}
        >
          {isForm ? "送信" : "承認"}
        </Press>
      </Answers>
    </>
  );
}

type LinkProps = Pick<AskedProps, "press" | "onAnswer" | "onOpenPage"> & {
  shown: Extract<Shown, { type: "link" }>;
};

function Link({ shown: { page, opened }, press, onAnswer, onOpenPage }: LinkProps) {
  const folds = useComing(fold);
  const [hasFailed, setHasFailed] = useState(false);
  // A double click opens it once: an address to sign in with can be good for one time.
  const since = useRef(-Infinity);
  const open = press(() => {
    if (performance.now() - since.current < NEW) return;
    since.current = performance.now();
    onOpenPage().then(
      () => setHasFailed(false),
      () => {
        since.current = -Infinity;
        setHasFailed(true);
      },
    );
  });
  // One that may be made to look like another site is not to be opened in passing.
  const isOdd = page.looks !== null && !opened;
  return (
    <>
      {page.looks !== null && (
        <p className="odd">
          <AlertMark />
          <span>
            「{page.looks}（{page.host}）」は別のサイトに似せたドメインの可能性があります
          </span>
        </p>
      )}
      <Address page={page} />
      {hasFailed && (
        <p ref={folds} className="wrong" role="alert">
          ブラウザで開くのに失敗しました
        </p>
      )}
      <Answers>
        {opened && (
          <PushButton className="aside" onClick={open}>
            再度開く
          </PushButton>
        )}
        <Press isFirst={isOdd} onPress={press(() => onAnswer({ type: "no" }))}>
          拒否
        </Press>
        {/* The same button, so that the keyboard stays on it. */}
        <Press isMain={!isOdd} onPress={opened ? press(() => onAnswer({ type: "yes" })) : open}>
          {opened ? "続行" : "ブラウザで開く"}
        </Press>
      </Answers>
    </>
  );
}

// All of the address, with the part that says whose page it is.
function Address({ page: { url, host } }: { page: Page }) {
  const at = url.indexOf(host, url.indexOf("//"));
  return (
    <div className="code whole address">
      <pre>
        {url.slice(0, at)}
        <b>{host}</b>
        {url.slice(at + host.length)}
      </pre>
    </div>
  );
}

// The box to write in keeps the keyboard.
function Answers({ children }: { children: ReactNode }) {
  return (
    <div className="choices" data-line="" onMouseDown={(event) => event.preventDefault()}>
      {children}
    </div>
  );
}

type PressProps = {
  isMain?: boolean;
  // Whether the keys go to this one first, without a main one that can be pressed.
  isFirst?: boolean;
  disabled?: boolean;
  onPress: () => void;
  children: ReactNode;
};

function Press({ isMain = false, isFirst = false, disabled, onPress, children }: PressProps) {
  return (
    <PushButton
      className={isMain ? "yes" : undefined}
      disabled={disabled}
      data-row={isMain ? "" : isFirst ? "no" : undefined}
      onClick={onPress}
    >
      {children}
    </PushButton>
  );
}
