import { useEffect, useState } from "react";

// Whether the last thing the user did was with the pointer and not with a key.
// WebKit rings a menu that was clicked, which macOS does with none.
export function useUsesPointer(): boolean {
  const [usesPointer, setUsesPointer] = useState(false);

  useEffect(() => {
    const onPointer = () => setUsesPointer(true);
    const onKey = () => setUsesPointer(false);
    window.addEventListener("pointerdown", onPointer);
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("pointerdown", onPointer);
      window.removeEventListener("keydown", onKey);
    };
  }, []);

  return usesPointer;
}
