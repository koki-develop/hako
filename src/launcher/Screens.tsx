import { useEffect, useLayoutEffect, useRef, useState } from "react";

import { loaded } from "../loaded";
import {
  firstClips,
  launcherTurned,
  onClipsChanged,
  onLauncherHidden,
  onLauncherShown,
  onLauncherTurn,
  onUninstallChanged,
  readClip,
  readUninstall,
  type Turn,
} from "./backend";
import { Clipboard } from "./clipboard/Clipboard";
import type { First } from "./clipboard/useWhole";
import Launcher, { type LauncherHandle } from "./Launcher";
import { type FirstUninstall, Uninstall } from "./uninstall/Uninstall";
import { sizeOf } from "./windowSize";

// How long the page waits for the pictures of the history before it shows without
// them.
const PICTURE_WAIT_MS = 100;

type Screen =
  | { of: "items"; round: number }
  | { of: "clipboard"; round: number; first: First }
  | { of: "uninstall"; round: number; first: FirstUninstall };

// The screens of the launcher, one at a time in its window: the items, which the
// page starts with, the clipboard history, and uninstalling an app. Rust says when
// to turn to one. The page turns once it has what that screen shows first, and says
// so: Rust shows the window once that is drawn, as macOS shows it with what the page
// drew last.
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
  // And how often what is being uninstalled has.
  const [uninstallChanges, setUninstallChanges] = useState(0);
  const uninstallChanged = useRef(0);

  useEffect(() => {
    async function turn({ to, round }: Turn) {
      latest.current = round;
      if (to === "items") {
        setScreen({ of: "items", round });
        return;
      }
      if (to === "uninstall") {
        const changes = uninstallChanged.current;
        const read = await readUninstall();
        if (latest.current !== round || !read) return;
        // The text stays, for when the user goes back.
        await itemsRef.current?.closeActions();
        if (latest.current !== round) return;
        setScreen({ of: "uninstall", round, first: { changes, read } });
        return;
      }
      const first = await readFirst(round, changed.current, Date.now());
      if (latest.current !== round) return;
      // Where the window has room for the actions it is clear, and this screen would show there.
      await itemsRef.current?.closeActions();
      if (latest.current !== round) return;
      itemsRef.current?.empty();
      setScreen({ of: "clipboard", round, first });
    }

    const listening = Promise.all([
      onLauncherTurn((asked) => void turn(asked)),
      onLauncherShown(() => setVisible(true)),
      onLauncherHidden(() => setVisible(false)),
      onClipsChanged(() => setChanges(++changed.current)),
      onUninstallChanged(() => setUninstallChanges(++uninstallChanged.current)),
    ]);
    return () => void listening.then((stops) => stops.forEach((stop) => stop()));
  }, []);

  // The page has the screen now, and its size.
  const { round } = screen;
  useLayoutEffect(() => {
    const root = rootRef.current;
    if (!root || round === 0) return;
    const size = sizeOf(root);
    const pictures = Array.from(root.querySelectorAll<HTMLImageElement>(".clipboard img"));
    if (pictures.length === 0) void launcherTurned(round, size);
    else void loaded(pictures, PICTURE_WAIT_MS).then(() => launcherTurned(round, size));
  }, [round]);

  return (
    <div ref={rootRef}>
      <Launcher ref={itemsRef} showing={screen.of === "items"} />
      {screen.of === "clipboard" && (
        <Clipboard key={screen.round} first={screen.first} changes={changes} visible={visible} />
      )}
      {screen.of === "uninstall" && (
        <Uninstall key={screen.round} first={screen.first} changes={uninstallChanges} />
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
