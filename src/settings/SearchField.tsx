import type { ChangeEvent, KeyboardEvent, RefObject } from "react";

import { CrossButton } from "../CrossButton";

type SearchFieldProps = {
  ref: RefObject<HTMLInputElement | null>;
  value: string;
  onChange: (value: string) => void;
  onKeyDown: (event: KeyboardEvent<HTMLInputElement>) => void;
  // The id of the list it searches.
  list: string;
};

// The search beside the name of a page. It has the keyboard as the page opens.
export function SearchField({ ref, value, onChange, onKeyDown, list }: SearchFieldProps) {
  const clear = () => {
    onChange("");
    ref.current?.focus();
  };
  return (
    <label className="search">
      <svg viewBox="0 0 16 16" aria-hidden="true">
        <path d="M11 6.800a4.200 4.200 0 1 1-8.400 0a4.200 4.200 0 1 1 8.400 0M10 10l3.500 3.500" />
      </svg>
      <input
        ref={ref}
        type="text"
        role="searchbox"
        aria-label="検索"
        aria-controls={list}
        placeholder="検索"
        value={value}
        onChange={(event: ChangeEvent<HTMLInputElement>) => onChange(event.target.value)}
        onKeyDown={onKeyDown}
        // The page is opened to find an app in it.
        // react-doctor-disable-next-line react-doctor/no-autofocus
        autoFocus
        spellCheck={false}
        autoCorrect="off"
        autoComplete="off"
        autoCapitalize="off"
      />
      {value && <CrossButton tabIndex={-1} aria-label="検索を消去" onClick={clear} />}
    </label>
  );
}
