# CI and releases

## Rules

- A workflow that an event starts and one that other workflows call are different files. The second has `workflow_call` alone and a name that starts with `_`. Shared steps go in a composite action.
- Keep third-party code away from the keys. `sign` runs Apple's tools alone, and `tap` GitHub's own actions and `gh` alone. `sign-update` needs Tauri's CLI: it is installed without running scripts, before the key is there, and one step gets the key.
- The certificate and the key to notarize with are secrets of the repository, and only `release.yml` passes the second. The key that signs updates and the key of the tap's GitHub App are in the `release` environment, which `main` alone can use.
- `ghasec` and `gh-actions-lock --verify` check the workflows. actionlint is not used.
- `workflows/actions.lock` holds the commit of every action a workflow uses, and GitHub runs that one. A workflow names an action by its full version (`@v7.0.1`), and a composite action by its SHA with the version in a comment, as `gh-actions-lock` does not edit those. After a change to a `uses`, or a workflow added or removed, run `gh-actions-lock` and commit all it changes. Never edit the lock by hand. Renovate updates it along with an action.
- The commit of a version never changes, unless someone moved its tag, as whoever takes over an action does. CI and releases are meant to stop then: `mismatched-sha-tag` of `ghasec`, `unreachable-pin`, `tag-commit-mismatch` or `repo-replaced` of `gh-actions-lock`, or GitHub refusing the lock. A pull request of Renovate that changes the commit but not the version is the same, even when it passes. Do not get past it: no new SHA or lock, no `--relock` or `--accept-moved`, no other version. Read what the author says and what changed between the two commits, and tell the owner. Nothing moves until the cause is known.
- `gh-actions-lock` asks the GitHub API about the repository of each action, which an agent's session may refuse. Then run it in CI, in a throwaway workflow on your branch that deletes its own file first, and copy the lock from the log. A workflow that is never merged needs no place in the lock: pin its actions by SHA. The last step of `lint` fails while it is there.
- The account runs five macOS jobs at once, and one run of CI takes up to five, so another macOS job makes every pull request wait.
- A pull request runs the macOS jobs only when it is ready for review and changes something other than an `AGENTS.md`, a `CLAUDE.md` or the `README.md` of the root (`scripts/only-docs.sh`). A new kind of document goes in that list only if nothing in the app or its checks reads it.
- A push to main builds and signs the app, but checks it only if the same files did not pass in the pull request already (`scripts/passed-in-pull-request.sh`, which says why on the page of the run). Take the results of those checks from the pull request. `daily.yml` checks main every morning, for what fails only now and then.
- A push to main that changes only those documents skips the macOS jobs altogether, and so has no disk image. Take it from the last commit that changed anything else.
- A skipped job looks as good as one that passed, and nothing on GitHub asks for the macOS jobs before a merge. Merge a pull request that changes anything else only once every job has passed, with none skipped, in the run of its last commit that started after it was marked ready. Re-running a run of the draft skips them again.
- The app is signed with the Developer ID in every build, as macOS ties the permissions a user gave to that signature. The certificate is valid for a year, and `sign` warns 30 days before it ends.
- The app has a provisioning profile (`src-tauri/signing/Hako.provisionprofile`), which allows its place in the keychain. It is in the repository as it is no secret: it is in every Hako. It names the certificate, so a new certificate needs a new profile: at developer.apple.com, under Profiles, edit "Hako Developer ID", choose the new certificate, generate and download it, and open a pull request that replaces the file. `sign` stops when the two do not match, as macOS would not start the app: replace the secrets only then, and merge it first.

## Releases

release-please keeps a pull request open with the next version. Merging it makes the release: the Release workflow builds, checks and notarizes that commit, publishes it, updates the Homebrew tap, and marks it as the latest, which offers it to the installed Hako. No workflow runs on that pull request, as the token of a workflow opens it: do not wait for checks there.

When a run fails:

- **Something outside the code (Apple, a key)**: fix it and re-run the failed jobs alone. Re-running all of them runs release-please again, which then releases nothing. The unsigned build is kept one day: later than that, re-run `verify / build`, which runs the jobs after it too.
- **`brew-check`, because of Hako**: the release is published but offered to nobody. Release the fix as the next version.
- **`tap` or `offer-update` alone**: re-run it.
- **The code needs a change, before `publish`**: delete the draft release and its tag, and release the change as the next version. `Release-As: X.Y.Z` in the footer of its commit sets the version.
- **"release-please released … but this run built …"**: delete the draft release and its tag, put the label `autorelease: pending` back on the merged pull request of the release, and re-run all the jobs of the Release run of its merge commit.

The installed Hako take only updates signed with the private half of `plugins.updater.pubkey` (`tauri.conf.json`). Without that key and its password no release reaches them, and each has to be installed again by hand. To change it, first release a version that has the new public key and is signed with the old key.
