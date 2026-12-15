"""Generate demo fixtures. Names may change, IDs and SKUs stay fixed."""

import csv, json, pathlib
from collections import Counter

with open("data/catalog.csv", encoding="utf-8-sig") as f:
    rows = list(csv.DictReader(f, delimiter=";"))
paths = {"Root": "pimcat000"}
for r in rows:
    parts = r["Online-Pfad"].split(" / ")
    for i, tag in enumerate(r["Abgeleitete Tags"].split(",")):
        if i < len(parts):
            paths[" / ".join(parts[: i + 1])] = tag
    if r["Weiterer Online-Pfad"]:
        paths[r["Weiterer Online-Pfad"]] = r["Abgeleitete Tags"].split(",")[-1]
tree = [
    dict(
        id=tag, label=path.split(" / ")[-1], parent=paths.get(path.rpartition(" / ")[0])
    )
    for path, tag in paths.items()
]
products = []
stats = Counter()
variants = []
prices = {}
for i, r in enumerate(rows):
    id = r["PIM-ID"]
    cats = [paths[r[k]] for k in ("Online-Pfad", "Weiterer Online-Pfad") if r[k]]
    tags = []
    for cat in cats:
        while cat:
            if cat not in tags:
                tags.append(cat)
            cat = next(x["parent"] for x in tree if x["id"] == cat)
    assert set(r["Abgeleitete Tags"].split(",")) == set(tags)
    stats.update(tags)
    vs = []
    for a in ("A", "B"):
        if not r["Ausführung " + a]:
            continue
        sku = id + "-" + a
        vs.append(
            dict(
                sku=sku,
                option=r["Ausführung " + a],
                image=r["Produktbild geplant"] + ("b" if a == "B" else ""),
            )
        )
        variants.append(
            dict(
                sku=sku,
                salzburg=4 + i % 4 if a == "A" else 1,
                wien=3 + i % 3 if a == "A" else 1,
            )
        )
        prices[sku] = (
            [1290, 475, 329, 225, 895, 219, 849, 189, 1295, 289, 645, 399][i // 6]
            + i % 6 * 20
            + (10 if a == "B" else 0)
        )
    products.append(
        dict(
            id=id,
            title=r["Produkt"],
            style=r["Stil"],
            department=r["Firmenhierarchie"],
            categories=cats,
            dimension=r["Maß"] + " " + r["cm"] + " cm",
            material=["Eiche", "Esche", "Stahl", "Kiefer", "Nussbaum", "Buche"][i % 6]
            if i // 6 not in (3, 7)
            else "Glas und Metall",
            room=r["Milieubild geplant"],
            variants=vs,
            online=False,
        )
    )
assert (len(products), len(variants), stats["pimcat100"], stats["pimcat110"]) == (
    72,
    96,
    60,
    21,
)
for path, data in [
    ("apps/pim/src/catalog.json", dict(tree=tree, products=products)),
    ("apps/inventory/src/locations.json", variants),
    ("apps/pim/src/prices.json", prices),
    ("apps/shopify/lib/navigation.json", tree),
]:
    pathlib.Path(path).write_text(json.dumps(data, ensure_ascii=False, indent=2) + "\n")
