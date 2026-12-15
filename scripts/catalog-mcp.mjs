// Shopify publishes this public UCP profile for integration tests.
const profile =
  "https://shopify.dev/ucp/agent-profiles/examples/2026-08-25/valid-with-capabilities.json";
const domain = "https://mstack-commerce.myshopify.com";
const { ucp } = await (await fetch(domain + "/.well-known/ucp")).json();
const { endpoint } = ucp.services["dev.ucp.shopping"].find((x) => x.transport === "mcp");
if (new URL(endpoint).origin !== domain) throw Error("Unexpected MCP endpoint");
const response = await fetch(endpoint, {
  method: "POST",
  headers: { "Content-Type": "application/json", Accept: "application/json, text/event-stream" },
  body: JSON.stringify({
    jsonrpc: "2.0",
    id: 1,
    method: "tools/call",
    params: {
      name: "search_catalog",
      arguments: {
        meta: { "ucp-agent": { profile } },
        catalog: {
          query: process.argv[2] || "Lina",
          context: { address_country: "AT", currency: "EUR", language: "de" },
        },
      },
    },
  }),
});
const { result, error } = await response.json();
if (!response.ok || error || result?.isError) {
  console.error(response.status, error?.message ?? result?.content?.[0]?.text);
  process.exitCode = 1;
} else console.log(JSON.stringify(result.structuredContent ?? result.content, null, 2));
