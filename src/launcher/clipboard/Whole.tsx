import { memo, type ReactNode, type RefObject } from "react";

import type { Found, WholeClip } from "../backend";
import { Files } from "./Files";
import { Picture } from "./Picture";
import { sizeOf } from "./size";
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
  return (
    <div className="pictures">
      {clip.pictures.map((picture, index) => (
        // They stay as they are, and in their order.
        // react-doctor-disable-next-line react-doctor/no-array-index-as-key
        <Picture
          key={index}
          address={picture.address}
          className="picture"
          style={sizeOf(picture, window.devicePixelRatio, clip.pictures.length === 1)}
        />
      ))}
    </div>
  );
}
