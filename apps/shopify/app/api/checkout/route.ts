import { z } from "zod";

import { shop } from "@/lib/shopify";
const cart = z
  .array(
    z.object({
      merchandiseId: z.string().regex(/^gid:\/\/shopify\/ProductVariant\/\d+$/),
      quantity: z.number().int().min(1).max(20),
    }),
  )
  .min(1)
  .max(96);
export async function POST(request: Request) {
  if (new URL(request.url).origin !== request.headers.get("origin"))
    return new Response(null, { status: 403 });
  const lines = cart.safeParse(await request.json().catch(() => null));
  if (!lines.success) return new Response(null, { status: 400 });
  const data = (await shop(
    "mutation Cart($lines:[CartLineInput!]!) @inContext(country: AT, language: DE) {cartCreate(input:{lines:$lines,buyerIdentity:{countryCode:AT}}){cart{checkoutUrl totalQuantity cost{totalAmount{amount currencyCode}}} userErrors {message}}}",
    { lines: lines.data },
  )) as {
    cartCreate: { cart: { checkoutUrl: string; totalQuantity: number }; userErrors: unknown[] };
  };
  const { cart: created, userErrors } = data.cartCreate;
  if (
    !created ||
    userErrors.length ||
    created.totalQuantity !== lines.data.reduce((total, x) => total + x.quantity, 0)
  )
    return new Response(null, { status: 409 });
  return Response.json(created, { headers: { "Cache-Control": "no-store" } });
}
