// The box the user writes in, on ProseMirror: a plain text whose lines are paragraphs, with
// images and files in between the letters, which a <textarea> cannot have.

import { baseKeymap, splitBlock } from "prosemirror-commands";
import { dropCursor } from "prosemirror-dropcursor";
import { history, redo, undo } from "prosemirror-history";
import { keymap } from "prosemirror-keymap";
import { Fragment, type Node, Schema, Slice } from "prosemirror-model";
import { EditorState, Selection, type Transaction } from "prosemirror-state";
import { Decoration, DecorationSet, EditorView } from "prosemirror-view";

import { isComposing } from "../../shared/keys/keys";
import type { Part } from "../backend";
import { trimCaret } from "../caret";
import { type Draft, isBlank, type Loading, named, withoutLoading } from "./parts";
import { close, pick, shut, type Slash, slash } from "./slash";

const schema = new Schema({
  nodes: {
    doc: { content: "line+" },
    line: { content: "(text | attached)*", toDOM: () => ["p", 0], parseDOM: [{ tag: "p" }] },
    text: {},
    // An image or a file, or one that is loading.
    attached: { inline: true, atom: true, attrs: { part: {} }, toDOM: () => ["span"] },
  },
});

// What was copied here, as the clipboard has it besides the text. WebKit gives a type of
// its own only to the page that it is from.
const COPIED = "application/x-hako-said";

// What WebKit calls an image that is in no file.
const NAMELESS = /^image\.(?:png|jpeg|gif)$/;

function linesOf(draft: Draft): Node[] {
  const lines: Node[][] = [[]];
  for (const part of draft) {
    if (part.type !== "text" && part.type !== "command") {
      lines[lines.length - 1].push(schema.node("attached", { part }));
      continue;
    }
    part.value.split(/\r\n?|\n/).forEach((text, at) => {
      if (at > 0) lines.push([]);
      if (text !== "") lines[lines.length - 1].push(schema.text(text));
    });
  }
  return lines.map((line) => schema.node("line", null, line));
}

function textIn(value: string): Draft {
  return [{ type: "text", value }];
}

function stateOf(draft: Draft): EditorState {
  const doc = schema.node("doc", null, linesOf(draft));
  const keys = keymap({
    "Shift-Enter": splitBlock,
    "Mod-z": undo,
    "Shift-Mod-z": redo,
  });
  const selection = Selection.atEnd(doc);
  const drop = dropCursor({ color: false, class: "drop-caret", width: 2 });
  const plugins = [history(), keys, keymap(baseKeymap), slash, drop];
  return EditorState.create({ doc, selection, plugins });
}

function draftOf(lines: Fragment): Draft {
  const draft: Draft = [];
  const write = (value: string) => {
    const last = draft[draft.length - 1];
    if (last?.type === "text") last.value += value;
    else if (value !== "") draft.push({ type: "text", value });
  };
  lines.forEach((line, _, at) => {
    if (at > 0) write("\n");
    line.forEach((node) => {
      if (node.isText) write(node.text!);
      else draft.push(node.attrs.part as Part | Loading);
    });
  });
  return draft;
}

function isAttached(node: Node): boolean {
  return node.type === schema.nodes.attached;
}

// Whether there are files in it, of the disk or of another app.
export function hasFiles(data: DataTransfer | null): boolean {
  return data?.types.includes("Files") ?? false;
}

// The name of a file from the clipboard or a drag, if it has one.
export function nameOf({ name }: File): string | null {
  return NAMELESS.test(name) ? null : name;
}

// Where in the window something was dropped.
export type Point = { left: number; top: number };

export type Editor = {
  draft: () => Draft;
  // Begins with this, with nothing to undo.
  begin: (draft: Draft) => void;
  // Puts this above what is there. It is not undone with what the user wrote.
  putAbove: (draft: Draft) => void;
  // Puts these in the place of what is selected, or where something was dropped if that
  // is in the text.
  attach: (attached: Loading[], at?: Point) => void;
  // Has these in the place of what was loading. It is not undone.
  load: (found: Record<string, Part[]>) => void;
  // Has only the name of an image that is gone.
  forget: (id: string) => void;
  focus: () => void;
  // Has the caret fit again once what is attached was drawn, which moves the text after it.
  fit: () => void;
  // Has this for its label.
  label: (label: string) => void;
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
  // What is written now, and the places in the page for what is attached, in its order.
  onDraft: (draft: Draft, places: HTMLElement[]) => void;
  // On what the user pastes, which is loading from then on.
  onFiles: (files: File[]) => Loading[];
  // On the one that the arrow keys go to, or none.
  onSelected: (place: HTMLElement | null) => void;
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

function sliceOf(draft: Draft): Slice {
  return new Slice(Fragment.from(linesOf(draft)), 1, 1);
}

// Claude Code only reads a file that a space or nothing is before. `before` is the letter
// that is before the first of them.
function apart(attached: Loading[], before: string): Draft {
  return attached.flatMap((one, at): Draft => {
    const [part] = named([one]);
    const isImage = part.type === "loading" && part.isImage;
    const isApart = at === 0 && (before === "" || /\s/.test(before));
    return isImage || isApart ? [one] : [...textIn(" "), one];
  });
}

// Whether nothing else is in a text, also when there is none.
function isAddress(text: string): boolean {
  return /^(?:(?:https?|data|blob|file):\S*)?$/.test(text.trim());
}

function selectionAt(tr: Transaction, view: EditorView, left: number, top: number): Selection {
  const place = view.posAtCoords({ left, top });
  return place ? Selection.near(tr.doc.resolve(place.pos)) : tr.selection;
}

// The page draws what is attached itself. A press or a key on it is for that, and selects
// nothing.
let places = 0;
function placeOf() {
  const dom = document.createElement("span");
  dom.dataset.place = String(++places);
  return { dom, stopEvent: ({ type }: Event) => type === "mousedown" || type === "keydown" };
}

export function edit(place: HTMLElement, props: EditorProps): Editor {
  const { onDraft, onFiles, onSelected, onSlash, onSlashKey } = props;
  const { onComposing, onSend, onNow, onEscape, onUp, onAbove } = props;
  let label = "";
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
  // Every line stays, also an empty one, and nothing of how it looked.
  const write = (tr: Transaction, draft: Draft) =>
    view.dispatch(tr.replaceSelection(sliceOf(draft)).scrollIntoView());
  const attach = (tr: Transaction, attached: Loading[]) => {
    // The user can choose none, and what is selected stays.
    if (attached.length === 0) return;
    const { $from: caret } = tr.selection;
    const before = caret.parent.textBetween(0, caret.parentOffset, null, "x").slice(-1);
    view.dispatch(tr.replaceSelection(sliceOf(apart(attached, before))).scrollIntoView());
  };
  // With the names of what is attached, as they are in here.
  const wordsOf = (lines: Fragment) => {
    const names = new Map<unknown, string>();
    const draft = draftOf(view.state.doc.content);
    named(draft).forEach((part, at) => "name" in part && names.set(draft[at], part.name));
    const nameIn = ({ attrs }: Node) => names.get(attrs.part) ?? "";
    return lines.textBetween(0, lines.size, "\n", nameIn);
  };
  const onCopy = (view: EditorView, event: ClipboardEvent) => {
    const { selection } = view.state;
    if (selection.empty || !event.clipboardData) return false;
    const { content } = selection.content();
    // All of it is of lines, also when it is one image alone.
    const lines = isAttached(content.firstChild!)
      ? Fragment.from(schema.node("line", null, content))
      : content;
    const draft = withoutLoading(draftOf(lines));
    event.preventDefault();
    event.clipboardData.clearData();
    event.clipboardData.setData("text/plain", wordsOf(lines));
    if (draft.some(({ type }) => type !== "text")) {
      event.clipboardData.setData(COPIED, JSON.stringify(draft));
    }
    if (event.type === "cut") view.dispatch(view.state.tr.deleteSelection().scrollIntoView());
    return true;
  };
  // What is attached is no text, which WebKit would show as selected.
  const selectedOf = ({ doc, selection: { from, to } }: EditorState) => {
    const all: Decoration[] = [];
    doc.nodesBetween(from, to, (node, at) => {
      if (isAttached(node)) all.push(Decoration.node(at, at + 1, { "data-selected": "" }));
    });
    return DecorationSet.create(doc, all);
  };
  const view = new EditorView(place, {
    state: stateOf([]),
    attributes: attributes(),
    decorations: selectedOf,
    nodeViews: { attached: placeOf },
    handleDOMEvents: { copy: onCopy, cut: onCopy },
    handlePaste(view, { clipboardData: data }) {
      if (!data) return true;
      const { tr } = view.state;
      const copied = data.getData(COPIED);
      const text = data.getData("text/plain");
      const files = Array.from(data.files);
      const isCell = /<t(?:able|d)\b/i.test(data.getData("text/html"));
      if (copied !== "") write(tr, JSON.parse(copied) as Draft);
      // The cells of a table come with an image of them, and an image with its address.
      else if (files.length > 0 && isAddress(text) && !(isCell && text)) attach(tr, onFiles(files));
      else if (text !== "") write(tr, textIn(text));
      return true;
    },
    handleDrop(view, event, _, isMoved) {
      const isHere = view.dragging !== null || isMoved;
      if (isHere) return false;
      const { dataTransfer: data } = event;
      const text = data?.getData("text/plain") ?? "";
      // Files are for all of the conversation.
      if (hasFiles(data) || text === "") return true;
      const { tr } = view.state;
      write(tr.setSelection(selectionAt(tr, view, event.clientX, event.clientY)), textIn(text));
      view.focus();
      return true;
    },
    clipboardTextSerializer: ({ content }) => wordsOf(content),
    dispatchTransaction(transaction) {
      view.updateState(view.state.apply(transaction));
      if (transaction.docChanged) tellOfDraft();
      tellOfSelected();
      tellOfSlash();
      caret.look();
    },
  });
  const caret = trimCaret(view.dom, () => {
    const { focusNode, focusOffset, isCollapsed } = getSelection()!;
    return isCollapsed && view.dom.contains(focusNode) ? [focusNode!, focusOffset] : null;
  });
  const tellOfDraft = () => {
    const places = view.dom.querySelectorAll<HTMLElement>("[data-place]");
    onDraft(draftOf(view.state.doc.content), Array.from(places));
  };
  let selected: HTMLElement | null = null;
  const tellOfSelected = () => {
    const now = view.dom.querySelector<HTMLElement>("[data-place].ProseMirror-selectednode");
    if (now !== selected) onSelected(now);
    selected = now;
  };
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
    // Return on what is attached opens it.
    if (event.target !== view.dom) return;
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
    if (isUp && draftOf(view.state.doc.content).length === 0) {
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
  const begin = (draft: Draft) => {
    view.updateState(stateOf(draft));
    tellOfDraft();
    tellOfSelected();
    tellOfSlash();
    caret.look();
  };
  // Puts something else in the place of what is attached, where there is something else.
  const change = (other: (part: Part | Loading) => Draft | undefined) => {
    const { tr } = view.state;
    view.state.doc.descendants((node, at) => {
      const parts = isAttached(node) ? other(node.attrs.part as Part | Loading) : undefined;
      if (parts === undefined) return;
      const [from, to] = [tr.mapping.map(at), tr.mapping.map(at + 1)];
      tr.replaceWith(from, to, linesOf(parts)[0].content);
    });
    if (tr.docChanged) view.dispatch(tr.setMeta("addToHistory", false));
  };
  return {
    draft: () => draftOf(view.state.doc.content),
    begin,
    putAbove(draft) {
      if (isBlank(draftOf(view.state.doc.content))) {
        begin(draft);
        view.dispatch(view.state.tr.scrollIntoView());
      } else {
        const tr = view.state.tr.insert(0, linesOf(draft));
        view.dispatch(tr.setMeta("addToHistory", false));
      }
    },
    attach(attached, at) {
      const { tr } = view.state;
      const { left, top, right, bottom } = view.dom.getBoundingClientRect();
      const isInside =
        at && at.left >= left && at.left <= right && at.top >= top && at.top <= bottom;
      if (isInside) tr.setSelection(selectionAt(tr, view, at.left, at.top));
      // What is selected is not what the user dropped it on.
      else if (at) tr.setSelection(Selection.near(tr.selection.$to, -1));
      attach(tr, attached);
      view.focus();
    },
    load: (found) => change((part) => (part.type === "loading" ? found[part.key] : undefined)),
    forget(id) {
      const parts = named(draftOf(view.state.doc.content));
      const gone = parts.find((part) => part.type === "image" && part.image.id === id);
      if (gone?.type !== "image") return;
      change((part) => {
        return part.type === "image" && part.value.id === id ? textIn(gone.name) : undefined;
      });
    },
    focus() {
      // It would break off a conversion.
      if (view.hasFocus()) return;
      view.focus();
      view.dispatch(view.state.tr.scrollIntoView());
    },
    fit: caret.look,
    label(now) {
      label = now;
      view.setProps({ attributes: attributes() });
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
      caret.stop();
      place.removeEventListener("keydown", onKeyDown, true);
      place.removeEventListener("compositionstart", onStart);
      place.removeEventListener("compositionend", onEnd);
      place.removeEventListener("blur", onBlur, true);
      view.destroy();
    },
  };
}
