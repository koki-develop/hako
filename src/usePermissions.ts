import { useCallback, useEffect, useState } from "react";

import {
  leavePermissions,
  type Permission,
  type PermissionState,
  pressPermission,
  readPermissions,
} from "./backend";

// macOS does not say when a permission changes, and the user is in System
// Settings as it does.
const EVERY_MS = 500;

export type PermissionsNow = {
  // Whether they were read, or could not be.
  read: boolean;
  // Nothing until they are read, and for as long as they cannot be.
  shown: PermissionState[];
  // Whether one is missing, or was since the window opened.
  lacked: boolean;
  press: (permission: Permission) => void;
};

// The permissions the user is to give, as they are now. One that macOS gave by
// itself is not among them: some versions ask for it and some do not. One that
// was missing stays, so that the user sees that it is given. They are read as the
// window opens and as they go out of sight, and again and again while they are
// `inSight`.
export function usePermissions(inSight = true): PermissionsNow {
  const [read, setRead] = useState(false);
  const [now, setNow] = useState<PermissionState[]>([]);
  const [missed, setMissed] = useState<ReadonlySet<Permission>>(new Set());

  useEffect(() => {
    let stopped = false;
    const look = async () => {
      const found = await readPermissions().catch(() => null);
      if (stopped) return;
      setRead(true);
      if (!found) return;
      setNow(found);
      const missing = found.filter(({ given }) => !given).map(({ permission }) => permission);
      setMissed((before) => new Set([...before, ...missing]));
    };
    void look();
    if (!inSight) {
      return () => {
        stopped = true;
      };
    }
    const timer = setInterval(() => void look(), EVERY_MS);
    return () => {
      stopped = true;
      clearInterval(timer);
      void leavePermissions();
    };
  }, [inSight]);

  const press = useCallback((permission: Permission) => void pressPermission(permission), []);
  const shown = now.filter(
    ({ permission }) => permission === "controlApps" || missed.has(permission),
  );
  return { read, shown, lacked: missed.size > 0, press };
}
