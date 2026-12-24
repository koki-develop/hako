// When something was copied, as the history says it: the time alone today, and
// with the day before. It keeps nothing for longer than three months, so no
// year.
export function copiedAt(at: number, now: number): string {
  const date = new Date(at);
  const today = new Date(now);
  const time = `${date.getHours()}:${String(date.getMinutes()).padStart(2, "0")}`;
  if (isSameDay(date, today)) return time;
  const yesterday = new Date(today.getFullYear(), today.getMonth(), today.getDate() - 1);
  if (isSameDay(date, yesterday)) return `昨日 ${time}`;
  return `${date.getMonth() + 1}月${date.getDate()}日 ${time}`;
}

function isSameDay(one: Date, other: Date): boolean {
  return one.toDateString() === other.toDateString();
}
