import { useEffectEvent, useLayoutEffect } from "react";

import { PushButton } from "../shared/ui/buttons";
import { Menu } from "../shared/ui/Menu";
import { useMenuButton } from "../shared/ui/useMenuButton";
import { translateInto } from "./backend";
import { type Language, LANGUAGES } from "./languages";

const all = Object.keys(LANGUAGES) as Language[];

type TargetProps = {
  language: Language;
  // Gives the keyboard to where the user writes.
  onLeave: () => void;
  // Whether its menu opens above the button.
  isUp?: boolean;
  // Is called once its menu is there, and once it is not.
  onChange?: () => void;
};

// What the text is translated into, as the heading of its translation, and the menu to choose it.
export function Target({ language, onLeave, isUp, onChange }: TargetProps) {
  const { open, close, button } = useMenuButton(onLeave);
  const isOpen = open !== null;
  const changed = useEffectEvent(() => onChange?.());
  useLayoutEffect(() => changed(), [isOpen]);
  return (
    <div className="target" data-up={isUp}>
      <PushButton {...button} aria-label={`翻訳先: ${LANGUAGES[language].name}`}>
        {LANGUAGES[language].name}
        <svg viewBox="0 0 10 6" aria-hidden="true">
          <path d="M1.5 1l3.5 3.5L8.5 1" />
        </svg>
      </PushButton>
      {open && (
        <Menu
          label="翻訳先"
          byKey={open.byKey}
          rows={all.map((one) => ({ name: LANGUAGES[one].name, chosen: one === language }))}
          onClose={close}
          onChoose={(at) => {
            close();
            if (all[at] !== language) void translateInto(all[at]);
          }}
        />
      )}
    </div>
  );
}
