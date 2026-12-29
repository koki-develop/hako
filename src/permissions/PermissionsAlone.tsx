import { useEffect } from "react";

import { windowReady } from "../shared/page/backend";
import { usePermissions } from "../shared/page/usePermissions";
import { Mark } from "../shared/ui/Mark";
import { Permissions } from "../shared/ui/Permissions";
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
