// @vitest-environment node
// The tests are beside the folder of the extension, not in it: the folder is what is
// added to Hako.
import { execFile, execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import type { IncomingMessage, ServerResponse } from "node:http";
import { createServer, type Server } from "node:https";
import type { AddressInfo } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { afterAll, beforeAll, beforeEach, expect, test } from "vitest";

const script = join(import.meta.dirname, "npm/search.sh");

// Plays npm: the script asks the address it always does, and curl is told in its own
// settings to connect here for it.
let settings: string;
let server: Server;
let answer: (response: ServerResponse) => void;
let asked: string[];

beforeAll(async () => {
  settings = mkdtempSync(join(tmpdir(), "hako-npm-"));
  const [key, certificate] = [join(settings, "key.pem"), join(settings, "certificate.pem")];
  execFileSync(
    "openssl",
    // prettier-ignore
    ["req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "1", "-subj", "/CN=registry.npmjs.org",
      "-addext", "subjectAltName=DNS:registry.npmjs.org", "-keyout", key, "-out", certificate],
    { stdio: "ignore" },
  );
  server = createServer(
    { key: readFileSync(key), cert: readFileSync(certificate) },
    (request: IncomingMessage, response) => {
      asked.push(request.url!);
      answer(response);
    },
  );
  await new Promise<void>((listening) => server.listen(0, "127.0.0.1", listening));
  const { port } = server.address() as AddressInfo;
  writeFileSync(
    join(settings, ".curlrc"),
    `connect-to = "registry.npmjs.org:443:127.0.0.1:${port}"\ncacert = "${certificate}"\nnoproxy = "*"\n`,
  );
});

afterAll(() => {
  server.close();
  rmSync(settings, { recursive: true });
});

beforeEach(() => {
  asked = [];
  finds();
});

/** What npm finds from here on. */
function finds(...packages: object[]) {
  answer = (response) =>
    response.end(JSON.stringify({ objects: packages.map((found) => ({ package: found })) }));
}

/** What the script writes and ends with, as Hako starts it for this text. */
function search(text: string) {
  return new Promise<{ code: unknown; output: string; error: string }>((ended) => {
    const env = { ...process.env, CURL_HOME: settings, LANG: "en_US.UTF-8" };
    execFile(script, [text], { env }, (failure, output, error) =>
      ended({ code: failure ? failure.code : 0, output, error }),
    );
  });
}

const page = (name: string) => `https://www.npmjs.com/package/${name}`;

test("lists what npm finds, in its order, each opening its page", async () => {
  finds(
    { name: "zod-form", description: 'Forms, "typed"', links: { npm: page("zod-form") } },
    { name: "@zod/mini", description: "小さい zod", links: { npm: page("@zod/mini") } },
    { name: "zod", description: "Schemas", links: { npm: page("zod") } },
  );
  const { code, output } = await search("zod");
  expect(code).toBe(0);
  const row = (title: string, subtitle: string) => ({
    title,
    subtitle,
    actions: [{ name: "npm で開く", open: page(title) }],
  });
  expect(JSON.parse(output)).toEqual({
    type: "list",
    rows: [
      row("zod-form", 'Forms, "typed"'),
      row("@zod/mini", "小さい zod"),
      row("zod", "Schemas"),
    ],
  });
});

test.each([
  ["none", {}],
  ["null", { description: null }],
])("lists a package whose description is %s", async (_, described) => {
  finds({ name: "bare", ...described, links: { npm: page("bare") } });
  const { output } = await search("bare");
  expect(JSON.parse(output).rows).toEqual([
    { title: "bare", subtitle: null, actions: [{ name: "npm で開く", open: page("bare") }] },
  ]);
});

test("answers a list without rows when npm finds nothing", async () => {
  const { code, output } = await search("zzzzqqqq");
  expect(code).toBe(0);
  expect(JSON.parse(output)).toEqual({ type: "list", rows: [] });
});

test.each([
  ["zo", "zo"],
  ["日本", "日本"],
  ["  react query　", "react query"],
  [`a&size=1"'$(id)%20+#`, `a&size=1"'$(id)%20+#`],
  ["x".repeat(64), "x".repeat(64)],
  [` ${"x".repeat(64)} `, "x".repeat(64)],
])("asks npm for %j", async (typed, text) => {
  expect((await search(typed)).code).toBe(0);
  const address = new URL(asked[0]!, "https://registry.npmjs.org");
  expect(asked).toHaveLength(1);
  expect(address.pathname).toBe("/-/v1/search");
  expect(Object.fromEntries(address.searchParams)).toEqual({ text, size: "100" });
});

test.each(["", "   ", "　", "z", " z ", "あ", "x".repeat(65)])(
  "asks nothing and shows nothing for %j, which npm refuses",
  async (typed) => {
    expect(await search(typed)).toEqual({ code: 0, output: "", error: "" });
    expect(asked).toEqual([]);
  },
);

test("says that npm is out of reach when it breaks off", async () => {
  answer = (response) => response.destroy();
  expect(await search("zod")).toEqual({
    code: 1,
    output: "",
    error: "npm につながりません\n",
  });
});

// npm refuses some texts, such as `$(id)`, with 403.
test.each([403, 503])("fails without words of its own when npm answers %d", async (status) => {
  answer = (response) => response.writeHead(status).end("<html>");
  expect(await search("zod")).toEqual({ code: 1, output: "", error: "" });
});
