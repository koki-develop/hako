# CI and releases

## Rules

- A workflow that an event starts and one that other workflows call are different files. The second has `workflow_call` alone and a name that starts with `_`. Shared steps go in a composite action.
- Keep third-party code away from the keys. `sign` runs Apple's tools alone, and `tap` GitHub's own actions and `gh` alone. `sign-update` needs Tauri's CLI: it is installed without running scripts, before the key is there, and one step gets the key.
- The certificate and the key to notarize with are secrets of the repository, and only `release.yml` passes the second. The key that signs updates and the key of the tap's GitHub App are in the `release` environment, which `main` alone can use.
- `ghasec` and `gh-actions-lock --verify` check the workflows. actionlint is not used.
- `workflows/actions.lock` holds the commit of every action a workflow uses, and GitHub runs that one. A workflow names an action by its full version (`@v7.0.1`), and a composite action by its SHA with the version in a comment, as `gh-actions-lock` does not edit those. After a change to a `uses`, or a workflow added or removed, run `gh-actions-lock` and commit all it changes. Renovate updates it along with an action.
- The commit of a version never changes, unless someone moved its tag, as whoever takes over an action does. CI and releases are meant to stop then: `mismatched-sha-tag` of `ghasec`, `unreachable-pin`, `tag-commit-mismatch` or `repo-replaced` of `gh-actions-lock`, or GitHub refusing the lock. A pull request of Renovate that changes the commit but not the version is the same, even when it passes. Do not get past it: no new SHA or lock, no `--relock` or `--accept-moved`, no other version. Read what the author says and what changed between the two commits, and tell the owner. Nothing moves until the cause is known.
- `gh-actions-lock` asks the GitHub API about the repository of each action, which an agent's session may refuse. Then run it in CI, in a throwaway workflow on your branch that deletes its own file first, and copy the lock from the log. A workflow that is never merged needs no place in the lock: pin its actions by SHA. The last step of `lint` fails while it is there.
- The account runs five macOS jobs at once, and one run of CI takes all five, so another macOS job makes every pull request wait.
- A pull request runs the macOS jobs only when it is ready for review and changes something other than an `AGENTS.md`, a `CLAUDE.md`, `src/DESIGN.md` or the `README.md` of the root (`scripts/documents.sh`). Of a stack, the top alone does. A push to main of those documents alone has no disk image: take it from the last commit that changed anything else.
- For a draft, start `check-rust.yml` by hand to run the Rust tests on one Mac, or `check-named.yml` for checks of the app (`checks/AGENTS.md`). Before a pull request that changes Rust is marked ready, the first has passed once on it, or on the top of its stack.
- The results for a commit of main are often elsewhere. When the same files passed in its pull request, they are there. When a release stopped its CI, they and the disk image are in the Release run, whose page says which run has those it left out. When a newer commit did (`scripts/stop-ci.sh`), the disk image is in the run of that commit, and the results are where that commit has its own. Until a Release run that failed passes, nothing has checked its disk image. What fails only now and then shows in `daily.yml`, which checks main every morning.
- Merge a pull request into main only once the status `mac` of its last commit is a success. A job that is green says less, as a skipped one looks the same.
- Pull requests that build on each other go in one stack, which takes one run on macOS for all of them:
  1. Open each as a draft into the branch of the one below it, the lowest into main, and put them in a stack: `gh api repos/{owner}/{repo}/stacks -F 'pull_requests[]=1' -F 'pull_requests[]=2'`. `stacks/<number>/add` adds to its top.
  2. Merge main into the lowest, and each branch into the one above. After a new commit, do so from there up; when main moves, into the top alone.
  3. Mark them ready, the top last: its run checks all of them, and puts `mac` on each.
  4. Merge the top, which merges all (one below alone was never checked without it): `gh api -X PUT repos/{owner}/{repo}/pulls/2/merge-async -f merge_method=squash`.

## Releases

release-please keeps a pull request open with the next version. Merging it makes the release: the Release workflow builds and notarizes that commit, checks it but for what passed before (`scripts/passed-before-release.sh`), publishes it, updates the Homebrew tap, and marks it as the latest, which offers it to the installed Hako. The Release workflow puts the status `mac` on that pull request, as CI does not run on it. When it lacks the status, close and reopen it, and CI runs.

When a run fails:

- **Something outside the code (Apple, a key)**: fix it and re-run the failed jobs alone. Re-running all of them runs release-please again, which then releases nothing. The unsigned build is kept one day: later than that, re-run `verify / app / build`, which runs the jobs after it too.
- **`brew-check`, because of Hako**: the release is published but offered to nobody. Release the fix as the next version.
- **`tap` or `offer-update` alone**: re-run it.
- **The code needs a change, before `publish`**: delete the draft release and its tag, and release the change as the next version. `Release-As: X.Y.Z` in the body of the commit on main sets the version: give it as the `commit_message` of the merge, as GitHub takes neither the description nor the footers of the commits there (nobody has done this here yet: check the commit).
- **"release-please released … but this run built …"**: delete the draft release and its tag, put the label `autorelease: pending` back on the merged pull request of the release, and re-run all the jobs of the Release run of its merge commit.
