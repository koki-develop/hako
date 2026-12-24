// How large the page asks the window to be, in points: as tall as the launcher, whose
// material ends there, and with this much room below it for what shows outside it, where
// the window is clear.
export type WindowSize = { height: number; below: number };

// The line around the actions is drawn outside them.
const EDGE = 1;

export function sizeOf(root: HTMLElement): WindowSize {
  const height = Math.ceil(root.getBoundingClientRect().height);
  const actions = root.querySelector('[data-actions="below"] > .actions');
  const below = actions ? Math.ceil(actions.getBoundingClientRect().bottom) + EDGE - height : 0;
  return { height, below };
}
