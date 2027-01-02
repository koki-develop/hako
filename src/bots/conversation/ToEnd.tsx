import type { Ref } from "react";

import { keepKeyboard } from "../../shared/page/keepKeyboard";
import { PushButton } from "../../shared/ui/buttons";
import { DownMark } from "../marks/marks";
import type { Below } from "./useFollowing";

type ToEndProps = {
  ref: Ref<HTMLButtonElement>;
  below: Below;
  onPress: () => void;
  onScroll: (pixels: number) => void;
};

// The way back to the end of a conversation, for who went up in it. It stays in the page when it
// does not show, so that it can fade.
export function ToEnd({ ref, below, onPress, onScroll }: ToEndProps) {
  return (
    <PushButton
      className="to-end"
      ref={ref}
      data-below={below ?? undefined}
      aria-label={below === "new" ? "一番下に移動、未読あり" : "一番下に移動"}
      onMouseDown={keepKeyboard}
      onClick={onPress}
      // It comes right where the pointer can be as the user scrolls.
      onWheel={({ deltaY }) => onScroll(deltaY)}
    >
      <DownMark />
      <i className="dot" />
    </PushButton>
  );
}
