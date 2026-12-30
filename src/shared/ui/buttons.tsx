// What a page has pressed, in place of `<button>`: whoever adds one says which of the two it is,
// and the pointer over it goes by that (pointer.css).

import type { ComponentProps } from "react";

// Looks like a button, a switch or a link: the pointer is a hand.
export function PushButton(props: ComponentProps<"button">) {
  return <button type="button" {...props} />;
}

// One of a list or a line of a page, to go to, to fold open or to choose, or a part of one: the
// pointer stays an arrow.
export function RowButton(props: ComponentProps<"button">) {
  return <button type="button" data-in-list="" {...props} />;
}
