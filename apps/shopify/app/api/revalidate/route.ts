import { createHmac, timingSafeEqual } from "node:crypto";

import { revalidateTag } from "next/cache";
export async function POST(req: Request) {
  const ts = req.headers.get("x-mstack-timestamp") ?? "",
    sig = Buffer.from(req.headers.get("x-mstack-signature") ?? "");
  if (!/^\d+$/.test(ts) || Math.abs(Date.now() / 1000 - Number(ts)) > 300 || sig.length !== 71)
    return new Response(null, { status: 401 });
  const body = await req.text();
  for (const [secret, tags] of [
    [process.env.CMS_SECRET, ["content"]],
    [process.env.PIM_SECRET, ["commerce-navigation", "products"]],
  ] as const) {
    if (
      secret &&
      timingSafeEqual(
        sig,
        Buffer.from(
          "sha256=" +
            createHmac("sha256", secret)
              .update(ts + "." + body)
              .digest("hex"),
        ),
      )
    ) {
      for (const tag of tags) revalidateTag(tag, { expire: 0 });
      return new Response(null, { status: 204 });
    }
  }
  return new Response(null, { status: 401 });
}
