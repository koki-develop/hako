import type { Action } from "../shared/page/backend";
import type { CategoryProps } from "./categories";
import { Group, Groups, HotkeyRow, Page } from "./parts";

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
      <Groups heading="ホットキー">
        {/* Not there on a macOS that has no way to switch. */}
        {values?.hotkeys.switcher !== undefined && (
          <Group>
            <HotkeyRow
              name="ウィンドウを切り替える"
              icon={<SwitcherIcon />}
              action="switcher"
              hotkeys={values.hotkeys}
              onChosen={hotkeysChosen}
            />
          </Group>
        )}
        <Group>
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
      </Groups>
    </Page>
  );
}

// Two windows, one behind the other.
function SwitcherIcon() {
  return (
    <svg className="windows-icon" viewBox="0 0 16 16" aria-hidden="true">
      <rect x="5" y="2.6" width="9.5" height="7.4" rx="1.7" />
      <path d="M3 6h-.1a1.4 1.4 0 0 0-1.4 1.4V12a1.4 1.4 0 0 0 1.4 1.4h7.2a1.4 1.4 0 0 0 1.4-1.4" />
    </svg>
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
