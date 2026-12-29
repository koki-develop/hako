import { inWords, keysOf } from "../shared/keys/hotkey";
import { signs } from "../shared/keys/modifiers";
import { Spoken } from "../shared/keys/Spoken";
import type { Hit } from "./backend";
import type { Entry } from "./results";

// What a row of the launcher's list shows of what it stands for.
export function EntryRow({ entry, selected }: { entry: Entry; selected: boolean }) {
  if (entry.kind === "answer") return <Calculated shown={entry.shown} />;
  return <Item hit={entry.hit} selected={selected} />;
}

// The name beside the icon says all the icon does, and a row is not for dragging.
// An icon at a new address keeps its image: WebKit shows the picture it had until
// the new one has loaded, which can take macOS seconds after the icon style
// changes, and an empty row would say less.
function Item({ hit, selected }: { hit: Hit; selected: boolean }) {
  return (
    <>
      <img
        className={hit.inside ? "hit-icon inside" : "hit-icon"}
        src={hit.icon}
        alt=""
        draggable={false}
      />
      <span className="hit-name">{hit.name}</span>
      {hit.place !== null && (
        <>
          {/* Drawn as nothing, and read as the space between the two. */}{" "}
          <span className="hit-place">{hit.place}</span>
        </>
      )}
      {selected && hit.hotkey !== null && <Hotkey hotkey={hit.hotkey} />}
      {hit.lacks && (
        <>
          {/* Drawn as nothing, and read as the space between the two. */}{" "}
          <span className="hit-lacks">
            {{ ai: "有効化が必要", permission: "権限が必要" }[hit.lacks]}
            <svg viewBox="0 0 8 12" aria-hidden="true">
              <path d="M2 2l4 4-4 4" />
            </svg>
          </span>
        </>
      )}
    </>
  );
}

// The hotkey that does the same, key by key.
function Hotkey({ hotkey }: { hotkey: string }) {
  const { held, last } = keysOf(hotkey);
  return (
    <>
      {/* Drawn as nothing, and read as the space between the two. */}{" "}
      <Spoken className="hit-hotkey" words={inWords(hotkey)}>
        {held.map((modifier) => (
          <kbd key={modifier}>{signs[modifier]}</kbd>
        ))}
        <kbd>{last}</kbd>
      </Spoken>
    </>
  );
}

// What a calculation comes to, as large as the text it was typed as. The sign is
// where the other rows have their icon.
function Calculated({ shown }: { shown: string }) {
  return (
    <>
      <span className="equals" aria-hidden="true">
        =
      </span>
      <span className="calculated">{shown}</span>
    </>
  );
}
