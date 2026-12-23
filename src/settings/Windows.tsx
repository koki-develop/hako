import type { Action } from "../backend";
import type { CategoryProps } from "./categories";
import { Group, HotkeyRow, Page } from "./parts";

type Row = {
  action: Action;
  name: string;
  // What the window takes of the display, 16 by 16.
  icon: string;
};

const rows: Row[] = [
  {
    action: "leftHalf",
    name: "左半分",
    icon: "M8 3v10H3.5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2z",
  },
  {
    action: "rightHalf",
    name: "右半分",
    icon: "M8 3h4.5a2 2 0 0 1 2 2v6a2 2 0 0 1-2 2H8z",
  },
  {
    action: "topHalf",
    name: "上半分",
    icon: "M1.5 8V5a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v3z",
  },
  {
    action: "bottomHalf",
    name: "下半分",
    icon: "M1.5 8h13v3a2 2 0 0 1-2 2h-9a2 2 0 0 1-2-2z",
  },
  {
    action: "maximized",
    name: "最大化",
    icon: "M3.5 3h9a2 2 0 0 1 2 2v6a2 2 0 0 1-2 2h-9a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2z",
  },
];

export default function Windows({ name, values, hotkeysChosen }: CategoryProps) {
  return (
    <Page name={name}>
      <Group heading="ホットキー">
        {rows.map((row) => (
          <HotkeyRow
            key={row.action}
            name={row.name}
            icon={<PlaceIcon taken={row.icon} />}
            action={row.action}
            hotkeys={values?.hotkeys}
            onChosen={hotkeysChosen}
          />
        ))}
      </Group>
    </Page>
  );
}

function PlaceIcon({ taken }: { taken: string }) {
  return (
    <svg className="place-icon" viewBox="0 0 16 16" aria-hidden="true">
      <path d={taken} />
      <rect x="1.5" y="3" width="13" height="10" rx="2" />
    </svg>
  );
}
