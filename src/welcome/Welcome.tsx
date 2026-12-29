import { useEffect, useState } from "react";

import { windowReady } from "../shared/page/backend";
import { usePermissions } from "../shared/page/usePermissions";
import { useSettings } from "../shared/page/useSettings";
import { Mark } from "../shared/ui/Mark";
import { onWelcomeFinish, welcomeFinished, welcomeShows } from "./backend";
import { type ScreenKey, screensFor } from "./screens";
import { Steps } from "./Steps";

// How long the end shows once the hotkey was pressed: the square turns and gets
// its check mark (0.54 s, in screen.css), which stays for a moment.
const CHECKED_MS = 540;
const STAYS_MS = 600;

type Shown = { key: ScreenKey; moves: number };

// The window of the first start: one screen after another on the left, with how
// far the user is above it, which the mark on the right says too.
function Welcome() {
  const { read, values, change, hotkeysChosen } = useSettings();
  // The screen that shows, and how many times the user went to another.
  const [{ key, moves }, setShown] = useState<Shown>({ key: "hello", moves: 0 });
  const [answered, setAnswered] = useState(false);
  const [finishing, setFinishing] = useState(false);
  // Rust says why when they cannot be read. What needs one asks for it later.
  const permissions = usePermissions(key === "permissions");
  const screens = screensFor(permissions.lacked);
  const at = screens.findIndex((screen) => screen.key === key);
  const { asksForHotkey, Page } = screens[at];
  // What a screen waited for can come once the user has left it.
  const goTo = (screen: number) => {
    const next = { key: screens[screen].key, moves: moves + 1 };
    setShown((now) => (now.moves === moves ? next : now));
  };

  useEffect(() => {
    void welcomeShows(asksForHotkey);
  }, [asksForHotkey]);

  useEffect(() => {
    const listening = onWelcomeFinish(() => setFinishing(true));
    return () => void listening.then((stop) => stop());
  }, []);

  useEffect(() => {
    if (!finishing) return;
    const still = matchMedia("(prefers-reduced-motion: reduce)").matches;
    const timer = setTimeout(
      () => void welcomeFinished(),
      still ? STAYS_MS : CHECKED_MS + STAYS_MS,
    );
    return () => clearTimeout(timer);
  }, [finishing]);

  // The window is out of sight until then, so it never shows half filled.
  useEffect(() => {
    if (read && permissions.read) void windowReady();
  }, [read, permissions.read]);

  // Until it is asked for, the hotkey is not taken from the page, and WebKit
  // presses the button that has the keyboard with Space whatever is held too.
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      const held = event.ctrlKey || event.altKey || event.metaKey;
      if (event.code === "Space" && held) event.preventDefault();
    };
    addEventListener("keydown", onKey);
    return () => removeEventListener("keydown", onKey);
  }, []);

  return (
    <main className="welcome">
      <div className="title-bar" data-tauri-drag-region />
      {at > 0 && <Steps at={finishing ? screens.length - 1 : at - 1} all={screens.length - 1} />}
      <div className="screen" data-first={moves === 0} inert={finishing}>
        <Page
          key={key}
          values={values}
          change={change}
          hotkeysChosen={hotkeysChosen}
          permissions={permissions}
          answered={answered}
          onAnswered={() => setAnswered(true)}
          next={() => goTo(at + 1)}
          back={() => goTo(at - 1)}
        />
      </div>
      <Mark done={finishing ? screens.length : at} all={screens.length} />
    </main>
  );
}

export default Welcome;
