import { expect, test } from "vitest";

import { keysOf } from "./hotkey";

test.each([
  ["⌥ Space", ["option"], "Space"],
  ["⌃ ⇧ K", ["control", "shift"], "K"],
  ["⌃ ⌥ ⇧ ⌘ テンキー 5", ["control", "option", "shift", "command"], "テンキー 5"],
  ["⌘ キー 10", ["command"], "キー 10"],
  ["F5", [], "F5"],
  // A layout can have one of the signs on a key.
  ["⌘ ⌃", ["command"], "⌃"],
])("takes %s apart", (hotkey, held, last) => {
  expect(keysOf(hotkey)).toEqual({ held, last });
});
