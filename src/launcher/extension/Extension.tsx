import { useCallback, useRef, useState } from "react";

import { type Came, leaveExtension, runExtensionAction, stopExtensionSearch } from "../backend";
import type { WindowSize } from "../windowSize";
import { ask, type FirstExtension, orFailed } from "./ask";
import { ExtensionList } from "./ExtensionList";

import "./style.css";

// A list of the extension: the one it starts with, or one that an action `run` opened. What it
// shows first `came`, or is still `coming`.
type Level = { run: string[] | null; came: Came | undefined; coming?: Promise<Came> };

type Props = {
  first: FirstExtension;
  // Whether the launcher is on the screen.
  visible: boolean;
};

// The screen of an extension. An action can open another list over the one it is in, which stays
// in the page out of sight, so that the user goes back to it as it was, and from the first to the
// items. Nothing of it stays in the page once that turns away, as this is taken out of it then.
export function Extension({ first, visible }: Props) {
  const { extension, turn } = first;
  const { name } = extension;
  const [levels, setLevels] = useState<Level[]>([
    { run: null, came: first.came, coming: first.came ? undefined : first.coming },
  ]);
  // The number of the latest search. The page asked for the first as it turned.
  const count = useRef(1);
  // The size the window has, once a list was drawn.
  const size = useRef<WindowSize>(undefined);

  const search = useCallback(
    (run: string[] | null, text: string) => ask(name, run, text, [turn, ++count.current]),
    [name, turn],
  );
  const stop = useCallback(() => void stopExtensionSearch([turn, ++count.current]), [turn]);
  const runScript = useCallback(
    (script: string[]) => orFailed(runExtensionAction(name, script, turn)),
    [name, turn],
  );

  function goBack() {
    if (levels.length > 1) setLevels(levels.slice(0, -1));
    else void leaveExtension();
  }

  return levels.map(({ run, came, coming }, index) => (
    <ExtensionList
      // Lists come and go at the end alone.
      // oxlint-disable-next-line react/no-array-index-key
      // react-doctor-disable-next-line react-doctor/no-array-index-as-key
      key={index}
      id={`extension-${index}`}
      extension={extension}
      came={came}
      coming={coming}
      showing={index === levels.length - 1}
      visible={visible}
      size={size}
      search={(text) => search(run, text)}
      stop={stop}
      run={runScript}
      onOpened={(script, shows) =>
        setLevels((current) => [...current, { run: script, came: shows }])
      }
      onBack={goBack}
    />
  ));
}
