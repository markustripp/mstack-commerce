import { notFound } from "next/navigation";
import { Suspense } from "react";

import { Store } from "@/components/store";
import { catalog, navigation } from "@/lib/shopify";
type Props = { params: Promise<{ token: string }> };
export const metadata = { referrer: "no-referrer", robots: { index: false, follow: false } };
export default function Page(p: Props) {
  return (
    <Suspense>
      <Preview {...p} />
    </Suspense>
  );
}
async function Preview({ params }: Props) {
  const { token } = await params;
  const r = await fetch("https://commerce-cms.headcodecms.com/draft/home", {
    cache: "no-store",
    headers: { "x-headcode-preview": token },
  });
  if (!r.ok) notFound();
  const [products, tree, entry] = await Promise.all([catalog(), navigation(), r.json()]);
  return (
    <>
      <div className="bg-amber-100 p-2 text-center">
        Entwurf · Nur die Startseite wird als Vorschau angezeigt.
      </div>
      <Store products={products} tree={tree} sections={entry.sections} />
    </>
  );
}
