// Writes emoji.json beside this file: each emoji and symbol that Hako finds, with its
// names and the words it is found by, in the order they show. The names and words are
// those of Unicode CLDR, and the order, the groups and the skin tones those of emojibase,
// whose Japanese has neither. Nobody has data with the readings of all of it, so they are
// made here with the dictionary of kuromoji (IPADIC). words.ts has what these lack.
// What it writes is in the repository, so that Hako needs no dictionary and no network.
// AGENTS.md says when to run it.
import { join } from "node:path";

import { FIRST, OFTEN, PARTS, READINGS, SYMBOLS, WORDS } from "./words";

type Row = {
  text: string;
  group: string;
  // In Japanese, as it reads, and in English.
  names: string[];
  words: string[];
  // With each of the five skin tones, the lightest first.
  tones?: string[];
  // What of it an older macOS may not draw: all of it, or those with a skin tone.
  newer?: "itself" | "tones";
  // Its place among those that people send most.
  often?: number;
  // The words of FIRST in words.ts.
  first?: string[];
};
type Annotations = Record<string, { default?: string[]; tts?: string[] }>;
type Emoji = {
  emoji: string;
  group?: number;
  order?: number;
  version: number;
  skins?: { emoji: string; tone: number | number[]; version: number }[];
};
type Token = { surface_form: string; reading?: string };
type Tokenizer = { tokenize: (text: string) => Token[] };

// The groups of emojibase, by their number. The one left out has the skin tones alone.
const GROUPS: Record<number, string> = {
  0: "people",
  1: "people",
  3: "nature",
  4: "food",
  5: "travel",
  6: "activities",
  7: "objects",
  8: "marks",
  9: "flags",
};
// Fewer than these mean that the data is written otherwise than it was: there were 1,923
// and 413 in January 2027.
const FEWEST_EMOJI = 1_900;
const FEWEST_SYMBOLS = 400;

// The longest first, as one can be in another.
const PARTS_BY_LENGTH = Object.entries(PARTS).toSorted((one, two) => two[0].length - one[0].length);

// The version of the emoji that the oldest macOS Hako runs on, 13, draws all of.
const DRAWN_BY_ALL = 14;

const KANJI = /[\p{Script=Han}々]/u;
const PLAIN = /\uFE0F/g;
// An emoji, also one that is newer than this.
const PICTURE = /\p{Emoji_Presentation}|[\u{1F000}-\u{1FAFF}]/u;

const here = import.meta.dir;
const modules = join(here, "node_modules");
const json = (path: string) => Bun.file(join(modules, path)).json();

const [japanese, english, emoji, tokenizer] = await Promise.all([
  annotations("ja"),
  annotations("en"),
  json("emojibase-data/en/data.json") as Promise<Emoji[]>,
  readTokenizer(),
]);
const unread = new Set<string>();
// What of words.ts some word needed.
const used = new Set<string>();
const rows = [...rowsOfEmoji(), ...rowsOfSymbols()].map(withFirst);
check();
// One on each line, for a diff that says of which a change is.
const lines = rows.map((row) => JSON.stringify(row)).join(",\n");
await Bun.write(join(here, "emoji.json"), `[\n${lines}\n]\n`);
await Bun.write(join(here, "LICENSE"), await licenses());

async function annotations(language: string): Promise<Annotations> {
  const [own, derived] = await Promise.all([
    json(`cldr-annotations-full/annotations/${language}/annotations.json`),
    json(`cldr-annotations-derived-full/annotationsDerived/${language}/annotations.json`),
  ]);
  return { ...derived.annotationsDerived.annotations, ...own.annotations.annotations };
}

async function readTokenizer(): Promise<Tokenizer> {
  const { default: kuromoji } = await import(join(modules, "kuromoji/src/kuromoji.js"));
  const builder = kuromoji.builder({ dicPath: join(modules, "kuromoji/dict") });
  return new Promise((resolve, reject) => {
    builder.build((error: unknown, built: Tokenizer) => (error ? reject(error) : resolve(built)));
  });
}

function rowsOfEmoji(): Row[] {
  return emoji
    .flatMap((one) => {
      const group = one.group === undefined ? undefined : GROUPS[one.group];
      return group ? [{ ...one, group }] : [];
    })
    .toSorted((one, two) => (one.order ?? 0) - (two.order ?? 0))
    .map(({ emoji: text, group, version, skins = [] }) => {
      const toned = [1, 2, 3, 4, 5].flatMap(
        (tone) => skins.find((skin) => skin.tone === tone) ?? [],
      );
      return {
        ...row(text, group),
        ...(OFTEN.includes(text) && { often: OFTEN.indexOf(text) }),
        ...(toned.length === 5 && { tones: toned.map((skin) => skin.emoji) }),
        ...(version > DRAWN_BY_ALL
          ? { newer: "itself" as const }
          : toned.some((skin) => skin.version > DRAWN_BY_ALL) && { newer: "tones" as const }),
      };
    });
}

// Those of words.ts first, as they are what people look for most.
function rowsOfSymbols(): Row[] {
  const known = new Set(
    emoji.flatMap((one) => [one.emoji, ...(one.skins ?? []).map((skin) => skin.emoji)]),
  );
  for (const one of known) known.add(one.replace(PLAIN, ""));
  const own = SYMBOLS.map(([text, name, reading, inEnglish, ...words]) => ({
    text,
    group: "symbols",
    names: [name, reading, inEnglish],
    words,
  }));
  const ofWords = new Set(own.map((one) => one.text));
  const others = Object.keys(japanese)
    .filter((text) => !known.has(text) && !known.has(text.replace(PLAIN, "")))
    .filter((text) => !ofWords.has(text))
    .map((text) => {
      if (PICTURE.test(text)) throw new Error(`emojibase does not have the emoji ${text}`);
      return row(text, "symbols");
    });
  return [...own, ...others];
}

function row(text: string, group: string): Row {
  const of = (all: Annotations) => all[text.replace(PLAIN, "")] ?? all[text];
  const [name] = of(japanese)?.tts ?? [];
  const [inEnglish] = of(english)?.tts ?? [];
  if (!name || !inEnglish) throw new Error(`CLDR has no name for ${text}`);
  const names = [name, ...read(name), inEnglish];
  const words = [
    ...(of(japanese)?.default ?? []),
    ...(WORDS[text] ?? []),
    ...(of(english)?.default ?? []),
  ];
  const all = new Set(words.flatMap((word) => [word, ...read(word)]));
  for (const one of names) all.delete(one);
  return { text, group, names, words: [...all] };
}

function withFirst(one: Row): Row {
  const first = FIRST[one.text];
  if (first === undefined) return one;
  const known = new Set([...one.names, ...one.words].map((word) => word.toLowerCase()));
  const added = first.filter((word) => !known.has(word.toLowerCase()));
  return { ...one, words: [...one.words, ...added], first };
}

// What a word with kanji reads as, in hiragana.
function read(word: string): string[] {
  if (!KANJI.test(word)) return [];
  const own = READINGS[word];
  if (own) {
    used.add(word);
    return [own];
  }
  const parts = PARTS_BY_LENGTH.filter(([part]) => word.includes(part));
  for (const [part] of parts) used.add(part);
  const known = parts.reduce((text, [part, reading]) => text.replaceAll(part, reading), word);
  const tokens = tokenizer.tokenize(known);
  const reading = tokens.map((token) => token.reading ?? token.surface_form).join("");
  if (KANJI.test(reading)) {
    unread.add(word);
    return [];
  }
  return [reading.replace(/[ァ-ヶ]/g, (kana) => String.fromCodePoint(kana.charCodeAt(0) - 0x60))];
}

function check(): void {
  const symbols = rows.filter((one) => one.group === "symbols").length;
  if (rows.length - symbols < FEWEST_EMOJI || symbols < FEWEST_SYMBOLS) {
    throw new Error(`there are ${rows.length - symbols} emoji and ${symbols} symbols alone`);
  }
  if (unread.size > 0) {
    throw new Error(`words.ts has to say how these read: ${[...unread].join(" ")}`);
  }
  const unused = [...Object.keys(READINGS), ...Object.keys(PARTS)].filter(
    (word) => !used.has(word),
  );
  const needed = [...Object.keys(WORDS), ...Object.keys(FIRST)];
  unused.push(...needed.filter((text) => rows.every((one) => one.text !== text)));
  const often = new Set(rows.flatMap((one) => (one.often === undefined ? [] : [one.text])));
  unused.push(...OFTEN.filter((text) => !often.has(text)));
  if (unused.length > 0) throw new Error(`no word needs these any more: ${unused.join(" ")}`);
}

async function licenses(): Promise<string> {
  const texts = [
    ["Unicode CLDR, the names and the words", "cldr-annotations-full/LICENSE"],
    ["emojibase, the order, the groups and the skin tones", "emojibase-data/LICENSE"],
    ["IPADIC by way of kuromoji.js, the readings", "kuromoji/NOTICE.md"],
  ];
  const parts = await Promise.all(
    texts.map(async ([of, path]) => {
      const text = await Bun.file(join(modules, path)).text();
      return `${of}\n${"-".repeat(of.length)}\n\n${text.trim()}\n`;
    }),
  );
  return `emoji.json is made of the data of these.\n\n${parts.join("\n\n")}`;
}
