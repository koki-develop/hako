// What the page of the Bots asks of Rust and hears from it. The names of these
// commands are written here and nowhere else in the page.

import { Channel, invoke, type InvokeArgs } from "@tauri-apps/api/core";

import type { Asked } from "./asking/choosing";
import type { Filled } from "./asking/filling";

// What the list shows of a Bot.
export type Row = {
  id: string;
  name: string;
  mark: number;
  // What it asks, or else the last thing it said, in one line. Empty when there is nothing.
  says: string;
  // Whether it waits for an answer itself, which a worker of it does apart.
  asks: boolean;
  // Whether there is something else that the user has not seen.
  unread: boolean;
  atWork: boolean;
  // Whether it waits for another Bot to reply.
  awaits: boolean;
  // The ones that it is not done with, the oldest first.
  workers: WorkerRow[];
  // Whether they are shown.
  expanded: boolean;
};

// `task` is what the user has the Bot do, `schedules` what it does at set times, and `notes`
// what it noted down, the newest first.
export type Setup = { task: string; schedules: Schedule[]; notes: Note[] };

// `when` is in words, and `prompt` is what the Bot is to do then.
export type Schedule = { id: string; name: string; when: string; prompt: string; paused: boolean };

// `file` is where it is among the notes, `about` one line, and `text` Markdown. `when` says
// what the Bot does when it needs it, and `source` where it is from, which can be an address.
// `at` is when it was last written.
export type Note = {
  file: string;
  about: string;
  when: string | null;
  source: string | null;
  text: string;
  at: number;
};

// What the user changes about a Bot. What is not there stays as it is.
export type Changes = { name?: string; mark?: number; task?: string };

// All that can be done with a Bot can be done with a worker, by its ID.
export type WorkerRow = {
  id: string;
  title: string;
  // Also while only a command that it left running still runs.
  runs: boolean;
  atWork: boolean;
  // Whether it waits for an answer.
  asks: boolean;
};

// The ID of the Bot that has the worker with this ID, or that has it itself.
export function botOf(id: string): string {
  return id.split("/")[0];
}

export type Tool =
  | { type: "run"; command: string }
  | { type: "edit"; path: string }
  | { type: "write"; path: string }
  // An edit or a whole file, in what the Bot notes down.
  | { type: "note"; path: string }
  // The same in what Claude Code remembers, of a repository or from before a Bot had notes.
  | { type: "memory"; path: string }
  | { type: "read"; path: string }
  | { type: "search"; pattern: string }
  | { type: "searchWeb"; query: string }
  | { type: "fetch"; url: string }
  | { type: "other"; name: string };

export type End = {
  at: string | null;
  outcome: "done" | "failed" | "refused" | "stopped" | "notRun";
  created: boolean;
  added: number;
  removed: number;
  // Whether there is something to show of what came out.
  output: boolean;
};

// What came out of a step. Each line of a hunk starts with a plus, a minus or a space.
export type Output =
  | { type: "text"; value: string }
  | { type: "changes"; value: { created: boolean; hunks: Hunk[] } };
export type Hunk = { oldStart: number; newStart: number; lines: string[] };

// An image that the user attached. `path` is the file that it is from, if it is from one,
// and the size is in pixels.
export type Image = { id: string; path: string | null; width: number; height: number };

// What the user says is in parts, in their order. The path of a folder ends with a slash.
export type Part =
  | { type: "text"; value: string }
  | { type: "command"; value: string }
  | { type: "image"; value: Image }
  | { type: "file"; value: { path: string } };

export type What =
  | { type: "said"; parts: Part[] }
  // To a worker, by its Bot.
  | { type: "told"; text: string }
  | { type: "answer"; text: string; cut: boolean }
  | { type: "step"; tool: Tool; end: End | null }
  | {
      type: "asked";
      questions: string[];
      reply: { type: "answers"; value: string[][] } | { type: "skipped" } | null;
    }
  | { type: "plan"; text: string; reply: "approved" | "replied" | "stopped" | "failed" | null }
  // In a form that Hako does not know. What it is comes when it is opened.
  | { type: "unknown" }
  | { type: "printed"; text: string }
  // Claude knows a summary of what is above it. `took` is in milliseconds.
  | { type: "compacted"; took: number | null }
  | { type: "cleared" }
  | ({ type: "server" } & OfServer)
  // Something between the Bot and the worker with this number. `output` is whether there is
  // a text to it.
  | { type: "worker"; worker: number; did: Did; output: boolean }
  | ({ type: "bot" } & OfBot)
  | ({ type: "message" } & Passed)
  | ({ type: "schedule" } & OfSchedule)
  | ({ type: "scheduled" } & Scheduled)
  | ({ type: "trouble" } & Trouble);

// The Bot made a Bot, `bot` being its ID, or changed one. `before` is the name that it had,
// if that was another one. `added` and `removed` are the lines of what it is to do, and
// `output` is whether there are any.
export type OfBot = {
  bot: string;
  name: string;
  before: string | null;
  created: boolean;
  added: number;
  removed: number;
  output: boolean;
};

// What went between the Bot and another one, `bot` being the ID of that one. `request` is the ID
// of the request that it is, or that it is about, and `output` whether there is a text to it.
export type Passed = {
  bot: string;
  name: string;
  did: "sent" | "replied" | "received" | "gotReply" | "ended";
  request: string;
  output: boolean;
};

// The Bot made a schedule, or changed or deleted one. `before` is the name that it had, if that
// was another one, `when` is in words, and `output` is whether there is something to do then.
export type OfSchedule = {
  name: string;
  before: string | null;
  did: "created" | "changed" | "deleted";
  when: string;
  output: boolean;
};

// The time of a schedule came. `due` is the one that it was for, as in `2026-12-30T09:00`.
export type Scheduled = { name: string; due: string; output: boolean };

// What a Bot waits for another one to reply to, since when in milliseconds.
export type Awaited = { request: string; since: number };

// What an MCP server asked while a tool of it ran, in its words, and what became of that.
export type OfServer = { server: string; message: string; wanted: Wanted; became: Became };
export type Wanted = "answer" | "confirmation" | "visit";
export type Became =
  | { type: "answered"; value: Given[] }
  // The user was at a page of this host.
  | { type: "opened"; value: string }
  | { type: "accepted" | "declined" | "skipped" | "takenBack" }
  // Hako does not know how to ask it.
  | { type: "unknown" };
export type Given = { label: string; value: string };

export type Did = "started" | "messaged" | "done" | "failed" | "notAllowed" | "finished";

// `at` is when it was said or began.
export type Item = { id: string; at: string | null; what: What };

export type Change =
  | { type: "add"; value: { item: Item; before: string | null } }
  | { type: "replace"; value: Item }
  | { type: "remove"; value: string }
  | { type: "writes"; value: string }
  | { type: "written" }
  // Since when Claude Code makes the conversation shorter, if it does.
  | { type: "compacts"; value: string | null };

// What a Bot waits for that goes on by itself. `soFar` is how far it is.
export type Holdup = { says: string; soFar: string | null };

// What keeps a Bot from going on.
export type Trouble = {
  says: string;
  // In the words of Claude Code or of macOS.
  why: string | null;
  // The settings that Claude Code cannot read. `setting` is empty for the file as a whole.
  files: { name: string; errors: { setting: string; message: string }[] }[];
  // The words of the button that has the Bot go on.
  goesOn: string | null;
};

export type ChoiceQuestion = {
  question: string;
  // Whether more than one can be chosen.
  several: boolean;
  options: { label: string; description: string | null }[];
};

export type Question = {
  id: string;
  // The ID of the item that it is about.
  item: string | null;
  // All that it asks, in one sentence.
  sentence: string;
  // What Claude says that it is for.
  description: string | null;
  shown:
    | { type: "code"; text: string }
    // Of a file, or of what a Bot is to do. Each line starts with a plus, a minus or a space.
    | { type: "change"; path: string | null; renamed: [string, string] | null; lines: string[] }
    | { type: "plan"; text: string }
    // To another Bot, as it is.
    | { type: "message"; text: string }
    // All of a schedule as it is to be.
    | { type: "schedule"; renamed: [string, string] | null; when: string; text: string }
    | { type: "choices"; questions: ChoiceQuestion[] }
    // Of an MCP server. Without a field, it is only a yes or a no.
    | { type: "form"; server: string; fields: Field[] }
    // `opened` is whether the user had the page opened from here.
    | { type: "link"; server: string; page: Page; opened: boolean };
  // What the user filled in when the window was last open.
  filled: Filled | null;
};

// `value` is there from the start.
export type Field = {
  key: string;
  label: string | null;
  description: string | null;
  required: boolean;
} & (
  | {
      type: "text";
      format: "email" | "uri" | "date" | "dateTime" | null;
      min: number | null;
      max: number | null;
      value: string | null;
    }
  | { type: "number"; whole: boolean; min: number | null; max: number | null; value: number | null }
  | { type: "yesNo"; value: boolean | null }
  | { type: "one"; options: { value: string; label: string }[]; value: string | null }
  | {
      type: "several";
      options: { value: string; label: string }[];
      min: number | null;
      max: number | null;
      value: string[];
    }
);

// `looks` is the host with the letters in it that are not of the alphabet, if there are
// any. It can look like another site then.
export type Page = { url: string; host: string; looks: string | null };

// What a worker waits for an answer to, which goes to its conversation. The wish is what it
// wants, after its title.
export type WorkerAsks = { worker: string; title: string; wish: string; question: Question };

// A worker, `worker` being its ID. `worked` is in milliseconds.
export type Known = { number: number; worker: string; title: string; worked: number };

export type Answer =
  | { type: "yes" }
  | { type: "no" }
  // For each of the choices, what was chosen and written.
  | { type: "chosen"; value: string[][] }
  // For an MCP server, by the keys of the fields.
  | { type: "filled"; value: Record<string, unknown> };

export type State =
  | { type: "idle" }
  | { type: "preparing" }
  | { type: "working" }
  | { type: "heldUp"; value: Holdup }
  | { type: "asks"; value: Question }
  | { type: "failed"; value: Trouble }
  // Its Bot is done with it, and it can only be read.
  | { type: "stopped" };

// What the user said to a Bot at work, which it did not read yet.
export type Waiting = { id: string; parts: Part[] };

// What the user chose for a Bot, as Claude Code calls it. The settings of the user say
// what was not chosen.
export type Choice = { model: string | null; effort: string | null };

export type Runs = {
  chosen: Choice;
  // What it runs with, once that is known. `model` is the `id` of one.
  now: { model: string; effort: string | null } | null;
  // What there is to choose, once Claude Code ran. One has the value `default`.
  models: { value: string; id: string; name: string; efforts: string[] }[];
};

// A command or a skill. The hint says what to write after it.
export type Command = { name: string; description: string; hint: string | null };

// What the user gets back in the box to write in: the Bot was stopped before it read it,
// or it was taken out of the queue. The number is higher each time.
export type Returned = { number: number; parts: Part[] };

// Something about the Bot with the ID `bot`. All but `row` and `returned` is only of the
// one that was opened last, and starts with `opened`.
export type News = { bot: string } &
  // It can be one that was gone.
  (
    | { type: "row"; value: Row }
    | { type: "gone" }
    | {
        type: "opened";
        value: {
          // Of a worker, and none for a Bot.
          title: string | null;
          items: Item[];
          writing: string;
          compacting: string | null;
          state: State;
          queue: Waiting[];
          held: string[] | null;
          runs: Runs;
          asking: WorkerAsks[];
          known: Known[];
          awaits: Awaited[];
        };
      }
    | { type: "changed"; value: Change[] }
    | { type: "now"; value: State }
    | { type: "queue"; value: Waiting[] }
    // Why hooks of the user held back what is in the box again, or that this is over.
    | { type: "held"; value: string[] | null }
    | { type: "returned"; value: Returned }
    | { type: "runs"; value: Runs }
    // There may be something else to offer after a slash.
    | { type: "commands" }
    // The newest first.
    | { type: "asking"; value: WorkerAsks[] }
    // The user pressed something outside the window that is of it, as a notice.
    | { type: "goTo" }
    // It is done with an answer that the user does not see.
    | { type: "answered" }
    | { type: "task"; value: string }
    | { type: "schedules"; value: Schedule[] }
    // The user wants to see what it is, from outside the window.
    | { type: "setup" }
    | { type: "known"; value: Known[] }
    | { type: "awaits"; value: Awaited[] }
  );

export type Begin = {
  rows: Row[];
  open: string | null;
  // The Bot to show the settings of, in the place of that conversation.
  setup: string | null;
  drafts: Record<string, Part[]>;
  choosings: Record<string, Asked>;
  // What is not in the drafts yet.
  returned: Record<string, Returned[]>;
};

// These run side by side in Rust, and what the user did last has to come last.
let last: Promise<unknown> = Promise.resolve();
function inTurn<Answer>(command: string, args: InvokeArgs): Promise<Answer> {
  const ask = () => invoke<Answer>(command, args);
  const asked = last.then(ask, ask);
  last = asked;
  return asked;
}

// Has Rust tell of the Bots from now on, in order.
export function followBots(onNews: (news: News) => void): Promise<Begin> {
  return invoke("follow_bots", { news: new Channel(onNews) });
}

export function openBot(id: string): Promise<void> {
  return inTurn("open_bot", { id });
}

// Shows the workers of a Bot in the list, or hides them, also the next time.
export function expandBot(id: string, expanded: boolean): Promise<void> {
  return inTurn("expand_bot", { id, expanded });
}

// The mark that the next Bot gets, when the user chooses no other.
export function freeMark(): Promise<number> {
  return invoke("free_mark_for_bot");
}

// Makes a Bot that is to do the `task`. Nothing when there is nothing to see in the name.
export function makeBot(name: string, mark: number, task: string): Promise<Row | null> {
  return inTurn("make_bot", { name, mark, task });
}

// What there is to change about a Bot, besides what its row shows.
export function setupOfBot(id: string): Promise<Setup> {
  return inTurn("setup_of_bot", { id });
}

// Answers with the row, with the name that the Bot has then.
export function setUpBot(id: string, changes: Changes): Promise<Row> {
  return inTurn("set_up_bot", { id, changes });
}

// The news have what comes of it. It does not wait for what else was asked, such as to delete
// a Bot, which first has to stop.
export function pauseSchedule(bot: string, id: string, paused: boolean): Promise<void> {
  return invoke("pause_schedule", { bot, id, paused });
}

export function deleteSchedule(bot: string, id: string): Promise<void> {
  return invoke("delete_schedule", { bot, id });
}

// The Bot is gone with the news of that, and its conversations a moment later.
export function deleteBot(id: string): Promise<void> {
  return inTurn("delete_bot", { id });
}

// Whether the window has the keyboard, and the user sees what comes.
export function botsInFront(inFront: boolean): Promise<void> {
  return inTurn("bots_in_front", { inFront });
}

// Answers with whether it was said. A Bot that is at work reads it when it gets to it, or
// at once when it `answers` what the Bot waits for.
export function sayToBot(id: string, parts: Part[], answers: boolean): Promise<boolean> {
  return inTurn("say_to_bot", { id, parts, answers });
}

// `id` is of the Bot or of its worker that asks.
export function answerBot(id: string, question: string, answer: Answer): Promise<void> {
  return inTurn("answer_bot", { id, question, answer });
}

// The items before the one with the ID `before`, none when it is the first.
export function earlierWithBot(id: string, before: string): Promise<Item[]> {
  return invoke("earlier_with_bot", { id, before });
}

// The commands and skills to offer for what is `typed` after a slash, the best first.
export function commandsOfBot(id: string, typed: string, first: boolean): Promise<Command[]> {
  return invoke("commands_of_bot", { id, typed, first });
}

export function outputOfStep(id: string, step: string): Promise<Output | null> {
  return invoke("output_of_step", { id, step });
}

// Keeps what the user chose of what the item with this ID asks.
export function keepChoosing(item: string, asked: Asked): Promise<void> {
  return inTurn("keep_choosing", { item, asked });
}

// Keeps what the user filled in for an MCP server, for as long as it asks.
export function keepFilled(id: string, question: string, filled: Filled): Promise<void> {
  return inTurn("keep_filled", { id, question, filled });
}

// Opens the page that an MCP server asks for. It fails when no browser opened.
export function openPageOfQuestion(id: string, question: string): Promise<void> {
  return inTurn("open_page_of_question", { id, question });
}

// Stops what the Bot does, and gives back what it did not read.
export function stopBot(id: string): Promise<void> {
  return inTurn("stop_bot", { id });
}

// Has a Bot go on that something kept from it.
export function goOnWithBot(id: string): Promise<void> {
  return inTurn("go_on_with_bot", { id });
}

export function openSettingsOfBot(id: string): Promise<void> {
  return invoke("open_settings_of_bot", { id });
}

// Has the Bot read all of its queue at once, and leave what it does for that.
export function readQueueNow(id: string): Promise<void> {
  return inTurn("read_queue_now", { id });
}

// Takes one text out of the queue. The user gets it `back`, or drops it.
export function takeOutOfQueue(id: string, said: string, back: boolean): Promise<void> {
  return inTurn("take_out_of_queue", { id, said, back });
}

// Has the Bot run with another model or effort from its next step on.
export function chooseForBot(id: string, choice: Choice): Promise<void> {
  return inTurn("choose_for_bot", { id, choice });
}

// Keeps what is written and not sent, as the window can close at any time. What came
// back up to the number `took` is in it now, and Rust does not keep that any more.
export function keepDraft(id: string, draft: Part[], took: number | null = null): Promise<void> {
  return inTurn("keep_draft", { id, draft: draft.length === 0 ? null : draft, took });
}

// Answers with whether it is copied.
export function copyText(text: string): Promise<boolean> {
  return invoke("copy_from_bot", { text });
}

// The URLs of the files that the user just pasted, dropped or chose. What is no file of
// this Mac has none.
export function pastedFiles(): Promise<string[]> {
  return invoke("pasted_files");
}
export function droppedFiles(): Promise<string[]> {
  return invoke("dropped_files");
}
export function chooseFiles(): Promise<string[]> {
  return invoke("choose_files");
}

// What there is at a URL, as something that the user can say.
export function attachFile(url: string): Promise<Part | null> {
  return invoke("attach_file", { url });
}

// The same for a file that has no URL. It is kept for as long as the Bot is there, unless
// it is an image.
export async function attachData(bot: string, file: File): Promise<Part | null> {
  const headers = { bot, name: encodeURIComponent(file.name) };
  return invoke("attach_data", await file.arrayBuffer(), { headers });
}

export function addressOf({ id }: Image): string {
  return `picture://localhost/${id}`;
}

// Shows a file or folder in the Finder.
export function showFile(path: string): Promise<void> {
  return invoke("show_file", { path });
}

// Opens the address in the browser of the user.
export function openLink(address: string): Promise<void> {
  return invoke("open_link", { address });
}
