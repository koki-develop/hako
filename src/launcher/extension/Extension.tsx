import { useCallback, useRef, useState } from "react";

import { leaveExtension, stopExtensionSearch } from "../backend";
import type { WindowSize } from "../windowSize";
import type { Level } from "./answers";
import { ask, type FirstExtension } from "./ask";
import { ExtensionList } from "./ExtensionList";
import { useActing } from "./useActing";

import "./style.css";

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
  const size = useRef<WindowSize>({ height: 0, below: 0 });

  const search = useCallback(
    (run: string[] | null, text: string) => ask(name, run, text, [turn, ++count.current]),
    [name, turn],
  );
  const stop = useCallback(() => void stopExtensionSearch([turn, ++count.current]), [turn]);
  const { run, isActing, finish } = useActing(name, turn);

  function goBack() {
    if (levels.length === 1) {
      void leaveExtension();
      return;
    }
    setLevels(levels.slice(0, -1));
    levels[levels.length - 1].onLeft?.();
  }

  return levels.map((level, index) => (
    <ExtensionList
      // Lists come and go at the end alone.
      // oxlint-disable-next-line react/no-array-index-key
      // react-doctor-disable-next-line react-doctor/no-array-index-as-key
      key={index}
      id={`extension-${index}`}
      extension={extension}
      level={level}
      showing={index === levels.length - 1}
      visible={visible}
      size={size}
      search={search}
      stop={stop}
      run={run}
      isActing={isActing}
      onDone={finish}
      onOpened={(next) => setLevels((current) => [...current, next])}
      onBack={goBack}
    />
  ));
}
