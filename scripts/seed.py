from pathlib import Path
import json

apps = []
for slug, name, description in [
    (
        "pim",
        "Product Information",
        "Check product readiness, online placement, approval and Shopify publication.",
    ),
    (
        "cms",
        "Headcode CMS",
        "Prepare and preview editorial content. Redeem a separate CMS invite.",
    ),
    (
        "order",
        "Order Analytics",
        "Count sold quantities by SKU. Reconcile missed order events.",
    ),
    (
        "inventory",
        "Inventory",
        "Check stock in Salzburg and Vienna. Test reservations separately from checkout.",
    ),
]:
    url = "https://commerce-" + slug + ".headcodecms.com"
    apps.append(
        dict(
            slug="commerce-" + slug,
            name=name,
            tagline=description,
            kind="mcp",
            url=url + ("/admin" if slug == "cms" else ""),
            health_url=url + "/health",
            mcp_resource=url + "/mcp",
            roles=["viewer", "editor", "admin"],
            tags=["Commerce"],
            usage_md=description,
        )
    )
bundles = [
    dict(
        slug="commerce-" + role,
        name="Commerce " + role.title(),
        description=desc,
        apps=[dict(app_slug=a["slug"], role=role) for a in apps],
    )
    for role, desc in [
        ("viewer", "Read the assortment and check availability."),
        ("editor", "Edit product data and prepare a campaign."),
        ("admin", "Approve products, publish navigation and reconcile orders."),
    ]
]
apps.append(
    dict(
        slug="commerce-shopify",
        kind="webapp",
        name="Storefront",
        tagline="Browse the furniture collection.",
        url="https://commerce.headcodecms.com",
        roles=["viewer"],
    )
)
for slug, name, url in [
    ("shopify-dev", "Shopify Dev MCP", "https://shopify.dev/docs/api/ai-toolkit"),
    ("shopify-admin", "Shopify MCP", "https://mcp.shopify.com"),
]:
    apps.append(
        dict(
            slug=slug,
            kind="external-mcp",
            name=name,
            tagline="External service. Shopify permissions apply independently.",
            url=url,
            roles=["external"],
        )
    )
apps.append(
    dict(
        slug="shopify-catalog",
        kind="external-mcp",
        name="Shopify Storefront Catalog",
        url="https://shopify.dev/docs/agents/catalog/storefront-catalog",
        mcp_resource="https://mstack-commerce.myshopify.com/api/ucp/mcp",
        tagline="Find products in the demo store using Shopify Catalog MCP.",
        usage_md="Use search_catalog with your UCP agent profile. Search for Lina and compare the SKUs with pim_catalog. See scripts/catalog-mcp.mjs.",
        roles=["external"],
    )
)


def save(path, data):
    Path(path).write_text(json.dumps(data, ensure_ascii=False, indent=2) + "\n")


save("data/hub.json", dict(apps=apps, bundles=bundles))
sections = {}
items = []


def block(name, **values):
    sections[name] = dict(
        type="object",
        additionalProperties=False,
        properties={k: dict(type="string", minLength=1) for k in values},
        required=list(values),
        fieldOrder=list(values),
    )
    items.append(dict(name=name, data=values))


block(
    "hero",
    eyebrow="Kollektion 01  /  Nordic",
    headline="Zeit für lange Abende.",
    text="Helles Holz, sanfte Formen und vier Stücke für einen Tisch, an dem man gerne bleibt.",
    image="R07",
    category="pimcat120",
    action="Esszimmer entdecken",
)
block(
    "campaign",
    eyebrow="Im Fokus",
    headline="Ein Platz für Lina.",
    text="Vom ersten Kaffee bis zum letzten Glas. Entdecke den Esszimmerstuhl in Eiche natur und Schwarz.",
    product="COM0031",
    image="P031",
)
block(
    "room",
    eyebrow="Wohnideen",
    headline="Das Wohnzimmer",
    image="R01",
    category="pimcat110",
)
save(
    "data/cms.schema.json",
    dict(
        sections=sections,
        globals=[
            dict(
                slug="home",
                path="/",
                description="Shop homepage",
                sections=list(sections),
                defaults=items,
            )
        ],
        collections=[],
    ),
)
save("data/cms.seed.json", [dict(slug="home", sections=items)])
