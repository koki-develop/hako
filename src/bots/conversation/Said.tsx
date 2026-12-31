import { type ReactNode, useLayoutEffect, useRef, useState } from "react";

import { cover } from "../../shared/motion/motion";
import { PushButton } from "../../shared/ui/buttons";
import { addressOf, type Image, type Part, showFile } from "../backend";
import {
  type Attached,
  type AttachedImage,
  endsOf,
  imagesOf,
  named,
  type NamedLoading,
  type NamedPart,
  spoken,
} from "../composer/parts";
import { FileMark, FolderMark } from "../marks/marks";

// The side that an image has at most when it is alone above what was said, in points.
const ALONE = 280;
// How high several are, and how wide each can be.
const ROW = 124;
const ROW_WIDTH = 320;
// One that is very long and narrow is cut, so that there is something to see and press.
const NARROWEST = 24;

// What the user said, with the images above it.
export function Bubble({ parts }: { parts: Part[] }) {
  const [large, setLarge] = useState<AttachedImage | null>(null);
  const all = named(parts);
  const images = imagesOf(all);
  // An image alone is there already.
  const says = all.some((part) => part.type !== "image" && !isBlank(part));
  const open = (attached: Attached) => {
    if (attached.type === "image") setLarge(attached);
    else void showFile(attached.path);
  };
  const text = all.map((part, at) => inText(part, at, open));
  if (images.length === 0) {
    return (
      <div className="said" role="group" aria-label="自分">
        {text}
      </div>
    );
  }
  return (
    <div className="said-with-images" role="group" aria-label="自分">
      <div className="images">
        {images.map((attached, at) => (
          <PushButton key={at} aria-label={spoken(attached)} onClick={() => setLarge(attached)}>
            <Picture image={attached.image} size={sizeOf(attached.image, images.length === 1)} />
          </PushButton>
        ))}
      </div>
      {says && <div className="said">{text}</div>}
      {large && <Large attached={large} onClose={() => setLarge(null)} />}
    </div>
  );
}

// The same on a line of its own, where nothing in it can be pressed.
export function Said({ parts }: { parts: Part[] }) {
  return <>{named(parts).map((part, at) => inText(part, at))}</>;
}

function inText(part: NamedPart, at: number, onOpen?: (attached: Attached) => void): ReactNode {
  if (part.type === "text") return <span key={at}>{part.text}</span>;
  if (part.type === "command") return <code key={at}>{part.text}</code>;
  return <Chip key={at} attached={part} onOpen={onOpen && (() => onOpen(part))} />;
}

type ChipProps = {
  attached: Attached | NamedLoading;
  onOpen?: () => void;
  // Its image is not there any more.
  onGone?: () => void;
};

// An image or a file in the middle of a text. The place of an image that is loading is
// empty.
export function Chip({ attached, onOpen, onGone }: ChipProps) {
  const [start, end] = endsOf(attached.name);
  const inside = (
    <>
      {attached.type === "image" ? (
        <Picture image={attached.image} onGone={onGone} />
      ) : attached.type === "loading" && attached.isImage ? (
        <span className="picture" />
      ) : attached.type === "folder" ? (
        <FolderMark />
      ) : (
        <FileMark />
      )}
      <span className="chip-start">{start}</span>
      <span>{end}</span>
    </>
  );
  if (!onOpen || attached.type === "loading") return <span className="chip">{inside}</span>;
  return (
    <PushButton className="chip" aria-label={spoken(attached)} onClick={onOpen}>
      {inside}
    </PushButton>
  );
}

// An image over all of the window, until it is clicked or Escape is pressed.
export function Large({ attached, onClose }: { attached: AttachedImage; onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  // Closed while it is still in the page, it gives the keyboard back to what had it.
  useLayoutEffect(() => {
    const shown = dialog.current!;
    shown.showModal();
    const leaves = cover(shown);
    return () => {
      leaves();
      shown.close();
    };
  }, []);
  return (
    // The pointer has all of it, and the keyboard has Escape.
    // react-doctor-disable-next-line react-doctor/no-noninteractive-element-interactions
    <dialog
      ref={dialog}
      className="large"
      aria-label={spoken(attached)}
      onClick={onClose}
      onClose={onClose}
      onKeyDown={(event) => {
        if (event.key !== "Escape") return;
        // It is for this alone, and does not stop the Bot.
        event.preventDefault();
        onClose();
      }}
    >
      {/* There is nothing to show of one that is gone. */}
      <img src={addressOf(attached.image)} alt="" onError={onClose} />
    </dialog>
  );
}

type Size = { width: number; height: number };

// The names of images are on what they are in.
function Picture({ image, size, onGone }: { image: Image; size?: Size; onGone?: () => void }) {
  const [isGone, setIsGone] = useState(false);
  // Its place stays empty, without the mark that a browser has for it.
  if (isGone) return <span className="picture" style={size} />;
  return (
    <img
      className="picture"
      src={addressOf(image)}
      alt=""
      loading="lazy"
      onError={() => {
        setIsGone(true);
        onGone?.();
      }}
      {...size}
    />
  );
}

function isBlank(part: NamedPart): boolean {
  return part.type === "text" && part.text.trim() === "";
}

// How large it is drawn, so that nothing moves once it is there.
function sizeOf({ width, height }: Image, alone: boolean): Size {
  const scale = alone ? Math.min(1, ALONE / width, ALONE / height) : ROW / height;
  const side = (length: number, most: number) =>
    Math.min(Math.max(Math.round(length * scale), Math.min(length, NARROWEST)), most);
  return alone
    ? { width: side(width, ALONE), height: side(height, ALONE) }
    : { width: side(width, ROW_WIDTH), height: ROW };
}
