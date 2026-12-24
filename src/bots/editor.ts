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
  focus: () => void;
  destroy: () => void;
};

type EditorProps = { label: string; onText: (text: string) => void; onSend: () => void };

export function edit(place: HTMLElement, { label, onText, onSend }: EditorProps): Editor {
  const view = new EditorView(place, {
    state: stateOf(""),
    attributes: { role: "textbox", "aria-multiline": "true", "aria-label": label },
    handleKeyDown(_, event) {
      // The Return that ends a conversion is not one to send with.
      if (event.key !== "Enter" || event.shiftKey || isComposing(event)) return false;
      if (!event.repeat) onSend();
      return true;
    },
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
  return {
    text: () => textOf(view.state.doc),
    begin(text) {
      view.updateState(stateOf(text));
      onText(text);
    },
    focus: () => view.focus(),
    destroy: () => view.destroy(),
  };
}
