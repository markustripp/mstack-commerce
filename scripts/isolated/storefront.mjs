// Preload only for the CI build. Never request a production catalog or a real checkout.
import { readFileSync } from "node:fs";

const read = path => JSON.parse(readFileSync(new URL("../../" + path, import.meta.url)));
const { tree, products } = read("apps/pim/src/catalog.json");
const home = read("data/cms.seed.json").find(entry => entry.slug === "home");
const nodes = products.map(p => ({
  title: p.title, handle: p.id.toLowerCase(), description: p.material,
  tags: p.categories, productType: p.department, images: { nodes: [{ altText: p.room }] },
  variants: { nodes: p.variants.map(v => ({
    id: v.sku, sku: v.sku, title: v.option, availableForSale: true,
    image: { altText: v.image }, price: { amount: "99", currencyCode: "EUR" },
  })) },
}));
globalThis.fetch = async input => {
  const url = new URL(input.url ?? input);
  if (url.href === "https://commerce-pim.headcodecms.com/navigation") return Response.json(tree);
  if (url.href === "https://commerce-cms.headcodecms.com/live/home") return Response.json(home);
  if (url.hostname === "mstack-commerce.myshopify.com" && url.pathname.endsWith("/graphql.json"))
    return Response.json({ data: { collection: { products: { nodes } } } });
  throw Error("Unexpected build request to " + url.host);
};
