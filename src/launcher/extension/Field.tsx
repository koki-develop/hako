import type { KeyboardEvent, RefObject } from "react";

import { Caret } from "../Caret";
import { SearchInput } from "../SearchInput";

type Props = {
  ref: RefObject<HTMLInputElement | null>;
  // What the extension is called, which stands in the input until something is typed.
  title: string;
  // The list under it, while there is one.
  listId: string | undefined;
  // Whether assistive technology is told of the list.
  visible: boolean;
  // Whether the clipboard history is over the launcher.
  covered: boolean | undefined;
  text: string;
  onType: (text: string) => void;
  // An input method begins to compose what is typed, or is done with it.
  onCompose: (composing: boolean) => void;
  onKeyDown: (event: KeyboardEvent<HTMLInputElement>) => void;
};

// The input of an extension with its cursor, which is all there is to type into on its screen.
export function Field({ ref, title, listId, visible, covered, text, ...on }: Props) {
  return (
    <>
      <SearchInput
        ref={ref}
        label={title}
        expanded={visible && listId !== undefined}
        list={listId}
        value={text}
        onType={on.onType}
        onCompositionStart={() => on.onCompose(true)}
        onCompositionEnd={() => on.onCompose(false)}
        onKeyDown={on.onKeyDown}
      />
      <Caret of={ref} text={text} shown={covered} />
    </>
  );
}
