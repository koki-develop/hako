import type { Keys } from "../shared/keys/hotkey";
import { type Modifier, modifiers } from "../shared/keys/modifiers";

const strokes: Record<Modifier, string> = {
  control: "M4.5 10.5L9 6l4.5 4.5",
  option: "M2.5 4.5h4l5 9.5h4M10.5 4.5h5",
  shift: "M9 2.5L15.5 9H12v6H6V9H2.5z",
  command:
    "M6.5 6.5h5v5h-5zM6.5 6.5V4.750A1.750 1.750 0 1 0 4.750 6.5H6.5M11.5 6.5h1.750A1.750 1.750 0 1 0 11.5 4.750V6.5M11.5 11.5v1.750a1.750 1.750 0 1 0 1.750-1.750H11.5M6.5 11.5H4.750a1.750 1.750 0 1 0 1.750 1.750V11.5",
};

function Sign({ of }: { of: Modifier }) {
  return (
    <svg className="sign" viewBox="0 0 18 18">
      <path d={strokes[of]} />
    </svg>
  );
}

function ModifierCap({ of }: { of: Modifier }) {
  return (
    <span className="cap modifier">
      <Sign of={of} />
      {of}
    </span>
  );
}

function kindOf(key: string): string {
  if (key === "Space") return "space";
  return key.length > 4 ? "long" : "short";
}

// The keys to press, as they are on the keyboard. The words say them too.
export function Caps({ held, last }: Keys) {
  return (
    <div className="caps pressed" aria-hidden="true">
      {held.map((of) => (
        <ModifierCap key={of} of={of} />
      ))}
      <span className={`cap ${kindOf(last)}`}>{last === "Space" ? "space" : last}</span>
    </div>
  );
}

// Where the keys that are pressed go: those held already, and the one to come.
export function EmptyCaps({ held }: { held: Modifier[] }) {
  return (
    <div className="caps" aria-hidden="true">
      {held.length > 0 ? (
        held.map((of) => <ModifierCap key={of} of={of} />)
      ) : (
        <span className="any-modifier">
          {modifiers.map((of) => (
            <span key={of} className="hole">
              <Sign of={of} />
            </span>
          ))}
        </span>
      )}
      <span className="hole space">
        <span className="caret" />
      </span>
    </div>
  );
}
