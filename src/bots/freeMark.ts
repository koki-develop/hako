// Which mark a new Bot gets.

import { BOT_MARKS } from "./botMarks";

// The first of those that the fewest Bots have. `taken` has the number of each Bot.
export function freeMark(taken: number[]): number {
  const counts = BOT_MARKS.map(
    (_, mark) => taken.filter((one) => one % BOT_MARKS.length === mark).length,
  );
  return counts.indexOf(Math.min(...counts));
}
