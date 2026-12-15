import { createShopifyRequestContext, createStorefrontClient } from "@shopify/hydrogen";
import { cacheTag, cacheLife } from "next/cache";
const storeDomain = "mstack-commerce.myshopify.com";
export async function shop(query: string, variables: Record<string, unknown> = {}) {
  const client = createStorefrontClient({
    type: "public",
    config: {
      storeDomain,
      apiVersion: "2026-10",
      publicStorefrontToken: process.env.STOREFRONT_KEY!,
    },
    requestContext: createShopifyRequestContext({
      i18n: { country: "AT", language: "DE" },
      request: new Request("https://" + storeDomain, { headers: { "x-request-id": "" } }),
    }),
  });
  const { data, errors } = await client.graphql(query as never, { variables } as never);
  if (errors?.length || !data) throw new Error("Storefront API unavailable");
  return data as unknown;
}
type Image = { altText: string };
export type Variant = {
  id: string;
  sku: string;
  title: string;
  image: Image;
  availableForSale: boolean;
  price: { amount: string; currencyCode: string };
};
export type Product = {
  title: string;
  handle: string;
  description: string;
  tags: string[];
  productType: string;
  images: { nodes: Image[] };
  variants: { nodes: Variant[] };
};
export type Category = { label: string; id: string; parent: string | null };
export type Section = {
  name: string;
  data: {
    eyebrow: string;
    headline: string;
    text: string;
    image: string;
    action: string;
    category: string;
    product: string;
  };
};
export async function catalog() {
  "use cache";
  cacheTag("products");
  cacheLife({ stale: 30, revalidate: 120, expire: 900 });
  const result =
    (await shop(`query Catalog {collection(handle:"pimcat000"){products(first:100){nodes{
 title handle description tags productType images(first:4){nodes{altText}}
 variants(first:4){nodes{sku id title availableForSale image{altText} price{amount currencyCode}}}
 }}}}`)) as { collection: { products: { nodes: Product[] } } };
  return result.collection.products.nodes.filter(
    (p) =>
      p.variants.nodes.length &&
      p.images.nodes.some((i) => i.altText?.startsWith("R")) &&
      p.variants.nodes.every(
        (v) => v.image?.altText && v.price.currencyCode === "EUR" && +v.price.amount > 0,
      ),
  );
}
export async function navigation(): Promise<Category[]> {
  "use cache";
  cacheTag("commerce-navigation");
  cacheLife({ stale: 30, revalidate: 300, expire: 3600 });
  try {
    const r = await fetch("https://commerce-pim.headcodecms.com/navigation", {
      signal: AbortSignal.timeout(3500),
    });
    if (r.ok) return await r.json();
  } catch {
    // The catalog stays usable even if the PIM is unavailable on a cold start.
  }
  return (await import("./navigation.json")).default;
}
export async function content(): Promise<Section[]> {
  "use cache";
  cacheTag("content");
  cacheLife("minutes");
  const r = await fetch("https://commerce-cms.headcodecms.com/live/home");
  if (!r.ok) throw Error("Home unavailable");
  return (await r.json()).sections;
}
