# The emoji and the symbols

`emoji.json` has what the emoji screen finds, with its names and words. It is made of the npm packages in `package.json`, and comes with their `LICENSE`. Never edit either by hand: a symbol or a word to add, a reading that is wrong, or what is to come first for a word, goes in `words.ts`.

After a change to `package.json`, `words.ts` or `generate.ts`, run `bun run emoji` and commit what it changes. The `lint` job of CI fails until then.

The packages are not in the `package.json` of Hako, as they are about 250 MB that no build needs. The age that Bun asks of them is in the `bunfig.toml` here: it does not read the one of the folder above.

Renovate moves the packages on, in a draft:

1. Run `bun run emoji` on its branch, and push the change as a commit of its own: Renovate would overwrite one that amends its commit.
2. When it stops because of a word it cannot read, add that to `words.ts`. Read the readings of the new words in the diff of `emoji.json` too: the dictionary is wrong about one in fifty or so.
3. Mark the pull request ready.

A new version of Unicode comes to CLDR and to emojibase at different times. An emoji that one of them has and the other lacks stops it: wait for the other.
