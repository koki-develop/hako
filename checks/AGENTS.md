# The checks of the built app

Swift Testing tests that start the built Hako on a Mac and drive it as a person would. They need macOS and take over its keyboard, pointer and screen, so they run in CI, for a pull request that is ready for review: push, and read the `check` jobs. To try a few of them before that, see below. `Sources/HakoDriver/` drives the app and the desktop, and `Tests/HakoChecks/` holds a suite for each part of the app.

Format on Linux with the Swift of `mise.toml` (`mise install swift`), from the root of the repository:

```sh
swift format format --in-place --recursive checks/Sources checks/Tests checks/Package.swift
```

To run them on a Mac, use one that nobody works on. They delete the record, the database, the settings and the log files of the Hako there and its start at login, quit apps such as TextEdit and the browser, leave the icon style at Default, and let Hako show notices. Without `CI=true` they refuse to run:

```sh
CI=true HAKO_APP=<path to Hako.app> swift test --package-path checks --no-parallel --skip IconStyle --skip Update
```

Then the same with `--filter IconStyle` in the place of the two `--skip`.

## Run a few of them on one Mac

When a check failed, try the change on that check alone before all of CI runs again. Turn the pull request back into a draft first, as a push to one that is ready runs all of CI, and push the change:

```sh
gh api repos/koki-develop/hako/actions/workflows/check-named.yml/dispatches \
  -f ref=<branch> \
  -f 'inputs[checks]=Hotkey/besideSpotlight Settings' \
  -f 'inputs[macos]=26' \
  -f 'inputs[times]=3' \
  -F return_run_details=true
```

- `checks` names suites or tests, as in the list the `check` jobs print first. They run in the order they always do, so to see whether one breaks another, name both. `Update` runs in CI alone.
- `macos` is 26 or 27, and 26 without it. `times` is how many times they run, once without it, within 20 minutes in all.
- It uses the app CI last signed from the same files, and builds and signs one when there is none, which takes about 4 minutes more, on two Macs in turn.
- Started again on a branch, it stops the run before.

## Rules

- A test starts Hako afresh through `withHako`, or goes through `withTidyDesktop` when it does without a running Hako, and does not depend on another test: the jobs of CI share the tests out among them, by the seconds in `times.json`. A new test counts as the average there and needs no entry: `.github/scripts/record-times.sh` makes the file anew from the last runs that checked what is on main, those of pull requests too.
- `withHako` starts a Hako that was started before. With `first`, the welcome shows in the place of the launcher.
- What a test changes of how the Mac looks is put back at its end and at the start of the next, as `Appearance` and `InputSource` do.
- Wait for what is expected with `wait`, and check that something stays as it is with `holds` (`Check.swift`). The next key comes 0.15 seconds after, so wait for all that it needs, such as the app it goes to being in front.
- What macOS, not Hako, fails at now and then goes through `allowing`, which tries it again two times at most and says each failure it let pass in a line that starts with `allowed: `. They can be counted in the logs of CI.
- Light or dark, the desktop and the accessibility settings are set with the `look` of `withHako`. A test of the icon style goes in `IconStyle`, which changes System Settings and runs after the others. One that needs an old Hako goes in `Update`, which `.github/scripts/check-update.sh` alone runs.
- To see a picture from an agent's session, print it to the log as base64: the host of the artifacts is out of its reach, and the log is not.
- A test that fails says what it waited for and what it saw last. Read the `check-evidence-*` artifact of the job before guessing: it holds the screen, the windows and the record. When the job ran out of time instead, the test that hung is the last one in its log that started and did not end.
- System Events names Hako as the app in front only while it has a Dock icon. To tell who has the keyboard, type and look where the text lands (`TextEdit.swift`).
- The runners start light, on a black desktop, with less transparency, which makes the glass opaque. macOS 27 runners leave the page out of pictures of the screen, so the launcher is checked on macOS 26 alone.
