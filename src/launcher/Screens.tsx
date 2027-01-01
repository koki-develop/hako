import { useEffect, useLayoutEffect, useRef, useState } from "react";

import {
  type ExtensionToGo,
  type EmojiSection,
  hideLauncher,
  launcherTurned,
  leaveClipboard,
  leaveEmoji,
  onClipsChanged,
  onLauncherHidden,
  onLauncherShown,
  onLauncherTurn,
  onUninstallChanged,
  readExtensionUninstall,
  readUninstall,
  searchEmoji,
  type Turn,
} from "./backend";
import { Clipboard } from "./clipboard/Clipboard";
import { oncePictured, readFirst } from "./clipboard/first";
import type { First } from "./clipboard/useWhole";
import { EmojiScreen } from "./emoji/EmojiScreen";
import { type FirstExtension, readFirst as readExtension } from "./extension/ask";
import { Extension } from "./extension/Extension";
import Launcher, { type LauncherHandle } from "./Launcher";
import { type FirstUninstall, Uninstall } from "./uninstall/Uninstall";
import { UninstallExtension } from "./uninstall/UninstallExtension";
import { sizeOf } from "./windowSize";

type Screen =
  | { of: "items"; round: number }
  | { of: "clipboard"; round: number; first: First; back: boolean }
  | { of: "emoji"; round: number; first: EmojiSection[]; back: boolean }
  | { of: "uninstall"; round: number; first: FirstUninstall }
  | { of: "extension"; round: number; first: FirstExtension }
  | { of: "uninstallExtension"; round: number; extension: ExtensionToGo };

// The screens of the launcher, one at a time in its window: the items, which the
// page starts with, the clipboard history, the emoji, uninstalling an app, an extension, and
// uninstalling an extension. Rust says when to turn to one. The page turns once it has what
// that screen shows first, and says so: Rust shows the window once that is drawn, as macOS
// shows it with what the page drew last. From a screen the user chose in the items they go
// back to them, so what they typed there stays until the window hides.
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
      const next = await read(to, round, back);
      if (latest.current !== round || !next) return;
      // Where the window has room for the actions it is clear, and the screen would show there.
      await itemsRef.current?.closeActions();
      if (latest.current !== round) return;
      // What an input method composes is typed first, and not lost with the input.
      if (document.activeElement instanceof HTMLElement) document.activeElement.blur();
      // The text stays for when the user goes back.
      if (!back) itemsRef.current?.empty();
      setScreen(next);
    }

    function read(to: Exclude<Turn["to"], "items">, round: number, back: boolean) {
      if (to === "uninstall") return readUninstalling(round, uninstallChanged.current);
      if (to === "extension") return readOpened(round);
      if (to === "uninstallExtension") return readToGo(round);
      if (to === "emoji") return readEmoji(round, back);
      return readHistory(round, changed.current, back);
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
    oncePictured(root, () => void launcherTurned(round, size));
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
      {screen.of === "emoji" && (
        <EmojiScreen
          key={screen.round}
          first={screen.first}
          visible={visible}
          onEscape={() => void (screen.back ? leaveEmoji() : hideLauncher())}
          back={screen.back}
        />
      )}
      {screen.of === "uninstall" && (
        <Uninstall key={screen.round} first={screen.first} changes={uninstallChanges} />
      )}
      {screen.of === "extension" && (
        <Extension key={screen.round} first={screen.first} visible={visible} />
      )}
      {screen.of === "uninstallExtension" && (
        <UninstallExtension key={screen.round} extension={screen.extension} />
      )}
    </div>
  );
}

// The screen of the history, with what it shows first.
async function readHistory(round: number, changes: number, back: boolean): Promise<Screen> {
  return { of: "clipboard", round, back, first: await readFirst(round, changes) };
}

// The screen of the emoji, with all of them.
async function readEmoji(round: number, back: boolean): Promise<Screen> {
  return { of: "emoji", round, back, first: await searchEmoji("") };
}

// The screen of the app that is uninstalled, or nothing when none is any more.
async function readUninstalling(round: number, changes: number): Promise<Screen | undefined> {
  const read = await readUninstall();
  return read ? { of: "uninstall", round, first: { changes, read } } : undefined;
}

// The screen of the extension that was opened, or nothing when none is any more.
async function readOpened(round: number): Promise<Screen | undefined> {
  const first = await readExtension(round);
  return first && { of: "extension", round, first };
}

// The question whether to uninstall an extension, or nothing when it is not asked any more.
async function readToGo(round: number): Promise<Screen | undefined> {
  const extension = await readExtensionUninstall();
  return extension ? { of: "uninstallExtension", round, extension } : undefined;
}
