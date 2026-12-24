import { createHash } from "node:crypto";
const url = `${process.env.ACTIONS_RESULTS_URL}twirp/github.actions.results.api.v1.CacheService/CreateCacheEntry`;
const version = createHash("sha256").update("probe").digest("hex");
const run = "51530717007";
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
console.log(`10 minutes and more later: ${await reserve(0)}`);
