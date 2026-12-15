export async function GET(_req: Request, { params }: { params: Promise<{ sku: string }> }) {
  const { sku } = await params;
  if (!/^COM\d{4}-[AB]$/.test(sku)) return new Response(null, { status: 404 });
  const r = await fetch("https://commerce-inventory.headcodecms.com/availability/" + sku, {
    cache: "no-store",
  });
  if (!r.ok) return new Response(null, { status: 503 });
  return Response.json((await r.json()).stock, { headers: { "Cache-Control": "no-store" } });
}
