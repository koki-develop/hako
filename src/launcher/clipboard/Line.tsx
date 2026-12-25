import type { Clip } from "../backend";
import { Picture } from "./Picture";

// What a row of the list shows of a clip. A file that is gone is faint.
export function Line({ clip, isGone }: { clip: Clip; isGone: boolean }) {
  if (clip.kind === "text") return <span className="hit-name">{clip.line}</span>;
  if (clip.kind === "images") {
    const { address, width, height } = clip.picture;
    return (
      <>
        <Picture address={address} className="hit-picture" />
        <span className="hit-name hit-size">
          {width} × {height}
          {others(clip.others)}
        </span>
      </>
    );
  }
  return (
    <span className={isGone ? "hit-file gone" : "hit-file"}>
      <img className="hit-icon" src={clip.icon} alt="" draggable={false} />
      <span className="hit-name">{clip.name}</span>
      {clip.others > 0 && <span className="hit-others">{others(clip.others)}</span>}
      {isGone && (
        <span className="unseen">
          {clip.others > 0 ? "一部のファイルが見つかりません" : "ファイルが見つかりません"}
        </span>
      )}
    </span>
  );
}

function others(count: number): string {
  return count > 0 ? ` ほか ${count} 件` : "";
}
