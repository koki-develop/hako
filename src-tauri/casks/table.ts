// What the casks of Homebrew tell of the folders that apps name after themselves, as
// Slack does with "Application Support/Slack". People write down there, for each app,
// what goes with it (`zap`), and it is all that Hako goes by for such a folder
// (../src/features/apps/uninstall/zap.rs). But a cask may also name what other apps use:
// https://docs.brew.sh/Cask-Cookbook#stanza-zap
// So the table has only what no cask of another app names in any way. Whatever is in
// doubt is left out, and stays on the Mac.

// A cask, as its Ruby file says. The file is read as text and never run.
export type Cask = {
  // Its name. What comes after "@" tells an edition, as in "slack@beta".
  token: string;
  // The names of the files of its apps.
  apps: string[];
  // Identifiers it names in any way.
  identifiers: Set<string>;
  // What `zap` moves to the Trash, from the home folder on.
  zapped: string[];
  // What `zap` removes once it is empty, which says nothing of what is in it.
  emptied: Set<string>;
  // Everything in ~/Library that the file names, in lower case.
  named: Set<string>;
};

// A row of the table, as zap.rs reads it.
export type Row = {
  app: string;
  identifiers: string[];
  // From ~/Library on.
  places: string[];
  editions: Edition[];
};

// Another edition of an app, such as a beta, which may use the same places.
export type Edition = {
  // The names of the files of its apps, or none when the cask does not tell them. They
  // tell the edition from the updater that all of them share.
  apps: string[];
  identifiers: string[];
};

const IDENTIFIER = /^[\w-]+(\.[\w-]+)+$/;
// Where macOS and its frameworks use the identifier of an app for the name.
const NAMED_BY_IDENTIFIER = [
  /^Library\/Preferences\/(.+)\.plist$/,
  /^Library\/Saved Application State\/(.+)\.savedState$/,
  /^Library\/(?:Caches|Containers|HTTPStorages)\/([^/]+)$/,
];
// What an updater and macOS add to one there.
const ADDED = /\.(ShipIt|binarycookies)$/;
// Where apps make folders of their own.
const OWN = /^Library\/(?:Application Support|Caches|Logs)\/(.+)$/;
const PATTERN = /[*?{]/;
// A file that an app puts in a browser for its extension there: it does not make the
// folder of the browser that of the app.
const FOR_A_BROWSER = /\/(nativemessaginghosts|external extensions)\/[^/]+\.json$/;
// Electron and the like: other apps are made of them and use their folders.
const FRAMEWORKS = ["electron", "nwjs", "chromium", "yandex"];
// Those with a command that keeps its files in the same folder, and is not among the
// formulae under the name of the folder: transmission-cli, onionshare-cli, and what Pear
// runs.
const WITH_COMMANDS = ["transmission", "onionshare", "keet"];
const LEFT_OUT = new Set([...FRAMEWORKS, ...WITH_COMMANDS]);

export function read(token: string, file: string): Cask {
  const text = file
    .split("\n")
    .filter((line) => !line.trimStart().startsWith("#"))
    .join("\n");
  const targets = all(text, /^\s*app "[^"]+",\s*target: "([^"]+)"/gm);
  const apps = targets.length > 0 ? targets : all(text, /^\s*app "([^"]+\.app)"/gm);
  const zap = text.match(/^( *)zap ([^]*?)(?=^\1\S|(?![^])|^ *end$)/m);
  const after = zap ? text.slice(zap.index) : "";
  const from = (key: string) =>
    listed(after, key).flatMap((path) => (path.startsWith("~/") ? [trimmed(path.slice(2))] : []));
  const zapped = [...from("trash"), ...from("delete")];

  const quits = listed(text, "quit");
  const files = zapped.flatMap((path) =>
    NAMED_BY_IDENTIFIER.flatMap((name) => path.match(name)?.[1] ?? []),
  );
  return {
    token,
    apps: [...new Set(apps.map((path) => path.split("/").pop() ?? path))],
    identifiers: new Set(
      [...quits, ...files.filter((name) => !ADDED.test(name))].filter((name) =>
        IDENTIFIER.test(name),
      ),
    ),
    zapped,
    emptied: new Set(from("rmdir").map((path) => path.toLowerCase())),
    named: new Set(
      all(text, /"(?:~|#\{Dir\.home\})\/(Library\/[^"]+)"/g).map((path) =>
        trimmed(path).toLowerCase(),
      ),
    ),
  };
}

// What stands in the first group of each match.
function all(text: string, pattern: RegExp): string[] {
  return Array.from(text.matchAll(pattern), (match) => match[1]);
}

// The strings a key has, which is one or a list.
function listed(text: string, key: string): string[] {
  return all(text, new RegExp(`\\b${key}:\\s*(\\[[^]*?\\]|"[^"]*")`, "g")).flatMap((value) =>
    all(value, /"([^"]+)"/g),
  );
}

function trimmed(path: string): string {
  return path.replace(/\/+$/, "");
}

// `commands` are the names of the formulae, which are of commands: one can be installed
// without the app of its name, as those of Unison and Bitcoin can, and has its files in
// the folder of that name too.
export function table(casks: Cask[], commands: Set<string>): Row[] {
  const names = new Names(casks);
  return casks.flatMap((cask) => {
    const [app, ...more] = cask.apps;
    if (!app || more.length > 0 || app.includes("#{")) return [];
    if (cask.identifiers.size === 0 || LEFT_OUT.has(appOf(cask))) return [];

    const places = cask.zapped.filter((path) => {
      const inside = path.match(OWN)?.[1];
      if (!inside || PATTERN.test(path) || tellsAnApp(path)) return false;
      if (commands.has(asFormula(inside.split("/")[0]))) return false;
      const others = names.of(path).filter((other) => other !== cask);
      return (
        // Another edition is there only when Hako can tell whether it is installed.
        others.every((other) => appOf(other) === appOf(cask) && other.identifiers.size > 0) &&
        names.above(path).every((other) => appOf(other) === appOf(cask))
      );
    });
    if (places.length === 0) return [];
    const editions = casks
      .filter((other) => other !== cask && appOf(other) === appOf(cask))
      .map(edition)
      .filter(({ identifiers }) => identifiers.length > 0);
    return {
      app,
      identifiers: [...cask.identifiers].sort(),
      places: places.map((path) => path.slice("Library/".length)),
      // Casks of older versions say the same.
      editions: [...new Map(editions.map((one) => [JSON.stringify(one), one])).values()],
    };
  });
}

function edition({ apps, identifiers }: Cask): Edition {
  const isTold = !apps.some((app) => app.includes("#{"));
  return { apps: isTold ? apps : [], identifiers: [...identifiers].sort() };
}

// What the editions of an app share of their names.
function appOf({ token }: Cask): string {
  return token.replace(/@.*/, "");
}

function asFormula(name: string): string {
  return name.toLowerCase().replace(/[ _]/g, "-");
}

// Whether the name is an identifier, by which Hako finds the file without the table.
function tellsAnApp(path: string): boolean {
  return /^[A-Za-z0-9-]+(\.[\w-]+){2,}$/.test(path.split("/").pop() ?? "");
}

// Which casks name a file, in whatever way.
class Names {
  private by = new Map<string, Cask[]>();
  private patterns: [RegExp, Cask[]][] = [];
  private sorted: string[];

  constructor(casks: Cask[]) {
    for (const cask of casks) {
      for (const path of cask.named) {
        this.by.set(path, [...(this.by.get(path) ?? []), cask]);
      }
    }
    this.sorted = [...this.by.keys()].sort();
    for (const [path, casks] of this.by) {
      const glob = path.replace(/#\{[^}]*\}/g, "*");
      if (PATTERN.test(glob)) this.patterns.push([matcher(glob), casks]);
    }
  }

  // The casks that name the path, or something in it.
  of(path: string): Cask[] {
    const wanted = path.toLowerCase();
    const found = [...(this.by.get(wanted) ?? [])];
    for (let at = this.firstFrom(`${wanted}/`); this.sorted[at]?.startsWith(`${wanted}/`); at++) {
      const inside = this.sorted[at];
      if (!FOR_A_BROWSER.test(inside)) found.push(...(this.by.get(inside) ?? []));
    }
    for (const [pattern, casks] of this.patterns) {
      if (pattern.test(wanted)) found.push(...casks);
    }
    return found;
  }

  // The casks that name a folder the path is in, below ~/Library/<folder>.
  above(path: string): Cask[] {
    const parts = path.toLowerCase().split("/");
    const folders = parts.slice(3).map((_, index) => parts.slice(0, index + 3).join("/"));
    return folders.flatMap((folder) =>
      (this.by.get(folder) ?? []).filter((cask) => !cask.emptied.has(folder)),
    );
  }

  private firstFrom(prefix: string): number {
    let low = 0;
    let high = this.sorted.length;
    while (low < high) {
      const middle = (low + high) >> 1;
      if (this.sorted[middle] < prefix) low = middle + 1;
      else high = middle;
    }
    return low;
  }
}

// The files a pattern of Ruby's Dir.glob finds.
function matcher(glob: string): RegExp {
  const parts = glob.split(/(\*|\?|\{[^}]*\})/).map((part) => {
    if (part === "*") return "[^/]*";
    if (part === "?") return "[^/]";
    if (part.startsWith("{")) return `(${part.slice(1, -1).split(",").map(literal).join("|")})`;
    return literal(part);
  });
  return new RegExp(`^${parts.join("")}$`);
}

function literal(text: string): string {
  return text.replace(/[.*+?^${}()|[\]\\]/g, String.raw`\$&`);
}
