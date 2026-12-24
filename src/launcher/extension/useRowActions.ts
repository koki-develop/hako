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
  // Runs a script, unless another runs.
  run: (script: string[]) => Promise<Came> | undefined;
  // The script an action ran is done, and the user is still where they chose it.
  onCame: (script: string[], came: Came) => void;
};

// What can be done with the selected row: Enter does the first, and the list of them, which is
// `open` for a row, does each.
export function useRowActions({ name, selected, run, onCame }: Props) {
  const actions = selected?.actions ?? NONE;
  // The row whose actions are listed, which stays the one they are of.
  const [open, setOpen] = useState<ExtensionRow>();
  // The script whose end the user waits for.
  const awaited = useRef<string[]>(undefined);
  const { take } = useTaking();

  const close = useCallback(() => setOpen(undefined), []);

  // The user goes on with something else: what a script comes to is for nobody then, and must not
  // take away what they do.
  const leave = useCallback(() => {
    awaited.current = undefined;
    close();
  }, [close]);

  useEffect(
    () => () => {
      awaited.current = undefined;
    },
    [],
  );

  // The launcher hides as something opens or is copied, and the actions stay until then: the
  // window would get smaller before the eyes of the user.
  function act({ does }: ExtensionAction) {
    if ("open" in does) void openFromExtension(name, does.open);
    else if ("copy" in does)
      void take(() => takeAnswer(does.copy, "copy"), { surely: true }).then(close);
    else void runScript(does.run);
  }

  async function runScript(script: string[]) {
    const coming = run(script);
    if (!coming) return;
    close();
    awaited.current = script;
    const came = await coming;
    if (awaited.current !== script) return;
    awaited.current = undefined;
    // They can be open again by now, over a list that something else takes the place of.
    close();
    onCame(script, came);
  }

  function enter() {
    if (actions.length > 0) act(actions[0]);
  }

  // A row with one action has nothing more to list.
  function toggle() {
    if (actions.length > 1) setOpen(open ? undefined : selected);
  }

  return { actions, open, act, enter, toggle, close, leave };
}
