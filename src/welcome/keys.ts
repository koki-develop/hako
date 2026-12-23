// The keys of a hotkey, one by one.

export const modifiers = ["control", "option", "shift", "command"] as const;
export type Modifier = (typeof modifiers)[number];

const signs: Record<string, Modifier> = {
  "⌃": "control",
  "⌥": "option",
  "⇧": "shift",
  "⌘": "command",
};

export type Keys = { held: Modifier[]; last: string };

// The keys in what a hotkey reads as, such as "⌃ ⌥ Space". The name of the key
// pressed with the others can have a space in it, as "テンキー 1" does.
export function keysOf(hotkey: string): Keys {
  const parts = hotkey.split(" ");
  const held: Modifier[] = [];
  while (parts.length > 1 && parts[0] in signs) held.push(signs[parts.shift() as string]);
  return { held, last: parts.join(" ") };
}
