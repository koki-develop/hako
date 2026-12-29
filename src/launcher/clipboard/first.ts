import { loaded } from "../../shared/page/loaded";
import { firstClips, readClip } from "../backend";
import type { First } from "./useWhole";

// How long a page waits for the pictures of the history before it shows without
// them.
const PICTURE_WAIT_MS = 100;

// What a page has of the history before it shows it, for the time with this number: the
// list, and the whole of the latest. The history had changed `changes` times then.
export async function readFirst(round: number, changes: number): Promise<First> {
  const turnedAt = Date.now();
  const clips = await firstClips(round);
  const latest = clips.state === "read" ? clips.clips[0] : undefined;
  const read = latest && { id: latest.id, clip: await readClip(latest.id, "") };
  return { changes, turnedAt, clips, read };
}

// Calls `then` once the pictures of the history under `root` have loaded, or the page
// has waited for them as long as it does: at once when it has none.
export function oncePictured(root: Element, then: () => void) {
  const pictures = Array.from(root.querySelectorAll<HTMLImageElement>(".clipboard img"));
  if (pictures.length === 0) then();
  else void loaded(pictures, PICTURE_WAIT_MS).then(then);
}
