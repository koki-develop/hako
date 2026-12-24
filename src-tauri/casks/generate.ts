// Writes the table of the casks of Homebrew (table.ts) to casks.json beside this file,
// and the license of Homebrew/homebrew-cask to LICENSE. The casks, and the formulae they
// are compared with, are those of the commits in commits.txt, which Renovate moves on.
// What it writes is in the repository, so that a build of the app needs nothing from
// GitHub, which does not always answer. AGENTS.md says when to run it.
import { basename, join } from "node:path";

import { read, type Row, table } from "./table";

// Fewer than this means that the casks are written otherwise than they were: there were
// 2,890 places in December 2026.
const FEWEST_PLACES = 2_500;
// And so are the formulae: there were 9,083 names.
const FEWEST_COMMANDS = 8_000;
// Apps that are there whatever changes, with one place each, and an edition that has the
// place too.
const EXPECTED = [
  ["Slack.app", "Application Support/Slack"],
  ["Google Chrome.app", "Application Support/Google/Chrome"],
  ["Firefox.app", "Application Support/Firefox", "org.mozilla.nightly"],
  ["Zed.app", "Application Support/Zed", "dev.zed.Zed-Preview"],
];
// Places that others use too, each for a reason of its own (table.ts).
const SHARED = [
  "Application Support/Unison",
  "Application Support/Transmission",
  "Application Support/Bitcoin",
  "Application Support/Cue",
  "Application Support/OnionShare",
  "Application Support/CodeBuddyExtension",
  "Application Support/Crest",
  "Application Support/OpenRA",
];
// GitHub does not answer now and then.
const TRIES = 4;

const here = import.meta.dir;
const { rows, license } = await make();
check(rows);
// A cask on each line, for a diff that says of which app a change is.
const lines = rows.map((row) => JSON.stringify(row)).join(",\n");
await Bun.write(join(here, "casks.json"), `[\n${lines}\n]\n`);
await Bun.write(join(here, "LICENSE"), license);

async function make(): Promise<{ rows: Row[]; license: string }> {
  const commits = (await Bun.file(join(here, "commits.txt")).text()).trim().split("\n");
  const [casksIn, formulaeIn] = await Promise.all(
    ["Homebrew/homebrew-cask", "Homebrew/homebrew-core"].map((repository) => {
      const commit = commits.find((line) => line.startsWith(`${repository} `))?.split(" ")[1];
      if (!commit) throw new Error(`commits.txt has no commit of ${repository}`);
      return fetchFiles(repository, commit);
    }),
  );

  const files = Array.from(casksIn);
  const license = await files.find(([path]) => /^[^/]+\/LICENSE$/.test(path))?.[1].text();
  if (!license) throw new Error("homebrew-cask has no LICENSE");
  const casks = await Promise.all(
    files
      .filter(([path]) => /^[^/]+\/Casks\/.+\.rb$/.test(path))
      .map(async ([path, file]) => read(basename(path, ".rb"), await file.text())),
  );
  casks.sort((one, two) => (one.token < two.token ? -1 : 1));

  const commands = new Set(
    Array.from(formulaeIn.keys()).flatMap(
      (path) => path.match(/^[^/]+\/(?:Formula\/.+\/|Aliases\/)([^/]+?)(?:\.rb)?$/)?.[1] ?? [],
    ),
  );
  if (commands.size < FEWEST_COMMANDS) {
    throw new Error(`homebrew-core has ${commands.size} names alone`);
  }
  return { rows: table(casks, commands), license };
}

async function fetchFiles(repository: string, commit: string): Promise<Map<string, File>> {
  const url = `https://codeload.github.com/${repository}/tar.gz/${commit}`;
  for (let attempt = 1; ; attempt++) {
    try {
      const answer = await fetch(url);
      if (!answer.ok) throw new Error(`it answered ${answer.status}`);
      return await new Bun.Archive(await answer.blob()).files();
    } catch (error) {
      if (attempt === TRIES) throw new Error(`could not fetch ${url}`, { cause: error });
      await Bun.sleep(attempt * 2_000);
    }
  }
}

function check(rows: Row[]) {
  const count = rows.reduce((sum, { places }) => sum + places.length, 0);
  if (count < FEWEST_PLACES) throw new Error(`the table has ${count} places alone`);
  for (const [app, place, edition] of EXPECTED) {
    const row = rows.find((row) => row.app === app && row.places.includes(place));
    if (!row) throw new Error(`the table does not have ${place} of ${app}`);
    if (edition && !row.editions.some(({ identifiers }) => identifiers.includes(edition))) {
      throw new Error(`the table does not say that ${edition} has ${place} too`);
    }
  }
  const shared = rows
    .flatMap(({ places }) => places)
    .filter((place) => SHARED.some((one) => place === one || place.startsWith(`${one}/`)));
  if (shared.length > 0) throw new Error(`the table has what others use: ${shared.join(", ")}`);
  console.log(`the table has ${count} places of ${rows.length} casks`);
}
