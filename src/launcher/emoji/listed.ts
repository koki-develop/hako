// The emoji as the screen has them: in their sections, with which one is selected.

import type { Emoji, EmojiHeading, EmojiSection } from "../backend";
import { laidOut, started, type View } from "./grid";

export type Listed = { sections: EmojiSection[]; view: View };

// A new list, which starts at the top with its first emoji selected.
export function fresh(sections: EmojiSection[]): Listed {
  const groups = sections.map(({ heading, emoji }) => ({
    headed: heading !== null,
    count: emoji.length,
  }));
  return { sections, view: started(laidOut(groups)) };
}

export type Selected = { heading: EmojiHeading | null; emoji: Emoji };

// The selected one, or nothing when there is none.
export function selectedOf({ sections, view }: Listed): Selected | undefined {
  let at = view.selected;
  for (const { heading, emoji } of sections) {
    if (at < emoji.length) return { heading, emoji: emoji[at] };
    at -= emoji.length;
  }
  return undefined;
}

// The id an emoji has in the page. One that is used often is in its own group too, so the
// heading is in it.
export function cellId(heading: EmojiHeading | null, { text }: Emoji): string {
  return `emoji-${heading ?? "found"}-${text}`;
}
