import { expect, test } from "vitest";

import { read, table } from "./table";

// A cask with an app, which quits an identifier and has these places in its zap.
function cask(token: string, app: string, identifier: string, trash: string[], more = "") {
  return read(
    token,
    `cask "${token}" do
  version "1.0"

  app "${app}"
${more}
  uninstall quit: "${identifier}"

  zap trash: [
${trash.map((path) => `    "~/Library/${path}",`).join("\n")}
  ]
end
`,
  );
}

const places = (...casks: ReturnType<typeof read>[]) =>
  Object.fromEntries(table(casks, new Set()).map((row) => [row.app, row.places]));

test("reads what a cask says of its app", () => {
  const slack = read(
    "slack",
    `cask "slack" do
  arch arm: "arm64", intel: "x64"

  app "Slack.app"
  # app "Other.app"

  uninstall quit:       "com.tinyspeck.slackmacgap",
            on_upgrade: :quit

  zap trash: [
        "~/Library/Application Support/Slack",
        # "~/Library/Application Support/Shared",
        "~/Library/Caches/com.tinyspeck.slackmacgap.ShipIt",
        "~/Library/Containers/com.tinyspeck.slackmacgap.helper",
        "~/Library/Logs/Slack/",
        "~/Library/Preferences/com.tinyspeck.slackmacgap.plist",
        "/Library/Logs/Slack",
      ],
      rmdir: "~/Library/Application Support/Company"

  caveats do
    "trash: \\"~/Library/Nothing\\""
  end
end
`,
  );
  expect(table([slack], new Set())).toEqual([
    {
      app: "Slack.app",
      identifiers: ["com.tinyspeck.slackmacgap", "com.tinyspeck.slackmacgap.helper"],
      places: ["Application Support/Slack", "Logs/Slack"],
      editions: [],
    },
  ]);
});

test("reads an app put under another name, and places in a delete or alone", () => {
  const code = read(
    "code",
    `cask "code" do
  app "Code - Release.app", target: "Code.app"
  uninstall quit: ["com.code.App", "com.code.Helper"]
  zap delete: "~/Library/Logs/Code",
      trash:  "~/Library/Application Support/Code"
end
`,
  );
  expect(table([code], new Set())).toEqual([
    {
      app: "Code.app",
      identifiers: ["com.code.App", "com.code.Helper"],
      places: ["Application Support/Code", "Logs/Code"],
      editions: [],
    },
  ]);
});

test("leaves out what Hako finds by the identifier, and what is no folder of one app", () => {
  const app = cask("tool", "Tool.app", "com.tool", [
    "Application Support/com.maker.tool",
    "Application Support/Tool*",
    "Caches/Tool",
    "Group Containers/Tool",
    "Preferences/Tool",
  ]);
  expect(places(app)).toEqual({ "Tool.app": ["Caches/Tool"] });
});

test("leaves out casks that do not tell one app", () => {
  const library = ["Application Support/Tool"];
  expect(places(cask("tool", "Tool.app", "Tool", library))).toEqual({});
  expect(places(cask("tool", "Tool #{version}.app", "com.tool", library))).toEqual({});
  expect(places(cask("tool", "Tool.app", "com.tool", library, '  app "Two.app"'))).toEqual({});
  expect(places(cask("electron", "Electron.app", "com.electron", library))).toEqual({});
});

test("leaves out what a cask of another app names, whatever the case and in whatever way", () => {
  const tool = cask("tool", "Tool.app", "com.tool", ["Application Support/Tool", "Logs/Tool"]);
  for (const path of [
    "Application Support/TOOL",
    "Application Support/Tool/plugins/other",
    "Application Support/To?l",
    "Application Support/{Tool,Other}",
    "Application Support/#{token}",
  ]) {
    const other = cask("other", "Other.app", "com.other", [path]);
    expect(places(tool, other)["Tool.app"], path).toEqual(["Logs/Tool"]);
  }
  // Not only in a zap.
  const other = read(
    "other",
    'cask "other" do\n  preflight do\n    rm "#{Dir.home}/Library/Logs/Tool"\n  end\nend\n',
  );
  expect(places(tool, other)["Tool.app"]).toEqual(["Application Support/Tool"]);
});

test("leaves out what is in a folder that a cask of another app names", () => {
  const tool = cask("tool", "Tool.app", "com.tool", ["Application Support/Company/Tool"]);
  const names = cask("other", "Other.app", "com.other", ["Application Support/Company"]);
  expect(places(tool, names)["Tool.app"]).toBeUndefined();

  // One that removes it once it is empty says nothing of what is in it.
  const empties = read(
    "other",
    'cask "other" do\n  zap rmdir: "~/Library/Application Support/Company"\nend\n',
  );
  expect(places(tool, empties)["Tool.app"]).toEqual(["Application Support/Company/Tool"]);
});

test("keeps the folder of a browser that others put a file for their extension in", () => {
  const browser = cask("browser", "Browser.app", "com.browser", ["Application Support/Browser"]);
  const other = cask("other", "Other.app", "com.other", [
    "Application Support/Browser/NativeMessagingHosts/com.other.json",
  ]);
  expect(places(browser, other)).toEqual({ "Browser.app": ["Application Support/Browser"] });
});

test("names the other editions that share a place, unless one cannot be told", () => {
  const support = ["Application Support/Firefox"];
  const casks = [
    cask("firefox", "Firefox.app", "org.firefox", support),
    cask("firefox@beta", "Firefox.app", "org.firefox", support),
    cask("firefox@dev", "Firefox Dev.app", "org.firefox.dev", support),
  ];
  const firefox = { apps: ["Firefox.app"], identifiers: ["org.firefox"] };
  const dev = { apps: ["Firefox Dev.app"], identifiers: ["org.firefox.dev"] };
  expect(table(casks, new Set()).map(({ app, editions }) => [app, editions])).toEqual([
    ["Firefox.app", [firefox, dev]],
    ["Firefox.app", [firefox, dev]],
    ["Firefox Dev.app", [firefox]],
  ]);

  // An installer, and a name that is put together.
  const installer = read(
    "firefox@esr",
    'cask "firefox@esr" do\n  pkg "Firefox.pkg"\n  uninstall quit: "org.firefox.esr"\nend\n',
  );
  const built = cask("firefox@old", "Firefox #{version}.app", "org.firefox.old", []);
  expect(table([casks[0], installer, built], new Set())[0].editions).toEqual([
    { apps: [], identifiers: ["org.firefox.esr"] },
    { apps: [], identifiers: ["org.firefox.old"] },
  ]);

  const untold = cask("firefox@old", "Firefox Old.app", "Firefox", support);
  expect(table([...casks, untold], new Set())).toEqual([]);
});

test("leaves out a folder that has the name of a command", () => {
  const casks = [
    cask("unison-app", "Unison.app", "edu.upenn.cis.Unison", ["Application Support/Unison"]),
    cask("bitcoin-core", "Bitcoin Core.app", "org.bitcoin.Qt", [
      "Application Support/Bitcoin/blocks",
      "Application Support/Bitcoin Core",
    ]),
  ];
  expect(table(casks, new Set(["unison", "bitcoin"])).map(({ places }) => places)).toEqual([
    ["Application Support/Bitcoin Core"],
  ]);
});
