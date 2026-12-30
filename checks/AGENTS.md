# The checks of the built app

Swift Testing tests that start the built Hako on a Mac and drive it as a person would. They need macOS and take over its keyboard, pointer and screen, so they run in CI, for a pull request that is ready for review: push, and read the `check` jobs. To try a few of them before that, see below. `Sources/HakoDriver/` drives the app and the desktop, and `Tests/HakoChecks/` holds a suite for each part of the app.

Format on Linux with the Swift of `mise.toml` (`mise install swift`), from the root of the repository:

```sh
swift format format --in-place --recursive checks/Sources checks/Tests checks/Package.swift
```

Never run them on a Mac someone uses. They delete what Hako keeps there, quit apps, delete files and change what macOS allows Hako, which is why they refuse to run without `CI=true`. How CI runs them is in `.github/scripts/check-app.sh`, but for `Update` and `Load`.

Nothing builds them before a Mac does, and a warning stops the build: try a new test with `check-named.yml` first.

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

- `checks` names suites or tests, as in the list the `check` jobs print first. They run in the order they always do, so to see whether one breaks another, name both. `Update` and `Load` do not run there.
- `macos` is 26 or 27, and 26 without it. `times` is how many times they run, once without it, within 20 minutes in all.
- It uses the app CI last signed from the same files, and builds and signs one when there is none, which takes about 4 minutes more, on two Macs in turn.
- Started again on a branch, it stops the run before.

## What Hako takes of the Mac

The suite `Load` measures, and `load.yml` compares main with the release in `load-base.txt` every night. A run that passed found nothing that is more. One that failed has a table on its page, where each such line ends in **more**. Without a table, it could not measure. When something is more:

- One night can be chance, as a few of 100 are. The next one tells.
- Find the release that brought it: `load.yml` takes any two that `Load` still works in.
- When only `claude` is more, see first whether Hako took a newer Claude Code.
- Make it lighter. Where a feature is worth it, put the first release that has it in `load-base.txt`, once that is out, and say in the pull request what is more and why.
- When what `Load` does no longer works in the old release, take the newest one that a night passed with.

## Rules

- A test starts Hako afresh through `withHako`, or goes through `withTidyDesktop` when it does without a running Hako, and does not depend on another test: the jobs of CI share the tests out among them. A new one needs no entry in `times.json`. It has 3 minutes at most.
- An error in the record fails a test with `withHako`. One that the test brings about goes in `hako.expectedErrors`, and the few that are the Mac's own are in `errorsOfTheMac` (`Hako.swift`).
- A window that a test leaves open fails the next one at its start, with the name of its app. A test closes what it opens, but for what `tidyDesktop` does: TextEdit, System Settings, the browser and the windows of the Finder.
- To tell whether an app runs, look for its processes with pgrep (`Tool.swift`), not with `NSRunningApplication`, whose list grows old in a process that polls.
- What a test changes of how the Mac looks is put back at its end and at the start of the next, as `Appearance`, `InputSource` and `KeyRepeat` do.
- A busy Mac lets go of a key late, by more than a second at times. A check of what goes by how long a key is held turns that off, as those of the switcher do.
- Wait for what is expected with `wait`, and check that something stays as it is with `holds` (`Check.swift`). The next key comes 0.15 seconds after, so wait for all that it needs, such as the app it goes to being in front.
- What macOS, not Hako, fails at now and then goes through `allowing`, which tries it again and says so in the log. What Hako fails at never does.
- Light or dark, the desktop and the accessibility settings are set with the `look` of `withHako`. A test of the icon style goes in `IconStyle`, which changes System Settings and runs after the others. One that updates an old Hako goes in `Update`, which `.github/scripts/check-update.sh` alone runs.
- To see a picture from an agent's session, print it to the log as base64: the host of the artifacts is out of its reach, and the log is not.
- A test that fails says what it waited for and what it saw last. Read the `check-evidence-*` artifact of the job before guessing: it holds the screen, the windows and the record. Where you cannot reach it, have the test print what you need. When the job ran out of time instead, the test that hung is the last one in its log that started and did not end.
- System Events names Hako as the app in front only while it has a Dock icon. To tell who has the keyboard, type and look where the text lands (`TextEdit.swift`).
- The runners start light, on a black desktop, with less transparency, which makes the glass opaque. Those with macOS 27 leave the page out of pictures of the screen: a check that judges the page by one, as `Glass` and `FirstShow` do, has a result that means nothing there, and a test that does more leaves that part out (`#available(macOS 27, *)`). CI runs on macOS 26, and `check-named.yml` on 27 too.
- What a runner did once is not yet how macOS behaves. Before a design rests on it, measure it several times, with the change and without in turn, and look for what people say of their own Macs.
