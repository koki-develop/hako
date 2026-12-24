import type { Heard, List } from "./backend";

// The list after what Rust told. One that is over tells of nothing any more: what comes late of it
// is of no list, or of another one.
export function next(list: List | null, heard: Heard): List | null {
  switch (heard.kind) {
    case "draw":
      return heard;
    case "over":
      return null;
    case "choose":
      if (list?.round !== heard.round) return list;
      return { ...list, chosen: heard.chosen, scrolled: heard.scrolled };
    case "picture":
      if (!list) return null;
      return {
        ...list,
        tiles: list.tiles.map((tile) =>
          tile.id === heard.id ? { ...tile, picture: heard.picture } : tile,
        ),
      };
  }
}
