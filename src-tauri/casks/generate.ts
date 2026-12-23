// Writes the table of the casks of Homebrew (table.ts) to src-tauri/target/casks, the
// folder `tauri build` puts in the app, with the license of Homebrew/homebrew-cask. The
// casks, and the formulae they are compared with, are those of the commits in
// commits.txt, which Renovate moves on.
//
// With --compare <file>, it writes nothing, and prints what is in the table since the
// commits in that file and what is not any more, for whoever is to merge the change.
import { mkdir, rm } from "node:fs/promises";
import { basename, join } from "node:path";

import { type Cask, read, type Row, table } from "./table";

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

type Made = { rows: Row[]; license: string };

const here = import.meta.dir;
const commits = join(here, "commits.txt");

const [flag, before] = Bun.argv.slice(2);
if (flag === "--compare") {
  const [old, now] = await Promise.all([make(before), make(commits)]);
  compare(old.rows, now.rows);
} else {
  const { rows, license } = await make(commits);
  check(rows);
  const folder = join(here, "../target/casks");
  await rm(folder, { recursive: true, force: true });
  await mkdir(folder, { recursive: true });
  await Bun.write(join(folder, "casks.json"), JSON.stringify(rows));
  await Bun.write(join(folder, "LICENSE"), license);
}

// The table of the commits in the file.
async function make(file: string): Promise<Made> {
  const lines = (await Bun.file(file).text()).trim().split("\n");
  const [casksIn, formulaeIn] = await Promise.all(
    ["Homebrew/homebrew-cask", "Homebrew/homebrew-core"].map((repository) => {
      const commit = lines.find((line) => line.startsWith(`${repository} `))?.split(" ")[1];
      if (!commit) throw new Error(`${file} has no commit of ${repository}`);
      return fetchFiles(repository, commit);
    }),
  );

  const casks: Cask[] = [];
  let license = "";
  for (const [path, file] of casksIn) {
    if (/^[^/]+\/Casks\/.+\.rb$/.test(path)) {
      casks.push(read(basename(path, ".rb"), await file.text()));
    } else if (/^[^/]+\/LICENSE$/.test(path)) {
      license = await file.text();
    }
  }
  if (license === "") throw new Error("homebrew-cask has no LICENSE");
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

function compare(old: Row[], now: Row[]) {
  // The identifiers count too: Hako leaves a place while an edition is installed.
  const [had, has] = [old, now].map(
    (rows) =>
      new Set(
        rows.flatMap(({ app, identifiers, places, editions }) => [
          ...places.map((place) => `${app}: ${place}`),
          ...identifiers.map((one) => `${app}: is ${one}`),
          ...editions.flatMap(({ apps, identifiers }) =>
            identifiers.map((one) => `${app}: shares with ${one} (${apps.join(", ")})`),
          ),
        ]),
      ),
  );
  const print = (sign: string, lines: string[]) =>
    lines.sort().forEach((line) => console.log(`${sign} ${line}`));
  print(
    "+",
    [...has].filter((line) => !had.has(line)),
  );
  print(
    "-",
    [...had].filter((line) => !has.has(line)),
  );
  console.log(`${had.size} lines before, ${has.size} now`);
}
