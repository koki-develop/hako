import { useEffect, useState } from "react";

// How long something takes before the page says that it is on its way. Anything shown sooner
// is a flicker: https://www.nngroup.com/articles/progress-indicators/
const SLOW_MS = 1000;

// Whether the page has been busy for long.
export function useSlow(isBusy: boolean): boolean {
  const [isSlow, setIsSlow] = useState(false);

  useEffect(() => {
    if (!isBusy) return;
    const timer = setTimeout(() => setIsSlow(true), SLOW_MS);
    return () => {
      clearTimeout(timer);
      setIsSlow(false);
    };
  }, [isBusy]);

  return isSlow;
}
