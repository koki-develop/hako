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
  press: (permission: Permission) => void;
};

// The permissions the user is to give, as they are now. One that macOS gave by
// itself is not among them: some versions ask for it and some do not. One that
// was missing stays, so that the user sees that it is given.
export function usePermissions(): PermissionsNow {
  const [read, setRead] = useState(false);
  const [shown, setShown] = useState<PermissionState[]>([]);

  useEffect(() => {
    let stopped = false;
    const look = async () => {
      const now = await readPermissions().catch(() => null);
      if (stopped) return;
      setRead(true);
      if (!now) return;
      setShown((before) => {
        const known = new Set(before.map(({ permission }) => permission));
        return now.filter(
          ({ permission, given }) =>
            permission === "controlApps" || !given || known.has(permission),
        );
      });
    };
    void look();
    const timer = setInterval(() => void look(), EVERY_MS);
    return () => {
      stopped = true;
      clearInterval(timer);
      void leavePermissions();
    };
  }, []);

  const press = useCallback((permission: Permission) => void pressPermission(permission), []);
  return { read, shown, press };
}
