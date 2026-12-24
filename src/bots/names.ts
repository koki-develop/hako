// The names of the Bots. Rust sees to what else is in one (`bot.rs`).

// How many characters there are at most.
const LENGTH = 40;

const characters = new Intl.Segmenter();

export function short(name: string): string {
  const all = [...characters.segment(name)];
  return all.length <= LENGTH ? name : name.slice(0, all[LENGTH].index);
}
