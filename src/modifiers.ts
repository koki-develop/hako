// The keys held down with another, in the order macOS writes them.

export const modifiers = ["control", "option", "shift", "command"] as const;
export type Modifier = (typeof modifiers)[number];

export const signs: Record<Modifier, string> = {
  control: "⌃",
  option: "⌥",
  shift: "⇧",
  command: "⌘",
};
