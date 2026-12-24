const { createHash } = require("node:crypto");
const url = `${process.env.ACTIONS_RESULTS_URL}twirp/github.actions.results.api.v1.CacheService/CreateCacheEntry`;
const version = createHash("sha256").update("probe").digest("hex");
const run = process.env.GITHUB_RUN_ID;
async function reserve(name) {
  const response = await fetch(url, {
    method: "POST",
    headers: {
      "content-type": "application/json",
      authorization: `Bearer ${process.env.ACTIONS_RUNTIME_TOKEN}`,
    },
    body: JSON.stringify({ key: `probe-${run}-${name}`, version }),
  });
  if (!response.ok) return `${response.status} ${await response.text()}`;
  const body = await response.json();
  // The address to upload to is a secret.
  if (body.signed_upload_url) body.signed_upload_url = "given";
  return `${response.status} ${JSON.stringify(body)}`;
}
async function probe(minute) {
  console.log(`reserved ${minute}: ${await reserve(minute)}`);
  await new Promise((done) => setTimeout(done, minute * 60000));
  console.log(`again after ${minute} min: ${await reserve(minute)}`);
}
Promise.all([0, 1, 3, 6, 10].map(probe));
