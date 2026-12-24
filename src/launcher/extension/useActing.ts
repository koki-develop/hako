import { useCallback, useRef, useState } from "react";

import { type Came, hideAfterExtension, runExtensionAction } from "../backend";
import { orFailed } from "./ask";

// Runs what the actions of an extension say, one at a time on its screen, whichever list they are
// in: pressing Enter again while one runs does nothing, as it can be what must not be done twice.
export function useActing(name: string, turn: number) {
  const [isActing, setIsActing] = useState(false);
  const isBusy = useRef(false);

  // Gives nothing while another script runs.
  const run = useCallback(
    (script: string[]): Promise<Came> | undefined => {
      if (isBusy.current) return undefined;
      isBusy.current = true;
      setIsActing(true);
      return orFailed(runExtensionAction(name, script)).then((came) => {
        isBusy.current = false;
        setIsActing(false);
        return came;
      });
    },
    [name],
  );

  // One was done with nothing to show: Rust hides the launcher, and none starts until it has.
  const finish = useCallback(() => {
    isBusy.current = true;
    void hideAfterExtension(turn);
  }, [turn]);

  return { run, isActing, finish };
}
