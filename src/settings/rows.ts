// How the rows of a list change while it is on the screen. Nothing here draws or
// asks anything.

// The rows of `fresh` in the order they are `shown`, so that none moves away from
// under the pointer, and new ones after them. A row that `fresh` has no more goes.
export function inPlace<Row extends { id: string }>(
  shown: readonly Row[],
  fresh: readonly Row[],
): Row[] {
  const left = new Map(fresh.map((row) => [row.id, row]));
  const staying = shown.flatMap(({ id }) => {
    const row = left.get(id);
    left.delete(id);
    return row ? [row] : [];
  });
  return [...staying, ...left.values()];
}
