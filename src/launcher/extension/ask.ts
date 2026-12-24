import {
  type Came,
  type ExtensionRound,
  type OpenedExtension,
  readExtension,
  searchExtension,
} from "../backend";

// How long the page waits for the first answer before it turns to the screen of an
// extension, which shows without it then. An answer within this time seems to be there at
// once, and the window would only get smaller and larger again:
// https://www.nngroup.com/articles/response-times-3-important-limits/
const FIRST_WAIT_MS = 100;

// An extension, the turn to its screen, and what its script answers with nothing typed: that
// `came` already, or is still `coming`.
export type FirstExtension = {
  extension: OpenedExtension;
  turn: number;
  came: Came | undefined;
  coming: Promise<Came>;
};

// What the page shows first of the extension that was opened, or nothing when none is any more.
export async function readFirst(turn: number): Promise<FirstExtension | undefined> {
  const extension = await readExtension();
  if (!extension) return undefined;
  const coming = ask(extension.name, null, "", [turn, 1]);
  const waited = new Promise<undefined>((resolve) => setTimeout(resolve, FIRST_WAIT_MS));
  return { extension, turn, came: await Promise.race([coming, waited]), coming };
}

// Runs the script the extension starts with, or what an action ran, with what was typed.
export function ask(
  name: string,
  run: string[] | null,
  text: string,
  round: ExtensionRound,
): Promise<Came> {
  return orFailed(searchExtension(name, run, text, round));
}

// Rust says why when a script could not be run at all.
export function orFailed(coming: Promise<Came>): Promise<Came> {
  return coming.catch(() => ({ came: "failed", said: null }));
}
