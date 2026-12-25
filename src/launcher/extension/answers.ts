// What a list of an extension shows, and how it changes with what its script answers.
// Nothing here draws or asks anything.

import type { Came, ExtensionRow } from "../backend";
import { listed, type View } from "../list";

// A list of an extension: the one it starts with, or one that an action `run` opened. What it
// shows first `came`, or is still `coming`. `onLeft` is
// called as the user goes back from it.
export type Level = {
  run: string[] | null;
  came: Came | undefined;
  coming?: Promise<Came>;
  onLeft?: () => void;
};

// What came last, how many had come before it, and the list as it is seen. Nothing came
// while the first is waited for. It is `composed` when an input method still composed the text
// that it answers.
export type Listed = {
  came: Came | undefined;
  composed: boolean;
  number: number;
  view: View;
};

export function fresh(came: Came | undefined): Listed {
  return { came, composed: false, number: 0, view: listed(rowsOf(came).length) };
}

// The answer in the place of the one before, with its first row selected. All its rows are new,
// as nothing in them says that one is the same as before.
export function answered(current: Listed, came: Came, composed: boolean): Listed {
  return { ...fresh(came), composed, number: current.number + 1 };
}

export function rowsOf(came: Came | undefined): ExtensionRow[] {
  return came?.came === "screen" ? came.screen.rows : [];
}

export function selectedRow({ came, view }: Listed): ExtensionRow | undefined {
  return rowsOf(came)[view.selected];
}

// What is said in the place of the list. A kana being typed ends in a letter for a moment,
// which finds nothing, so that is said only of text that is not `composed`. A script
// that had nothing to show says nothing either.
export function saidOf({ came, composed }: Listed): string | undefined {
  switch (came?.came) {
    case "screen":
      return came.screen.rows.length > 0 || composed ? undefined : "見つかりません";
    case "failed":
      return came.said ?? "エラーが発生しました";
    case "timedOut":
      return "タイムアウトしました";
    default:
      return undefined;
  }
}
