// Whom the conversation that is open is with.

import { botOf, type Row } from "./backend";

export type Who = {
  id: string;
  // The Bot, or the one whose worker it is.
  bot: Row;
  name: string;
  atWork: boolean;
};

export function whoIs(rows: Row[], open: string | null): Who | null {
  const bot = rows.find(({ id }) => open !== null && id === botOf(open));
  if (!bot || open === null) return null;
  if (open === bot.id) return { id: open, bot, name: bot.name, atWork: bot.atWork };
  // None is there any more when the Bot is done with it.
  const worker = bot.workers.find(({ id }) => id === open);
  return { id: open, bot, name: "ワーカー", atWork: worker?.atWork ?? false };
}

// A name with words after it: a space goes only between Japanese and what is not.
export function named(name: string): string {
  return /[!-~]$/.test(name) ? `${name} ` : name;
}
