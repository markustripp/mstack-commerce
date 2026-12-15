"use client";
import {
  ArrowRight,
  ArrowUpRight,
  ChevronDown,
  ChevronLeft,
  ChevronRight,
  Menu,
  Minus,
  Plus,
  Search,
  ShoppingBag,
  Trash2,
} from "lucide-react";
import Image from "next/image";
import Link from "next/link";
import { useEffect, useState } from "react";

import { Button } from "@/components/ui/button";
import { Sheet, SheetTitle, SheetContent } from "@/components/ui/sheet";
import type { Category, Product, Section, Variant } from "@/lib/shopify";

type Props = { products: Product[]; tree: Category[]; sections?: Section[]; slug?: string };
type Bag = Record<string, number>;
const euros = (n: number | string) =>
  new Intl.NumberFormat("de-AT", {
    style: "currency",
    currency: "EUR",
    minimumFractionDigits: 0,
    maximumFractionDigits: 2,
  }).format(Number(n));
const picture = (id: string) => "/catalog/" + id + ".jpg";
const collection = (id: string) => "/kollektion/" + id;
const product = (p: Product) => "/produkt/" + p.handle;
const price = (p: Product) => Math.min(...p.variants.nodes.map((v) => +v.price.amount));
const room = (p: Product) => p.images.nodes.find((i) => i.altText.startsWith("R"))?.altText;
function Photo({
  id,
  alt = "",
  priority = false,
  sizes = "(max-width: 700px) 48vw, 25vw",
}: {
  id: string;
  alt?: string;
  priority?: boolean;
  sizes?: string;
}) {
  if (!/^[PR]\d{2,3}b?$/.test(id)) return null;
  return (
    <Image
      fill
      src={picture(id)}
      alt={alt}
      sizes={sizes}
      preload={priority}
      className="object-cover"
    />
  );
}
function Card({ p }: { p: Product }) {
  const v = p.variants.nodes[0];
  return (
    <Link className="piece" href={product(p)} prefetch={false}>
      <div className="frame">
        <Photo id={v.image.altText} alt={p.title} />
        {room(p) && (
          <div className="hoverimage">
            <Photo id={room(p)!} />
          </div>
        )}
        <span className="round">
          <ArrowUpRight size={17} />
        </span>
      </div>
      <div className="flex items-start justify-between gap-2 pt-3">
        <strong>{p.title}</strong>
        <span className="shrink-0">
          {p.variants.nodes.length > 1 && "ab "}
          {euros(price(p))}
        </span>
      </div>
      <small>
        {v.title}
        {p.variants.nodes.length > 1 && " +1"}
      </small>
    </Link>
  );
}
function Grid({ products }: { products: Product[] }) {
  return (
    <div className="pieces">
      {products.map((p) => (
        <Card p={p} key={p.handle} />
      ))}
    </div>
  );
}
function Story({ section, products }: { section: Section; products: Product[] }) {
  const d = section.data;
  const item = d.product && products.find((p) => p.handle === d.product.toLowerCase());
  if (d.product && !item) return null;
  const href = item ? product(item) : collection(d.category);
  if (section.name === "hero")
    return (
      <section className="hero">
        <div className="copy">
          <span className="kicker">
            <i />
            {d.eyebrow}
          </span>
          <h1>{d.headline}</h1>
          <p>{d.text}</p>
          <Link href={href} className="cta">
            {d.action}
            <ArrowRight size={19} />
          </Link>
        </div>
        <div className="scene">
          <Photo id={d.image} alt={d.headline} sizes="(max-width: 760px) 100vw, 62vw" priority />
          {products.some((p) => p.handle === "com0031") && d.image === "R07" && (
            <Link className="pin" href="/produkt/com0031" aria-label="Esszimmerstuhl Lina ansehen">
              <Plus size={19} />
              <span>Stuhl Lina</span>
            </Link>
          )}
          <a className="scene-link" href="#im-raum">
            Im Raum ansehen <ArrowUpRight size={15} />
          </a>
        </div>
      </section>
    );
  return (
    <Link href={href} className={"story " + section.name}>
      <div className="frame">
        <Photo id={d.image} alt={d.headline} sizes="(max-width: 700px) 92vw, 45vw" />
      </div>
      <span className="kicker">{d.eyebrow}</span>
      <h2>
        {d.headline}
        <ArrowUpRight />
      </h2>
      {d.text && <p>{d.text}</p>}
    </Link>
  );
}
function Home({
  sections,
  products,
  tree,
}: Required<Pick<Props, "sections" | "products" | "tree">>) {
  const [offset, setOffset] = useState(0);
  const ids = [
    "pimcat111",
    "pimcat122",
    "pimcat121",
    "pimcat210",
    "pimcat123",
    "pimcat131",
    "pimcat112",
    "pimcat141",
    "pimcat113",
    "pimcat220",
    "pimcat132",
    "pimcat142",
  ];
  const tiles = ids
    .map((id) => tree.find((t) => t.id === id))
    .filter((t): t is Category => !!t && products.some((p) => p.tags.includes(t.id)));
  const hero = sections.find((s) => s.name === "hero");
  return (
    <>
      {hero && <Story section={hero} products={products} />}
      <section className="block-section">
        <div className="section-title">
          <h2>Nach Kategorie stöbern</h2>
          <div className="flex gap-2">
            <button
              className="round"
              aria-label="Zurück"
              onClick={() => setOffset((offset + tiles.length - 1) % tiles.length)}
            >
              <ChevronLeft size={18} />
            </button>
            <button
              className="round"
              aria-label="Weiter"
              onClick={() => setOffset((offset + 1) % tiles.length)}
            >
              <ChevronRight size={18} />
            </button>
          </div>
        </div>
        <div className="tiles">
          {[...tiles.slice(offset), ...tiles.slice(0, offset)].slice(0, 6).map((t) => {
            const p = products
              .filter((item) => item.tags.includes(t.id))
              .toSorted((a, b) => a.handle.localeCompare(b.handle))[0];
            return (
              <Link href={collection(t.id)} key={t.id}>
                <div className="frame">
                  <Photo
                    id={p.variants.nodes[0].image.altText}
                    sizes="(max-width: 700px) 42vw, 16vw"
                  />
                </div>
                <strong>{t.label}</strong>
              </Link>
            );
          })}
        </div>
      </section>
      <section className="block-section" id="im-raum">
        <div className="section-title">
          <h2>Aus dem Look</h2>
          <Link href={collection(hero?.data.category ?? "pimcat000")}>
            Alle ansehen <ArrowRight size={16} />
          </Link>
        </div>
        <Grid products={products.filter((p) => room(p) === hero?.data.image)} />
      </section>
      <section className="block-section stories">
        {sections
          .filter((s) => s.name !== "hero")
          .map((s) => (
            <Story key={s.name} section={s} products={products} />
          ))}
      </section>
    </>
  );
}
function Listing({
  tree,
  products,
  node,
}: {
  tree: Category[];
  products: Product[];
  node: Category;
}) {
  const [style, filter] = useState(""),
    [sort, order] = useState("");
  const available = products.filter((p) => p.tags.includes(node.id));
  const list = available.filter((p) => !style || p.productType === style);
  if (sort) list.sort((a, b) => (price(a) - price(b)) * (sort === "desc" ? -1 : 1));
  return (
    <section className="block-section">
      <Link className="crumb" href="/">
        Startseite
      </Link>
      <h1>{node.parent ? node.label : "Alle Produkte"}</h1>
      <div className="filters">
        {tree
          .filter((t) => t.parent === node.id)
          .map((t) => (
            <Link className="chip" href={collection(t.id)} key={t.id}>
              {t.label}
            </Link>
          ))}
      </div>
      <div className="filters border-t py-4">
        <span className="mr-auto">{list.length} Produkte</span>
        <select aria-label="Stil" value={style} onChange={(e) => filter(e.target.value)}>
          <option value="">Alle Stile</option>
          {[...new Set(available.map((p) => p.productType))].toSorted().map((s) => (
            <option key={s}>{s}</option>
          ))}
        </select>
        <select aria-label="Sortieren" value={sort} onChange={(e) => order(e.target.value)}>
          <option value="">Sortieren</option>
          <option value="asc">Preis aufsteigend</option>
          <option value="desc">Preis absteigend</option>
        </select>
      </div>
      <Grid products={list} />
    </section>
  );
}
function Stock({ sku }: { sku: string }) {
  const [stock, setStock] = useState<{ location: string; available: number }[]>();
  useEffect(() => {
    const cancel = new AbortController();
    fetch("/api/stock/" + sku, { signal: cancel.signal })
      .then((r) => (r.ok ? r.json() : []))
      .then(setStock)
      .catch(() => {
        if (!cancel.signal.aborted) setStock([]);
      });
    return () => cancel.abort();
  }, [sku]);
  return (
    <div className="stock">
      <strong>Filialbestand · Simulation</strong>
      <p>
        {stock?.length
          ? stock.map((s) => s.location + " (" + s.available + ")").join(" · ")
          : "Keine Bestandsauskunft"}
      </p>
      <small>Die Anzeige reserviert keinen Artikel.</small>
    </div>
  );
}
function Detail({ p, tree, add }: { p: Product; tree: Category[]; add: (v: Variant) => void }) {
  const [v, set] = useState(p.variants.nodes[0]);
  const [photo, show] = useState(v.image.altText);
  const category = tree.findLast((t) => p.tags.includes(t.id));
  return (
    <section className="detail">
      <div>
        <div className="frame">
          <Photo id={photo} alt={p.title} sizes="(max-width:760px) 96vw, 52vw" priority />
        </div>
        <div className="flex gap-3 pt-3">
          {p.images.nodes.map((i) => (
            <button
              key={i.altText}
              className="thumb"
              aria-label={
                i.altText.startsWith("R")
                  ? "Im Raum"
                  : p.variants.nodes.find((option) => option.image.altText === i.altText)?.title
              }
              aria-pressed={i.altText === photo}
              onClick={() => {
                show(i.altText);
                const variant = p.variants.nodes.find(
                  (option) => option.image.altText === i.altText,
                );
                if (variant) set(variant);
              }}
            >
              <Photo id={i.altText} sizes="96px" />
            </button>
          ))}
        </div>
      </div>
      <div className="info">
        {category && (
          <Link href={collection(category.id)} className="crumb">
            {category.label}
          </Link>
        )}
        <h1>{p.title}</h1>
        <p className="text-xl">{euros(v.price.amount)}</p>
        <p className="my-4">
          {p.productType} · {p.description}
        </p>
        <div className="border-t pt-6">Ausführung</div>
        <div className="filters">
          {p.variants.nodes.map((o) => (
            <button
              key={o.id}
              aria-pressed={v.id === o.id}
              className="chip"
              onClick={() => {
                set(o);
                show(o.image.altText);
              }}
            >
              {o.title}
            </button>
          ))}
        </div>
        <small>Artikelnr. {v.sku}</small>
        <Button className="cta my-6 w-full" disabled={!v.availableForSale} onClick={() => add(v)}>
          {v.availableForSale ? "In den Warenkorb" : "Ausverkauft"}
          <ShoppingBag size={18} />
        </Button>
        <Stock sku={v.sku} key={v.sku} />
        <p className="mt-5 text-sm">
          Demo-Shop. Der Checkout läuft im geschützten Shopify-Testshop. Keine Lieferung.
        </p>
      </div>
    </section>
  );
}
export function Store({ products, tree, sections, slug }: Props) {
  const [panel, setPanel] = useState<"search" | "menu" | "bag" | null>(null);
  const [query, search] = useState("");
  const [bag, setBag] = useState<Bag>({});
  const [busy, wait] = useState(false),
    [error, fail] = useState(false);
  useEffect(() => {
    try {
      const data = JSON.parse(localStorage.getItem("formraum-v1") ?? "{}");
      if (data && typeof data === "object") setBag(data);
    } catch {
      /* private mode */
    }
  }, []);
  const item = products.find((p) => p.handle === slug),
    node = tree.find((t) => t.id === slug);
  const entries = products.flatMap((p) =>
    p.variants.nodes
      .filter((v) => Number.isInteger(bag[v.id]) && bag[v.id] > 0)
      .map((v) => ({ p, v, qty: bag[v.id] })),
  );
  const count = entries.reduce((n, i) => n + i.qty, 0);
  const change = (v: Variant, qty: number) => {
    const next = { ...bag, [v.id]: Math.max(0, Math.min(qty, 20)) };
    setBag(next);
    fail(false);
    try {
      localStorage.setItem("formraum-v1", JSON.stringify(next));
    } catch {
      /* private mode */
    }
  };
  const checkout = async () => {
    wait(true);
    fail(false);
    try {
      const r = await fetch("/api/checkout", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify(entries.map((i) => ({ merchandiseId: i.v.id, quantity: i.qty }))),
      });
      if (!r.ok) throw Error();
      location.assign((await r.json()).checkoutUrl);
    } catch {
      fail(true);
      wait(false);
    }
  };
  const root = tree.find((n) => !n.parent);
  const departments = tree.filter((n) => n.parent === root?.id);
  const nav = tree.filter(
    (n) => n.parent === departments[0]?.id || (n.parent === root?.id && n !== departments[0]),
  );
  const close = () => setPanel(null);
  const matches = products.filter((p) =>
    [p.title, p.productType, p.description, ...p.variants.nodes.flatMap((v) => [v.sku, v.title])]
      .join(" ")
      .toLowerCase()
      .includes(query.trim().toLowerCase()),
  );
  return (
    <>
      <div className="notice">
        Demo-Shop <span /> Österreich · EUR <span /> Testbestellungen ohne Versand
      </div>
      <header className="mast">
        <button className="mobile" onClick={() => setPanel("menu")} aria-label="Menü öffnen">
          <Menu />
        </button>
        <Link className="brand" href="/">
          formraum<span>.</span>
        </Link>
        <nav>
          <button onClick={() => setPanel("menu")}>
            Alle Produkte <ChevronDown size={15} />
          </button>
          {nav.map((t) => (
            <Link key={t.id} href={collection(t.id)}>
              {t.label}
            </Link>
          ))}
        </nav>
        <div className="actions">
          <button aria-label="Suche" onClick={() => setPanel("search")}>
            <Search size={22} />
          </button>
          <button aria-label={"Warenkorb, " + count} onClick={() => setPanel("bag")}>
            <ShoppingBag size={22} />
            <b>{count}</b>
          </button>
        </div>
      </header>
      <main>
        {sections ? (
          <Home sections={sections} products={products} tree={tree} />
        ) : item ? (
          <>
            <Detail
              p={item}
              tree={tree}
              add={(v) => {
                change(v, (bag[v.id] ?? 0) + 1);
                setPanel("bag");
              }}
            />
            <section className="block-section">
              <div className="section-title">
                <h2>Passt dazu</h2>
              </div>
              <Grid products={products.filter((p) => p !== item && room(p) === room(item))} />
            </section>
          </>
        ) : node ? (
          <Listing products={products} tree={tree} node={node} />
        ) : null}
      </main>
      <footer>
        <Link className="brand" href="/">
          formraum<span>.</span>
        </Link>
        <p>Eine Demo von mstack · Fiktives Sortiment</p>
        <Link href="/kollektion/pimcat000">Alle Produkte ↗</Link>
      </footer>
      <Sheet
        open={panel !== null}
        onOpenChange={(open) => {
          if (!open) close();
        }}
      >
        <SheetContent side={panel === "menu" ? "left" : "right"} className="overflow-auto p-6">
          <SheetTitle className="text-xl">
            {panel === "menu"
              ? "Kollektionen"
              : panel === "search"
                ? "Suche"
                : "Warenkorb (" + count + ")"}
          </SheetTitle>
          {panel === "menu" && (
            <div className="menu">
              <Link onClick={close} href={collection("pimcat000")}>
                Alle Produkte <ArrowRight size={17} />
              </Link>
              {departments.map((d) => (
                <div key={d.id}>
                  <Link onClick={close} href={collection(d.id)}>
                    {d.label}
                  </Link>
                  {tree
                    .filter((n) => n.parent === d.id)
                    .map((t) => (
                      <div key={t.id}>
                        <Link onClick={close} href={collection(t.id)}>
                          {t.label}
                        </Link>
                        <div className="flex flex-wrap gap-x-4">
                          {tree
                            .filter((n) => n.parent === t.id)
                            .map((l) => (
                              <Link onClick={close} key={l.id} href={collection(l.id)}>
                                {l.label}
                              </Link>
                            ))}
                        </div>
                      </div>
                    ))}
                </div>
              ))}
            </div>
          )}
          {panel === "search" && (
            <>
              <input
                aria-label="Suchbegriff"
                className="w-full rounded-full border px-5 py-3"
                type="search"
                value={query}
                onChange={(e) => search(e.target.value)}
                placeholder="Produkt, Material oder Stil"
              />
              <small>{matches.length} Ergebnisse</small>
              {matches.map((p) => (
                <Link className="row" onClick={close} href={product(p)} key={p.handle}>
                  <div className="thumb">
                    <Photo id={p.variants.nodes[0].image.altText} sizes="82px" />
                  </div>
                  <span>
                    {p.title}
                    <br />
                    <small>{p.productType}</small>
                  </span>
                  <strong className="ml-auto">{euros(price(p))}</strong>
                </Link>
              ))}
            </>
          )}
          {panel === "bag" &&
            (!count ? (
              <>
                <p>Dein Warenkorb ist leer.</p>
                <Button className="cta" onClick={close}>
                  Weiter stöbern
                </Button>
              </>
            ) : (
              <>
                {entries.map(({ p, v, qty }) => (
                  <div key={v.id} className="row">
                    <Link onClick={close} className="thumb" href={product(p)}>
                      <Photo id={v.image.altText} alt={p.title} sizes="82px" />
                    </Link>
                    <div className="grow">
                      <p>{p.title}</p>
                      <small>{v.title}</small>
                      <div className="mt-2 flex items-center gap-3">
                        <button aria-label="Weniger" onClick={() => change(v, qty - 1)}>
                          <Minus size={16} />
                        </button>
                        {qty}
                        <button
                          aria-label="Mehr"
                          disabled={qty === 20}
                          onClick={() => change(v, qty + 1)}
                        >
                          <Plus size={16} />
                        </button>
                      </div>
                    </div>
                    <div className="flex flex-col items-end gap-3">
                      <strong>{euros(+v.price.amount * qty)}</strong>
                      <button aria-label="Entfernen" onClick={() => change(v, 0)}>
                        <Trash2 size={17} />
                      </button>
                    </div>
                  </div>
                ))}
                <div className="mt-auto flex justify-between border-t pt-4">
                  <strong>Zwischensumme</strong>
                  <strong>
                    {euros(entries.reduce((n, i) => n + i.qty * +i.v.price.amount, 0))}
                  </strong>
                </div>
                <small>Der Testshop fragt nach einem Passwort. Es wird keine Ware versendet.</small>
                {error && (
                  <p role="alert">
                    Der Warenkorb konnte nicht übertragen werden. Bitte prüfe die Verfügbarkeit und
                    versuche es erneut.
                  </p>
                )}
                <Button className="cta" disabled={busy} onClick={checkout}>
                  {busy ? "Shopify wird geöffnet …" : "Zum Testcheckout"} <ArrowRight size={18} />
                </Button>
              </>
            ))}
        </SheetContent>
      </Sheet>
    </>
  );
}
