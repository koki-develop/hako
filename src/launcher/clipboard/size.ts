// How large a copied image is shown beside the list. Nothing here draws.

import type { Picture } from "../backend";

export type Size = { width: number; height: number };

// The room for it, which is what style.css leaves inside `.whole`.
export const ROOM: Size = { width: 394, height: 262 };
// An image whose shorter side would be shorter than this to fit, such as a
// screenshot of a long page, says nothing that small.
const THIN = 80;

// An image fits in the room, and is no larger than it is with a pixel of its own on
// each of the screen, which has `density` of them to a point. One that would be too
// thin fits by its shorter side alone, and is scrolled.
export function sizeOf({ width, height }: Picture, density: number): Size {
  const across = Math.min(1 / density, ROOM.width / width);
  const down = Math.min(1 / density, ROOM.height / height);
  const fits = Math.min(across, down);
  const isThin = Math.min(width, height) * fits < THIN;
  const scale = isThin ? Math.max(across, down) : fits;
  return { width: Math.round(width * scale), height: Math.round(height * scale) };
}
