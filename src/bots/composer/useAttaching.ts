import { useCallback, useRef, useState } from "react";

import { attachData, attachFile, type Part } from "../backend";
import { nameOf } from "./editor";
import type { Loading } from "./parts";

// How many of them Rust looks at at once. Each takes a process, and a photo much memory.
const AT_ONCE = 4;
const last: Promise<unknown>[] = Array.from({ length: AT_ONCE }, () => Promise.resolve());
let asks = 0;
function inTurn(ask: () => Promise<Part | null>): Promise<Part | null> {
  const place = asks++ % AT_ONCE;
  const asked = last[place].then(ask, ask);
  last[place] = asked;
  return asked;
}

// Has Rust look at what the user attaches, and keeps what it found by the keys of what is
// loading, for the drafts of all Bots: the user can go to another one before it is there.
// Nothing is found of what cannot be attached.
export function useAttaching() {
  const [found, setFound] = useState<Record<string, Part[]>>({});

  const keys = useRef(0);
  const load = useCallback((name: string | null, asked: Promise<(Part | null)[]>): Loading => {
    const key = String(++keys.current);
    const put = (parts: (Part | null)[]) => {
      const there = parts.filter((part) => part !== null);
      setFound((found) => ({ ...found, [key]: there }));
    };
    asked.then(put, () => put([]));
    return { type: "loading", key, name };
  }, []);

  // `urls` are of the same files, in their order. There are none when no file of this Mac
  // is in it.
  const attachFiles = useCallback(
    (bot: string, files: File[], urls: Promise<string[]>) =>
      files.map((file, at) => {
        const look = async () => {
          const all = await urls;
          if (all.length === 0) return [await inTurn(() => attachData(bot, file))];
          const isLast = at === files.length - 1;
          const mine = all.slice(at, isLast ? undefined : at + 1);
          return Promise.all(mine.map((url) => inTurn(() => attachFile(url))));
        };
        return load(nameOf(file), look());
      }),
    [load],
  );
  const attachUrls = useCallback(
    (urls: string[]) =>
      urls.map((url) =>
        load(
          nameIn(url),
          inTurn(() => attachFile(url)).then((part) => [part]),
        ),
      ),
    [load],
  );
  return { found, attachFiles, attachUrls };
}

function nameIn(url: string): string {
  const name = url.split("/").filter(Boolean).pop() ?? url;
  try {
    return decodeURIComponent(name);
  } catch {
    return name;
  }
}
