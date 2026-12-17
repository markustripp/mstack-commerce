# Commerce betreiben

## Installation

Die öffentliche Website liegt im Vercel-Projekt `commerce-shopify` unter `apps/shopify`. Sie benötigt `STOREFRONT_KEY`, `PIM_SECRET` und `CMS_SECRET`. Für die lokale Entwicklung diese Werte für den Prozess bereitstellen und in der App `pnpm install --frozen-lockfile` und `pnpm dev` ausführen. Die App verwendet die veröffentlichten Demo-Daten.

Der Uncloud-Kontext heißt `commerce`. Auf der ARM64-VM laufen sechs Dienste mit eigenen Volumes. Die Versionen stehen in [compose.yaml](../compose.yaml). Auth und Hub verwenden lokal gebaute Images aus den Stammprojekten. Das CMS-Image ist auf einen Commit festgelegt. Die Dienste greifen auf kein Volume des Entwicklungsservers zu.

Die Zugangsdaten gehören ausschließlich in die Laufzeitumgebung. Die Variablennamen für Uncloud stehen in der Compose-Datei. Der Store-Client erhält niemals den Admin-Schlüssel. Die Shopify-App-Konfiguration liegt in [shopify.app.toml](../shopify/shopify.app.toml).

## Berechtigungen

Wer eine interne App im Hub erstellt, erhält für diese App die Rolle `admin`. Der Hub prüft dafür die Kombination aus Aussteller und Benutzer-ID. Für die vorbelegten Demo-Dienste gilt weiter das Paket `commerce-admin`. Headcode prüft zusätzlich seine eigene Mitgliederliste.

- **Privat starten.** Ein Hub-Admin prüft den MCP-Endpunkt und wählt **Activate privately**. Die App bleibt privat. **Publish Org-Wide** veröffentlicht sie im Katalog.
- **Übergeben.** In den App-Details **Transfer ownership** wählen. ID und Aussteller stehen im Kontomenü des neuen Owners. Die bisherigen Rechte aus Teams oder direkten Freigaben bleiben erhalten.
- **Sperren.** Unter **Approvals & Access** die Person auswählen und **Suspend** verwenden. Der Hub sperrt den Zugriff sofort und liefert für neue Tokens keine App-Rollen mehr. Bereits ausgestellte App-Tokens können bis zum Ablauf gültig bleiben. Bei einem Austritt auch den Anmeldedienst sowie getrennte Zugänge in Headcode und bei externen Anbietern berücksichtigen.
- **Entfernen.** Alle Apps einschließlich Entwürfen und archivierten Einträgen übergeben. Danach kann der Hub-Admin die Mitgliedschaft mit `member_revoke` entfernen.

Bei einer Übergabe oder Rollenänderung im jeweiligen Dienst neu anmelden. Der isolierte Test prüft die Übergabe, die Sperre und die Rechte im signierten PIM-Token mit zwei fiktiven Konten.

## Änderungen

1. In der betroffenen Rust-App `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` und `cargo test` ausführen. Die PIM-Oberfläche zusätzlich in `apps/pim/web` mit `npm ci`, `npm run lint` und `npm run build` prüfen. Den Shop mit `pnpm lint`, `pnpm typecheck` und `pnpm build` prüfen.
2. Bei einer Backend-Änderung den einzelnen Dienst als neues ARM64-Image bauen, auf den Commerce-Host übertragen und die Version im Compose-File setzen. Vor dem Austausch einen Snapshot anlegen. Den betroffenen Dienst mit `uc -c commerce stop commerce-pim` anhalten und mit `uc -c commerce deploy --no-build -y commerce-pim` aktualisieren. Den Namen für andere Dienste anpassen. Pro lokaler Datenbank darf nur eine Instanz schreiben.
3. Vom Repository aus `node scripts/smoke.mjs` ausführen. Mit gesetztem `STOREFRONT_KEY` werden alle 21 Collections gegen die Ausgangsdaten geprüft. Mit beiden Hook-Schlüsseln werden auch gültige und manipulierte Anfragen getestet. Das leert die Demo-Caches.
4. Auf dem Host prüft `sh scripts/isolated/run.sh` den Zugriff mit einer eigenen Wegwerfdatenbank. Der Container hat nur Loopback. Er verwendet die laufenden Binärversionen und die öffentlichen Beispieldaten. Es werden keine echten Anmeldelinks verschickt.

## Tool-Auswahl in Claude Code prüfen

PIM, Inventory und Order mit Leserechten verbinden. In einer neuen Sitzung ohne Tool-Namen fragen.

> Ermittle die SKU des schwarzen Stuhls Lina. Wie viele Stück sind in Salzburg und Wien verfügbar? Wie viele wurden gestern nach Wiener Zeit bestellt und wie viele erstattet? Bitte nur lesen.

Erwartet werden `pim_catalog`, `inventory_stock` und `order_report`. Die SKU muss in allen Ergebnissen übereinstimmen. Fehlen Bestelldaten, soll Claude die Lücke benennen. Es darf keine Reservierung, Freigabe oder Synchronisation auslösen.

Der isolierte Test prüft `server/discover`, `tools/list`, Lesezugriffe und Rollen mit MCP `2026-07-28`. Die Auswahl der Tools durch das Modell wird separat geprüft.

## Ersteinrichtung

`python3 scripts/catalog.py` erzeugt aus der CSV die Produkt-, Preis-, Menü- und Bestandsdaten. `python3 scripts/seed.py` erzeugt den Hub-Katalog, die Rollenpakete und die Headcode-Startseite. `sh scripts/bootstrap.sh` initialisiert Hub und CMS auf dem Host bei gestoppten Diensten. Das Schema und die Startseite müssen zur Storefront passen.

Vor dem ersten PIM-Import die Bilder veröffentlichen, die ID-Definition in Shopify anlegen und die Zielpublikation prüfen. `commerce-pim launch-catalog` im einmaligen Container mit dem PIM-Volume ausführen. Beim nächsten Start verarbeitet der Worker die Freigaben. Spätere Änderungen über MCP ausführen. Das Kontrollprodukt ist separat und hat kein PIM-Tag.

## Sicherung

Alle sechs Datenbanken erstellen lokal alle sechs Stunden einen Snapshot mit 48 Ständen. Für die Wiederherstellung den betroffenen Dienst stoppen, das bisherige Volume aufbewahren und die ausgewählte Datenbankdatei in ein leeres Volume kopieren. Der Dateiname lautet `auth.db`, `hub.db`, `headcode.db` oder für die drei Fachanwendungen `app.db`. Eigentümer und Berechtigungen des Dienstes übernehmen. Keine Transaktionsdateien des alten Standes mitkopieren. Den Dienst zuerst isoliert starten, die Datensätze prüfen und dann das Volume umstellen.

Die lokalen Kopien gehen bei einem vollständigen Serververlust mit verloren. Fotos des Demo-Sortiments liegen im Repository. Später ins CMS hochgeladene Medien benötigen eine separate Dateisicherung. Das Verzeichnis `/data/media` ist im Datenbank-Snapshot nicht enthalten.

## Abnahme am 15. Dezember 2026

- Alle 72 freigegebenen Produkte und 96 Varianten waren in der Storefront kaufbar. Die 21 Collections stimmten mit den PIM-Zuordnungen überein. Das externe Shopify-MCP fand Lina über das offizielle UCP-Beispielprofil.
- Bei wiederholter Freigabe blieben die Shopify-IDs, ein manuell geänderter Preis und ein zusätzliches Tag erhalten. Nach dem Zurückziehen war Lina bei der ersten Kontrolle nach sechs Sekunden verschwunden.
- Im isolierten Test waren Hub, PIM und Headcode für dieselbe Identität erreichbar. Ein Leser konnte nicht freigeben. Ohne Milieubild scheiterte auch der Admin. Eine eigene CMS-Einladung war erforderlich. Der Entwurf blieb bis zur Veröffentlichung getrennt.
- Die erste simulierte Hook-Zustellung antwortete mit HTTP 503. Die zweite gelang. Die Vercel-Route akzeptierte beide gültigen Signaturen und lehnte manipulierte Nachrichten ab.
- Bestellung #1001 wurde über die Admin API ohne Transaktion erzeugt. Bestellung #1002 kam aus dem Checkout. Bogus lehnte den ersten Versuch ab und bestätigte den zweiten. Ein vollständiger Abgleich aus einer leeren Datenbank ergab vier bestellte und zwei als bezahlt markierte Stück der SKU `COM0031-B`.
- Storno, Erstattung, doppelte Zustellung, Ablauf von Reservierungen und Konkurrenz um das letzte Stück sind automatisierte Tests. Die Anbindung einer echten Filialkasse bleibt offen.
- Der Neustart aller sechs Dienste und das Einlesen aller sechs Datenbankkopien wurden geprüft. Es gibt keine kostenpflichtige Zusatzsicherung.
