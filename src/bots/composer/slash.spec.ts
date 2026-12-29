import { splitBlock } from "prosemirror-commands";
import { history, undo } from "prosemirror-history";
import { Schema } from "prosemirror-model";
import { EditorState, TextSelection, type Transaction } from "prosemirror-state";
import { expect, test } from "vitest";

import { pick, shut, slash } from "./slash";

const schema = new Schema({
  nodes: { doc: { content: "line+" }, line: { content: "text*" }, text: {} },
});

// The box with these lines in it, as after the user came back to it. The caret is at `|`.
function box(...lines: string[]): EditorState {
  const texts = lines.map((line) => line.replace("|", ""));
  const nodes = texts.map((text) => schema.node("line", null, text ? schema.text(text) : []));
  const doc = schema.node("doc", null, nodes);
  const line = lines.findIndex((text) => text.includes("|"));
  const before = texts.slice(0, line).reduce((sum, text) => sum + text.length + 2, 0);
  const caret = before + 1 + lines[line].indexOf("|");
  const selection = TextSelection.create(doc, caret);
  return EditorState.create({ doc, selection, plugins: [history(), slash] });
}

function type(state: EditorState, text: string): EditorState {
  return state.apply(state.tr.insertText(text));
}

function erase(state: EditorState): EditorState {
  const { from } = state.selection;
  return state.apply(state.tr.delete(from - 1, from));
}

function move(state: EditorState, by: number): EditorState {
  const to = TextSelection.create(state.doc, state.selection.from + by);
  return state.apply(state.tr.setSelection(to));
}

function dispatched(state: EditorState, make: (dispatch: (tr: Transaction) => void) => void) {
  let after = state;
  make((tr) => (after = state.apply(tr)));
  return after;
}

const typed = (state: EditorState) => {
  const now = slash.getState(state)!.now;
  return now && { typed: now.typed, first: now.first };
};

function shown(state: EditorState): string[] {
  const lines: string[] = [];
  state.doc.forEach((line) => void lines.push(line.textContent));
  const { $from } = state.selection;
  const line = lines[$from.index(0)];
  const at = $from.parentOffset;
  lines[$from.index(0)] = `${line.slice(0, at)}|${line.slice(at)}`;
  return lines;
}

test("opens after a slash that starts the text or a word", () => {
  expect(typed(type(box("|"), "/"))).toEqual({ typed: "", first: true });
  expect(typed(type(box("|"), "／"))).toEqual({ typed: "", first: true });
  expect(typed(type(box("|"), "/dev"))).toEqual({ typed: "dev", first: true });
  expect(typed(type(box("|のあと"), "/開発"))).toEqual({ typed: "開発", first: true });
  for (const before of [["あ |"], ["あ\u3000|"], ["あ", "|"], [" |"]]) {
    expect(typed(type(box(...before), "/d"))).toEqual({ typed: "d", first: false });
  }
  expect(typed(type(box("|"), "/Users/a"))).toEqual({ typed: "Users/a", first: true });
  for (const [before, text] of [
    ["|", "・"],
    ["src|", "/bots"],
    ["https:/|", "/"],
    ["/dev|", " "],
    ["/dev|", "\u3000"],
  ]) {
    expect(typed(type(box(before), text))).toBeNull();
  }
});

test("opens only for what the user writes", () => {
  // What was written before is there, and the caret goes along it.
  expect(typed(box("/dev|"))).toBeNull();
  expect(typed(move(box("/dev|"), -1))).toBeNull();
  // One letter less.
  expect(typed(erase(box("/dev|")))).toEqual({ typed: "de", first: true });
  const undone = erase(type(box("/d|"), "ev"));
  expect(typed(dispatched(move(move(undone, -4), 4), (dispatch) => undo(undone, dispatch)))).toBe(
    null,
  );
  const above = box("|");
  expect(typed(above.apply(above.tr.insertText("/a").setMeta("addToHistory", false)))).toBeNull();
});

test("goes by what is before the caret, and closes once it leaves the word", () => {
  const open = type(box("|"), "/dev");
  expect(typed(move(open, -2))).toEqual({ typed: "d", first: true });
  const out = move(open, -4);
  expect(typed(out)).toBeNull();
  expect(typed(move(out, 4))).toBeNull();
  expect(typed(dispatched(open, (dispatch) => splitBlock(open, dispatch)))).toBeNull();
  const some = TextSelection.create(open.doc, 2, 4);
  expect(typed(open.apply(open.tr.setSelection(some)))).toBeNull();
});

test("is not at the start any more once something is put above it", () => {
  const open = type(box("|"), "/dev");
  const line = schema.node("line", null, schema.text("やあ"));
  const now = open.apply(open.tr.insert(0, line).setMeta("addToHistory", false));
  expect(typed(now)).toEqual({ typed: "dev", first: false });
});

test("stays shut until the slash is written anew", () => {
  const open = type(box("|"), "/de");
  const closed = open.apply(shut(open));
  expect(typed(closed)).toBeNull();
  const more = type(closed, "v");
  expect(typed(more)).toBeNull();
  expect(typed(type(more, " /a"))).toEqual({ typed: "a", first: false });
  const line = schema.node("line");
  expect(typed(type(more.apply(more.tr.insert(0, line)), "x"))).toBeNull();
  let gone = closed;
  for (let left = 3; left > 0; left--) gone = erase(gone);
  expect(typed(type(gone, "/"))).toEqual({ typed: "", first: true });
});

test("puts the name in the place of what was typed, with one space after it", () => {
  const into = (text: string, ...lines: string[]) => {
    const open = type(box(...lines), text);
    const picked = open.apply(pick(open, "dev-flow"));
    expect(typed(picked)).toBeNull();
    return shown(picked);
  };
  expect(into("/de", "|")).toEqual(["/dev-flow |"]);
  expect(into("／", "|")).toEqual(["/dev-flow |"]);
  expect(into("/de", "先に |あとで")).toEqual(["先に /dev-flow |あとで"]);
  expect(into("/de", "| あとで")).toEqual(["/dev-flow |あとで"]);
  expect(into("/de", "|\u3000あとで")).toEqual(["/dev-flow\u3000|あとで"]);
  expect(into("/de", "あ", "|", "い")).toEqual(["あ", "/dev-flow |", "い"]);
});

test("undoes what was picked by itself", () => {
  const open = type(box("|"), "/de");
  const picked = open.apply(pick(open, "dev-flow"));
  const undone = dispatched(picked, (dispatch) => undo(picked, dispatch));
  expect(shown(undone)).toEqual(["/de|"]);
  expect(typed(undone)).toBeNull();
});
