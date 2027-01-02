import { Fragment, useState } from "react";
import { createPortal } from "react-dom";

import { arrives } from "../../shared/motion/motion";
import { useComing } from "../../shared/motion/useComing";
import { keepKeyboard } from "../../shared/page/keepKeyboard";
import { showFile } from "../backend";
import { Chip, Large } from "../conversation/Said";
import { type AttachedImage, type Draft, named, type NamedLoading } from "./parts";
import { Peek } from "./Peek";

type AttachmentsProps = {
  draft: Draft;
  // Where each of what is attached to it is drawn, in its order.
  places: HTMLElement[];
  // The one that the arrow keys went to.
  reached: HTMLElement | null;
  // The image with this ID is gone.
  onGone: (id: string) => void;
};

// The images and files in the box to write in. The box itself has only places for them.
export function Attachments({ draft, places, reached, onGone }: AttachmentsProps) {
  const [pointed, setPointed] = useState<HTMLElement | null>(null);
  const [large, setLarge] = useState<AttachedImage | null>(null);

  const all = named(draft).filter((part) => "name" in part);
  // Those of a draft that was there have no places at first.
  const comes = useComing(arrives, places.length >= all.length);
  const shown = [pointed, reached].find((place) => place && places.includes(place));
  const peeked = shown && all[places.indexOf(shown)];
  const open = (attached: (typeof all)[number]) => {
    if (attached.type === "image") setLarge(attached);
    else if (!isLoading(attached)) void showFile(attached.path);
  };
  return (
    <>
      {peeked?.type === "image" && <Peek image={peeked.image} place={shown!} />}
      {all.map((attached, at) => {
        const place = places[at];
        if (!place) return null;
        const chip = (
          // For the pointer alone: the arrow keys go to it as well.
          // react-doctor-disable-next-line react-doctor/no-static-element-interactions
          <span
            ref={comes}
            onMouseDown={keepKeyboard}
            onMouseEnter={() => setPointed(place)}
            onMouseLeave={() => setPointed(null)}
          >
            <Chip
              attached={attached}
              onOpen={() => open(attached)}
              onGone={() => attached.type === "image" && onGone(attached.image.id)}
            />
          </span>
        );
        return <Fragment key={place.dataset.place}>{createPortal(chip, place)}</Fragment>;
      })}
      {large && <Large attached={large} onClose={() => setLarge(null)} />}
    </>
  );
}

function isLoading(attached: { type: string }): attached is NamedLoading {
  return attached.type === "loading";
}
