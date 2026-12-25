// How far the user is: a part for each screen that sets something, done, showing
// now or left. `at` counts the parts that are done.
export function Steps({ at, all }: { at: number; all: number }) {
  // What is done at the end is still the last one.
  const now = Math.min(at + 1, all);
  return (
    <div
      className="steps"
      role="progressbar"
      aria-label="進行状況"
      aria-valuemin={0}
      aria-valuemax={all}
      aria-valuenow={now}
      aria-valuetext={`ステップ ${now} / ${all}`}
    >
      {Array.from({ length: all }, (_, part) => (
        <i key={part} data-is={part < at ? "done" : part === at ? "now" : "left"} />
      ))}
    </div>
  );
}
