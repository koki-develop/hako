import type { ChangeEvent, KeyboardEvent, RefObject } from "react";

import { CrossButton } from "./CrossButton";

import "./search.css";

type SearchFieldProps = {
  ref: RefObject<HTMLInputElement | null>;
  // What it is called, where that is not clear from its place.
  label?: string;
  value: string;
  onChange: (value: string) => void;
  onKeyDown: (event: KeyboardEvent<HTMLInputElement>) => void;
  // The id of the list it searches.
  list: string;
  // Whether it has the keyboard as it comes.
  autoFocus?: boolean;
};

// The search beside the name of what it searches.
export function SearchField(props: SearchFieldProps) {
  const { ref, label = "検索", value, onChange, onKeyDown, list, autoFocus = false } = props;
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
        aria-label={label}
        aria-controls={list}
        placeholder="検索"
        value={value}
        onChange={(event: ChangeEvent<HTMLInputElement>) => onChange(event.target.value)}
        onKeyDown={onKeyDown}
        // Only where the page is opened to find something in it.
        // react-doctor-disable-next-line react-doctor/no-autofocus
        autoFocus={autoFocus}
        spellCheck={false}
        autoCorrect="off"
        autoComplete="off"
        autoCapitalize="off"
      />
      {value && <CrossButton tabIndex={-1} aria-label="検索を消去" onClick={clear} />}
    </label>
  );
}
