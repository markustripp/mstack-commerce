# Commerce betreiben

## Installation

Die öffentliche Website liegt im Vercel-Projekt `commerce-shopify` unter `apps/shopify`. Sie benötigt `STOREFRONT_KEY`, `PIM_SECRET` und `CMS_SECRET`. Für die lokale Entwicklung diese Werte für den Prozess bereitstellen und in der App `pnpm install --frozen-lockfile` und `pnpm dev` ausführen. Die App verwendet die veröffentlichten Demo-Daten.

Der Uncloud-Kontext heißt `commerce`. Auf der ARM64-VM laufen sechs Dienste mit eigenen Volumes. [compose.yaml](../compose.yaml) enthält die Startversionen. Die aktiven Images zeigt `uc -c commerce ps`. Die Images für Auth, Hub und CMS sind auf die jeweiligen Release-Commits der Stammprojekte festgelegt. Die Dienste greifen auf kein Volume des Entwicklungsservers zu.

Die Zugangsdaten gehören ausschließlich in die Laufzeitumgebung. Die Variablennamen für Uncloud stehen in der Compose-Datei. Der Store-Client erhält niemals den Admin-Schlüssel. Die Shopify-App-Konfiguration liegt in [shopify.app.toml](../shopify/shopify.app.toml).

## Berechtigungen

Wer eine interne App im Hub erstellt, erhält für diese App die Rolle `admin`. Der Hub prüft dafür die Kombination aus Aussteller und Benutzer-ID. Für die vorbelegten Demo-Dienste gilt weiter das Paket `commerce-admin`. Headcode prüft zusätzlich seine eigene Mitgliederliste.

- **Privat starten.** Ein Hub-Admin prüft den MCP-Endpunkt und wählt **Activate privately**. Die App bleibt privat. **Publish Org-Wide** veröffentlicht sie im Katalog.
- **Übergeben.** In den App-Details **Transfer ownership** wählen. ID und Aussteller stehen im Kontomenü des neuen Owners. Die bisherigen Rechte aus Teams oder direkten Freigaben bleiben erhalten.
- **Sperren.** Unter **Approvals & Access** die Person auswählen und **Suspend** verwenden. Der Hub sperrt den Zugriff sofort und liefert für neue Tokens keine App-Rollen mehr. Bereits ausgestellte App-Tokens können bis zum Ablauf gültig bleiben. Bei einem Austritt auch den Anmeldedienst sowie getrennte Zugänge in Headcode und bei externen Anbietern berücksichtigen.
- **Entfernen.** Alle Apps einschließlich Entwürfen und archivierten Einträgen übergeben. Danach kann der Hub-Admin die Mitgliedschaft mit `member_revoke` entfernen.

Bei einer Übergabe oder Rollenänderung im jeweiligen Dienst neu anmelden. Der isolierte Test prüft die Übergabe, die Sperre und die Rechte im signierten PIM-Token mit zwei fiktiven Konten.

## Von der Idee zur Freigabe

1. Im Hub einen privaten Entwurf mit Owner anlegen. Die erste UI kann lokal mit Beispieldaten entstehen.
2. Zur Einreichung einen Branch wie `app/assortment-analysis` anlegen. Die App liegt in `apps/assortment-analysis`. Im [Pull Request](../.github/pull_request_template.md) die benötigten Rechte und die Abnahme dokumentieren.
3. Bei lesenden Auswertungen prüfen Fachbereich und Technik das Ergebnis. Bei Schreibzugriffen oder eigenen Daten zusätzlich Rollen, Migration und Wiederherstellung prüfen. Bei externen Systemen oder personenbezogenen Daten IT und bei Bedarf Security und Datenschutz einbeziehen.
4. Nach Review und grünen Checks mergen. Bei neuen Diensten zuerst Volume, Domain, Routing, Auth-Registrierung und Hub-Eintrag vorbereiten. Nach erfolgreichem Deployment privat aktivieren. Eine Veröffentlichung für weitere Benutzer erfordert eine eigene Freigabe im Hub.

Das Deployment prüft den gemergten PR und die CI. Ein unabhängiges Vier-Augen-Review erfordert passende Branch-Regeln und eine zweite berechtigte Person. Die Hub-Oberfläche zeigt derzeit keinen Git-Status an.

## Lokal prüfen

- `scripts/check.sh pim` prüft eine App. Ohne Argument prüft das Skript alle Apps. Voraussetzungen sind Rust mit Clippy und rustfmt, Node 26 und pnpm 12.18.0. Der Prüfbuild der Storefront verwendet lokale Fixtures. Vercel baut mit den konfigurierten Live-Diensten.
- `scripts/changed.sh origin/main` zeigt die betroffenen Apps. Gemeinsame Änderungen prüfen alle Apps. `scripts/ci.sh` baut auf ARM64 alle Kandidaten und testet den Stack ohne Netzwerk mit Wegwerfdatenbanken. Für lokale Teilprüfungen einen Basis-Commit übergeben. Fehlende Vergleichsimages der drei Testdienste werden beim ersten Lauf gebaut.
- `scripts/security.sh` scannt Git-Historie und Lockfiles. `scripts/security.sh daily` prüft zusätzlich die mstack-Versionen, die drei referenzierten Images und frisch gebaute Dienste. Der Tageslauf meldet alle hohen und kritischen Befunde. Beim Image-Build blockieren hohe und kritische Befunde mit verfügbarer Korrektur. Dependabot schlägt wöchentlich Updates vor. Änderungen an kopierten Modulen müssen nach einem Diff übernommen werden.
- `scripts/isolated/run.sh` ohne Argumente verwendet auf dem Server die laufenden Binärversionen. Der Testcontainer hat nur Loopback. Er verwendet eigene Daten und versendet keine E-Mails.

## Deployment

Der Merge auf `main` erzeugt für geänderte Backends ein geprüftes ARM64-Image mit der vollständigen Commit-ID. GitHub Actions hält das Artefakt sieben Tage vor. Bei Ablauf den passenden erfolgreichen Release erneut ausführen. Die Storefront läuft separat über die Git-Integration von Vercel.

1. Einen sauberen aktuellen `main` verwenden. Der Operator benötigt GitHub CLI mit Leserechten, Docker, Uncloud mit dem Kontext `commerce`, Node 26, jq, tar und shasum. Die Compose-Variablen nur lokal bereitstellen. Für den Online-Snapshot benötigt `MSTACK_ADMIN_TOKEN` ein kurzlebiges Admin-Token für genau den betroffenen MCP-Dienst. Alternativ auf einer einzelnen VM `COMMERCE_SSH` und bei Bedarf `COMMERCE_SSH_KEY` setzen. Ohne Token stoppt der Operator damit den Dienst für eine vollständige Volume-Sicherung inklusive WAL und Medien. Das Skript vergleicht das Archiv unter `/var/backups/commerce` mit dem gestoppten Volume. Die Archive enthalten sensible Daten und müssen auf dem Host geschützt und regelmäßig bereinigt werden.
2. `scripts/deploy.sh pim` aufrufen. Möglich sind auch `inventory` und `order`. Das Skript sucht den letzten relevanten Merge, prüft PR und Release sowie Image-ID, Revision und Architektur. Ein fehlgeschlagener Rollout lässt sich damit auch nach einem späteren unabhängigen Merge wiederholen.
3. Vor der Bestätigung die Datenbankkompatibilität prüfen. Das Skript überträgt das Image, prüft die Sicherung und wechselt erst danach die Version. Uncloud beendet die bisherige Instanz vor dem Start der neuen. Die Unterbrechung dauert bis zum erfolgreichen Start. Pro Volume darf nur eine Instanz schreiben.
4. Health, MCP-Schutz und öffentliche Demo-Funktionen werden ohne Hook-Schlüssel geprüft. Das Protokoll liegt auf dem jeweiligen Volume unter `/data/releases.log`. Mit gesetzten Hook-Schlüsseln kann ein manueller Lauf von `node scripts/smoke.mjs` die Demo-Caches leeren.

Bei kompatiblem Datenstand und laufendem Dienst wechselt `scripts/deploy.sh pim --rollback` auf das vorherige Image. Das alte Image auf dem Host behalten. Wenn der Container nicht startet, den Dienst manuell mit dem vorherigen Image aus der Operator-Ausgabe wiederherstellen. Bei inkompatiblen Migrationen Schreibzugriffe stoppen und den Datenstand vor einer Wiederherstellung prüfen. Ein automatisches Zurückspielen würde neuere Daten gefährden.

Für eine eigene VM gelten dieselben Anforderungen an Uncloud, DNS, TLS und persistente Volumes. Die aktuellen Releases sind für Linux ARM64 gebaut. Eine x86-64-VM benötigt passende Images für alle sechs Dienste. Vor einem Umzug insbesondere das CMS-Image prüfen.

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
