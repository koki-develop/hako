import { useEffect, useState } from "react";

import { type Clip, type Found, findFiles } from "../backend";

// How long a clip is selected before anyone looks for its files, which starts a
// process that nothing stops: not while the selection only passes over it.
const REST_MS = 150;

// Where the files are of each clip that was selected, by its id. When that cannot be
// told of one, it has none.
export function useFound(selected: Clip | undefined): ReadonlyMap<number, Found[]> {
  const [found, setFound] = useState<ReadonlyMap<number, Found[]>>(new Map());
  const id = selected?.kind === "files" ? selected.id : undefined;

  useEffect(() => {
    if (id === undefined) return;
    const rest = setTimeout(() => {
      findFiles(id).then(
        (files) => setFound((current) => new Map(current).set(id, files)),
        // Rust records why.
        () => {},
      );
    }, REST_MS);
    return () => clearTimeout(rest);
  }, [id]);

  return found;
}
