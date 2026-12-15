import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { callTool, getAccessToken, logout } from "@/api/mcp";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Badge } from "@/components/ui/badge";

type Category = { id: string; parent: string | null; label: string };
type Item = {
  product: {
    id: string;
    title: string;
    department: string;
    variants: { sku: string; image: string; option: string }[];
    room: string;
    online: boolean;
    style: string;
    dimension: string;
    material: string;
  };
  tags: string[];
  issue?: string;
  pending: boolean;
  unreleased: boolean;
  error?: string;
  shopify?: {
    published: boolean;
    variants?: { sku: string; availableForSale: boolean; price: { amount: string } }[];
  };
};
type Catalog = { tree: Category[]; items: Item[] };
export function App() {
  const [query, search] = useState("");
  const [filter, select] = useState("");
  const [id, open] = useState("COM0031");
  const session = useQuery({
    queryKey: ["session"],
    queryFn: () => getAccessToken(),
    retry: false,
  });
  const catalog = useQuery({
    queryKey: ["catalog"],
    queryFn: () => callTool<Catalog>("pim_catalog"),
    enabled: Boolean(session.data),
    retry: false,
    refetchInterval: 30000,
  });
  const { items, tree } = catalog.data ?? { items: [], tree: [] };
  const shown = items.filter(
    ({ product: p, tags }) =>
      (!filter || p.department.startsWith(filter) || tags.includes(filter)) &&
      [p.title, p.id, ...p.variants.map((v) => v.sku)]
        .join(" ")
        .toLowerCase()
        .includes(query.toLowerCase()),
  );
  const item = shown.find((i) => i.product.id === id) ?? shown[0];
  const p = item?.product;
  function branch(parent: string | null): React.ReactNode {
    return tree
      .filter((n) => n.parent === parent)
      .map((n) => (
        <div key={n.id} className={parent ? "ml-3 border-l pl-2" : ""}>
          <button aria-pressed={filter === n.id} onClick={() => select(n.id)}>
            {n.label}
          </button>
          {branch(n.id)}
        </div>
      ));
  }
  const departments = [...new Set(items.map((i) => i.product.department))];
  return (
    <main className="mx-auto max-w-[1580px] px-5 pb-12 text-sm">
      <header className="mb-6 flex items-center justify-between border-b py-5">
        <h1 className="text-xl font-semibold">
          Commerce <span className="text-muted-foreground">/ Product information</span>
        </h1>
        {session.data ? (
          <Button variant="outline" onClick={() => void logout()}>
            Sign out
          </Button>
        ) : (
          <a href="/auth/login">Sign in</a>
        )}
      </header>
      {session.error || catalog.error ? (
        <p role="alert">
          {(session.error ?? catalog.error)?.message} Request access in the Commerce Hub.
        </p>
      ) : !session.data ? (
        <a href="/auth/login">Sign in to browse the catalog →</a>
      ) : (
        <div className="grid items-start gap-6 md:grid-cols-[200px_1fr] xl:grid-cols-[225px_1fr_420px]">
          <aside className="max-h-[78vh] overflow-auto leading-7 [&_button]:block [&_button]:cursor-pointer [&_button]:hover:underline [&_button[aria-pressed=true]]:font-bold">
            <button onClick={() => select("")}>All products ({items.length})</button>
            <details open>
              <summary className="mt-4 font-semibold">Online categories</summary>
              {branch(null)}
            </details>
            <details open>
              <summary className="mt-4 font-semibold">Company structure</summary>
              {[...new Set(departments.map((d) => d.split(" / ")[0]))].map((group) => (
                <div key={group}>
                  <button onClick={() => select(group)}>{group}</button>
                  {departments
                    .filter((d) => d.startsWith(group + " / "))
                    .map((d) => (
                      <button
                        key={d}
                        className="ml-4"
                        aria-pressed={filter === d}
                        onClick={() => select(d)}
                      >
                        {d.split(" / ")[1]}
                      </button>
                    ))}
                </div>
              ))}
            </details>
          </aside>
          <section>
            <Input
              value={query}
              onChange={(e) => search(e.target.value)}
              placeholder="Search by SKU or product name"
            />
            <p className="py-3 text-muted-foreground">{shown.length} results</p>
            <div className="max-h-[72vh] overflow-auto">
              {shown.map((i) => (
                <button
                  className="flex w-full cursor-pointer items-center justify-between gap-2 border-b p-3 text-left hover:bg-muted aria-pressed:bg-muted"
                  aria-pressed={i === item}
                  key={i.product.id}
                  onClick={() => open(i.product.id)}
                >
                  <span>
                    {i.product.title}
                    <small className="block text-muted-foreground">
                      {i.product.id} · {i.product.style}
                    </small>
                  </span>
                  <Badge variant="outline">
                    {i.issue
                      ? "Incomplete"
                      : i.error
                        ? "Sync error"
                        : i.pending
                          ? "Queued"
                          : i.shopify?.published
                            ? "Published"
                            : "Offline"}
                  </Badge>
                </button>
              ))}
            </div>
          </section>
          {p && (
            <section className="rounded-xl border p-5 md:col-span-2 xl:col-span-1">
              <h2 className="text-xl font-semibold">{p.title}</h2>
              <p className="py-2">
                {p.material} · {p.dimension}
              </p>
              {p.room && (
                <img
                  alt={p.room}
                  className="mb-3 rounded-lg"
                  src={"https://commerce.headcodecms.com/catalog/" + p.room + ".jpg"}
                />
              )}
              <p>{p.department}</p>
              <p className="my-2 text-muted-foreground">{item.tags.join(" · ")}</p>
              <p>
                {item.issue ?? "Data complete"} ·{" "}
                {item.unreleased ? "Draft" : p.online ? "Approved" : "Withdrawn"}
              </p>
              <p>
                Sync:{" "}
                {item.error || (item.pending ? "queued" : item.shopify ? "complete" : "not run")} ·
                Channel: {item.shopify?.published ? "published" : "offline"}
              </p>
              {p.variants.map((v) => {
                const sale = item.shopify?.variants?.find((s) => s.sku === v.sku);
                return (
                  <div key={v.sku} className="mt-3 flex items-center gap-3 border-t pt-3">
                    <img
                      className="w-20"
                      alt={v.option}
                      src={"https://commerce.headcodecms.com/catalog/" + v.image + ".jpg"}
                    />
                    <div>
                      {v.sku} · {v.option}
                      <br />
                      {sale
                        ? sale.price.amount +
                          " EUR · " +
                          (sale.availableForSale ? "Buyable" : "Unavailable")
                        : "No sale data"}
                    </div>
                  </div>
                );
              })}
              <p className="mt-5 text-xs text-muted-foreground">
                Use pim_edit and pim_release in your agent. Storefront data as of last sync.
              </p>
            </section>
          )}
        </div>
      )}
    </main>
  );
}
