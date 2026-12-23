import { useEffect, useState } from "react";

import { readPermissions, windowReady } from "../backend";
import { Mark } from "../Mark";
import { useSettings } from "../useSettings";
import { onWelcomeFinish, welcomeFinished, welcomeShows } from "./backend";
import { screensFor } from "./screens";

// How long the end shows once the hotkey was pressed: the square turns and gets
// its check mark (0.54 s, in screen.css), which stays for a moment.
const CHECKED_MS = 540;
const STAYS_MS = 600;

// The window of the first start: one screen after another on the left, and on
// the right a mark that says how far the user is.
function Welcome() {
  const { read, values, change, hotkeysChosen } = useSettings();
  const [at, setAt] = useState(0);
  const [finishing, setFinishing] = useState(false);
  // Nothing until it is known.
  const [lacksPermission, setLacksPermission] = useState<boolean>();
  const screens = screensFor(lacksPermission ?? false);
  const { key, asksForHotkey, Page } = screens[at];

  useEffect(() => {
    void readPermissions()
      .then((permissions) => permissions.some(({ given }) => !given))
      // Rust says why. What needs one asks for it later.
      .catch(() => false)
      .then(setLacksPermission);
  }, []);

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
    if (read && lacksPermission !== undefined) void windowReady();
  }, [read, lacksPermission]);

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
      <div className="screen" data-first={at === 0} inert={finishing}>
        <Page
          key={key}
          values={values}
          change={change}
          hotkeysChosen={hotkeysChosen}
          next={() => setAt((now) => now + 1)}
        />
      </div>
      <Mark done={finishing ? screens.length : at} all={screens.length} />
    </main>
  );
}

export default Welcome;
