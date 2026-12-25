// The day of a time in milliseconds, with its year when that is not the one of `now`.
export function day(time: number, now = Date.now()): string {
  const at = new Date(time);
  const short = `${at.getMonth() + 1}/${at.getDate()}`;
  const year = at.getFullYear();
  return year === new Date(now).getFullYear() ? short : `${year}/${short}`;
}
