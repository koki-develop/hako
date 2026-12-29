// What the user says, in parts, as the page has names for them. Nothing here draws or
// asks anything.

import type { Image, Part } from "../backend";

// How much of a long name is always there before what kind of file it is.
const BEFORE_KIND = 4;
// What is longer than this after the last dot says nothing of the kind.
const KIND = 8;

// The names of the images that Rust makes one of for Claude.
const IMAGE = /\.(?:png|jpe?g|gif|webp|hei[cf]|tiff?|bmp)$/i;

// What one sees as a letter can be several.
const symbols = new Intl.Segmenter(undefined, { granularity: "grapheme" });

// An image or a file, with its name.
export type AttachedImage = { type: "image"; image: Image; name: string };
export type Attached = AttachedImage | { type: "file" | "folder"; path: string; name: string };

export type NamedPart =
  | Attached
  | { type: "text"; text: string }
  | { type: "command"; text: string };

// Something that the user attached, before Rust told what it is. `name` is of its file.
export type Loading = { type: "loading"; key: string; name: string | null };
export type NamedLoading = { type: "loading"; isImage: boolean; name: string };

// What is written and not sent.
export type Draft = (Part | Loading)[];

// The images that are from no file are counted.
export function named(parts: Part[]): NamedPart[];
export function named(parts: Draft): (NamedPart | NamedLoading)[];
export function named(parts: Draft): (NamedPart | NamedLoading)[] {
  let count = 0;
  return parts.map((part): NamedPart | NamedLoading => {
    if (part.type === "text" || part.type === "command") {
      return { type: part.type, text: part.value };
    }
    if (part.type === "loading") {
      const { type, name } = part;
      if (name === null) return { type, isImage: true, name: `画像${++count}` };
      return { type, isImage: IMAGE.test(name), name };
    }
    if (part.type === "file") {
      const { path } = part.value;
      return { type: path.endsWith("/") ? "folder" : "file", path, name: lastOf(path) };
    }
    const { path } = part.value;
    const name = path === null ? `画像${++count}` : lastOf(path);
    return { type: "image", image: part.value, name };
  });
}

export function imagesOf(parts: NamedPart[]): AttachedImage[] {
  return parts.filter((part) => part.type === "image");
}

// As VoiceOver reads it.
export function spoken({ type, name }: Attached): string {
  const kind = { image: "画像", file: "ファイル", folder: "フォルダ" }[type];
  return `${name}、${kind}`;
}

// All of it as text, with the names.
export function wordsOf(parts: Part[]): string {
  return named(parts)
    .map((part) => ("name" in part ? part.name : part.text))
    .join("");
}

// Whether there is nothing to send in it.
export function isBlank(draft: Draft): boolean {
  return draft.every((part) => part.type === "text" && part.value.trim() === "");
}

// What of it Rust knows, or can keep.
export function withoutLoading(draft: Draft): Part[] {
  return draft.filter((part) => part.type !== "loading");
}

// With what there is in the place of what was loading, by its key.
export function loaded(draft: Draft, found: Record<string, Part[]>): Draft {
  return draft.flatMap((part) => (part.type === "loading" && found[part.key]) || [part]);
}

// A name in two, so that what does not fit goes missing in between, and not the end.
export function endsOf(name: string): [string, string] {
  const letters = Array.from(symbols.segment(name), ({ segment }) => segment);
  const dot = letters.lastIndexOf(".");
  const has = dot > 0 && letters.length - dot <= KIND;
  const end = Math.max((has ? dot : letters.length) - BEFORE_KIND, 0);
  return [letters.slice(0, end).join(""), letters.slice(end).join("")];
}

function lastOf(path: string): string {
  // Of the disk itself there is nothing else.
  return path.split("/").filter(Boolean).pop() ?? path;
}
