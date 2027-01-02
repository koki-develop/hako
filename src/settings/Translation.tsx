import type { Model } from "../shared/page/backend";
import type { CategoryProps } from "./categories";
import { Group, OfAi, Page, SelectRow } from "./parts";

const MODELS: Record<Model, string> = { opus: "Opus", sonnet: "Sonnet", haiku: "Haiku" };

export default function Translation({ name, values, change }: CategoryProps) {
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
      </OfAi>
    </Page>
  );
}
