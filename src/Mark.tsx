import { type CSSProperties, useState } from "react";

// The H of the icon of Hako and the square in it, which turns and grows with
// each screen the user is done with, and turns back and shrinks as they go back.
// It is whole, with a check mark, once they are done with all of them.
export function Mark({ done, all }: { done: number; all: number }) {
  const [last, setLast] = useState({ done, back: false });
  if (last.done !== done) setLast({ done, back: done < last.done });
  const { back } = last;
  return (
    <div className="mark" aria-hidden="true">
      <svg className="h" viewBox="236.3 236.3 551.4 551.4">
        <path d="M236.3 265.8a29.5 29.5 0 0 1 29.5-29.5h59.1a29.5 29.5 0 0 1 29.6 29.5v216.7a68.9 68.9 0 0 0 68.9 68.9h177.2a68.9 68.9 0 0 0 68.9-68.9V265.8a29.5 29.5 0 0 1 29.6-29.5h59.1a29.5 29.5 0 0 1 29.5 29.5v492.4a29.5 29.5 0 0 1-29.5 29.5h-59.1a29.5 29.5 0 0 1-29.6-29.5v-69a29.5 29.5 0 0 0-29.5-29.5H384a29.5 29.5 0 0 0-29.5 29.5v69a29.5 29.5 0 0 1-29.6 29.5h-59.1a29.5 29.5 0 0 1-29.5-29.5Z" />
      </svg>
      {(done > 0 || back) && (
        <div
          key={done}
          className="square"
          data-whole={done === all}
          data-back={back}
          style={
            {
              "--from": (back ? done + 1 : done - 1) / all,
              "--to": done / all,
            } as CSSProperties
          }
        >
          <div className="turning">
            {done === all && (
              <svg className="check" viewBox="0 0 60 60">
                <path d="M17.5 31.5L26 40l17-18.5" pathLength="1" />
              </svg>
            )}
          </div>
        </div>
      )}
    </div>
  );
}
