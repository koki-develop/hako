// The order of the rows of a list. Nothing here draws or asks anything.

// As the Finder orders names in Japanese: numbers and Latin letters, then kana, then
// kanji by how they are read. A 9 comes before a 10. The order Rust breaks ties with
// is no order to look for a name in, as it has kanji by their code.
const names = new Intl.Collator("ja", { numeric: true });

export function byName<Row extends { name: string }>(rows: readonly Row[]): Row[] {
  return [...rows].sort((a, b) => names.compare(a.name, b.name));
}
