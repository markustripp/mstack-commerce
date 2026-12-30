// Adapted from the Headcode MCP smoke client. Only localhost and disposable storage.
import { createHash, randomBytes } from "node:crypto";
import { readFileSync } from "node:fs";

const email = "test@commerce.local";
const authLogFile = "/tmp/auth-log";
const redirectUri = "http://127.0.0.1:9999/callback";

const step = (_label, fn) => fn();
const check = (ok, message) => {
  if (!ok) throw new Error(message);
  console.log(`ok  ${message}`);
};
const b64url = (buffer) => buffer.toString("base64url");
const decode = (part) => JSON.parse(Buffer.from(part, "base64url").toString());

// One OAuth client and login session per user. Each connection still obtains
// a fresh, audience-specific token so role changes are tested on every grant.
let client;
const sessions = new Map();

async function connect(port, who = email) {
  const mcpUrl = "http://localhost:" + port + "/mcp";
  const challenge = await step("challenge", () => fetch(mcpUrl, { method: "POST", body: "{}" }));
  const wwwAuthenticate = challenge.headers.get("www-authenticate");
  const { origin, pathname } = new URL(mcpUrl);
  const metadataUrl =
    wwwAuthenticate?.match(/resource_metadata="([^"]+)"/)?.[1] ??
    `${origin}/.well-known/oauth-protected-resource${pathname}`;
  check(
    challenge.status === 401,
    `401 (${wwwAuthenticate ? "with resource_metadata" : "well-known fallback"})`,
  );

  const resource = await step("resource metadata", () => fetch(metadataUrl).then((r) => r.json()));
  check(resource.resource === mcpUrl, `resource is ${mcpUrl}`);
  const issuer = new URL(resource.authorization_servers[0]);
  const server = await step("auth server metadata", () =>
    fetch(`${issuer.origin}/.well-known/oauth-authorization-server${issuer.pathname}`).then((r) =>
      r.json(),
    ),
  );
  check(issuer.href === "http://localhost:3121/api/auth" && server.issuer === issuer.href, `issuer ${server.issuer}`);

  // 2. Dynamic Client Registration (DCR).
  client ??= await step("register", () =>
    fetch(server.registration_endpoint, {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({
        client_name: "Headcode v4 smoke test",
        redirect_uris: [redirectUri],
        token_endpoint_auth_method: "none",
        grant_types: ["authorization_code", "refresh_token"],
        response_types: ["code"],
      }),
    }).then((r) => r.json()),
  );
  check(client.client_id, "client registered");

  // 3. Sign in, authorize with PKCE, accept consent, obtain EdDSA at+jwt.
  const authBase = issuer.href.replace(/\/$/, "");
  const post = (path, body) =>
    fetch(`${authBase}${path}`, {
      method: "POST",
      headers: { "content-type": "application/json", origin: issuer.origin },
      body: JSON.stringify(body),
    });

  async function signIn(accountEmail, label) {
    let cookie = sessions.get(accountEmail);
    if (!cookie) {
      const beforeLen = readFileSync(authLogFile, "utf8").length;
      const sent = await step(`${label} magic-link`, () =>
        post("/sign-in/magic-link", { email: accountEmail, callbackURL: "/" }),
      );
      check(sent.ok, `magic link sent to ${accountEmail}`);
      let verifyUrl = "";
      for (let i = 0; i < 30; i++) {
        const slice = readFileSync(authLogFile, "utf8").slice(beforeLen);
        const m = slice.match(/https?:\/\/[^\s"\\]+magic-link\/verify\?[^\s"\\]+/);
        if (m) {
          verifyUrl = m[0];
          break;
        }
        await new Promise((r) => setTimeout(r, 100));
      }
      check(verifyUrl, `magic link captured for ${accountEmail}`);
      const verified = await step(`${label} verify`, () =>
        fetch(verifyUrl, { redirect: "manual" }),
      );
      cookie = verified.headers
        .getSetCookie()
        .map((c) => c.split(";")[0])
        .join("; ");
      check(cookie, `signed in via magic link as ${accountEmail}`);
      sessions.set(accountEmail, cookie);
    }
    const verifier = b64url(randomBytes(32));
    const authorize = new URL(server.authorization_endpoint);
    authorize.search = new URLSearchParams({
      response_type: "code",
      client_id: client.client_id,
      redirect_uri: redirectUri,
      scope: resource.scopes_supported.join(" "),
      state: "smoke",
      code_challenge: b64url(createHash("sha256").update(verifier).digest()),
      code_challenge_method: "S256",
      resource: mcpUrl,
    });
    let location = await step(`${label} authorize`, () =>
      fetch(authorize, { headers: { cookie }, redirect: "manual" }).then(
        async (r) => r.headers.get("location") ?? (await r.json()).url,
      ),
    );
    if (location && new URL(location, issuer).pathname === "/consent") {
      const consent = await step(`${label} consent`, () =>
        fetch(`${authBase}/oauth2/consent`, {
          method: "POST",
          headers: {
            "content-type": "application/json",
            origin: issuer.origin,
            cookie,
          },
          body: JSON.stringify({
            accept: true,
            oauth_query: new URL(location, issuer).search.slice(1),
          }),
        }).then((r) => r.json()),
      );
      location = consent.url;
    }
    const code = location && new URL(location).searchParams.get("code");
    check(code, "authorization code");

    const token = await step(`${label} token`, () =>
      fetch(server.token_endpoint, {
        method: "POST",
        headers: { "content-type": "application/x-www-form-urlencoded" },
        body: new URLSearchParams({
          grant_type: "authorization_code",
          code,
          redirect_uri: redirectUri,
          client_id: client.client_id,
          code_verifier: verifier,
          resource: mcpUrl,
        }),
      }).then((r) => r.json()),
    );
    const [header, payload] = (token.access_token ?? "").split(".");
    const claims = decode(payload);
    check(
      header && decode(header).typ === "at+jwt" && [claims.aud].flat().includes(mcpUrl),
      `JWT access token (${decode(header).alg})`,
    );
    return { token: token.access_token, sub: claims.sub, iss: claims.iss };
  }

  // 4. MCP helpers.
  let id = 0;
  const signed = await signIn(who, "oauth");
  const version = "2026-07-28";
  const rpc = async (method, params = {}) => {
    const _meta = {
      "io.modelcontextprotocol/protocolVersion": version,
      "io.modelcontextprotocol/clientInfo": { name: "commerce-test", version: "1" },
      "io.modelcontextprotocol/clientCapabilities": {},
    };
    const response = await fetch(mcpUrl, {
      method: "POST",
      headers: {
        authorization: `Bearer ${signed.token}`,
        "content-type": "application/json",
        accept: "application/json, text/event-stream",
        "mcp-protocol-version": version,
        "mcp-method": method,
        ...(params.name && { "mcp-name": params.name }),
      },
      body: JSON.stringify({ jsonrpc: "2.0", id: ++id, method, params: { ...params, _meta } }),
    });
    return response.json();
  };
  const call = async (name, args = {}) => {
    const response = await rpc("tools/call", { name, arguments: args });
    if (response.error) return { refused: response.error.message };
    if (response.result?.isError) return { refused: JSON.stringify(response.result.content) };
    return response.result.structuredContent;
  };

  return { ...signed, rpc, call };
}
const hub = await connect(3120);
const invite = async (client, name) => {
  const token = readFileSync("/tmp/" + name + "/bootstrap-invite.txt", "utf8").trim();
  const r = await client.call("invite_redeem", { token });
  check(!r?.refused, "bootstrap " + name);
};
await invite(hub, "hub");
const apps = await hub.call("apps_list", {});
check(
  ["commerce-cms", "commerce-pim"].every((id) => JSON.stringify(apps).includes(id)),
  "hub catalog contains CMS + PIM",
);
const { install_commands: setup } = await hub.call("app_get", { slug: "commerce-pim" });
check(setup.claude_code.includes("http://localhost:3123/mcp") && setup.codex.includes("commerce-pim"), "PIM connection commands");
const assign = async (role) => {
  const r = await hub.call("user_bundles_set", { sub: hub.sub, bundles: ["commerce-" + role] });
  check(!r?.refused, "assigned " + role);
};
await assign("viewer");
const reader = await connect(3123);
const order = await connect(3124);
const inventory = await connect(3125);
for (const [service, name, topic] of [
  [reader, "pim_catalog", /product/i],
  [order, "order_report", /order/i],
  [inventory, "inventory_stock", /stock/i],
]) {
  const info = await service.rpc("server/discover");
  const list = await service.rpc("tools/list");
  check(topic.test(info.result?.instructions), name + " server instructions");
  check(list.result?.tools.some((t) => t.name === name && topic.test(t.description)), name + " description");
  check(!list.result?.tools.some((t) => t.name === "backup_snapshot"), name + " omits backup_snapshot");
}
check((await inventory.call("inventory_stock", { sku: "COM0031-B" })).stock?.length === 2, "viewer sees both locations");
check((await order.call("order_report")).zone === "Europe/Vienna", "viewer sees order report");
check(reader.sub === hub.sub, "same user in PIM and hub");
let checkRead = await reader.call("pim_catalog", { query: "COM0031" });
check(checkRead?.items?.length === 1, "viewer sees Lina");
check(
  (await reader.call("pim_release", { id: "COM0031", online: true })).refused,
  "viewer release refused",
);
await assign("admin");
const editor = await connect(3123);
const edit = (room) => editor.call("pim_edit", { id: "COM0031", room });
const release = () => editor.call("pim_release", { id: "COM0031", online: true });
await edit("");
check((await release()).refused?.includes("Missing room"), "missing room blocks approval");
await edit("R07");
check((await release()).queued === "COM0031", "complete release queued");
const cms = await connect(3122);
check(cms.sub === hub.sub, "same user in Headcode");
check((await cms.call("publish")).refused, "Hub role alone does not publish CMS");
await invite(cms, "cms");
let home = JSON.parse(readFileSync("/check/cms.seed.json"))[0];
home.sections[0].data.headline = "Isolated preview";
const update = await cms.call("entry_update", { ...home, version: "draft" });
check(!update?.refused, "write draft with Lina reference");
const preview = await cms.call("preview_link");
const r = await fetch("http://localhost:3122/draft/home", {
  headers: { "x-headcode-preview": preview.token },
});
const read = async () => await (await fetch("http://localhost:3122/live/home")).text();
check(
  r.ok &&
    (await r.text()).includes("Isolated preview") &&
    !(await read()).includes("Isolated preview"),
  "draft separate from live",
);
await cms.call("publish");
check((await read()).includes("Isolated preview"), "CMS publish");
console.log("PASS isolated");

// Exercise ownership in the disposable Hub and verify the resulting signed PIM roles.
const transfer = (client, slug, who) =>
  client.call("app_transfer_ownership", { slug, iss: who.iss, sub: who.sub });
const person = "maker@commerce.local";
const member = await connect(3120, person);
const { token } = await hub.call("invite_create", { role: "editor" });
check((await member.call("invite_redeem", { token })).role === "editor", "editor onboarded");
const flyer = { slug: "flyer", visibility: "public" };
const draft = await member.call("create_app_prompt", {
  name: "Flyer",
  description: "Weekly offers",
  components: ["mcp", "internal-app"],
});
check(draft.registered_draft, "creator draft");
const detail = async () => (await member.call("app_get", { slug: flyer.slug })).app;
check((await detail()).my_role === "admin", "creator gets app admin");
check((await member.call("app_publish", flyer)).refused, "owner cannot publish organization wide");
check((await hub.call("app_publish", flyer)).status === "live", "published by Hub admin");
check((await detail()).my_role === "admin", "admin retained on publish");

const subject = { iss: member.iss, sub: member.sub };
const suspend = (suspended) => hub.call("member_suspend", { ...subject, suspended });
const jwtRole = (client) => decode(client.token.split(".")[1]).role;
check((await transfer(hub, "commerce-pim", member)).ok, "PIM assigned to editor");
const ownerPim = await connect(3123, person);
check(jwtRole(ownerPim) === "admin", "owner has signed PIM admin token");
check((await ownerPim.call("pim_catalog", { query: "COM0031" })).items?.length === 1, "owner reads PIM");
check((await hub.call("member_revoke", subject)).refused, "cannot remove an owner");
check((await suspend(true)).ok, "emergency suspension");
check((await member.call("my_setup")).refused, "previous Hub token blocked");
const { members } = await hub.call("members_list");
check(members.some((m) => m.sub === member.sub && m.suspended), "suspended member visible");
check(!jwtRole(await connect(3123, person)), "suspended user receives no new PIM role");
check((await transfer(hub, "commerce-pim", hub)).ok, "Hub admin takes over after suspension");
check((await suspend(false)).ok, "Hub access restored");
check(!jwtRole(await connect(3123, person)), "former owner has no PIM admin on next token");
check((await transfer(member, flyer.slug, hub)).ok, "transfer by current owner");
check((await hub.call("member_revoke", subject)).ok, "can now remove member");
const hubTools = await hub.rpc("tools/list");
check(!hubTools.result?.tools.some((t) => t.name === "backup_snapshot"), "Hub omits backup_snapshot");
console.log("PASS ownership");
