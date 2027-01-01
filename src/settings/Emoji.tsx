import { useId } from "react";

import type { Tone } from "../shared/page/backend";
import type { CategoryProps } from "./categories";
import { Group, HotkeyRow, Page } from "./parts";

// The same emoji in each color, from the yellow one on.
const TONES: [Tone, string, string][] = [
  ["none", "👋", "黄色"],
  ["light", "👋🏻", "薄い肌色"],
  ["mediumLight", "👋🏼", "やや薄い肌色"],
  ["medium", "👋🏽", "中間の肌色"],
  ["mediumDark", "👋🏾", "やや濃い肌色"],
  ["dark", "👋🏿", "濃い肌色"],
];

export default function Emoji({ name, values, change, hotkeysChosen }: CategoryProps) {
  return (
    <Page name={name}>
      <Group>
        <ToneRow tone={values?.emojiTone} onChange={(emojiTone) => void change({ emojiTone })} />
      </Group>
      <Group heading="ホットキー">
        <HotkeyRow
          name="絵文字と記号を開く"
          action="emoji"
          hotkeys={values?.hotkeys}
          onChosen={hotkeysChosen}
        />
      </Group>
    </Page>
  );
}

// The color of the skin, chosen by how an emoji looks with it. Nothing when it is not known:
// none can be chosen then.
function ToneRow({ tone, onChange }: { tone: Tone | undefined; onChange: (tone: Tone) => void }) {
  const nameId = useId();
  return (
    <div className="row">
      <span id={nameId}>肌の色</span>
      <span className="tones" role="radiogroup" aria-labelledby={nameId}>
        {TONES.map(([value, emoji, called]) => (
          <label key={value} className="tone">
            <input
              type="radio"
              name={nameId}
              aria-label={called}
              checked={value === tone}
              disabled={tone === undefined}
              onChange={() => onChange(value)}
            />
            <span aria-hidden="true">{emoji}</span>
          </label>
        ))}
      </span>
    </div>
  );
}
