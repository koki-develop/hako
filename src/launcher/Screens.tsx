import { useEffect, useLayoutEffect, useRef, useState } from "react";

import { loaded } from "../loaded";
import {
  firstClips,
  launcherTurned,
  onClipsChanged,
  onLauncherHidden,
  onLauncherShown,
  onLauncherTurn,
  readClip,
  type Turn,
} from "./backend";
import { Clipboard } from "./clipboard/Clipboard";
import type { First } from "./clipboard/useWhole";
import Launcher, { type LauncherHandle } from "./Launcher";

// How long the page waits for the pictures of the history before it shows without
// them.
const PICTURE_WAIT_MS = 100;

type Screen = { of: "items"; round: number } | { of: "clipboard"; round: number; first: First };

// The screens of the launcher, one at a time in its window: the items, which the
// page starts with, and the clipboard history. Rust says when to turn to one. The
// page turns once it has what that screen shows first, and says so: Rust shows the
// window once that is drawn, as macOS shows it with what the page drew last.
export function Screens() {
  const [screen, setScreen] = useState<Screen>({ of: "items", round: 0 });
  const [visible, setVisible] = useState(false);
  const rootRef = useRef<HTMLDivElement>(null);
  const itemsRef = useRef<LauncherHandle>(null);
  // The latest turn asked for. An earlier one that comes to its end is dropped.
  const latest = useRef(0);
  // How often the history has changed. It is counted here, so that no change is missed
  // while the page turns.
  const [changes, setChanges] = useState(0);
  const changed = useRef(0);

  useEffect(() => {
    async function turn({ to, round }: Turn) {
      latest.current = round;
      if (to === "items") {
        setScreen({ of: "items", round });
        return;
      }
      const first = await readFirst(round, changed.current, Date.now());
      if (latest.current !== round) return;
      itemsRef.current?.empty();
      setScreen({ of: "clipboard", round, first });
    }

    const listening = Promise.all([
      onLauncherTurn((asked) => void turn(asked)),
      onLauncherShown(() => setVisible(true)),
      onLauncherHidden(() => setVisible(false)),
      onClipsChanged(() => setChanges(++changed.current)),
    ]);
    return () => void listening.then((stops) => stops.forEach((stop) => stop()));
  }, []);

  // The page has the screen now, and its height.
  const { round } = screen;
  useLayoutEffect(() => {
    const root = rootRef.current;
    if (!root || round === 0) return;
    const height = Math.ceil(root.getBoundingClientRect().height);
    const pictures = Array.from(root.querySelectorAll<HTMLImageElement>(".clipboard img"));
    if (pictures.length === 0) void launcherTurned(round, height);
    else void loaded(pictures, PICTURE_WAIT_MS).then(() => launcherTurned(round, height));
  }, [round]);

  return (
    <div ref={rootRef}>
      <Launcher ref={itemsRef} showing={screen.of === "items"} />
      {screen.of === "clipboard" && (
        <Clipboard key={screen.round} first={screen.first} changes={changes} visible={visible} />
      )}
    </div>
  );
}

async function readFirst(round: number, changes: number, turnedAt: number): Promise<First> {
  const clips = await firstClips(round);
  const latest = clips.state === "read" ? clips.clips[0] : undefined;
  return {
    changes,
    turnedAt,
    clips,
    read: latest && { id: latest.id, clip: await readClip(latest.id, "") },
  };
}
