import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { type KeyboardEvent, useEffect, useRef, useState } from "react";

function App() {
  const [query, setQuery] = useState("");
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    const unlisten = listen("launcher-shown", () => {
      setQuery("");
      inputRef.current?.focus();
    });

    return () => {
      void unlisten.then((stop) => stop());
    };
  }, []);

  function handleKeyDown(event: KeyboardEvent<HTMLInputElement>) {
    if (event.key !== "Escape") return;
    // Escape during a composition belongs to the input method. WebKit reports
    // the key that ends a composition with keyCode 229 and isComposing false.
    if (event.nativeEvent.isComposing || event.keyCode === 229) return;

    event.preventDefault();
    void invoke("hide_launcher");
  }

  return (
    <input
      ref={inputRef}
      className="search"
      type="text"
      placeholder="検索"
      value={query}
      onChange={(event) => setQuery(event.target.value)}
      onKeyDown={handleKeyDown}
      autoFocus
      spellCheck={false}
      autoCorrect="off"
      autoComplete="off"
      autoCapitalize="off"
    />
  );
}

export default App;
