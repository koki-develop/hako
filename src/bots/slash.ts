// The `/` that the user writes a command or a skill after, in the box to write in.
// Nothing here draws or asks anything.

import { closeHistory, isHistoryTransaction } from "prosemirror-history";
import { type EditorState, Plugin, TextSelection, type Transaction } from "prosemirror-state";

export type Slash = {
  // Where it is.
  from: number;
  // What is between it and the caret.
  typed: string;
  // Whether the text starts with it. Only then is it a command for Claude Code.
  first: boolean;
};

type Slashes = {
  // The one there is something to offer after.
  now: Slash | null;
  // Where the one is that the user shut that for.
  shut: number | null;
};

// Has nothing offered any more. After the slash that is `shut` only when it is written anew.
type Close = { shut: boolean };

// Stands for what is no text, such as an image. It takes one place, as that does.
const OTHER = "\ufffc";

const NOTHING: Slashes = { now: null, shut: null };

export const slash: Plugin<Slashes> = new Plugin<Slashes>({
  state: {
    init: () => NOTHING,
    apply(tr, before, _, state) {
      const close = tr.getMeta(slash) as Close | undefined;
      if (close) return { now: null, shut: close.shut ? before.now!.from : before.shut };
      const shut = moved(before.shut, tr);
      const now = atCaret(state);
      if (now === null || now.from === shut) return { now: null, shut };
      const isOpen = now.from === moved(before.now?.from ?? null, tr);
      if (!isOpen && !isWritten(tr)) return { now: null, shut };
      return { now: isSame(now, before.now) ? before.now : now, shut };
    },
  },
});

export function shut(state: EditorState): Transaction {
  return state.tr.setMeta(slash, { shut: true } satisfies Close);
}

// For when the box loses the keyboard.
export function close(state: EditorState): Transaction {
  return state.tr.setMeta(slash, { shut: false } satisfies Close);
}

// Puts this name in the place of what is between the slash and the caret. What is after
// the caret stays.
export function pick(state: EditorState, name: string): Transaction {
  const { from } = slash.getState(state)!.now!;
  const { $from: caret } = state.selection;
  const { parent, parentOffset } = caret;
  const has = /^\s/.test(parent.textBetween(parentOffset, parent.content.size, null, OTHER));
  // It can be a full-width one, which Claude Code does not know.
  const tr = state.tr.insertText(`/${name}${has ? "" : " "}`, from, caret.pos);
  const after = TextSelection.create(tr.doc, from + name.length + 2);
  return closeHistory(tr.setSelection(after)).scrollIntoView();
}

function atCaret({ selection }: EditorState): Slash | null {
  if (!selection.empty) return null;
  const { $from: caret } = selection;
  const before = caret.parent.textBetween(0, caret.parentOffset, null, OTHER);
  const word = /(?:^|\s)[/／]([^\s\ufffc]*)$/.exec(before);
  if (!word) return null;
  const typed = word[1];
  const from = caret.pos - typed.length - 1;
  return { from, typed, first: from === 1 };
}

// Not what came back with ⌘Z or from the queue.
function isWritten(tr: Transaction): boolean {
  return tr.docChanged && !isHistoryTransaction(tr) && tr.getMeta("addToHistory") !== false;
}

// Where what was there is now, unless it is gone.
function moved(from: number | null, tr: Transaction): number | null {
  if (from === null) return null;
  const { pos, deletedAfter } = tr.mapping.mapResult(from, 1);
  return deletedAfter ? null : pos;
}

function isSame(one: Slash, other: Slash | null): boolean {
  return one.from === other?.from && one.typed === other.typed && one.first === other.first;
}
