# mstack-commerce

> Historischer Plan vom 15. Dezember 2026. Für PostgreSQL 19, Tests, Sicherung und Deployment gilt [Betrieb und Abnahme](BETRIEB.md).

Fahrplan für die eigenständige Commerce-Demo · 15. Dezember 2026

**Ziel.** Mit [72 fiktiven Produkten](../data/catalog.csv) testen wir Navigation, Filter, Berechtigungen und Bestellungen. Ein einzelner Artikel dient als erster technischer Test. Das Sortiment ist ein Vorschlag. Die Bildkennungen beschreiben den Bedarf, die Bilder stehen noch aus.

## 1. Die Demo

> Kann der Esszimmerstuhl Lina in Eiche natur und Schwarz heute online gehen? Prüfe die Bilder, die Kategorie und die Freigabe. Bereite die Startseite vor und zeige mir die Vorschau.

1. Der Agent liest das Produkt im PIM. Das Milieubild fehlt. Die Prüfung nennt den Grund und sperrt die Veröffentlichung.
2. Die Redaktion ergänzt das Bild über MCP. Der Agent bereitet in Headcode einen Entwurf vor. Ein Benutzer mit Leserechten darf prüfen, aber nicht freigeben.
3. Eine berechtigte Person gibt den Artikel frei. Das PIM überträgt die freigegebene Version. Sobald Preis, Varianten und Bilder in Shopify stimmen, veröffentlichen wir den Artikel im Headless-Kanal.
4. Die Redaktion veröffentlicht die vorbereitete Startseite. Ein Klick auf das Produkt führt bis zum Shopify-Testcheckout.
5. Nach der Bestellung beantwortet der Agent die Frage „Welche Variante wurde heute wie oft bestellt?“ und nennt den Datenstand.

**Warum mstack-hub?** Im Hub findet das Team die Dienste, beantragt Zugriff und verbindet seinen Agenten. Für die Demo muss derselbe angemeldete Benutzer tatsächlich PIM und Headcode aufrufen können. Wir zeigen auch einen abgelehnten Schreibversuch. Der Hub erteilt keine Shopify-Rechte und ersetzt die Mitgliedschaft in Headcode nicht.

## 2. Stand und technische Basis

| Bereich | Geprüfter Stand und Konsequenz |
| --- | --- |
| Shopify | [mstack-commerce](https://admin.shopify.com/store/mstack-commerce) ist im Partnerkonto Tripp Agency als Dev Store eingerichtet. Österreich, Basic-Testplan, ohne Beispieldaten. Die CLI bestätigt den Typ `dev`, der Shop ist passwortgeschützt. Der erste Produktsync steht aus. |
| mstack | Rust, rmcp, eingebettetes Turso, Auth, Rollen, Ereignisse und lokale Sicherungen sind vorhanden. Jede App besitzt ihre eigene Datenbank. Alle drei lokalen Repositories enthalten noch nicht eingecheckte Änderungen. Vor dem Kopieren der Vorlage den Stand abgleichen. |
| mstack-hub | Katalog, Anträge, Rollenpakete und `external-mcp` sind vorhanden. Die automatische Auth-Registrierung gilt für interne MCP-Dienste. Der Assistent zur App-Erstellung erzeugt einen Startprompt. Ein gemeinsames Gateway ist ein späteres Experiment. |
| Headcode | Eigene Instanz für den Shop. Der CMS-Dienst sendet signierte Cache-Updates und wiederholt fehlgeschlagene Zustellungen. Der frühere Ausfalltest mit HTTP 503 gelang über `localhost`. Das Verhalten bei expliziter Bindung an `127.0.0.1` ist noch zu klären. |
| Betrieb | Beim letzten Test liefen fünf Dienste auf `mstack-1` unter Uncloud. 41 Smoke-Tests und die Wiederherstellung der fünf Datenbanken waren erfolgreich. Lokale Sicherungen alle sechs Stunden, 48 Stände. Bei Serververlust gehen diese Kopien ebenfalls verloren. |

**Namen.** Der interne Bezeichner lautet `commerce`. Das geplante Repository und der eigene Hetzner-Server heißen `mstack-commerce`. Die Apps haben eigene Abhängigkeiten und Lockfiles.

| Quelle | Dienst | Geplante Adresse |
| --- | --- | --- |
| `apps/shopify` | `commerce-shopify` auf Vercel | `commerce.headcodecms.com` |
| `apps/pim` | `commerce-pim` | `commerce-pim.headcodecms.com` |
| `apps/order` | `commerce-order` | `commerce-order.headcodecms.com` |
| `apps/inventory` | `commerce-inventory` | `commerce-inventory.headcodecms.com` |
| mstack-hub | `commerce-hub` | `commerce-hub.headcodecms.com` |
| mstack-auth | `commerce-auth` | `commerce-auth.headcodecms.com` |
| Headcode CMS | `commerce-cms` | `commerce-cms.headcodecms.com` |

**Betrieb.** Eigener Uncloud-Cluster, eigene Anmeldung, Hub-Instanz, CMS, Daten, Secrets und Sicherungen auf dem Commerce-Server. Hub, Auth und CMS als versionierte Images aus ihren Stammprojekten betreiben. Der Entwicklungsserver bleibt vorerst `mstack-1`. Vor einer Umbenennung in `mstack-dev` die bestehenden Deployments und SSH-Verweise prüfen. Kostenpflichtige Ressourcen brauchen eine eigene Freigabe.

**Abnahme.** In einer isolierten Testumgebung alle Verbindungen zum Entwicklungsserver ausschließen. Anmeldung, Katalog, PIM, Veröffentlichung, Shop und Auswertung müssen trotzdem funktionieren. Den Entwicklungsserver dafür nicht abschalten.

## 3. Wer pflegt welche Daten?

| System | Verantwortlich für |
| --- | --- |
| PIM | Dauerhafte Produkt- und Varianten-IDs, SKU, Merkmale, Produkt- und Milieubild, Firmenhierarchie, Online-Kategorien und Online-Freigabe |
| Shopify | Verkaufbare Varianten, Preise, Warenkorb, Checkout, Bestellungen und Erstattungen. Für den ersten Test Preise in Shopify manuell setzen. |
| Inventory | Verfügbarkeit je Variante in Salzburg und Wien. Welches System Bestände und Reservierungen verbindlich führt, bleibt offen. |
| Headcode CMS | Texte, Kampagnen, Hero, Teaser, Landingpages, Entwürfe und Freigabe der Seiten. Produkte und Collections über stabile Referenzen einbinden. |
| Next.js | Navigation aus der veröffentlichten Online-Hierarchie. Produktlisten und Kaufdaten aus Shopify. Redaktionelle Inhalte aus Headcode. |
| Order Analytics | Auswertungen pro Bestellung und Position. Keine Kundennamen, Adressen oder vollständigen Webhook-Inhalte speichern. |

Die Storefront verwendet den Storefront-Zugang. Die Admin-Zugangsdaten liegen ausschließlich im zuständigen Backend. Ein Agent erhält nur die für seine Aufgabe freigegebenen Funktionen.

Ein Produkt kann im PIM freigegeben sein und trotzdem im Shop fehlen. Die Detailansicht zeigt deshalb getrennt, ob die Daten vollständig sind, ob der letzte Sync gelang, ob Shopify das Produkt im Headless-Kanal veröffentlicht hat und ob die gewählte Variante kaufbar ist.

## 4. Fahrplan mit Abnahmekriterien

| Schritt | Umsetzung | Fertig, wenn … |
| --- | --- | --- |
| 1. Testshop | Bestehenden Dev Store nutzen. EUR und Sprache prüfen, Headless-Kanal, Storefront-Zugang und App mit minimalen Admin-Rechten einrichten. Ein Kontrollprodukt anlegen. | Next.js liest das Produkt, legt die richtige Variante in den Warenkorb und erreicht den Testcheckout. Den Zugriff aus einem frischen Browser prüfen. |
| 2. PIM und Hub | Lina mit zwei Varianten, zwei Bildtypen, beiden Hierarchien und Online-Schalter anlegen. PIM und Shop-CMS über den Hub finden und mit dem Agenten verbinden. Das Kontrollprodukt bleibt getrennt. | Ein Leser kann prüfen. Eine berechtigte Person kann die vollständige Version freigeben. Ein fehlendes Bild blockiert die erste Freigabe. |
| 3. Shopify-Sync | Ein Produkt per Admin GraphQL anlegen und aktualisieren. Status im Headless-Kanal und Ergebnis über die Storefront API separat prüfen. | Auch nach einem Abbruch gibt es genau ein Produkt mit zwei Varianten. Preis und manuelle Tags bleiben erhalten. Bei `online=false` verschwindet es aus dem Zielkanal. |
| 4. Collections und Menü | Das gesamte Sortiment im PIM testen. Tags aller Ebenen ableiten, Artikel mehrfach zuordnen und Zweige verschieben. Eine Cache-Benachrichtigung unterbrechen. | Die Mengen pro Collection stimmen. Der Produktlink bleibt stabil. Ein verpasster Cache-Aufruf wird nachgeholt. Nur freigegebene Produkte mit beiden Bildtypen erscheinen im Shop. |
| 5. Shop und erste Bestellung | Headcode-Entwurf mit echter Produktreferenz, Vorschau, Veröffentlichung, Produktseite, Warenkorb und Testbestellung. Den Analytics-Empfänger vor der Bestellung anschließen. | Preis und Variante stimmen bis in den Checkout. Es fließt kein echtes Geld. Eine wiederholte Zustellung verdoppelt keine Position. |
| 6. Sortiment und Betrieb | Shop gestalten und PIM-Suche ergänzen. Danach Standortbestände, Stornos, Erstattungen und Abgleich testen. Auf der Demo-Infrastruktur neu starten und eine Sicherung zurückspielen. | Eine zweite Person kann die Demo mit Testdaten wiederholen und einen fehlgeschlagenen Sync ohne Datenbankeingriff beheben. |

## 5. Die wichtigsten Experimente

### Produktabgleich

Eine stabile PIM-ID dient als [Custom ID](https://shopify.dev/docs/apps/build/metafields/working-with-custom-ids). Die Zuordnung zu den Shopify-IDs für Produkt und Varianten speichern wir im PIM. Ein umbenannter Artikel bleibt derselbe Artikel.

Der Agent kombiniert PIM und Headcode. Den Shopify-Abgleich führt der PIM-Dienst als eigenen Auftrag aus, auch nach einem Neustart oder wenn der Chat geschlossen ist. Bei unklarer Antwort zuerst den Zielzustand lesen. Eine ältere Wiederholung darf eine neuere Freigabe nicht überschreiben.

Bei [`productSet`](https://shopify.dev/docs/api/admin-graphql/latest/mutations/productSet) können fehlende Einträge in übermittelten Listen entfernt werden. Nur eigene Felder übertragen. Zweimal dieselbe Version senden und einen Abbruch nach erfolgreichem Schreiben simulieren. Bei einer Änderung der Varianten die vollständige gewünschte Liste abgleichen. [Produktstatus und Veröffentlichung im Kanal](https://shopify.dev/docs/api/admin-graphql/latest/mutations/publishablePublish) separat prüfen.

### Firmenhierarchie, Online-Kategorien und Collections

Das PIM speichert die Zuordnung zu den ausgewählten Online-Kategorien. Für Shopify berechnet es alle Tags entlang der zugehörigen Pfade bis zur Wurzel. Die interne Warengruppe bleibt davon unabhängig.

| Online-Knoten für Sofa Liv | Shopify-Tag | Produkte im Beispiel bei vollständiger Freigabe |
| --- | --- | ---: |
| Root | `pimcat000` | 72 |
| Möbel | `pimcat100` | 60 |
| Wohnzimmer unter Möbel | `pimcat110` | 21 |
| Sofas | `pimcat111` | 6 |

Jede [automatische Collection](https://help.shopify.com/en/manual/products/collections/conditions) braucht nur die Bedingung für ihren eigenen Tag. Die IDs sind dauerhaft und enthalten keine Pfadlogik. Merkmale wie Material stehen in Metafeldern.

- **Umbenennen.** „Sofas“ wird „Couches“. Der Tag und der Link bleiben erhalten.
- **Mehrfachzuordnung.** Sideboard Sven steht im Esszimmer und im Wohnzimmer. Beide Pfade zusammen ergeben sechs unterschiedliche Tags. Entfällt das Wohnzimmer, bleiben Root, Möbel und der Esszimmerpfad erhalten.
- **Verschieben.** Bei einem neuen Elternknoten alle betroffenen Produkte im Teilbaum neu berechnen. Nur eigene Tags ergänzen oder entfernen. Ein komplettes [Überschreiben der Tag-Liste](https://shopify.dev/docs/api/admin-graphql/latest/input-objects/ProductSetInput) könnte manuelle Tags löschen.

### Navigation

**Variante A ist gesetzt.** Next.js liest den veröffentlichten Menübaum direkt aus dem PIM. Ein neuer Menüpunkt erscheint erst, wenn die referenzierte Collection oder Headcode-Seite erreichbar ist.

1. Die Menükomponente nutzt `use cache` und `cacheTag('commerce-navigation')`. Als Startwert schlage ich fünf Minuten für [`cacheLife`](https://nextjs.org/docs/app/api-reference/functions/cacheLife) vor. Der nächste Abruf nach Ablauf löst die Aktualisierung im Hintergrund aus.
2. Sobald die neue Hierarchie veröffentlicht ist, sendet das PIM einen signierten Hook. Die Route ruft [`revalidateTag`](https://nextjs.org/docs/app/api-reference/functions/revalidateTag) für die Navigation mit `{ expire: 0 }` auf. Der nächste Serverabruf lädt den neuen Stand.
3. Fehlgeschlagene Hooks werden erneut zugestellt. Produktdaten aus Shopify und Inhalte aus Headcode haben eigene Cache-Tags.

Beim Test die Zeit von der Freigabe bis zur sichtbaren Änderung messen. Auch einen verlorenen Hook und einen kalten Cache bei ausgefallenem PIM prüfen. Ein gespiegeltes Shopify-Menü kommt erst infrage, wenn ein weiterer Kanal es benötigt.

### Externe MCP-Dienste

| Zugang | Aufgabe in der Demo |
| --- | --- |
| [Shopify Dev MCP und AI Toolkit](https://shopify.dev/docs/api/ai-toolkit) | Dokumentation, API-Schemas, Validierung und Entwicklung mit der CLI |
| [Shopify MCP](https://shopify.dev/docs/api/shopify-mcp) | Bevorzugter künftiger Zugang. Am 15. Dezember bot `create_store` direkt auf `mcp.shopify.com` nur Name und Land an. Die CLI hat den Dev Store im Partnerkonto angelegt. Bestehende Shops über unterstützte Connectoren testen. |
| [Storefront Catalog MCP](https://shopify.dev/docs/agents/catalog/storefront-catalog) | Für genau unseren Shop über UCP nach Lina suchen und die sichtbaren Varianten mit dem PIM vergleichen. Dafür braucht der Agent ein Profil. |
| [Ask MCP](https://shopify.dev/docs/agents/ask) und [Shop MCP](https://shopify.dev/docs/agents/shop-mcp) | Später Versandfragen zum Shop und eine händlerübergreifende Produktsuche erproben. |

**Erster externer Test.** Sobald das erste Produkt sichtbar ist, den Katalog an der Shopify-Domain mit einem passenden UCP-Profil abfragen. Die Next.js-Domain auf Vercel stellt den Shopify-Endpunkt nicht automatisch bereit. Bei [Dev Stores](https://shopify.dev/docs/apps/build/stores/development-stores) bleibt der Passwortschutz bestehen. Ist der Katalogzugriff gesperrt, dokumentieren wir das und testen die externe Suche getrennt an einem verfügbaren Testkatalog. Der Shop funktioniert weiter über die Storefront API. Der [frühere Storefront-MCP-Endpunkt](https://shopify.dev/docs/apps/build/storefront-mcp) bietet die alten Katalog- und Warenkorbwerkzeuge nicht mehr.

Die gemeinsame Hub-Adresse für viele MCP-Dienste bleibt ein eigenes Experiment. Erst wenn die direkte Verbindung funktioniert, vergleichen wir sie mit Registry, Discovery und Gateway. Die zentrale Frage ist, ob der Agent mit einer Verbindung die richtige erlaubte Funktion findet und der Zieldienst unberechtigte Aufrufe weiterhin ablehnt.

## 6. Shop, Bestellungen und Bestand

**Shop.** Als Basis dient [vercel/shop](https://github.com/vercel/shop). Den bestehenden Dev Store `mstack-commerce.myshopify.com` manuell verbinden. Das aktuelle Projekt verbindet Next.js mit dem Hydrogen SDK und shadcn/ui. Den optionalen Eve-Agenten lassen wir zunächst deaktiviert.

**Design.** [Hyper](https://themes.shopify.com/themes/hyper/presets/hyper) dient als visuelle Referenz. [FoxEcom untersagt die Weiterverwendung der Demo-Inhalte in anderen Shops](https://hyper-theme-demo.myshopify.com/products/ray-sofa-basic). Eigene Umsetzung mit shadcn/ui und passenden Komponenten aus dem [Directory](https://ui.shadcn.com/docs/directory). Priorität haben mobile Navigation, Suche, Startseite, Collection mit Filtern, Produktgalerie mit Varianten und Warenkorb.

### Sortiment und Bildproduktion

Sechs Einrichtungsstile mit je zwölf Artikeln ergeben 72 Produkte. Davon haben 24 je zwei Ausführungen. Die [Sortimentsdatei](../data/catalog.csv) enthält damit 96 geplante Varianten. Die Kennungen P001 bis P072 und R01 bis R18 sind Platzhalter für die Bildproduktion.

| Motiv je Stil | Vier sichtbare Produkte |
| --- | --- |
| Wohnzimmer | Sofa, Sessel, Couchtisch, Stehleuchte |
| Esszimmer | Esstisch, Stuhl, Sideboard, Pendelleuchte |
| Schlafzimmer mit Arbeitsplatz | Bett, Nachttisch, Schreibtisch, Bürostuhl |

Als Muster zuerst das Esszimmer R07 mit Taro, Lina, Sven und Halo gestalten. Jeden Artikel einmal freigestellt und alle vier gemeinsam im Raum zeigen. Das PIM verknüpft dasselbe Milieubild mit allen vier Artikeln. Erst nach Prüfung von Formen, Proportionen und Materialien die Serie fortsetzen.

Für konsistente Ansichten eignen sich eigene 3D-Modelle und passende [CC0-Assets von Poly Haven](https://polyhaven.com/license). Die Bildrechte je Quelle für Demo, Artikel und Weitergabe im Repository dokumentieren. Eine Szene mit einem schwarzen Stuhl belegt nur diese Ausführung. Wenn jede Farbvariante eigene Bilder braucht, steigt der Aufwand über die 72 Produktbilder und 18 Raumszenen hinaus.

### Interne Anwendungen

**PIM-Oberfläche.** Schlanke interne Ansicht mit Vite und shadcn/ui im Rust-Dienst. Zwei Bäume, Suche nach SKU oder Name, Produktdetails, Prüfstatus und später Bestände. Änderungen zuerst über MCP. Eine installierbare Claude-Oberfläche bleibt optional.

**Order Analytics.** Der Dienst empfängt `orders/create` über HTTPS. Er prüft die [Shopify-Signatur und Zustell-ID](https://shopify.dev/docs/apps/build/webhooks/verify-deliveries) und speichert jede Position eindeutig über Shop, Bestellung und Positions-ID. Die Auswertung zählt die bestellte Menge. Zwei Stück in einer Position ergeben eine Zeile und zwei bestellte Stück. Bezahlte, stornierte und erstattete Mengen folgen separat. Eine bewusst ausgelassene Bestellung muss ein [Abgleich mit Shopify](https://shopify.dev/docs/apps/build/webhooks#implement-reconciliation-jobs) nachtragen. Für den Start reichen Turso und SQL.

**Inventory.** Salzburg und Wien liefern je Variante verfügbare Mengen. Für den technischen Test können wir [Shopify-Bestände](https://shopify.dev/docs/api/admin-graphql/latest/objects/InventoryLevel) verwenden. Die Entscheidung zwischen Shopify, Warenwirtschaft und eigenem Reservierungsdienst bleibt offen.

Der entscheidende Test ist der gleichzeitige Verkauf des letzten Stücks an der Kasse und im Online-Shop. Für diesen Test setzen wir den Mindestbestand auf eins. Nur ein Kanal darf das Stück verbindlich zusagen. Danach testen wir abgebrochene Checkouts, die Freigabe von Reservierungen, doppelte Ereignisse und eine vorübergehend getrennte Filiale.

Für die Anzeige kann ein verzögerter Abgleich genügen. Für eine verbindliche Zusage brauchen beide Kanäle eine gemeinsame Reservierung oder getrennte Kontingente. Vor der Umsetzung klären wir, wo der Shopify-Checkout diese Regel durchsetzen kann. Offen bleibt auch, ob der Mindestbestand vor dem Kauf genügt oder danach eine Reserve bleiben muss.

## 7. Später

- Eve, Vercel Board und Slack für Benachrichtigungen, Rückfragen und Freigaben. Beispiel „Welche beworbenen Produkte unterschreiten heute die Bestandsgrenze?“
- Einen zentralen Suchdienst, PostgreSQL oder DataFusion mit Parquet erst bei einem konkreten Bedarf anhand derselben Testdaten vergleichen.
- Die messbaren Ergebnisse als Artikel veröffentlichen. Geeignete Themen sind wiederholbare Produktsynchronisation, PIM gegen Shopify-Menü und die Zusammenarbeit interner und externer MCP-Dienste.

**Nächster Schritt.** Sortiment und Bildstil am Esszimmer R07 prüfen. Anschließend den Headless-Kanal mit der lokalen Storefront verbinden. Deutsch, EUR und englische interne Oberflächen sind Vorschläge.
