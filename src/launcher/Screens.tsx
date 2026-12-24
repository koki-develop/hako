import { useEffect, useLayoutEffect, useRef, useState } from "react";

import { loaded } from "../loaded";
import {
  firstClips,
  hideLauncher,
  launcherTurned,
  leaveClipboard,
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
  | { of: "clipboard"; round: number; first: First; back: boolean }
  | { of: "uninstall"; round: number; first: FirstUninstall };

// The screens of the launcher, one at a time in its window: the items, which the
// page starts with, the clipboard history, and uninstalling an app. Rust says when
// to turn to one. The page turns once it has what that screen shows first, and says
// so: Rust shows the window once that is drawn, as macOS shows it with what the page
// drew last. From a screen the user chose in the items they go back to them, so what
// they typed there stays until the window hides.
export function Screens() {
  const [screen, setScreen] = useState<Screen>({ of: "items", round: 0 });
  const [visible, setVisible] = useState(false);
  const [shows, setShows] = useState(0);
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
    async function turn({ to, round, back }: Turn) {
      latest.current = round;
      if (to === "items") {
        setScreen({ of: "items", round });
        return;
      }
      const next =
        to === "uninstall"
          ? await readUninstalling(round, uninstallChanged.current)
          : await readHistory(round, changed.current, back);
      if (latest.current !== round || !next) return;
      // Where the window has room for the actions it is clear, and the screen would show there.
      await itemsRef.current?.closeActions();
      if (latest.current !== round) return;
      // The text stays for when the user goes back.
      if (!back) itemsRef.current?.empty();
      setScreen(next);
    }

    const listening = Promise.all([
      onLauncherTurn((asked) => void turn(asked)),
      onLauncherShown(() => {
        setVisible(true);
        setShows((count) => count + 1);
      }),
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
        <Clipboard
          key={screen.round}
          first={screen.first}
          changes={changes}
          visible={visible}
          shows={shows}
          onEscape={() => void (screen.back ? leaveClipboard() : hideLauncher())}
          back={screen.back}
        />
      )}
      {screen.of === "uninstall" && (
        <Uninstall key={screen.round} first={screen.first} changes={uninstallChanges} />
      )}
    </div>
  );
}

// The screen of the history, with what it shows first.
async function readHistory(round: number, changes: number, back: boolean): Promise<Screen> {
  const turnedAt = Date.now();
  const clips = await firstClips(round);
  const latest = clips.state === "read" ? clips.clips[0] : undefined;
  const read = latest && { id: latest.id, clip: await readClip(latest.id, "") };
  return { of: "clipboard", round, back, first: { changes, turnedAt, clips, read } };
}

// The screen of the app that is uninstalled, or nothing when none is any more.
async function readUninstalling(round: number, changes: number): Promise<Screen | undefined> {
  const read = await readUninstall();
  return read ? { of: "uninstall", round, first: { changes, read } } : undefined;
}
