# Commerce betreiben

## Installation

Die Storefront liegt im Vercel-Projekt `commerce-shopify` unter `apps/shopify`. Next.js lädt den Katalog schon beim Build.

| Umgebung | Benötigte Variablen |
| --- | --- |
| Preview und lokale Entwicklung | `STOREFRONT_KEY` für den [öffentlichen Shopify-Katalogzugriff](https://shopify.dev/docs/api/storefront/latest) |
| Production | Zusätzlich `PIM_SECRET` und `CMS_SECRET` für signierte Cache-Aktualisierungen |

Lokal `STOREFRONT_KEY` für den Prozess setzen und in der App `pnpm install --frozen-lockfile` und `pnpm dev` ausführen. Die App verwendet die veröffentlichten Demo-Daten. Ohne die Signaturschlüssel bleiben die Webhooks gesperrt.

Der Uncloud-Kontext `commerce` läuft auf einer eigenen ARM64-VM. PostgreSQL 19 ist nur im internen Docker-Netz erreichbar. Die Daten des Entwicklungsservers bleiben getrennt.

| Datenbank | Schema | Dienst |
| --- | --- | --- |
| `auth` | `public` | Better Auth |
| `hub` | `public` | Hub |
| `apps` | `app_cms`, `app_pim`, `app_inventory`, `app_order` | Je ein Schema für Headcode, PIM, Inventory und Order |

Pro Dienst legt `mstack/infra/postgres/provision.sh` zwei Rollen an. `migrate_<dienst>` führt Schemaänderungen aus. `runtime_<dienst>` liest und schreibt nur im eigenen Schema. Der `search_path` ist Teil der Rollenkonfiguration. Die [Compose-Datei](../compose.yaml) übergibt jeder App nur ihre eigene Laufzeit-URL als `DATABASE_URL`. Nur Headcode benötigt ein dauerhaftes Volume für Medien.

Die Zugangsdaten gehören ausschließlich in die Laufzeitumgebung. Die Variablennamen für Uncloud stehen in der Compose-Datei. Der Store-Client erhält niemals den Admin-Schlüssel. Die Shopify-App-Konfiguration liegt in [shopify.app.toml](../shopify/shopify.app.toml).

## Berechtigungen

Für die optionale Microsoft-Anmeldung eine eigene Web-App in Entra für genau einen Mandanten registrieren. Die Rücksprungadresse ist `https://commerce-auth.headcodecms.com/api/auth/callback/microsoft`. Bei jedem Deployment von `commerce-auth` die drei Werte `MICROSOFT_TENANT_ID` (Verzeichnis-GUID), `MICROSOFT_CLIENT_ID` und `MICROSOFT_CLIENT_SECRET` aus dem Secret-Store übergeben. Ohne diese Angaben bleibt nur der Magic Link. Nach dem Deployment die Anmeldearten unter `/health` prüfen. Eine neue Kombination aus Aussteller und Benutzer-ID (`iss`, `sub`) benötigt eine eigene Hub-Freigabe.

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
4. Nach Review und grünen Checks mergen. Bei neuen Diensten zuerst Schema und Rollen in `apps`, bei Bedarf Medien-Volume, Domain, Routing, Auth-Registrierung und Hub-Eintrag vorbereiten. Nach erfolgreichem Deployment privat aktivieren. Eine Veröffentlichung für weitere Benutzer erfordert eine eigene Freigabe im Hub.

Das Deployment prüft den gemergten PR und die CI. Ein unabhängiges Vier-Augen-Review erfordert passende Branch-Regeln und eine zweite berechtigte Person. Die Hub-Oberfläche zeigt derzeit keinen Git-Status an.

## Lokal prüfen

- `scripts/check.sh pim` prüft eine App. Ohne Argument prüft das Skript alle Apps. Benötigt werden Rust mit Clippy und rustfmt, Node 26 ab 26.15.1 und pnpm 12.18.0. Für Rust-Tests `TEST_DATABASE_URL` explizit auf eine leere PostgreSQL-19-Testdatenbank mit Recht zum Anlegen von Schemas setzen. Jeder Test legt ein eigenes Schema an. Die Storefront verwendet lokale Testdaten.
- `scripts/changed.sh origin/main` zeigt die betroffenen Apps. `scripts/ci.sh` baut und prüft auf ARM64 alle Apps, mit Basis-Commit nur die betroffenen. Ohne `TEST_DATABASE_URL` startet es lokal einen temporären PostgreSQL-Container. GitHub Actions stellt PostgreSQL 19 als Dienst bereit.
- Die GHCR-Images für Auth, Hub und CMS stehen mit vollständiger Commit-ID oder SHA-256-Digest in [scripts/images.env](../scripts/images.env). Die drei Pakete müssen dem Repository Lesezugriff für GitHub Actions gewähren. CI lädt sie mit `packages: read`. Lokal die Images vorher mit Docker laden oder `AUTH_IMAGE`, `HUB_IMAGE` und `CMS_IMAGE` auf lokale Images setzen.
- PIM, Inventory und Order laufen als nicht privilegierter Benutzer in einem per Digest fixierten Distroless-Image auf Debian 13. Im Container gibt es keine Shell. Für die Diagnose `docker logs`, `docker inspect` und `/health` verwenden.
- `scripts/security.sh` scannt Git-Historie und Lockfiles. `scripts/security.sh daily` prüft zusätzlich Versionen und Quelltext der kopierten mstack-Module, die referenzierten Images (`auth`, `hub`, `cms`, `postgres`) und frisch gebaute Dienste. Der Tageslauf schlägt bei kritischen und bei behebbaren hohen Befunden fehl. Hohe Befunde ohne Fix bleiben als Warnung sichtbar. Die Zusammenfassung trennt Meldungen mit und ohne bekannte Fix-Version. Ein Fix für eine eingebettete Bibliothek bedeutet noch kein verfügbares Container-Update. Beim Image-Build und Deployment blockieren alle kritischen sowie behebbare hohe Befunde. Dependabot prüft Docker-Images täglich und andere Abhängigkeiten wöchentlich. Änderungen an kopierten Modulen müssen nach einem Diff übernommen werden.
- Nach jedem Auth-Update den freigegebenen Digest aus `scripts/images.env` auch für die [Laufzeitprüfung](https://github.com/markustripp/mstack/tree/main/infra/security) auf dem Host hinterlegen. `systemctl status mstack-auth-check@commerce-auth.service` zeigt das Ergebnis.
- `scripts/isolated/run.sh` ohne Argumente verwendet auf dem Server die laufenden Container-Images und Binärversionen gegen einen isolierten Wegwerf-Container mit PostgreSQL 19 in einem internen Docker-Netz. Der Lauf nutzt dieselben Datenbank- und Schema-Grenzen wie die Demo, prüft Migrationen, Anmeldung und Rechte mit fiktiven Benutzern und versendet keine E-Mails. Lokal verwendet `scripts/isolated/run.sh --images TAG` die Images `commerce-<dienst>:TAG`. Für abweichende lokale Namen `PIM_IMAGE`, `INVENTORY_IMAGE` und `ORDER_IMAGE` setzen. CI und Release ignorieren lokale Image-Overrides.

## Deployment

Der Merge auf `main` erzeugt für geänderte Backends ein geprüftes ARM64-Image mit der vollständigen Commit-ID. GitHub Actions hält das Artefakt sieben Tage vor. Bei Ablauf den passenden erfolgreichen Release erneut ausführen. Die Storefront läuft separat über die Git-Integration von Vercel.

1. Mit aktuellem, sauberem `main` arbeiten. Lokal GitHub CLI mit Leserechten, Docker Compose, Uncloud mit dem Kontext `commerce`, Node 26 ab 26.15.1, jq, tar und shasum bereitstellen. Die Compose-Variablen, `COMMERCE_SSH`, bei Bedarf `COMMERCE_SSH_KEY` und den absoluten Host-Pfad `COMMERCE_BACKUP_SCRIPT` setzen. Die Migrationszugänge bleiben auf dem Server.
2. `scripts/deploy.sh pim` aufrufen. Möglich sind auch `inventory` und `order`. Das Skript sucht den letzten relevanten Merge, prüft PR und Release sowie Image-ID, Revision und Architektur. Ein fehlgeschlagener Rollout lässt sich damit auch nach einem späteren unabhängigen Merge wiederholen.
3. Vor der Bestätigung die Datenbankkompatibilität prüfen. Das Skript überträgt das Image, startet auf dem Host die zentrale PostgreSQL-Sicherung über `mstack/infra/postgres/backup.sh`, prüft die Prüfsummen und führt `<service> --migrate` im einmaligen Container im Docker-Netz des Dienstes aus und wechselt erst danach die Version. Uncloud beendet die bisherige Instanz vor dem Start der neuen. Die Unterbrechung dauert bis zum erfolgreichen Start.
4. Health, MCP-Schutz und öffentliche Demo-Funktionen werden ohne Hook-Schlüssel geprüft. Rollback-Verweis und Release-Protokoll liegen auf dem Host unter `/var/lib/commerce/releases/` (nicht in den flüchtigen App-Containern). Mit gesetzten Hook-Schlüsseln kann ein manueller Lauf von `node scripts/smoke.mjs` die Demo-Caches leeren.

Das bisherige Image muss mindestens `db-postgres` 0.2.0 enthalten, um mit einer neueren Schemaversion zu starten. Nur geprüfte, abwärtskompatible Migrationen erhalten in der ersten SQL-Zeile den Kommentar `-- backward-compatible`. Vor dem Rollout das bisherige Image mit dem neuen Schema in einer isolierten Datenbank testen. Eine spätere Migration entfernt überholte Spalten erst nach Ablauf der Rückwechselfrist.

Bei kompatiblem Datenstand und laufendem Dienst wechselt `scripts/deploy.sh pim --rollback` auf das vorherige Image aus `/var/lib/commerce/releases/`, erstellt zuvor eine zentrale PostgreSQL-Sicherung und führt keine Migration aus. Das alte Image auf dem Host behalten. Wenn der Container nicht startet, den Dienst manuell mit dem vorherigen Image aus der Operator-Ausgabe wiederherstellen. Bei inkompatiblen Migrationen Schreibzugriffe stoppen und den Datenstand vor einer Wiederherstellung prüfen. Ein automatisches Zurückspielen würde neuere Daten gefährden.

Für eine eigene VM gelten dieselben Anforderungen an Uncloud, DNS, TLS, PostgreSQL 19 und das CMS-Medien-Volume. Die aktuellen Releases sind für Linux ARM64 gebaut. Eine x86-64-VM benötigt passende Images für alle sechs Dienste und PostgreSQL 19. Vor einem Umzug insbesondere das CMS-Image prüfen.

## Tool-Auswahl in Claude Code prüfen

PIM, Inventory und Order mit Leserechten verbinden. In einer neuen Sitzung ohne Tool-Namen fragen.

> Ermittle die SKU des schwarzen Stuhls Lina. Wie viele Stück sind in Salzburg und Wien verfügbar? Wie viele wurden gestern nach Wiener Zeit bestellt und wie viele erstattet? Bitte nur lesen.

Erwartet werden `pim_catalog`, `inventory_stock` und `order_report`. Die SKU muss in allen Ergebnissen übereinstimmen. Fehlen Bestelldaten, soll Claude die Lücke benennen. Es darf keine Reservierung, Freigabe oder Synchronisation auslösen.

Der isolierte Test prüft `server/discover`, `tools/list`, Lesezugriffe und Rollen mit MCP `2026-07-28`. Die Auswahl der Tools durch das Modell wird separat geprüft.

## Ersteinrichtung

1. Auf dem Host im internen Netz `mstack/infra/postgres/provision.sh auth hub cms pim inventory order` ausführen. Standardwerte sind `MSTACK_NETWORK=uncloud` und `MSTACK_PG_DIR=/etc/mstack-postgres`. Dort liegen die geschützten `migrate_<dienst>.env` und `runtime_<dienst>.env`.
2. Die geprüften Images auf den Host laden. Bei Bedarf `docker login ghcr.io` mit Leserechten verwenden. `PIM_VERSION`, `INVENTORY_VERSION` und `ORDER_VERSION` auf die vollständigen Release-Commit-IDs setzen. Für direkte Compose-Aufrufe auch die drei Image-Referenzen aus `scripts/images.env` bereitstellen. `uc -c commerce ps` zeigt die aktiven Versionen.
3. Bei gestoppten Diensten einmal `scripts/bootstrap.sh` auf dem Host ausführen. Es migriert alle sechs Dienste, legt `commerce_cms_pg_data` an und lädt Hub-Katalog, CMS-Schema und Startseite mit den Laufzeitrollen. Die Startdaten liegen in `data/`. `python3 scripts/catalog.py` und `python3 scripts/seed.py` erzeugen sie bei Bedarf neu.
4. Nach den Migrationen den Befehl aus Schritt 1 wiederholen. Er entzieht den Laufzeitrollen Schreibrechte auf die Migrationshistorie sowie Änderungs- und Löschrechte auf das Audit-Log. Für den Start in Uncloud die Werte von `DATABASE_URL` aus den zugehörigen Laufzeitdateien als `AUTH_DATABASE_URL`, `HUB_DATABASE_URL`, `CMS_DATABASE_URL`, `PIM_DATABASE_URL`, `INVENTORY_DATABASE_URL` und `ORDER_DATABASE_URL` bereitstellen. Die ersten Admin-Einladungen aus `/data/bootstrap-invite.txt` im jeweiligen Hub- und CMS-Container vertraulich einlösen. Im Hub ist die Datei nach einem Containertausch weg. Bei Bedarf im Hub-Container mit `mstack-hub invite create admin` eine neue Einladung erzeugen.

Vor dem ersten PIM-Import die Bilder veröffentlichen, die ID-Definition in Shopify anlegen und die Zielpublikation prüfen. `commerce-pim launch-catalog` mit der PIM-Laufzeitrolle ausführen. Beim nächsten Start verarbeitet der Worker die Freigaben. Spätere Änderungen über MCP ausführen. Das Kontrollprodukt ist separat und hat kein PIM-Tag.

## Sicherung und Wiederherstellung

`mstack/infra/postgres/backup.sh` sichert Rollen, die drei Datenbanken `auth`, `hub` und `apps` und die CMS-Medien aus `commerce_cms_pg_data/media`. Der Operator prüft vor einem Versionswechsel die Prüfsummen. Sicherungen liegen standardmäßig in `/var/backups/mstack-postgres`. Auf dem Demo-Server ist eine lokale Sicherung alle sechs Stunden vorgesehen. Bei Verlust der VM gehen lokale Kopien verloren. `mstack/infra/postgres/check-restore.sh <Backup-Verzeichnis>` prüft die Archive und stellt die Datenbanken in einem temporären Container ohne Netzwerkzugriff wieder her.

Zuerst die Prüfsummen kontrollieren. Die Sicherung in einer separaten PostgreSQL-Instanz mit passenden Rollen wiederherstellen und prüfen. Für eine einzelne App nur ihr Schema aus `apps.dump` mit `pg_restore --schema=app_pim` oder dem entsprechenden Schemanamen einlesen. Vor der Übernahme die Schreibzugriffe des betroffenen Dienstes stoppen, den aktuellen Stand sichern und Migrationen sowie Berechtigungen prüfen. Beim CMS die Medien des gleichen Sicherungsstands ergänzen. Nach dem Start Health, Anmeldung und Fachfunktion prüfen.

## Abnahme am 15. Dezember 2026 vor der PostgreSQL-Umstellung

- Alle 72 freigegebenen Produkte und 96 Varianten waren in der Storefront kaufbar. Die 21 Collections stimmten mit den PIM-Zuordnungen überein. Das externe Shopify-MCP fand Lina über das offizielle UCP-Beispielprofil.
- Bei wiederholter Freigabe blieben die Shopify-IDs, ein manuell geänderter Preis und ein zusätzliches Tag erhalten. Nach dem Zurückziehen war Lina bei der ersten Kontrolle nach sechs Sekunden verschwunden.
- Im isolierten Test waren Hub, PIM und Headcode für dieselbe Identität erreichbar. Ein Leser konnte nicht freigeben. Ohne Milieubild scheiterte auch der Admin. Eine eigene CMS-Einladung war erforderlich. Der Entwurf blieb bis zur Veröffentlichung getrennt.
- Die erste simulierte Hook-Zustellung antwortete mit HTTP 503. Die zweite gelang. Die Vercel-Route akzeptierte beide gültigen Signaturen und lehnte manipulierte Nachrichten ab.
- Bestellung #1001 wurde über die Admin API ohne Transaktion erzeugt. Bestellung #1002 kam aus dem Checkout. Bogus lehnte den ersten Versuch ab und bestätigte den zweiten. Ein vollständiger Abgleich aus einer leeren Datenbank ergab vier bestellte und zwei als bezahlt markierte Stück der SKU `COM0031-B`.
- Storno, Erstattung, doppelte Zustellung, Ablauf von Reservierungen und Konkurrenz um das letzte Stück sind automatisierte Tests. Die Anbindung einer echten Filialkasse bleibt offen.
- Der Neustart aller sechs Dienste und das Einlesen aller sechs Datenbankkopien wurden geprüft. Es gibt keine kostenpflichtige Zusatzsicherung.
