// What the pages of the categories are made of, as in System Settings: groups
// of rows, each with the name of a setting and what changes it.

import { type ReactNode, useId, useRef } from "react";

import { usedBy } from "../actions";
import { AwaitedKeys } from "../AwaitedKeys";
import type { Action, Hotkeys, InUse } from "../backend";
import { CrossButton } from "../CrossButton";
import { useChoosing } from "../useChoosing";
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
      <div className="page-content">{children}</div>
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
  // Nothing when it is not known: the switch cannot be pressed then.
  on: boolean | undefined;
  onChange: (on: boolean) => void;
};

export function SwitchRow({ name, on, onChange }: SwitchRowProps) {
  const id = useId();
  return (
    <div className="row">
      <span id={id}>{name}</span>
      <button
        type="button"
        role="switch"
        className="switch"
        aria-checked={on ?? false}
        aria-labelledby={id}
        disabled={on === undefined}
        onClick={() => onChange(!on)}
      >
        <span className="knob" />
      </button>
    </div>
  );
}

type SelectRowProps<Value extends string> = {
  name: string;
  description: string;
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
        <small id={descriptionId} className="description">
          {description}
        </small>
      </span>
      <span className="select">
        <select
          id={id}
          aria-describedby={descriptionId}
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
      <button
        type="button"
        id={buttonId}
        className="push"
        aria-labelledby={`${nameId} ${buttonId}`}
        onClick={onPress}
      >
        {button}
      </button>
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
        <button
          ref={field}
          type="button"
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
        </button>
        {/* Tab ends the waiting, and goes on from the hotkey. Delete does what this does then. */}
        {hotkey && !required && (
          <CrossButton
            tabIndex={choosing ? -1 : 0}
            aria-label="なしにする"
            aria-describedby={nameId}
            onClick={focusAnd(remove)}
          />
        )}
      </span>
      {inUse && <InUseLine inUse={inUse} onReplace={focusAnd(replace)} />}
    </div>
  );
}

// What a hotkey says in its row.
export function HotkeyText({ choosing, hotkey }: { choosing: boolean; hotkey?: string | null }) {
  return choosing ? <AwaitedKeys /> : (hotkey ?? "なし");
}

// Says why the keys that were pressed did not become the hotkey, and offers to take
// them where they can be. Return does it too, so Tab goes by the button.
export function InUseLine({ inUse, onReplace }: { inUse: InUse; onReplace: () => void }) {
  const [before, by, after] = usedBy(inUse);
  return (
    <span className="in-use">
      <span className="used-by" role="alert">
        {/* In one piece, as assistive technology reads each text apart, unless the name can be
            too long for the line. */}
        {inUse.app === null ? (
          before + by + after
        ) : (
          <>
            <span>{before}</span>
            <span className="used-by-name">{by}</span>
            <span>{after}</span>
          </>
        )}
      </span>
      {inUse.replaceable && (
        <button type="button" tabIndex={-1} className="replace" onClick={onReplace}>
          置き換える
        </button>
      )}
    </span>
  );
}
