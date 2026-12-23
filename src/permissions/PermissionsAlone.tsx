import { useEffect } from "react";

import { windowReady } from "../backend";
import { Mark } from "../Mark";
import { Permissions } from "../Permissions";
import { usePermissions } from "../usePermissions";
import { permissionsFinished } from "./backend";

const CLOSE = { given: "閉じる", missing: "閉じる" };

// The window with the permissions alone, for what needs one that is not given. The
// mark is whole once every one is.
export function PermissionsAlone() {
  const { read, shown, press } = usePermissions();

  // The window is out of sight until then, so it never shows without them.
  useEffect(() => {
    if (read) void windowReady();
  }, [read]);

  return (
    <main>
      <div className="title-bar" data-tauri-drag-region />
      <div className="screen" data-first>
        <Permissions
          shown={shown}
          press={press}
          button={CLOSE}
          leave={() => void permissionsFinished()}
        />
      </div>
      <Mark done={shown.filter(({ given }) => given).length} all={Math.max(shown.length, 1)} />
    </main>
  );
}
