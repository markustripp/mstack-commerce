import { Store } from "@/components/store";
import { catalog, content, navigation } from "@/lib/shopify";
export default async function Index() {
  const [products, sections, tree] = await Promise.all([catalog(), content(), navigation()]);
  return <Store products={products} tree={tree} sections={sections} />;
}
