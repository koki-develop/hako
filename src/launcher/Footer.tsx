import type { ReactNode } from "react";

import { ShortcutKey } from "../shared/keys/ShortcutKey";
import { ENTER } from "../shared/keys/shortcuts";
import { OPEN_ACTIONS } from "./keys";

import "./footer.css";

type Props = {
  // Whether assistive technology is told of it.
  visible: boolean;
  // What Enter does with what is selected, or nothing where there is nothing to do it with.
  enter?: { name: string; run: () => void };
  // Whether the actions are open, and what opens and closes them, where there are any.
  actions?: { open: boolean; toggle: () => void };
  // What stands at its start.
  children?: ReactNode;
};

// The keys that do something with what is selected, at the bottom of a screen. A click on one does
// what the key does. With the actions open Enter does one of them, so it is not shown here.
export function Footer({ visible, enter, actions, children }: Props) {
  return (
    <div className="footer" aria-hidden={!visible}>
      {children}
      {enter && !actions?.open && (
        <button type="button" className="footer-key" tabIndex={-1} onClick={enter.run}>
          <span className="footer-name">{enter.name}</span>
          <ShortcutKey shortcut={ENTER} />
        </button>
      )}
      {actions && (
        <button
          type="button"
          className="footer-key"
          tabIndex={-1}
          aria-haspopup="dialog"
          aria-expanded={actions.open}
          onClick={actions.toggle}
        >
          アクション
          <ShortcutKey shortcut={OPEN_ACTIONS} />
        </button>
      )}
    </div>
  );
}
