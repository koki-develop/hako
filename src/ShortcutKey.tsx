import { inWords } from "./hotkey";
import { shownKeys, type Shortcut } from "./shortcuts";
import { Spoken } from "./Spoken";

// The key that does something, beside what it does. It is shown in the signs of macOS and
// read in words.
export function ShortcutKey({ shortcut }: { shortcut: Shortcut }) {
  const keys = shownKeys(shortcut);
  return (
    <>
      {/* Drawn as nothing, and read as the space between the two. */}{" "}
      <Spoken className="action-key" words={inWords(keys.join(" "))}>
        {keys.join("")}
      </Spoken>
    </>
  );
}
