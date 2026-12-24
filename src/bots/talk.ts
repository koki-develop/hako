// The conversation that is open, as it is after each thing Rust tells of it. Nothing
// here draws or asks anything.

import type { Change, Item, News, State } from "./backend";

export type Talk = {
  bot: string;
  items: Item[];
  // What came so far of the answer that is on its way, which is below all items.
  writing: string;
  state: State;
};

// None until Rust told all of the one that was opened.
export function told(talk: Talk | null, open: string | null, news: News): Talk | null {
  if (news.bot !== open || news.type === "row") return talk;
  if (news.type === "opened") return { bot: news.bot, ...news.value };
  if (talk?.bot !== news.bot) return talk;
  if (news.type === "now") return { ...talk, state: news.value };
  return news.value.reduce(changed, talk);
}

function changed(talk: Talk, change: Change): Talk {
  const { items } = talk;
  switch (change.type) {
    case "add": {
      const { item, before } = change.value;
      const at = before === null ? -1 : items.findIndex(({ id }) => id === before);
      if (at < 0) return { ...talk, items: [...items, item] };
      return { ...talk, items: [...items.slice(0, at), item, ...items.slice(at)] };
    }
    case "replace": {
      const now = change.value;
      return { ...talk, items: items.map((item) => (item.id === now.id ? now : item)) };
    }
    case "remove":
      return { ...talk, items: items.filter(({ id }) => id !== change.value) };
    case "writes":
      return { ...talk, writing: talk.writing + change.value };
    case "written":
      return { ...talk, writing: "" };
  }
}

// With the items that come before the first one of it.
export function withEarlier(talk: Talk | null, bot: string, earlier: Item[]): Talk | null {
  if (talk?.bot !== bot) return talk;
  return { ...talk, items: [...earlier, ...talk.items] };
}
