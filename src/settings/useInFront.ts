import { useEffect, useState } from "react";

// Whether the window has the keyboard. macOS draws the windows behind it with
// less colour. The page draws before the window shows, which then takes the
// keyboard, so it starts as it is to look there.
export function useInFront(): boolean {
  const [inFront, setInFront] = useState(true);
  useEffect(() => {
    const onFocus = () => setInFront(true);
    const onBlur = () => setInFront(false);
    window.addEventListener("focus", onFocus);
    window.addEventListener("blur", onBlur);
    return () => {
      window.removeEventListener("focus", onFocus);
      window.removeEventListener("blur", onBlur);
    };
  }, []);
  return inFront;
}
