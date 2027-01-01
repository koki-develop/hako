import type { ComponentProps } from "react";

type Props = Pick<
  ComponentProps<"input">,
  "ref" | "value" | "onKeyDown" | "onCompositionStart" | "onCompositionEnd"
> & {
  // What it searches, which it shows while it is empty.
  label: string;
  // Whether it says that its list is open, and the id of that list while one is in the page.
  expanded: boolean;
  list: string | undefined;
  // What that is, when it is not a list of rows.
  popup?: "grid";
  onType: (text: string) => void;
};

// The input at the top of a screen that searches. It is a combobox to assistive technology,
// which hears of the selected row through it:
// https://www.w3.org/WAI/ARIA/apg/patterns/combobox/
export function SearchInput({ ref, label, expanded, list, popup, value, onType, ...on }: Props) {
  return (
    <input
      ref={ref}
      className="search"
      type="text"
      role="combobox"
      aria-label={label}
      aria-autocomplete="list"
      aria-haspopup={popup}
      aria-expanded={expanded}
      aria-controls={list}
      placeholder={label}
      value={value}
      onChange={(event) => onType(event.target.value)}
      {...on}
      // The screen exists to type into this input.
      // react-doctor-disable-next-line react-doctor/no-autofocus
      autoFocus
      spellCheck={false}
      autoCorrect="off"
      autoComplete="off"
      autoCapitalize="off"
    />
  );
}
