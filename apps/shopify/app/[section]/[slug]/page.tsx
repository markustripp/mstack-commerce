import { notFound } from "next/navigation";
import { Suspense } from "react";

import { Store } from "@/components/store";
import { catalog, navigation } from "@/lib/shopify";
type Props = { params: Promise<{ section: string; slug: string }> };
export default function Page(props: Props) {
  return (
    <Suspense fallback={<main className="p-12">FORMRAUM</main>}>
      <ProductPage {...props} />
    </Suspense>
  );
}
async function ProductPage({ params }: Props) {
  const [{ section, slug }, products, tree] = await Promise.all([params, catalog(), navigation()]);
  const detail = section === "produkt" && products.some((p) => p.handle === slug);
  const collection = section === "kollektion" && tree.some((t) => t.id === slug);
  if (!detail && !collection) notFound();
  return <Store key={slug} products={products} tree={tree} slug={slug} />;
}
