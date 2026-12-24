// The box the user writes in, on ProseMirror: a plain text whose lines are paragraphs.
// Pictures and files are to go in between the letters, which a <textarea> cannot have.

import { baseKeymap, splitBlock } from "prosemirror-commands";
import { history, redo, undo } from "prosemirror-history";
import { keymap } from "prosemirror-keymap";
import { Fragment, type Node, Schema, Slice } from "prosemirror-model";
import { EditorState, Selection } from "prosemirror-state";
import { EditorView } from "prosemirror-view";

import { isComposing } from "../keys";
import { close, pick, shut, type Slash, slash } from "./slash";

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
  const plugins = [history(), keys, keymap(baseKeymap), slash];
  return EditorState.create({ doc, selection, plugins });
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
  // Puts this name after the slash that something is offered for.
  pick: (name: string) => void;
  // Has nothing offered for that slash any more.
  shut: () => void;
  // Says that this list belongs to it, and this row of it is selected, by their IDs.
  offer: (offered: { list: string; row: string } | null) => void;
  destroy: () => void;
};

type EditorProps = {
  label: string;
  onText: (text: string) => void;
  // What there is to offer something for, not in the middle of a conversion.
  onSlash: (slash: Slash | null) => void;
  // On a key while there is. Answers with whether it was for that.
  onSlashKey: (event: KeyboardEvent, slash: Slash) => boolean;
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
  const { label, onText, onSlash, onSlashKey } = props;
  const { onComposing, onSend, onNow, onEscape, onUp, onAbove } = props;
  let hint: string | null = null;
  let offered: { list: string; row: string } | null = null;
  const attributes = () => {
    const all: Record<string, string> = { "aria-label": label };
    if (hint !== null) all["aria-placeholder"] = hint;
    // VoiceOver follows the selected row of a combo box, and not of a text box. The row
    // comes last, as WebKit looks at what the element is by then.
    if (offered === null) return { ...all, role: "textbox", "aria-multiline": "true" };
    return {
      ...all,
      role: "combobox",
      "aria-autocomplete": "list",
      "aria-haspopup": "listbox",
      "aria-expanded": "true",
      "aria-controls": offered.list,
      "aria-activedescendant": offered.row,
    };
  };
  const view = new EditorView(place, {
    state: stateOf(""),
    attributes: attributes(),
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
      tellOfSlash();
    },
  });
  let isConverting = false;
  // Nothing yet, so that it says so of what it begins with too.
  let told: Slash | null | undefined;
  const tellOfSlash = () => {
    if (isConverting) return;
    const { now } = slash.getState(view.state)!;
    if (now !== told) onSlash(now);
    told = now;
  };
  // Before ProseMirror, which leaves every Return right after a conversion to WebKit. One
  // that ends a conversion is no Return to send with, and one with ⌘ is for something else.
  const onKeyDown = (event: KeyboardEvent) => {
    if (isComposing(event)) {
      if (event.key === "Enter" && !event.shiftKey) event.stopPropagation();
      return;
    }
    const { now } = slash.getState(view.state)!;
    if (now && onSlashKey(event, now)) {
      event.stopPropagation();
      event.preventDefault();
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
    else {
      isConverting = false;
      onComposing(false);
      tellOfSlash();
    }
  };
  const onStart = () => {
    clearTimeout(ending);
    isConverting = true;
    onComposing(true);
  };
  place.addEventListener("compositionstart", onStart);
  place.addEventListener("compositionend", onEnd);
  const onBlur = () => {
    if (slash.getState(view.state)!.now) view.dispatch(close(view.state));
  };
  // WebKit says no `focusout` when another app comes to the front.
  place.addEventListener("blur", onBlur, true);
  const begin = (text: string) => {
    view.updateState(stateOf(text));
    onText(text);
    tellOfSlash();
  };
  return {
    text: () => textOf(view.state.doc),
    begin,
    putAbove(text) {
      if (textOf(view.state.doc).trim() === "") {
        begin(text);
        view.dispatch(view.state.tr.scrollIntoView());
      } else {
        const tr = view.state.tr.insert(0, linesOf(text));
        view.dispatch(tr.setMeta("addToHistory", false));
      }
    },
    focus() {
      // It would break off a conversion.
      if (view.hasFocus()) return;
      view.focus();
      view.dispatch(view.state.tr.scrollIntoView());
    },
    hint(now) {
      hint = now;
      view.setProps({ attributes: attributes() });
    },
    pick: (name) => view.dispatch(pick(view.state, name)),
    shut: () => view.dispatch(shut(view.state)),
    offer(now) {
      offered = now;
      view.setProps({ attributes: attributes() });
    },
    destroy() {
      clearTimeout(ending);
      place.removeEventListener("keydown", onKeyDown, true);
      place.removeEventListener("compositionstart", onStart);
      place.removeEventListener("compositionend", onEnd);
      place.removeEventListener("blur", onBlur, true);
      view.destroy();
    },
  };
}
