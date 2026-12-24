# The table of the casks

`casks.json` tells Hako which folders to move to the Trash along with an app it uninstalls. It is made of the casks of Homebrew at the commits in `commits.txt`, and comes with their `LICENSE`. Never edit either by hand.

After a change to `commits.txt`, `generate.ts` or `table.ts`, run `bun run casks` and commit what it changes. The `lint` job of CI fails until then. When main has changed something here since, merge it in and run it again before the merge: two changes that each pass can leave a table that fits neither.

Renovate moves `commits.txt` on once a month, in a draft:

1. Run `bun run casks` on its branch, and push the change as a commit of its own: Renovate would overwrite one that amends its commit.
2. Read the diff of `casks.json` before the merge, each folder that is new above all: Hako will move it to the Trash. When it is not of that app alone, have `table.ts` leave it out.
3. Mark the pull request ready.
