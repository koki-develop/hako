// The categories of the settings, in the order the sidebar lists them. A
// category is a component in a file of its own and one entry here.

import type { ComponentType } from "react";

import type { Values } from "../backend";
import type { Settings } from "../useSettings";
import Apps from "./Apps";
import ClipboardHistory from "./ClipboardHistory";
import General from "./General";
import Windows from "./Windows";

// What the page of a category gets: its name, the settings, and how to change them.
export type CategoryProps = { name: string } & Pick<
  Settings,
  "values" | "change" | "hotkeysChosen" | "readAgain"
>;

export type Category = {
  key: string;
  name: string;
  // The strokes of its icon, 16 by 16.
  icon: string;
  Page: ComponentType<CategoryProps>;
  // Whether there is anything in it on this Mac. Without it, there is.
  isThere?: (values: Values) => boolean;
};

export const categories: readonly [Category, ...Category[]] = [
  {
    key: "general",
    name: "一般",
    icon: "M10.3 8a2.3 2.3 0 1 1-4.6 0a2.3 2.3 0 1 1 4.6 0M12.7 8a4.7 4.7 0 1 1-9.4 0a4.7 4.7 0 1 1 9.4 0M8 1.6v1.7M8 12.7v1.7M1.6 8h1.7M12.7 8h1.7M3.5 3.5l1.2 1.2M11.3 11.3l1.2 1.2M12.5 3.5l-1.2 1.2M4.7 11.3l-1.2 1.2",
    Page: General,
  },
  {
    key: "apps",
    name: "アプリ",
    icon: "M3.2 2h2.4a1.2 1.2 0 0 1 1.2 1.2v2.4a1.2 1.2 0 0 1-1.2 1.2H3.2A1.2 1.2 0 0 1 2 5.6V3.2A1.2 1.2 0 0 1 3.2 2M10.4 2h2.4A1.2 1.2 0 0 1 14 3.2v2.4a1.2 1.2 0 0 1-1.2 1.2h-2.4a1.2 1.2 0 0 1-1.2-1.2V3.2A1.2 1.2 0 0 1 10.4 2M3.2 9.2h2.4a1.2 1.2 0 0 1 1.2 1.2v2.4A1.2 1.2 0 0 1 5.6 14H3.2A1.2 1.2 0 0 1 2 12.8v-2.4a1.2 1.2 0 0 1 1.2-1.2M10.4 9.2h2.4a1.2 1.2 0 0 1 1.2 1.2v2.4a1.2 1.2 0 0 1-1.2 1.2h-2.4a1.2 1.2 0 0 1-1.2-1.2v-2.4a1.2 1.2 0 0 1 1.2-1.2",
    Page: Apps,
  },
  {
    key: "clipboardHistory",
    name: "クリップボード履歴",
    icon: "M5.6 2.9H4.4A1.4 1.4 0 0 0 3 4.3v8.3A1.4 1.4 0 0 0 4.4 14h7.2a1.4 1.4 0 0 0 1.4-1.4V4.3a1.4 1.4 0 0 0-1.4-1.4h-1.2M6.6 1.7h2.8a1 1 0 0 1 1 1v.7a1 1 0 0 1-1 1H6.6a1 1 0 0 1-1-1v-.7a1 1 0 0 1 1-1M5.7 7.6h4.6M5.7 10.4h4.6",
    Page: ClipboardHistory,
  },
  {
    key: "windows",
    name: "ウィンドウ",
    icon: "M3.4 2.8h9.2A1.4 1.4 0 0 1 14 4.2v7.6a1.4 1.4 0 0 1-1.4 1.4H3.4A1.4 1.4 0 0 1 2 11.8V4.2a1.4 1.4 0 0 1 1.4-1.4M2 6h12",
    Page: Windows,
    isThere: ({ hotkeys }) => hotkeys.switcher !== undefined,
  },
];
