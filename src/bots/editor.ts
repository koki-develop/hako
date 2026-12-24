// The box the user writes in, on ProseMirror: a plain text whose lines are paragraphs.
// Pictures and files are to go in between the letters, which a <textarea> cannot have.

import { baseKeymap, splitBlock } from "prosemirror-commands";
import { history, redo, undo } from "prosemirror-history";
import { keymap } from "prosemirror-keymap";
import { Fragment, type Node, Schema, Slice } from "prosemirror-model";
import { EditorState, Selection } from "prosemirror-state";
import { EditorView } from "prosemirror-view";

import { isComposing } from "../keys";

const schema = new Schema({
  nodes: {
    doc: { content: "line+" },
    line: { content: "text*", toDOM: () => ["p", 0], parseDOM: [{ tag: "p" }] },
    text: {},
  },
});

function linesOf(text: string): Node[] {
  return text
    .split(/\r\n?|\n/)
    .map((line) => schema.node("line", null, line === "" ? [] : [schema.text(line)]));
}

function stateOf(text: string): EditorState {
  const doc = schema.node("doc", null, linesOf(text));
  const keys = keymap({
    "Shift-Enter": splitBlock,
    "Mod-z": undo,
    "Shift-Mod-z": redo,
  });
  const selection = Selection.atEnd(doc);
  return EditorState.create({ doc, selection, plugins: [history(), keys, keymap(baseKeymap)] });
}

function textOf(doc: Node): string {
  return doc.textBetween(0, doc.content.size, "\n");
}

export type Editor = {
  text: () => string;
  // Begins with this text, with nothing to undo.
  begin: (text: string) => void;
  // Puts this text above what is there. It is not undone with what the user wrote.
  putAbove: (text: string) => void;
  focus: () => void;
  // Says this besides its label while it is empty.
  hint: (hint: string | null) => void;
  destroy: () => void;
};

type EditorProps = {
  label: string;
  onText: (text: string) => void;
  // Whether the user converts something.
  onComposing: (composing: boolean) => void;
  onSend: () => void;
  // On ⌘Return.
  onNow: () => void;
  // These answer with whether they did anything: on Escape, and on the key that goes
  // to what is above.
  onEscape: () => boolean;
  onUp: () => boolean;
  // On the up arrow in the empty box.
  onAbove: () => void;
};

export function edit(place: HTMLElement, props: EditorProps): Editor {
  const { label, onText, onComposing, onSend, onNow, onEscape, onUp, onAbove } = props;
  const attributes: Record<string, string> = {
    role: "textbox",
    "aria-multiline": "true",
    "aria-label": label,
  };
  const view = new EditorView(place, {
    state: stateOf(""),
    attributes,
    // Every line stays, also an empty one, and nothing of how it looked.
    handlePaste(view, event) {
      const text = event.clipboardData?.getData("text/plain");
      if (!text) return true;
      const lines = new Slice(Fragment.from(linesOf(text)), 1, 1);
      view.dispatch(view.state.tr.replaceSelection(lines).scrollIntoView());
      return true;
    },
    clipboardTextSerializer: ({ content }) => content.textBetween(0, content.size, "\n"),
    dispatchTransaction(transaction) {
      view.updateState(view.state.apply(transaction));
      if (transaction.docChanged) onText(textOf(view.state.doc));
    },
  });
  // Before ProseMirror, which leaves every Return right after a conversion to WebKit. One
  // that ends a conversion is no Return to send with, and one with ⌘ is for something else.
  const onKeyDown = (event: KeyboardEvent) => {
    if (isComposing(event)) {
      if (event.key === "Enter" && !event.shiftKey) event.stopPropagation();
      return;
    }
    // A key held down may have closed something first.
    if (event.key === "Escape" && !event.repeat && onEscape()) event.preventDefault();
    if (event.key === "Tab" && event.shiftKey && onUp()) event.preventDefault();
    const isUp = event.key === "ArrowUp" && !event.metaKey && !event.altKey && !event.shiftKey;
    if (isUp && textOf(view.state.doc) === "") {
      event.preventDefault();
      onAbove();
    }
    if (event.key !== "Enter" || event.shiftKey) return;
    event.stopPropagation();
    event.preventDefault();
    if (event.repeat || event.ctrlKey || event.altKey) return;
    if (event.metaKey) onNow();
    else onSend();
  };
  place.addEventListener("keydown", onKeyDown, true);
  // ProseMirror takes in what was converted a moment after it ended.
  let ending: ReturnType<typeof setTimeout> | undefined;
  const onEnd = () => {
    if (view.composing) ending = setTimeout(onEnd, 10);
    else onComposing(false);
  };
  const onStart = () => {
    clearTimeout(ending);
    onComposing(true);
  };
  place.addEventListener("compositionstart", onStart);
  place.addEventListener("compositionend", onEnd);
  return {
    text: () => textOf(view.state.doc),
    begin(text) {
      view.updateState(stateOf(text));
      onText(text);
    },
    putAbove(text) {
      const { doc } = view.state;
      const tr = view.state.tr.setMeta("addToHistory", false);
      if (textOf(doc).trim() === "") {
        const all = tr.replaceWith(0, doc.content.size, linesOf(text));
        view.dispatch(all.setSelection(Selection.atEnd(all.doc)).scrollIntoView());
      } else {
        view.dispatch(tr.insert(0, linesOf(text)));
      }
    },
    focus() {
      view.focus();
      view.dispatch(view.state.tr.scrollIntoView());
    },
    hint(hint) {
      const now = { ...attributes };
      if (hint !== null) now["aria-placeholder"] = hint;
      view.setProps({ attributes: now });
    },
    destroy() {
      clearTimeout(ending);
      place.removeEventListener("keydown", onKeyDown, true);
      place.removeEventListener("compositionstart", onStart);
      place.removeEventListener("compositionend", onEnd);
      view.destroy();
    },
  };
}
