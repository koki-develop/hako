// The keys of a hotkey, one by one, for a page that draws each by itself.

import { type Modifier, modifiers, signs } from "./modifiers";

export type Keys = { held: Modifier[]; last: string };

// The keys in what a hotkey reads as, such as "⌃ ⌥ Space". The name of the key
// pressed with the others can have a space in it, as "テンキー 1" does.
export function keysOf(hotkey: string): Keys {
  const parts = hotkey.split(" ");
  const held: Modifier[] = [];
  while (parts.length > 1) {
    const modifier = modifiers.find((one) => signs[one] === parts[0]);
    if (!modifier) break;
    held.push(modifier);
    parts.shift();
  }
  return { held, last: parts.join(" ") };
}
