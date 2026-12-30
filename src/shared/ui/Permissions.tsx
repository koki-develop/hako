import type { Permission, PermissionState } from "../page/backend";
import type { PermissionsNow } from "../page/usePermissions";
import { PushButton } from "./buttons";
import { Button, Buttons, Words } from "./parts";

type Looks = { name: string; icon: string };

// What Hako calls each permission, and draws beside it. What System Settings
// calls it comes from Rust, as it changes with macOS.
const looks: Record<Permission, Looks> = {
  controlApps: {
    name: "ほかのアプリの操作",
    icon: "M5.500 3.500L18.500 11.200L12.600 12.700L9.800 18.300Z",
  },
  readClipboard: {
    name: "コピーした内容の読み取り",
    icon: "M9 8.500A1.500 1.500 0 0 1 10.500 7H18A1.500 1.500 0 0 1 19.500 8.500V19A1.500 1.500 0 0 1 18 20.500H10.500A1.500 1.500 0 0 1 9 19ZM15 7V5A1.500 1.500 0 0 0 13.500 3.500H6A1.500 1.500 0 0 0 4.500 5V15.500A1.500 1.500 0 0 0 6 17H9",
  },
  controlFinder: {
    name: "Finder の操作",
    icon: "M3.500 8V6.500A1.500 1.500 0 0 1 5 5H9L11.200 7.500H19A1.500 1.500 0 0 1 20.500 9V17.500A1.500 1.500 0 0 1 19 19H5A1.500 1.500 0 0 1 3.500 17.500ZM3.500 10.800H20.500",
  },
  seeScreen: {
    name: "画面の読み取り",
    icon: "M3.500 5.500h17v11.500h-17zM9 20.500h6M12 17v3.500",
  },
};

type Props = Pick<PermissionsNow, "shown" | "press"> & {
  // What the button says once every one is given, and until then.
  button: { given: string; missing: string };
  leave: () => void;
};

// The permissions Hako needs of macOS, whatever it needs them for: more parts of
// Hako come to need the same ones. Every one of them can wait.
export function Permissions({ shown, press, button, leave }: Props) {
  const all = shown.length > 0 && shown.every(({ given }) => given);
  return (
    <>
      <Words heading="macOS の権限を設定">一部の機能を使うのに必要です。</Words>
      <ul className="permissions">
        {shown.map((state) => (
          <Row key={state.permission} {...state} press={press} />
        ))}
      </ul>
      <Buttons>
        <Button main={all} onPress={leave}>
          {all ? button.given : button.missing}
        </Button>
      </Buttons>
    </>
  );
}

type RowProps = PermissionState & { press: (permission: Permission) => void };

// The switch shows what macOS has: pressing it leads to where the user gives the
// permission, and changes nothing by itself.
function Row({ permission, nameInSettings, given, press }: RowProps) {
  const { name, icon } = looks[permission];
  const id = `permission-${permission}`;
  return (
    <li>
      <svg viewBox="0 0 24 24" aria-hidden="true">
        <path d={icon} />
      </svg>
      <span>
        <strong id={id}>{name}</strong>
        <small id={`${id}-in-settings`}>{nameInSettings}</small>
      </span>
      <PushButton
        role="switch"
        className="switch"
        aria-checked={given}
        aria-labelledby={id}
        aria-describedby={`${id}-in-settings`}
        onClick={(event) => {
          if (event.detail < 2) press(permission);
        }}
      >
        <span className="knob" />
      </PushButton>
    </li>
  );
}
