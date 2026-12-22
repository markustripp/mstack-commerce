# mstack-commerce

[Shop](https://commerce.headcodecms.com) · [Commerce Hub](https://commerce-hub.headcodecms.com) · [PIM](https://commerce-pim.headcodecms.com) · [Headcode](https://commerce-cms.headcodecms.com/admin) · [Shopify Dev Store](https://admin.shopify.com/store/mstack-commerce)

Der Möbelshop FORMRAUM zeigt, wie ein Agent Produktdaten, redaktionelle Inhalte und Bestellungen über mehrere MCP-Dienste verbindet. Das Sortiment ist fiktiv. Für den Checkout gilt der Passwortschutz von Shopify. Es gibt keine echten Zahlungen und keinen Versand.

## Architektur

- **Storefront** mit Next.js auf Vercel. Headcode liefert Inhalte, das PIM die Navigation und Shopify Preise und Checkout.
- **Backend** mit unabhängigen Rust-Diensten auf Uncloud mit zentralem PostgreSQL 19. Auth und Hub nutzen eigene Datenbanken. Headcode, PIM, Inventory und Order haben jeweils ein Schema in `apps`. Jeder Dienst hat getrennte Rollen für Migration und Betrieb. Produktsync und Bestellabgleich laufen auch ohne Agent.
- **MCP** verbindet den Agenten direkt mit den Diensten. Der Hub verwaltet Zugänge. Der Client wählt die Tools aus.

## Entwicklung

Für die lokalen Rust-Tests braucht `TEST_DATABASE_URL` eine separate PostgreSQL-19-Testdatenbank mit dem Recht, Schemas anzulegen. `scripts/check.sh pim` prüft die App lokal. GitHub Actions prüft Pull Requests und baut nach dem Merge die geänderten Dienste. Der Operator startet das Deployment. Die Veröffentlichung im Hub folgt separat. [Review, Tests und Betrieb](docs/BETRIEB.md)

## Zugriff

- **Hub** verwaltet den Katalog und die Rollenpakete. Für die vorbelegten Dienste PIM, Inventory und Order gibt das Paket `commerce-admin` die Admin-Rechte. Eine neue Person kann es mit einer Hub-Einladung erhalten. Nach Rollenänderungen den jeweiligen Dienst neu verbinden.
- **Eigene Apps** gehören der Person, die sie erstellt. Sobald ein Hub-Admin den internen MCP-Dienst aktiviert, erhält der Owner die Rolle `admin`. Vor dem Entfernen eines Mitglieds müssen alle seine Apps übergeben werden. [Übergabe und Sperre](docs/BETRIEB.md#berechtigungen)
- **Headcode** verwaltet Mitglieder separat. Wer dort noch keinen Zugang hat, löst mit demselben Konto eine CMS-Einladung ein. Für bereits eingerichtete Konten entfällt dieser Schritt. Shopify verwaltet seine Berechtigungen selbst.

## Demo mit Lina

1. Im Hub anmelden und den Zugriff auf PIM, Headcode und Order prüfen.
2. Im Agenten `pim_catalog` nach `COM0031` fragen. Lina gibt es in Eiche natur und Schwarz. `pim_edit` mit leerem `room` speichert einen unvollständigen Entwurf. Die zuletzt freigegebene Fassung bleibt online. Ein neuer Freigabeversuch muss scheitern.
3. Das Bild `R07` ergänzen. Ein Admin startet `pim_release` mit `online: true`. Den Status bis zur Bestätigung in `pim_catalog` prüfen. Bei Fehlern versucht der Dienst die Übertragung erneut. Eine erneute Freigabe stößt den Abgleich sofort an. `online: false` zieht den Artikel aus dem Vertriebskanal zurück.
4. In Headcode den Entwurf von `home` bearbeiten. Der Abschnitt `campaign` verweist auf `COM0031`. Vorschau prüfen und die Startseite freigeben. Änderungen an Artikeln werden separat im PIM freigegeben.
5. [Lina](https://commerce.headcodecms.com/produkt/com0031) in Schwarz wählen und den Testcheckout öffnen. Bei Bedarf vorher als Store-Admin in Shopify „View your online store“ im selben Browser öffnen.
6. Nur bei sichtbarem **Test Payment Gateway** die [Shopify-Testdaten](https://help.shopify.com/en/manual/checkout-settings/test-orders/payments-test-mode) verwenden. Als Name gilt `Test payment gateway`. Die Nummern `1`, `2` und `3` simulieren Erfolg, Ablehnung und Gateway-Fehler. Ein zukünftiges Ablaufdatum und drei beliebige Prüfziffern genügen. Ausschließlich fiktive Kontaktdaten verwenden.
7. Im Agenten `order_report` mit Datum in Wien abfragen. Die Zahlen für bestellt, bezahlt, storniert und erstattet können sich überschneiden. Der Abgleich `order_reconcile` lädt Bestellungen erneut von Shopify. Der Dienst liest nur Bestellstatus und Positionen. Kundendaten und Webhook-Rohdaten werden nicht gespeichert.

## Verbindungen

| Dienst | Aufgabe |
| --- | --- |
| [commerce-auth](https://commerce-auth.headcodecms.com) | Anmeldung und dienstspezifische Zugriffstokens |
| [commerce-hub](https://commerce-hub.headcodecms.com/mcp) | Katalog, Rollenpakete und Zugriffsanträge |
| [commerce-pim](https://commerce-pim.headcodecms.com/mcp) | Produktentwürfe, Kategorien, Freigabe und Shopify-Abgleich |
| [commerce-cms](https://commerce-cms.headcodecms.com/mcp) | Seitenschema, Inhalte, Vorschau, Veröffentlichung |
| [commerce-inventory](https://commerce-inventory.headcodecms.com/mcp) | Simulierte Verfügbarkeit in Salzburg und Wien. Reservierungen laufen nach zehn Minuten ab. |
| [commerce-order](https://commerce-order.headcodecms.com/mcp) | Signierte Webhooks, Bestellstatistik und stündlicher Abgleich der letzten sieben Tage |
| [Shopify Catalog MCP](https://mstack-commerce.myshopify.com/api/ucp/mcp) | Produktsuche per UCP. Mit `node scripts/catalog-mcp.mjs Lina` direkt ausprobieren. |

Der Agent ruft die Dienste direkt auf. PIM, Inventory und Order prüfen die Rolle im jeweiligen Token. Headcode prüft die Mitgliedschaft anhand von Aussteller und Benutzer-ID. Die eigene Admin-App nutzt Client Credentials für die GraphQL Admin API. Der Shop kennt nur den Storefront-Zugang und die beiden Hook-Schlüssel. Die PIM- und Order-Dienste teilen sich im Dev Store eine Shopify-App. Für eine Trennung der Admin-Berechtigungen wären zwei Apps notwendig.

## Daten und Grenzen

- Der Demo-Katalog hat 72 Artikel, 96 Varianten und 21 automatische Collections. Das PIM leitet alle Eltern-Tags aus den Online-Kategorien ab. Pro Collection gibt es genau eine Tag-Regel. Shopify verwaltet die Preise nach dem ersten Import. Der eindeutige Schlüssel ist `commerce.external_id` vom Typ `id`.
- Next.js liest das Menü vom PIM und die Artikel über das Hydrogen SDK. Nach fünf Minuten kann Next.js das Menü neu laden. Ein signierter Hook leert den Cache nach Änderungen. Bei einem kalten Start ohne PIM greift die mitgelieferte Ausgangshierarchie. Produktlisten verwenden die Tags der Shopify-Gesamtcollection. Die Demo liest bis zu 100 Produkte und vier Varianten je Produkt.
- Der Shop läuft als eigene Next.js-Storefront über die Publikation **Online Store**. Die Installation des separaten Shopify-Kanals **Headless** scheiterte mit HTTP 422. Die Kanal-ID steht in `apps/pim/src/sync.rs`. Vor einem Wechsel dort die Publikation und auf Vercel den Storefront-Zugang gemeinsam umstellen und die Collections erneut prüfen.
- Bestände und Reservierungen sind ein eigener Test. Die Kasse erzwingt sie derzeit nicht. Der Bestellabgleich verarbeitet bis zu 100 Positionen je Bestellung und Erstattung und bricht bei größeren Bestellungen mit einem Fehler ab.
- Die Dateien in `apps/shopify/public/catalog` sind eigene Renderings. `scripts/render.py` erzeugt sie mit Mitsuba 3.9 und NumPy aus den eigenen Modellen erneut. Es werden nur fehlende Dateien gerendert. Die Hyper-Demo diente als Designreferenz. Die Lizenzen von mstack und Vercel Shop liegen im Repository.

## Betrieb und Tests

Siehe [Betrieb und Abnahme](docs/BETRIEB.md). [Der ursprüngliche Fahrplan](docs/PLAN.md) hält auch die späteren Experimente fest.

## Lizenz

Der eigene Code, die Beispieldaten und die 114 mit [Mitsuba](scripts/render.py) erzeugten Katalogbilder stehen unter der [MIT-Lizenz](LICENSE). Für den übernommenen Code gelten zusätzlich die MIT-Hinweise für [Vercel Shop](apps/shopify/LICENSE-VERCEL-SHOP) und [shadcn/ui](LICENSE-SHADCN). Der Shop enthält keine Bilder oder Theme-Dateien aus Hyper.
