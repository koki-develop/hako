// What the launcher's page asks of Rust and hears from it, besides what every
// page does. The names of these commands and events are written here and nowhere
// else in the page. Rust sends launcher-draw, launcher-shown, launcher-hidden,
// launcher-turn, launcher-covered, launcher-uncovered, clips-changed and uninstall-changed to this
// window, but Tauri also gives them to a listen without a target in any other page: do not listen
// for these names there.

import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

import type { Action, AppId } from "../shared/page/backend";
import type { WindowSize } from "./windowSize";

// What an item cannot run without: that the AI features are turned on, or a permission.
export type Lack = "ai" | "permission";

// An item as Rust lists it, whatever its kind. Its id tells it apart from every
// other item, and the page passes it back as it came, reading nothing in it. Its
// icon is the address the picture is asked for at, which Rust answers. Its place
// says where it is when the name alone does not, and an item is inside when it is
// a part of something that is listed too, as a setting is of its pane. One that
// lacks something cannot run: running it has Rust ask the user for that. Most items
// open as they are run, and the others do something at once. Only what has actions,
// or can have a hotkey, lists them. Its hotkey is what the one that does the same
// reads as, such as "⌥ Space", or null without one.
export type Hit = {
  id: string;
  name: string;
  icon: string;
  place: string | null;
  inside: boolean;
  lacks: Lack | null;
  opens: boolean;
  hasActions: boolean;
  hotkey: string | null;
};

// How the text reads as a calculation or a conversion of units: not as one, as one
// that may have an answer once more is typed, or as one with this answer, which is
// copied without what makes it easier to read.
export type Calculation =
  | { state: "other" }
  | { state: "unfinished" }
  | { state: "answer"; shown: string; copied: string };

// The items the text finds, best first, whether every kind of item had been
// listed, and the text as a calculation. While Hako starts, some kinds may not be
// listed yet. With no text, the kinds the launcher shows without do not count.
export type Answer = { hits: Hit[]; complete: boolean; calculation: Calculation };

export function searchItems(query: string): Promise<Answer> {
  return invoke<Answer>("search_items", { query });
}

// Runs the item with an id the launcher listed: opening an app also hides the
// launcher.
export function runItem(id: string): Promise<void> {
  return invoke("run_item", { id });
}

// What can be done with an item besides running it.
export type ItemAction = "quit" | "forceQuit" | "uninstall" | "uninstallExtension" | "openSettings";

// An action, and whether the user gave Hako the permissions it needs.
export type Offer = { action: ItemAction; permitted: boolean };

// What can be done with the item now, in the order to list it: an app that does
// not run cannot be quit.
export function itemActions(id: string): Promise<Offer[]> {
  return invoke<Offer[]>("item_actions", { id });
}

// Does it, which also hides the launcher, or turns it to the screen that asks first.
// Without a permission it needs, the window for that opens in its place.
export function actOnItem(id: string, action: ItemAction): Promise<void> {
  return invoke("act_on_item", { id, action });
}

// An answer has no styles to leave out.
export type TakeAnswer = Exclude<How, "pasteTextAlone">;

// Takes the answer to a calculation, as `takeClip` does a clip.
export function takeAnswer(answer: string, how: TakeAnswer): Promise<void> {
  return invoke("take_answer", { answer, how });
}

// What the hotkey of an item is asked for by, which is not the id of the item for what Hako does
// itself, and what it reads as when there is one.
export type ItemHotkey = { id: AppId | Action; hotkey: string | null };

// The hotkey of an item, or null for an item that can have none.
export function hotkeyOfItem(id: string): Promise<ItemHotkey | null> {
  return invoke("hotkey_of_item", { id });
}

export function hideLauncher(): Promise<void> {
  return invoke("hide_launcher");
}

export function resizeLauncher(size: WindowSize): Promise<void> {
  return invoke("resize_launcher", size);
}

// Has macOS announce the text through assistive technology, which does nothing while
// none is on.
export function announce(text: string): Promise<void> {
  return invoke("announce", { text });
}

// Says the page has its first full list, sized the window to it and has the
// icons of its rows, so that Rust can have it draw once out of sight. Some icons
// may be missing when it waited for them as long as it does: `gaveUpAfter` is
// then how long that was, in milliseconds.
export function launcherReady(gaveUpAfter: number | null): Promise<void> {
  return invoke("launcher_ready", { gaveUpAfter });
}

// Says the page has drawn out of sight.
export function launcherDrawn(): Promise<void> {
  return invoke("launcher_drawn");
}

// The screen the page is to show, and the number to say back once it does. The user goes
// `back` from it to the items when they chose it there.
export type Turn = {
  to: "items" | "clipboard" | "uninstall" | "extension" | "uninstallExtension" | "emoji";
  round: number;
  back: boolean;
};

// Rust asks the page to turn to a screen.
export function onLauncherTurn(handler: (turn: Turn) => void): Promise<UnlistenFn> {
  return listen<Turn>("launcher-turn", (event) => handler(event.payload));
}

// Says the page has turned, and how large it is now: the window takes that size, and
// once this is drawn it shows, if it was waiting for the page.
export function launcherTurned(round: number, size: WindowSize): Promise<void> {
  return invoke("launcher_turned", { round, ...size });
}

// Rust asks the page to draw once while the launcher is out of sight.
export function onLauncherDraw(handler: () => void): Promise<UnlistenFn> {
  return listen("launcher-draw", handler);
}

// Rust says so each time it shows the launcher.
export function onLauncherShown(handler: () => void): Promise<UnlistenFn> {
  return listen("launcher-shown", handler);
}

// Rust says so each time it hides the launcher, however it was hidden.
export function onLauncherHidden(handler: () => void): Promise<UnlistenFn> {
  return listen("launcher-hidden", handler);
}

// Rust says so when the clipboard history shows over the launcher, which has lost the
// keyboard to it.
export function onLauncherCovered(handler: () => void): Promise<UnlistenFn> {
  return listen("launcher-covered", handler);
}

// Rust says so when that history closed alone: the launcher has the keyboard again.
export function onLauncherUncovered(handler: () => void): Promise<UnlistenFn> {
  return listen("launcher-uncovered", handler);
}

// An image that was copied: where the page gets it, once there is one it can show,
// and its size in pixels.
export type Picture = { address: string | null; width: number; height: number };

// Something that was copied, as the list shows it. It was copied at a time in
// milliseconds since 1970. Of images or files copied at once it shows one, and how
// many others there are.
export type Clip = { id: number; copiedAt: number } & (
  | { kind: "text"; line: string }
  | { kind: "images"; picture: Picture; others: number }
  | { kind: "files"; name: string; icon: string; others: number }
);

// What was copied that a search found, the latest first, and how many there are
// in all; or that the history is still being read, or could not be.
export type Clips =
  | { state: "read"; clips: Clip[]; total: number }
  | { state: "reading" }
  | { state: "failed" };

// Where in a text the words searched for are.
export type Mark = { start: number; end: number };

// The whole of what was copied, and the name of the app it was copied from, unless
// that is gone. A text can be styled, and pasted without its styles.
export type WholeClip = { app: string | null; styled: boolean } & (
  | { kind: "text"; text: string; marks: Mark[] }
  | { kind: "images"; pictures: Picture[] }
  | { kind: "files"; files: File[] }
);

// A file as it was when it was copied, with the address of its icon.
export type File = { name: string; marks: Mark[]; icon: string; folder: string };

// Where a file is now, or null when it is gone.
export type Found = { name: string; folder: string } | null;

// What to show of the history first, for the turn with this number. It comes
// within a moment, even when the history takes longer to read.
export function firstClips(round: number): Promise<Clips> {
  return invoke<Clips>("first_clips", { round });
}

export function searchClips(query: string): Promise<Clips> {
  return invoke<Clips>("search_clips", { query });
}

// Gives null when it is not there any more.
export function readClip(id: number, query: string): Promise<WholeClip | null> {
  return invoke<WholeClip | null>("read_clip", { id, query });
}

// Where each file of a clip is now. It can take a few seconds.
export function findFiles(id: number): Promise<Found[]> {
  return invoke<Found[]>("find_files", { id });
}

// What to do with a clip or an answer: paste it into the app the user came from, or
// only leave it on the clipboard.
export type How = TakeHow | "pasteTextAlone";
export type TakeHow = "paste" | "copy";

// Takes a clip out of the history, which hides the launcher, or the history alone when
// it is over the launcher. It answers once that is done, or once nothing comes of it:
// reading it can take a few seconds.
export function takeClip(id: number, how: How): Promise<void> {
  return invoke("take_clip", { id, how });
}

// The user did something else before what they chose was taken: it is not any more.
export function stopTaking(): Promise<void> {
  return invoke("stop_taking");
}

// Goes back from the history to the items it was chosen in.
export function leaveClipboard(): Promise<void> {
  return invoke("leave_clipboard");
}

export function deleteClip(id: number): Promise<void> {
  return invoke("delete_clip", { id });
}

export function deleteAllClips(): Promise<void> {
  return invoke("delete_all_clips");
}

// Rust says so when the history has changed, such as when it has been read.
export function onClipsChanged(handler: () => void): Promise<UnlistenFn> {
  return listen("clips-changed", handler);
}

// An emoji or a symbol, with the color of the skin the user chose.
export type Emoji = { text: string; name: string; symbol: boolean };

// What the emoji of a section have in common. `emoji` are those that were found and are no
// symbols.
export type EmojiHeading =
  | "used"
  | "emoji"
  | "people"
  | "nature"
  | "food"
  | "travel"
  | "activities"
  | "objects"
  | "marks"
  | "flags"
  | "symbols";

// Some emoji, under a heading unless they are all of one sort.
export type EmojiSection = { heading: EmojiHeading | null; emoji: Emoji[] };

// Those that the text finds, or all of them without one. None of the sections is empty.
export function searchEmoji(query: string): Promise<EmojiSection[]> {
  return invoke<EmojiSection[]>("search_emoji", { query });
}

// Takes the emoji as `takeClip` does a clip.
export function takeEmoji(text: string, how: TakeHow): Promise<void> {
  return invoke("take_emoji", { text, how });
}

// Goes back from the emoji to the items.
export function leaveEmoji(): Promise<void> {
  return invoke("leave_emoji");
}

// A file that goes to the Trash with an app, and the disk space it takes, or null when
// macOS does not let Hako look.
export type Leftover = { name: string; folder: string; size: number | null };

// Where uninstalling an app has got to: it asks the user first, waits for the app to
// quit, and moves the files. It ends there, or when the app is stuck or files are left.
export type Stage = "asking" | "quitting" | "moving" | "stuck" | "left";

// The app that is to go, and the files that go with it, the app itself first. Until
// they are measured no size says anything. Of what is left it has those files alone.
export type Uninstalling = {
  name: string;
  icon: string;
  stage: Stage;
  runs: boolean;
  measured: boolean;
  files: Leftover[];
};

// Gives null when nothing is being uninstalled any more.
export function readUninstall(): Promise<Uninstalling | null> {
  return invoke<Uninstalling | null>("read_uninstall");
}

// Moves the files that are shown to the Trash, once the app has quit.
export function uninstall(byForce: boolean): Promise<void> {
  return invoke("uninstall", { byForce });
}

// Calls it off and turns back to the items.
export function leaveUninstall(): Promise<void> {
  return invoke("leave_uninstall");
}

// Rust says so when what it gives has changed.
export function onUninstallChanged(handler: () => void): Promise<UnlistenFn> {
  return listen("uninstall-changed", handler);
}

// The extension that the user is asked whether to uninstall.
export type ExtensionToGo = { title: string; icon: string };

// Gives null when the page is not to ask any more.
export function readExtensionUninstall(): Promise<ExtensionToGo | null> {
  return invoke<ExtensionToGo | null>("read_extension_uninstall");
}

// Moves the extension to the Trash and turns back to the items, or fails with the
// extension where it was.
export function uninstallExtension(): Promise<void> {
  return invoke("uninstall_extension");
}

// Turns back to the items.
export function leaveExtensionUninstall(): Promise<void> {
  return invoke("leave_extension_uninstall");
}

// The extension whose screen the page shows.
export type OpenedExtension = { name: string; title: string };

// What Enter or the actions do with a row of an extension: open an address in the browser, copy a
// text, or run another script of it, with what that is started with.
export type ExtensionAction = {
  name: string;
  does: { open: string } | { copy: string } | { run: string[] };
};

// A row a script lists. The first of its actions is what Enter does.
export type ExtensionRow = {
  title: string;
  subtitle: string | null;
  detail: string | null;
  actions: ExtensionAction[];
};

// What came of a script: a screen, nothing to show, or that it failed, with what it says about
// that. It is stopped when something else was asked for.
export type Came =
  | { came: "screen"; screen: { type: "list"; rows: ExtensionRow[] } }
  | { came: "nothing" }
  | { came: "failed"; said: string | null }
  | { came: "timedOut" }
  | { came: "stopped" };

// The number of the turn to the screen of an extension, and of the search there, which is higher
// with each.
export type ExtensionRound = [turn: number, search: number];

// Gives null when the page is not to show one any more.
export function readExtension(): Promise<OpenedExtension | null> {
  return invoke<OpenedExtension | null>("read_extension");
}

// Runs the script the extension starts with, or the one that an action ran, with what was typed.
// It stops the search before.
export function searchExtension(
  name: string,
  run: string[] | null,
  text: string,
  round: ExtensionRound,
): Promise<Came> {
  return invoke<Came>("search_extension", { name, run, text, round });
}

export function stopExtensionSearch(round: ExtensionRound): Promise<void> {
  return invoke("stop_extension_search", { round });
}

// Runs what an action says, to its end.
export function runExtensionAction(name: string, run: string[]): Promise<Came> {
  return invoke<Came>("run_extension_action", { name, run });
}

// Hides the launcher once Enter is up, unless it left the screen of this turn first.
export function hideAfterExtension(turn: number): Promise<void> {
  return invoke("hide_after_extension", { turn });
}

// Opens an address in the browser, which hides the launcher.
export function openFromExtension(name: string, address: string): Promise<void> {
  return invoke("open_from_extension", { name, address });
}

// Goes back from the extension to the items it was chosen in.
export function leaveExtension(): Promise<void> {
  return invoke("leave_extension");
}
