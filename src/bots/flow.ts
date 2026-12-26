// What of an answer that is on its way has its place yet, and how fast the rest gets one.
// It arrives in pieces of any size at any time, and is to go on as evenly as it can.

// How far behind what arrived it stays, in milliseconds, so that a gap does not stop it.
const BEHIND = 450;
// How long it takes to go as fast as what arrives, in milliseconds.
const TURNS = 250;
// The longest word that is waited for: a checksum is as long.
const LONGEST = 64;

export type Flow = {
  // Where it is in the text, which can be after `end` while what is there says nothing.
  at: number;
  // In letters per millisecond.
  speed: number;
  // Up to where the text has its place.
  end: number;
};

export const NOWHERE: Flow = { at: 0, speed: 0, end: 0 };

// Where it is after `passed` milliseconds more.
export function further(flow: Flow, text: string, passed: number): Flow {
  const meant = (text.length - flow.at) / BEHIND;
  const speed =
    flow.speed === 0 ? meant : flow.speed + (meant - flow.speed) * (1 - Math.exp(-passed / TURNS));
  const to = Math.min(text.length, flow.at + speed * passed);
  const place = placeOf(text, Math.ceil(to));
  // It waits where more has to arrive first, and goes past what is no letter.
  const at = place.at === Math.ceil(to) ? to : Math.max(flow.at, place.at);
  return { at, speed, end: Math.max(flow.end, place.end) };
}

type Place = { at: number; end: number };

// Up to where the text has its place once it is to go on to `to`: never within something that
// would look different, or move to the next line, as more arrives.
export function placeOf(text: string, to: number): Place {
  if (to === 0) return { at: 0, end: 0 };
  const start = text.lastIndexOf("\n", to - 1) + 1;
  const after = text.indexOf("\n", start);
  const line = text.slice(start, after < 0 ? undefined : after);
  const isWhole = after >= 0;
  const next = after + 1;

  const fence = openFence(text.slice(0, start));
  if (fence !== null) {
    // It may be the line that closes the code.
    if (/^[\s>]*(?:`+|~+)?\s*$/.test(line)) {
      return { at: isWhole ? next : start, end: start };
    }
    // A line of code goes on to the right, so that nothing in it moves. It has no room before
    // there is something in it.
    const end = whole(text, to);
    return { at: to, end: text.slice(start, end).trim() === "" ? start : end };
  }
  if (OPENS.test(line)) {
    // There is no box before there is something in it.
    const first = isWhole ? text.slice(next).search(/\S/) : -1;
    return { at: first < 0 ? start : next + first, end: start };
  }
  if (!isWhole && MAY_OPEN.test(line)) return { at: start, end: start };

  // The first row of a table and the line below it are one, as that says that it is a table.
  const above = text.lastIndexOf("\n", start - 2) + 1;
  const isBelow = start > 0 && /^[\s>|:-]*$/.test(line) && ROW.test(text.slice(above, start));
  const row = isBelow && !isInTable(text, start) ? above : start;
  if (ROW.test(text.slice(row, row + line.length + 1)) || row < start) {
    const end = endOfRow(text, row);
    if (end === null) return { at: row, end: row };
    // The letters of a row come one after the other, though they have their place together.
    if (end > 0) return { at: Math.max(to, end - lettersOf(text.slice(row, end))), end };
  }
  // What a line begins with says what it is.
  const sign = SIGN.exec(line)![0].length;
  if (sign === line.length && !isWhole) return { at: start, end: start };
  if (start + sign >= to) return { at: to, end: start };
  return inLine(text, start, start + sign, to);
}

const OPENS = /^[\s>]*(?:(?:[-*+]|\d+[.)])\s+)*(?:`{3}[^`]*|~{3}.*)$/;
const MAY_OPEN = /^[\s>]*(?:(?:[-*+]|\d+[.)])\s+)*(?:`{1,3}|~{1,3})$/;
// Quotes, lists, tasks and headings. Dashes can be below a heading, or a line of their own.
const SIGN =
  /^[\s>]*(?:(?:[-*+]|\d{1,9}[.)])(?:\s+|$))*(?:\[(?:[ xX](?:\](?:\s+|$)|$)|$))?(?:\d{1,9}[.)]?$|#{1,6}(?:\s+|$)|[-=*_][-=*_\s]*$)?/;

// The fence that opened the code which the text ends in.
function openFence(text: string): string | null {
  let open: string | null = null;
  for (const line of text.split("\n")) {
    const found = /^[\s>]*(?:(?:[-*+]|\d+[.)])\s+)*(`{3,}|~{3,})(.*)$/.exec(line);
    if (!found) continue;
    const [, fence, rest] = found;
    if (open === null) {
      if (!(fence[0] === "`" && rest.includes("`"))) open = fence;
    } else if (fence.startsWith(open) && rest.trim() === "") open = null;
  }
  return open;
}

// But not |x| at the start of a sentence, which has room behind it and none within.
const ROW = /^[\s>]*(?:(?:[-*+]|\d+[.)])\s+)*\|(?![^\s|][^|\n]*\|[^\S\n])/;

// Where the row ends that begins at `start`, with the line below the first one. 0 when it is
// of no table, and nothing while more has to arrive.
function endOfRow(text: string, start: number): number | null {
  const after = text.indexOf("\n", start);
  if (after < 0) return null;
  if (isInTable(text, start)) return after + 1;
  const below = text.indexOf("\n", after + 1);
  const rule = text.slice(after + 1, below < 0 ? undefined : below);
  if (below < 0) return /^[\s>|:-]*$/.test(rule) ? null : 0;
  return RULE.test(rule) ? below + 1 : 0;
}

function isInTable(text: string, start: number): boolean {
  const before = text.slice(0, start).split("\n").slice(0, -1);
  for (let at = before.length - 1; at > 0 && before[at].includes("|"); at--) {
    if (RULE.test(before[at])) return true;
  }
  return false;
}

const RULE = /^[\s>]*\|?\s*:?-+:?\s*(?:\|\s*:?-+:?\s*)*\|?\s*$/;

function lettersOf(row: string): number {
  return row
    .split("\n")[0]
    .replace(/[|`*]|\s+(?=\|)/g, "")
    .replace(/^\s+/, "").length;
}

const DELIMITERS = /^(?:[*_~]+|`+)/;
// A link or a picture, as long as it can still be one.
const LINK =
  /^!?\[(?:[^\]\n]|\\\])*(?:\](?:\((?:[^()\s]|\([^()\s]*(?:\)|$))*(?:\s+"[^"\n]*"?)?\s*(\))?)?)?/;

// The end of the word at `to`, or of what comes before it while the rest is on its way.
function inLine(text: string, start: number, from: number, to: number): Place {
  // The last place where a line can break, which is at or before `to` until it returns.
  let end = start;
  let before = "";
  // What closes the code that it is in.
  let code = "";
  for (let at = from; at < text.length;) {
    const left = text.slice(at, at + 40);
    if (code === "" && /^!?\[/.test(left)) {
      const newline = text.indexOf("\n", at);
      const rest = text.slice(at, newline < 0 ? undefined : newline);
      const link = LINK.exec(rest)!;
      const isAll = link[1] === ")";
      // It can be a bracket that nothing closes, too.
      const isOpen = newline < 0 && link[0] === rest;
      const waits = rest.includes("](") || rest.length < LONGEST;
      if (!isAll && isOpen && waits) return { at: Math.min(to, end), end: trimmed(text, end) };
      if (isAll) {
        const said = /^!?\[([^\]]*)/.exec(link[0])![1];
        const first = said[0] ?? "";
        if (breaks(before, first)) {
          if (at >= to) return { at: to, end: trimmed(text, at) };
          end = at;
        }
        at += link[0].length;
        before = said[said.length - 1] ?? before;
        // Where it goes is no letter.
        if (at > to) to = Math.max(to, at - said.length);
        continue;
      }
    }
    const signs = DELIMITERS.exec(left)?.[0];
    if (signs) {
      if (signs === code) code = "";
      else if (code === "" && signs[0] === "`") code = signs;
      at += signs.length;
      continue;
    }
    const letter = firstOf(left);
    if (breaks(before, letter)) {
      if (at >= to) return { at: to, end: trimmed(text, at) };
      end = at;
    }
    if (letter === "\n") return { at: Math.max(to, at), end: trimmed(text, at) };
    at += letter.length;
    before = letter;
    if (at - end > LONGEST && at >= to) return { at: to, end: whole(text, to) };
  }
  if (/\s$/.test(before)) end = text.length;
  return { at: Math.min(to, end), end: trimmed(text, end) };
}

// Signs at the end belong to what comes after them, or to what is closed all the same.
function trimmed(text: string, end: number): number {
  return end - (/[*_~`]+$/.exec(text.slice(0, end))?.[0].length ?? 0);
}

// Japanese and the like, where a line can break between most letters.
const WIDE = /[\u2e80-\u9fff\uf900-\ufaff\ufe30-\ufe4f\uff00-\uffef]|[\ud840-\ud87f]/;
const OPENING = /[([{「『（［｛〈《【〔“‘￥＄]/;
const CLOSING =
  /[)\]}」』）］｝〉》】〕”’、。，．,.:;!?：；！？・…‥ー〜～々〻ゝゞヽヾ゛゜‼⁇⁈⁉ぁぃぅぇぉっゃゅょゎァィゥェォッャュョヮヵヶ％%]/;

// Whether a line can break between the two. Where that is not clear, it cannot.
function breaks(before: string, letter: string): boolean {
  if (before === "" || /\s/.test(letter)) return false;
  if (/\s/.test(before)) return true;
  if (OPENING.test(before) || CLOSING.test(letter)) return false;
  return WIDE.test(before) || WIDE.test(letter);
}

const ALONE =
  /^[ -~\n\u3000-\u3029\u3040-\u3098\u309b-\u9fff\uff00-\uffef](?:[ -~\n\u3000-\u3029\u3040-\u3098\u309b-\u9fff\uff00-\uffef]|$)/;
const segments = new Intl.Segmenter("ja", { granularity: "grapheme" });

// A letter as it is drawn, which can be made of several.
function firstOf(text: string): string {
  const near = text.slice(0, 40);
  // Most letters are one alone, and to ask takes long.
  if (ALONE.test(near)) return near[0];
  return segments.segment(near).containing(0)!.segment;
}

// The end of the letter that `at` is in, or its start while more of it can arrive.
function whole(text: string, at: number): number {
  const from = Math.max(0, text.lastIndexOf("\n", at - 1) + 1, at - 40);
  let end = from;
  while (end < at) {
    const letter = firstOf(text.slice(end));
    if (end + letter.length === text.length && !/^[ -~]$/.test(letter)) break;
    end += letter.length;
  }
  return end;
}
