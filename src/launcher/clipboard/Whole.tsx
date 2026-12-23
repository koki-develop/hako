import { type CSSProperties, memo, type ReactNode, type RefObject } from "react";

import type { Found, WholeClip } from "../backend";
import { Files } from "./Files";
import { Picture } from "./Picture";
import { ROOM, type Size, sizeOf } from "./size";
import { Text } from "./Text";

type Props = {
  clip: WholeClip | undefined;
  found: Found[] | undefined;
  scrollerRef: RefObject<HTMLDivElement | null>;
};

// The whole of the selected clip. It is drawn only when it is another: a text can be
// long.
export const Whole = memo(function Whole({ clip, found, scrollerRef }: Props) {
  return (
    <div ref={scrollerRef} className="whole" role="region" aria-label="内容">
      {clip && contentOf(clip, found)}
    </div>
  );
});

function contentOf(clip: WholeClip, found: Found[] | undefined): ReactNode {
  if (clip.kind === "text") return <Text text={clip.text} marks={clip.marks} />;
  if (clip.kind === "files") return <Files files={clip.files} found={found} />;
  const isAlone = clip.pictures.length === 1;
  const sizes = clip.pictures.map((picture) => sizeOf(picture, window.devicePixelRatio, isAlone));
  const isWide = sizes.some(({ width }) => width > ROOM.width);
  return (
    <div className={isWide ? "pictures wide" : "pictures"}>
      {clip.pictures.map(({ address }, index) => (
        // They stay as they are, and in their order.
        // react-doctor-disable-next-line react-doctor/no-array-index-as-key
        <Picture key={index} address={address} className="picture" style={shapeOf(sizes[index])} />
      ))}
    </div>
  );
}

// Not a height, so that one keeps its shape where a scroll bar takes some of the room.
function shapeOf({ width, height }: Size): CSSProperties {
  return { width, aspectRatio: `${width} / ${height}` };
}
