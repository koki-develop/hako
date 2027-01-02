// What the pages of the categories are made of, as in System Settings: groups
// of rows, each with the name of a setting and what changes it.

import { type ReactNode, type RefCallback, useId, useRef } from "react";

import { HotkeyText } from "../shared/keys/HotkeyText";
import { useChoosing } from "../shared/keys/useChoosing";
import { UsedBy } from "../shared/keys/UsedBy";
import { fold } from "../shared/motion/motion";
import { useComing } from "../shared/motion/useComing";
import type { Action, Hotkeys, InUse } from "../shared/page/backend";
import { PushButton } from "../shared/ui/buttons";
import { CrossButton } from "../shared/ui/CrossButton";
import { Switch } from "../shared/ui/Switch";
import { askForAi } from "./backend";
import { useStopElsewhere } from "./useStopElsewhere";

type PageProps = {
  name: string;
  // What stays beside the name while the settings under it scroll.
  beside?: ReactNode;
  children: ReactNode;
};

// The page of a category.
export function Page({ name, beside, children }: PageProps) {
  return (
    <main className="page">
      <div className="page-top" data-tauri-drag-region>
        <h1 className="page-name" data-tauri-drag-region>
          {name}
        </h1>
        {beside}
      </div>
      <div className="page-content" data-scrolled="">
        {children}
      </div>
    </main>
  );
}

// Only rows whose names leave open what they are have a heading. It names their
// group for assistive technology too, as the group under them is not of it.
export function Group({ heading, children }: { heading?: string; children: ReactNode }) {
  if (!heading) return <div className="group">{children}</div>;
  return (
    <Headed heading={heading} className="group">
      {children}
    </Headed>
  );
}

// More than one group under one heading.
export function Groups({ heading, children }: { heading: string; children: ReactNode }) {
  return (
    <Headed heading={heading} className="groups">
      {children}
    </Headed>
  );
}

// What only the AI features use. While they are off it is faint, and a press anywhere on it
// leads to where the user turns them on.
export function OfAi({ on, children }: { on: boolean; children: ReactNode }) {
  return (
    <div className="of-ai">
      <div inert={!on}>{children}</div>
      {!on && <PushButton aria-label="AI 機能を有効化" onClick={() => void askForAi()} />}
    </div>
  );
}

type HeadedProps = { heading: string; className: string; children: ReactNode };

function Headed({ heading, className, children }: HeadedProps) {
  const headingId = useId();
  return (
    <>
      <h2 id={headingId} className="group-heading">
        {heading}
      </h2>
      <div role="group" aria-labelledby={headingId} className={className}>
        {children}
      </div>
    </>
  );
}

type SwitchRowProps = {
  name: string;
  description?: string;
  // Nothing when it is not known: the switch cannot be pressed then.
  on: boolean | undefined;
  onChange: (on: boolean) => void;
};

export function SwitchRow({ name, description, on, onChange }: SwitchRowProps) {
  const id = useId();
  const descriptionId = useId();
  return (
    <div className="row">
      <span>
        <span id={id}>{name}</span>
        {description && (
          <small id={descriptionId} className="description">
            {description}
          </small>
        )}
      </span>
      <Switch
        on={on}
        onChange={onChange}
        aria-labelledby={id}
        aria-describedby={description && descriptionId}
      />
    </div>
  );
}

type SelectRowProps<Value extends string> = {
  name: string;
  description?: string;
  // The name of each.
  options: Record<Value, string>;
  // Nothing when it is not known: none can be chosen then.
  value: Value | undefined;
  onChange: (value: Value) => void;
};

// The menu it opens is the one of macOS.
export function SelectRow<Value extends string>(props: SelectRowProps<Value>) {
  const { name, description, options, value, onChange } = props;
  const id = useId();
  const descriptionId = useId();
  return (
    <div className="row">
      <span>
        <label htmlFor={id}>{name}</label>
        {description && (
          <small id={descriptionId} className="description">
            {description}
          </small>
        )}
      </span>
      <span className="select">
        <select
          id={id}
          aria-describedby={description && descriptionId}
          value={value}
          disabled={value === undefined}
          onChange={({ currentTarget }) => onChange(currentTarget.value as Value)}
        >
          {Object.entries<string>(options).map(([option, called]) => (
            <option key={option} value={option}>
              {called}
            </option>
          ))}
        </select>
        <svg viewBox="0 0 10 14" aria-hidden="true">
          <path d="M2.5 5L5 2.5L7.5 5M2.5 9L5 11.5L7.5 9" />
        </svg>
      </span>
    </div>
  );
}

type ButtonRowProps = {
  name: string;
  // What the button says it does with it.
  button: string;
  onPress: () => void;
};

export function ButtonRow({ name, button, onPress }: ButtonRowProps) {
  const nameId = useId();
  const buttonId = useId();
  return (
    <div className="row">
      <span id={nameId}>{name}</span>
      <PushButton
        id={buttonId}
        className="push"
        aria-labelledby={`${nameId} ${buttonId}`}
        onClick={onPress}
      >
        {button}
      </PushButton>
    </div>
  );
}

type HotkeyRowProps = {
  name: string;
  // Shown before the name.
  icon?: ReactNode;
  action: Action;
  // Nothing when they are not known: it cannot be pressed then.
  hotkeys: Hotkeys | undefined;
  // Whether the action always has one, so that it cannot be removed.
  required?: boolean;
  onChosen: (hotkeys: Hotkeys) => void;
};

// Pressed, the hotkey waits for the keys to become, until it has them or
// something else is pressed. Keys that another action has are said under it.
export function HotkeyRow({ name, icon, action, hotkeys, required, onChosen }: HotkeyRowProps) {
  const { choosing, inUse, start, stop, replace, remove } = useChoosing(action, onChosen);
  const folds = useComing(fold);
  const hotkey = hotkeys?.[action];
  const row = useRef<HTMLDivElement>(null);
  const field = useRef<HTMLButtonElement>(null);
  const nameId = useId();
  const hotkeyId = useId();

  useStopElsewhere(choosing, stop, (pressed) => {
    const button = pressed.closest("button");
    return button !== null && row.current!.contains(button);
  });

  // WebKit does not focus a button that is clicked, and Tab goes on from here.
  const focusAnd = (act: () => void) => () => {
    field.current?.focus();
    act();
  };

  return (
    <div className="row" ref={row}>
      <span id={nameId} className="hotkey-name">
        {icon}
        {name}
      </span>
      <span className="hotkey-field">
        <PushButton
          ref={field}
          id={hotkeyId}
          className="hotkey"
          data-choosing={choosing}
          data-none={hotkey === null}
          aria-labelledby={`${nameId} ${hotkeyId}`}
          disabled={hotkeys === undefined}
          // The second click of a double click on the button in it lands here.
          onClick={(event) => {
            if (event.detail < 2) focusAnd(start)();
          }}
        >
          <HotkeyText choosing={choosing} hotkey={hotkey} />
        </PushButton>
        {/* Tab ends the waiting, and goes on from the hotkey. Delete does what this does then. */}
        {hotkey && !required && (
          <CrossButton
            tabIndex={choosing ? -1 : 0}
            aria-label="ホットキーを解除"
            aria-describedby={nameId}
            onClick={focusAnd(remove)}
          />
        )}
      </span>
      {inUse && <InUseLine ref={folds} inUse={inUse} onReplace={focusAnd(replace)} />}
    </div>
  );
}

type InUseLineProps = { ref?: RefCallback<HTMLElement>; inUse: InUse; onReplace: () => void };

// Says why the keys that were pressed did not become the hotkey, and offers to take
// them where they can be. Return does it too, so Tab goes by the button.
export function InUseLine({ ref, inUse, onReplace }: InUseLineProps) {
  return (
    <span ref={ref} className="in-use">
      <span className="in-use-why" role="alert">
        <UsedBy inUse={inUse} />
      </span>
      {inUse.replaceable && (
        <PushButton tabIndex={-1} className="replace" onClick={onReplace}>
          置き換える
        </PushButton>
      )}
    </span>
  );
}
