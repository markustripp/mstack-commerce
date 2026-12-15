import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { createHmac } from "node:crypto";

const shop = "https://commerce.headcodecms.com";
const base = (key) => "https://commerce-" + key + ".headcodecms.com";
const fixture = JSON.parse(readFileSync(new URL("../apps/pim/src/catalog.json", import.meta.url)));
const send = (url, options) => fetch(url, { signal: AbortSignal.timeout(15000), ...options });
const read = async (url) => {
  const r = await send(url);
  assert.ok(r.ok, url + " " + r.status);
  return r.json();
};
for (const name of ["auth", "hub", "cms", "pim", "inventory", "order"]) {
  assert.equal((await read(base(name) + "/health")).ok, true);
  if (name === "auth") continue;
  assert.equal((await send(base(name) + "/mcp", { method: "POST" })).status, 401);
  const resource = await read(base(name) + "/.well-known/oauth-protected-resource/mcp");
  assert.equal(resource.resource, base(name) + "/mcp");
  assert.deepEqual(resource.authorization_servers, [base("auth") + "/api/auth"]);
}
console.log("6 services up, 5 protected MCP endpoints use the Commerce issuer");
assert.equal((await send(base("hub") + "/internal/resources")).status, 401);
assert.equal(
  (await send(base("order") + "/webhooks/shopify", { method: "POST", body: "{}" })).status,
  401,
);
assert.equal((await send(base("cms") + "/draft/home")).status, 401);
assert.equal((await read(base("cms") + "/admin/config")).site, shop);
assert.ok(
  (await read(base("cms") + "/live/home")).sections.some((s) => s.data.product === "COM0031"),
);
assert.equal((await read(base("inventory") + "/availability/COM0031-B")).stock.length, 2);
assert.ok((await (await send(shop + "/produkt/com0031")).text()).includes("Esszimmerstuhl Lina"));
assert.equal((await send(shop + "/api/revalidate", { method: "POST", body: "{}" })).status, 401);
if (process.env.PIM_SECRET && process.env.CMS_SECRET) {
  for (const secret of [process.env.PIM_SECRET, process.env.CMS_SECRET]) {
    const ts = String(Math.floor(Date.now() / 1000)),
      body = '{"test":true}';
    const sig =
      "sha256=" +
      createHmac("sha256", secret)
        .update(ts + "." + body)
        .digest("hex");
    const post = (payload) =>
      send(shop + "/api/revalidate", {
        method: "POST",
        body: payload,
        headers: { "x-mstack-signature": sig, "x-mstack-timestamp": ts },
      });
    assert.equal((await post(body + " ")).status, 401);
    assert.equal((await post(body)).status, 204);
  }
  console.log("CMS and PIM hooks accepted, modified payloads denied");
}
console.log("Lina available, draft and webhook access protected");
if (process.env.STOREFRONT_KEY) {
  const tree = await read(base("pim") + "/navigation");
  const expected = new Map(tree.map((t) => [t.id, new Set()]));
  for (const p of fixture.products)
    for (let id of p.categories)
      while (id) {
        expected.get(id).add(p.id.toLowerCase());
        id = tree.find((t) => t.id === id).parent;
      }
  let count = 0;
  for (const [key, set] of expected) {
    const r = await send("https://mstack-commerce.myshopify.com/api/2026-10/graphql.json", {
      method: "POST",
      headers: {
        "Content-Type": "application/json",
        "X-Shopify-Storefront-Access-Token": process.env.STOREFRONT_KEY,
      },
      body: JSON.stringify({
        query:
          "query Verify($key:String!){collection(handle:$key){products(first:100){nodes{handle variants(first:3){nodes{sku availableForSale}} images(first:4){nodes{altText}}}}}}",
        variables: { key },
      }),
    });
    const result = await r.json();
    assert.ok(!result.errors, "Storefront API error");
    const items = result.data.collection.products.nodes;
    assert.deepEqual(new Set(items.map((p) => p.handle)), set, key);
    for (const p of items) {
      assert.ok(p.variants.nodes.every((v) => v.availableForSale));
      assert.equal(p.images.nodes.length, p.variants.nodes.length + 1);
      if (key === "pimcat000") count += p.variants.nodes.length;
    }
  }
  assert.equal(count, 96);
  console.log(expected.size, "collections verified against demo fixtures, 96 buyable variants");
}
