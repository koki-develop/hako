# The icons

`Hako.icon` is the icon of Hako, in Icon Composer's format. Xcode makes `Assets.car` of it with the app, for macOS 26 and later. After a change to it, make the pictures again on a Mac, such as a runner of CI:

- `icon.icns`, for macOS 15 and earlier, the dialogs and the disk image: `actool` with `--app-icon` and a `--minimum-deployment-target` before 26 writes one up to 256 px. Add the 512 px picture that `NSWorkspace` gives for the built app.
- `icon.png`: the 256 px picture of it, which the `README.md` of the root and the window that turns on the AI features (`src/ai/`) show. Tauri cannot be built without a PNG, and shows it nowhere itself.
- `tray.png` and `tray-update.png`, the H in the menu bar without and with the mark of an update, are drawn apart: 22 pt at 2x, of which macOS uses the alpha channel alone.

`HakoBots.icon` is that of Hako Bots, which macOS shows where it lists what the Bots may use. `bots/make.sh` makes all the pictures of it with each build. It is the first Bot of `src/shared/marks/botMarks.tsx`, as is `public/bots.svg` in the launcher, not somebody else: change them together.
