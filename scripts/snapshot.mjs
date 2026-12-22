import assert from "node:assert/strict";

export async function snapshot(url, token) {
  assert.ok(token, "Set MSTACK_ADMIN_TOKEN for the selected service");
  const version = "2026-07-28";
  const response = await fetch(url, {
    method: "POST",
    redirect: "error",
    signal: AbortSignal.timeout(60000),
    headers: {
      authorization: "Bearer " + token,
      "content-type": "application/json",
      accept: "application/json, text/event-stream",
      "mcp-protocol-version": version,
      "mcp-method": "tools/call",
      "mcp-name": "backup_snapshot",
    },
    body: JSON.stringify({
      jsonrpc: "2.0", id: 1, method: "tools/call",
      params: {
        name: "backup_snapshot", arguments: {},
        _meta: {
          "io.modelcontextprotocol/protocolVersion": version,
          "io.modelcontextprotocol/clientInfo": { name: "commerce-deploy", version: "1" },
          "io.modelcontextprotocol/clientCapabilities": {},
        },
      },
    }),
  });
  assert.ok(response.ok, "Snapshot HTTP " + response.status);
  const { result } = await response.json();
  const data = result?.structuredContent;
  assert.ok(!result?.isError && data?.size_bytes > 0, "Snapshot missing or refused");
  assert.match(data.path, /\/backups\/snap-\d{8}T\d{6}Z\.db$/);
  return data;
}

if (import.meta.main) {
  const app = process.argv[2];
  assert.ok(["pim", "inventory", "order"].includes(app));
  const { path, size_bytes } = await snapshot(
    "https://commerce-" + app + ".headcodecms.com/mcp", process.env.MSTACK_ADMIN_TOKEN,
  );
  assert.ok(path.startsWith("/data/backups/snap-") && Number.isSafeInteger(size_bytes));
  console.log(path, size_bytes);
}
