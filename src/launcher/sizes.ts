import type { CSSProperties } from "react";

import { MAX_HEIGHT, PADDING_BOTTOM, PADDING_TOP, ROW_HEIGHT } from "./list";

// The sizes the list, and what is in its place, are drawn with. They come from where
// the list's scrolling is worked out.
export const LIST_SIZES = {
  "--list-height": `${MAX_HEIGHT}px`,
  "--list-padding-top": `${PADDING_TOP}px`,
  "--list-padding-bottom": `${PADDING_BOTTOM}px`,
  "--row-height": `${ROW_HEIGHT}px`,
} as CSSProperties;
