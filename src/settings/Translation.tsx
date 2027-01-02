import type { Model } from "../shared/page/backend";
import type { CategoryProps } from "./categories";
import { Group, HotkeyRow, OfAi, Page, SelectRow } from "./parts";

const MODELS: Record<Model, string> = { opus: "Opus", sonnet: "Sonnet", haiku: "Haiku" };

export default function Translation({ name, values, change, hotkeysChosen }: CategoryProps) {
  return (
    <Page name={name}>
      <OfAi on={values?.aiFeatures !== false}>
        <Group>
          <SelectRow
            name="モデル"
            options={MODELS}
            value={values?.translationModel}
            onChange={(translationModel) => void change({ translationModel })}
          />
        </Group>
        <Group heading="ホットキー">
          <HotkeyRow
            name="選択した文を翻訳"
            action="translateSelection"
            hotkeys={values?.hotkeys}
            onChosen={hotkeysChosen}
          />
        </Group>
      </OfAi>
    </Page>
  );
}
