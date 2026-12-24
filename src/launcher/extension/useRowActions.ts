import { useCallback, useEffect, useRef, useState } from "react";

import {
  type Came,
  type ExtensionAction,
  type ExtensionRow,
  openFromExtension,
  takeAnswer,
} from "../backend";
import { useTaking } from "../useTaking";

const NONE: ExtensionAction[] = [];

type Props = {
  // What the extension is called.
  name: string;
  selected: ExtensionRow | undefined;
  run: (script: string[]) => Promise<Came>;
  // The script an action ran came to something the user is to see.
  onCame: (script: string[], came: Came) => void;
};

// What can be done with the selected row: Enter does the first, and the list of them, which is
// `open` for a row, does each. It is one at a time: while the script of one runs, `isActing`, and
// however often Enter is pressed, no other is done.
export function useRowActions({ name, selected, run, onCame }: Props) {
  const actions = selected?.actions ?? NONE;
  // The row whose actions are listed, which stays the one they are of.
  const [open, setOpen] = useState<ExtensionRow>();
  const [isActing, setIsActing] = useState(false);
  // Whether the user has not gone back from the list: what comes then is for nobody.
  const isHere = useRef(true);
  const { take } = useTaking();

  const close = useCallback(() => setOpen(undefined), []);

  useEffect(() => {
    isHere.current = true;
    return () => {
      isHere.current = false;
    };
  }, []);

  // The launcher hides as something opens or is copied, and the actions stay until then: the
  // window would get smaller before the eyes of the user.
  function act({ does }: ExtensionAction) {
    if (isActing) return;
    if ("open" in does) void openFromExtension(name, does.open);
    else if ("copy" in does)
      void take(() => takeAnswer(does.copy, "copy"), { surely: true }).then(close);
    else void runScript(does.run);
  }

  // One with nothing to show is done, and Rust hides the launcher.
  async function runScript(script: string[]) {
    close();
    setIsActing(true);
    const came = await run(script);
    if (!isHere.current || came.came === "nothing") return;
    setIsActing(false);
    onCame(script, came);
  }

  function enter() {
    if (actions.length > 0) act(actions[0]);
  }

  // A row with one action has nothing more to list.
  function toggle() {
    if (actions.length > 1) setOpen(open ? undefined : selected);
  }

  return { actions, open, isActing, act, enter, toggle, close };
}
