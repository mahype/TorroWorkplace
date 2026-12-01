# Mail in der Suite: Konten, Mail-App, Rechte

Stand: 2026-10-11. **Konzept zur Besprechung.** Beantwortet die offene Frage „Mail-Client der
Suite“ aus [roadmap.md](roadmap.md#offene-fragen). Die Entscheidungen, die noch offen sind,
stehen am Ende.

Die Erweiterung um wiederverwendbare, begrenzte Dokument-Abläufe wird in
[mail-workflows.md](mail-workflows.md) beschrieben, einschließlich Vorlagen, eigener Autorisierung,
browserfreiem Abruf und gekennzeichneten HTML-Rechnungskopien. Dort steht auch der aktuelle
Implementierungsstand; eine gespeicherte Definition schaltet keine Automatik ein.

## Ausgangslage

- **Workplace** kennt genau ein Konto: Nextcloud (`AccountKind::Nextcloud`, `accounts.json`,
  Geheimnis im Schlüsselbund). `PimService` hält einen einzigen Zustand, `stored()` nimmt das
  erste Konto. Die Kennungen von Sammlungen sind CalDAV-URLs ohne Bezug zum Konto. Ein Trait für
  mehrere Anbieter (`torro_pim::Provider`) gibt es, aber nichts setzt ihn um.
- **Rechte je Agent** stehen im Dienst (A.1/A.2): eigener Schlüssel je Client, Stufe je Bereich,
  Auswahl von Kalendern und Aufgabenlisten. Es fehlen die Seiten in der Steuerzentrale (A.6–A.8)
  und die Freigaben (A.3).
- **TorroMail** ist eine eigenständige Zugriffsschicht für Agenten, ausdrücklich kein
  Mail-Programm: eigener IMAP-Client (synchron, IMAP4rev1-Teilmenge), SMTP, Autodiscovery,
  SQLite-Cache mit FTS5, 15 MCP-Tools, macOS-App (SwiftUI) und TUI zum Einrichten. Kein IDLE,
  kein Hintergrund-Sync, nichts zu Kalender oder Kontakten.

## Was in einem Mail-Konto steckt

Eine Richtigstellung vorweg: **IMAP transportiert nur Mail.** Termine und Aufgaben liegen nicht
im IMAP-Postfach, sondern beim selben Anbieter hinter einem anderen Protokoll. Ein „Mail-Konto“
ist in Wahrheit ein Zugang, hinter dem mehrere Dienste stehen können:

| Dienst | Protokoll | Was es bringt | Für uns |
|---|---|---|---|
| Mail lesen | IMAP | Ordner, Nachrichten, Flags, Schlagworte (`$Label1`, Gmail-Labels), Quota | Kern der Mail-App |
| Mail senden | SMTP | Versand | Kern der Mail-App |
| Push | IMAP IDLE / NOTIFY | Neue Mail sofort statt Abfrage | Sync im Kern |
| Filter, Abwesenheit | ManageSieve (Port 4190) | Serverseitige Regeln, Abwesenheitsnotiz | später, sehr nützlich |
| Kalender, Aufgaben | CalDAV (VEVENT, VTODO) | Dasselbe wie bei Nextcloud | haben wir schon (`torro-pim-caldav`) |
| Kontakte | CardDAV | Adressbuch, Empfänger-Vorschläge | später, eigene App |
| Einladungen in Mails | iMIP (`text/calendar`, REQUEST/REPLY/CANCEL) | Termin annehmen/ablehnen aus der Mail | Brücke Mail ↔ Kalender |
| Visitenkarten in Mails | `text/vcard` | Kontakt übernehmen | später |

Sonderfälle, die wir **nicht** unterstützen: Kolab legt Termine als Mails in IMAP-Ordnern ab,
Apple Notes nutzt einen IMAP-Ordner „Notes“, Outlook hat lokale Kalender „(Nur dieser
Computer)“. Google und Microsoft haben eigene Schnittstellen (Google bietet CalDAV mit OAuth,
Microsoft 365 nur Graph/EWS). JMAP (Fastmail, Stalwart) bündelt Mail, Kalender und Kontakte in
einem Protokoll, ein Kandidat für später.

**Folge für das Kontomodell:** Ein Konto ist eine Anmeldung mit **Diensten**. Beim Einrichten
eines Mail-Kontos sucht der Kern zusätzlich nach CalDAV/CardDAV derselben Domain (RFC 6764:
SRV `_caldavs._tcp`, `/.well-known/caldav`) und bietet gefundene Dienste an, vorausgewählt.
Nextcloud ist dann einfach ein Konto mit den Diensten Kalender, Aufgaben (später Kontakte,
Dateien), aber ohne Mail.

```
Konto (Anmeldung, ein Geheimnis)
 ├─ Mail      IMAP + SMTP          → Mail-App
 ├─ Kalender  CalDAV VEVENT        → Kalender-App
 ├─ Aufgaben  CalDAV VTODO         → Aufgaben-App
 └─ Kontakte  CardDAV              → später
```

## Linke Leiste für Konten (wie Mailbird)?

Mailbird hat links eine schmale Spalte mit einem Symbol je Konto, daneben die Ordner, dann Liste
und Lesebereich. Unsere Apps haben links schon die Seitenleiste aus `torro_gui::shell` (232 px,
eingeklappt 52 px, im schmalen Modus als Schublade). Eine Kontenleiste käme **zusätzlich davor**.

**Entschieden (2026-10-11): keine eigene Kontenleiste, in keiner App.** Stattdessen gilt überall
dasselbe Muster:

1. **Alle Konten zusammen ist der Normalfall.** Der Kalender legt alle Kalender übereinander, die
   Aufgaben zeigen alle Listen, die Mail zeigt einen gemeinsamen Posteingang. Wer nur ein Konto
   hat, sieht vom Konzept „Konto“ gar nichts.
2. **Konten sind Gruppen in der vorhandenen Seitenleiste** (`sidebar_group_in`): „Calendars ▾“
   wird zu „Nextcloud ▾ / mailbox.org ▾“ mit den Kalendern darunter; in der Mail-App hat jedes
   Konto eine aufklappbare Gruppe mit seinen Ordnern. Gruppen erscheinen erst ab zwei Konten.
3. **Trennung nach Konto geht über Fenster, nicht über Knöpfe.** Ein Fenster kann auf ein Konto
   festgelegt werden (`--account <id>`, wie das geplante `--window` in [settings.md](settings.md)),
   und die Workspace-Vorlage merkt sich das. Wer Arbeit und Privat trennen will, legt zwei
   Mail-Kacheln nebeneinander. Das ist der Tiling-Weg und passt zu „eine App, eine Frage, ein
   Fenster“.

Warum keine Leiste:

- Im Kalender und bei Aufgaben ist ein Umschalter je Konto falsch: Er blendet Termine anderer
  Konten aus, genau die, die man für die Planung braucht.
- Sie kostet in jeder Kachel 52–64 px Breite, und Breite ist im Tiling knapp.
- Bei ein bis zwei Konten ist sie Dekoration.
- Mailbird braucht sie, weil es ein All-in-one-Programm mit eingebetteten Fremd-Apps ist. Genau
  das ersetzt bei uns der Tiling-Manager ([vision.md](vision.md)).

Gleich bedienbar bleibt es trotzdem: Konto-Gruppen, Konto-Farbe und `--account` funktionieren in
allen Apps gleich.

## Die Mail-App

> **Entschieden 2026-10-12:** keine eigene App. Was hier steht (Größenklassen, Schreibfenster,
> Einladungen), gilt für die Mail-Tiefe im Eingang `torroinbox` ([eingang.md](eingang.md)).
>
> **Aktualisierung 2026-10-21 (#267):** Die untenstehende Aussage, es gebe keine eigenen
> Kontoeinstellungen im Mail-Fenster, ist durch [settings.md](settings.md) überholt.
> Mail-spezifische Einstellungen liegen hinter dem Zahnrad des Eingang/Mail-Fensters;
> Backup & Restore liegt dort unter Konten → Konto ([Konzept](mail-backup.md)).

Arbeitsname `torromail` (siehe offene Entscheidungen). Eigener Prozess, Iced, `torro_gui::shell`,
spricht nur über IPC mit dem Dienst wie Kalender und Aufgaben.

| Größe | Aufbau |
|---|---|
| **Breit** (≥ 1024) | Seitenleiste (oben „Inbox“ für alle Konten, „Flagged“, „Drafts“, darunter je Konto die Ordner) · Nachrichtenliste · Lesebereich. Drei Spalten wie Mailbird, nur ohne Kontenleiste. Ist keine Mail offen, steht im Lesebereich die **Übersicht** (#409, seit #485 schlank): was hereinkommt (Säulen je Tag nach Hauptkategorie, darunter die Kategorien), „Details ›“ zur Statistikseite und „What's new“ mit den Neuigkeiten der Suite. Kennzahlen, Absender und Posteingang stehen auf der Statistikseite. Über der Liste steht der Pfad `[Overview] › Ansicht`; „Overview“ im Pfad und `Esc` schließen die Mail; ein Klick auf „All“ oben in der Seitenleiste (#445) tut es auch, Ansicht und Scrollstand bleiben |
| **Mittel** | Seitenleiste eingeklappt (52 px) · Liste · Nachricht im Paneel über der Liste (Muster U.3/U.5); „Overview“ öffnet die Übersicht ebenso als Paneel |
| **Schmal** | Liste; Nachricht öffnet sich darüber mit Zurück; die Übersicht ersetzt die Liste, „‹ Ansicht“ führt zurück |
| **Mini / Leiste** | Anzeige, keine Mini-App: ungelesen je Konto, die drei neuesten Absender. Frage: „Wer wartet auf mich?“ |

**Übersicht und Statistik (#565).** Zeitraum (7/30/90 Tage) und Konto stehen in beiden Ansichten
rechtsbündig über den Zahlen, in den Einstellungen immer unter den vier Reitern. Reicht die tatsächliche
Inhaltsbreite nicht, stehen die beiden Filtergruppen rechts untereinander. Lange Kontonamen werden mit
„…“ gekürzt und sind im Tooltip vollständig lesbar; das Dropdown bleibt begrenzt. Der wiederholte Satz
mit Konto und Zeitraum entfällt. „As of …“ steht leise unter dem Inhalt und bezieht sich auf die
tatsächlich angezeigte Antwort, auch während „Updating…“ die nächste Auswahl lädt. Ohne Antwort fehlt
die Fußnote; Laden, Fehler mit „Retry“ und der leere Zeitraum bleiben eigene Zustände.

Die vier Kennzahlen bleiben ausschließlich in Einstellungen › Statistik › Overview: ein Raster mit
vier, zwei oder einer Spalte nach den gemessenen Beschriftungen und Werten, mit umbrechenden Notizen.
Die Übersicht behält Diagramm, Kategorien, „Details ›“ und linksbündige Neuigkeiten in Lesebreite.
Beide Diagrammstellen benutzen dieselbe additive Säulendarstellung (`widgets::volume_chart`): Nullbasis,
höchstens vier runde Achsenintervalle, präzise proportionale Stapel ohne Mindesthöhen, dezentes Raster
und feste Kategorienfarben. Die Inhaltsbreite bestimmt die Höhe (vier bzw. fünf Zeilen). Beschriftungen
werden nach gemessenen Abständen ausgedünnt, nicht die Säulen; der neueste Zeitpunkt bleibt benannt.
Jede Säule hat über ihre ganze Höhe einen Tooltip mit Datum, Summe und allen Reihenwerten. Die
Datentabelle und die Wochen-Buckets bei 90 Tagen bleiben unverändert. Kategorien ohne Tagesdaten
älterer Dienste zeigen weiterhin kein Tagesdiagramm. Andere Diagrammnutzer bleiben unverändert.

Reproduzierbare Prüfzustände mit `torroinbox --demo --view mail --open <zustand> --shots <ordner>`:
`mail-overview`, `mail-overview-{empty,loading,error,full}`, `statistics`,
`statistics-{table,senders,inbox,categories,empty,loading,error,full}`. `full` zeigt 90 Tage mit großen,
ungleichen Werten, Nulltagen und langen Namen; erzwungene Zustände werden nicht nachgeladen. Die
Prüfmatrix umfasst alle sechs Fenstergrößen, hell/dunkel und Standard/Komfort/Dicht; zusätzlich sind
schmale Lesespalte, Zoom 150 %, Filterwechsel, Tastatur und Diagramm-Tooltips zu prüfen. `--open`
bleibt ausschließlich Demo; unbekannte Zustände enden mit Exit 64. API/MCP und Berechnungen bleiben
unverändert.

- **Schreiben in einem eigenen Fenster.** Im Tiling kachelt es sich neben die Liste, man kann
  beim Schreiben nachlesen. Im Fenster-Modus als Paneel. Aufbau ohne Kästen (#627, Entwurf
  [`prototypes/mail-compose/`](prototypes/mail-compose/index.html); die Fassung A aus #460 steht in
  [`fassung-a.html`](prototypes/mail-compose/fassung-a.html)): Kopfzeile mit Titel, Zustand des Entwurfs und Schließen;
  Von, An (Cc und Bcc als Textknöpfe am Ende der Zeile) und Betreff als Zeilen mit Haarlinie dazwischen; die
  Bezeichnung der Zeile mit dem Cursor wird kräftiger. Darunter das Papier randlos bis an die Kanten: der Text als ein
  Dokument ohne Rahmen und ohne Fokusrahmen um einzelne Absätze (nur der Cursor zeigt, wo man schreibt), höchstens in
  der Lesebreite, die Signatur leise unter „–“, Anhänge als Karten (neutrale Kachel mit der Dateiart, Name, Größe, ×).
  Alle Zeilen sind gleich hoch, ihr Inhalt mittig, die Werte stehen auf einer Achse; in den Zeilen gibt es keine
  gerahmten Bedienelemente („Von“ ist Text mit Pfeil, das × eines Empfängers steht in seiner Pille). Über dem Papier
  eine Zeile mit den Werkzeugen: „Aa“ blendet die Formate ein und aus (fett, kursiv, unterstrichen | Listen, Zitat |
  Link, Formatierung entfernen; was in schmalen Kacheln nicht passt, steht von hinten im Menü „…“; die Wahl bleibt in
  `ui.json`, `flags` › `compose.format_bar`), rechts Anhang, Bild und ◐. Die Fußleiste hat nur „Senden“ mit dem
  Tastenkürzel daneben (schmal nur das Symbol) und rechts „Entwurf verwerfen“ (mit Rückfrage; ein gespeicherter
  Entwurf wandert in den Papierkorb). **Antworten** haben keine Zeile „Von“: Der Kopf heißt „Antwort an …“ und nennt
  das Konto klein („von …“, bei mehreren Konten ein Knopf), der Betreff steht in normaler Schrift und wird kräftig,
  sobald er den Fokus hat (Klick oder Tab), der zitierte Verlauf unter „Verlauf anzeigen“; gesendet wird er immer. Beim Weiterleiten bleibt der
  Verlauf offen, dort ist er der Inhalt. Empfänger werden Chips, Vorschläge kommen aus Adressbuch und Mails
  ([kontakte.md](kontakte.md), „Empfänger-Vorschläge“). Das **Papier** schaltet ◐ hell oder dunkel, unabhängig vom
  Fenster und von den Mailfarben des Lesers (Einstellung `compose_paper`, gemerkt); die gesendete Mail bleibt gleich.
  **Der Text ist seit #969 ein echter WYSIWYG-Editor** (Entscheidung 10): Das Schreibfenster ist ein tao/wry-Fenster
  mit der Webansicht des Systems (WKWebView, WebKitGTK, WebView2) und dem Editor Squire. Der Text ist ein
  durchgehendes, sichtbar formatiertes Dokument: Fett, Kursiv, Unterstrichen, Listen, Links, Zitate, Auswahl über
  Absätze und Bilder, Rückgängig und Wiederholen (Squire), Formatieren ohne sichtbare Zeichen. Der alte Editor aus
  gestapelten Iced-Textfeldern mit Markdown-Zeichen und eigenen Bild-Blöcken (`compose/document.rs`) ist entfernt; es
  gibt keinen zweiten Weg. Aufbau, Zeilen, Chips, Vorschläge, Papier ◐, Antworten und Entwürfe sind wie oben
  beschrieben, nur als Seite im Fenster (`crates/torroinbox/assets/compose/`); der Dienst hält den Entwurf
  (`compose/session.rs`), die Seite zeigt ihn und meldet, was die Person tut (JSON über die Brücke).
  **Bilder im Text (#461)** stehen an der Stelle im Text: über „Bild“, Ziehen einer Bilddatei auf den Text (an der
  Stelle des Ziehens; Dateien an anderer Stelle des Fensters und alle anderen Dateien werden Anhänge) oder Einfügen
  eines Screenshots. Der Dienst bereitet das Bild vor (`mail.prepare_image`, `mail.upload_image`); die Seite zeigt die
  Vorschau unter der eigenen Adresse `/img/<cid>` des Fensters, der Entwurf nennt es `cid:<cid>`. Beim gewählten Bild
  stehen Klein/Mittel/Groß (höchstens natürliche Breite bzw. 320/640/960 Pixel), Original, „Als Anhang“ und Entfernen.
  Normal wird auf höchstens 1600 Pixel Breite verkleinert, nie vergrößert; Originale bleiben nur im Dienst-RAM
  und werden nach einer Stunde ohne Nutzung vergessen; das offene Fenster bereitet sie nach 20 Minuten neu vor (Takt und Speichern). Ein
  Quellenverlust sperrt den Versand, statt ein Bild unbemerkt wegzulassen.
  **Einfügen (#462)**: Die Seite nimmt nicht, was die Zwischenablage anbietet, sondern gibt HTML und Text an den Dienst
  (`html::prepare_paste`, dieselbe Bereinigung wie bisher); zurück kommt HTML, das nur enthält, was Mail erlaubt:
  Fett/Kursiv/Unterstrichen, Listen, Zitate und sichere Web-/Mail-Links; Fremdstile, Skripte, Bilder und Signatur-/
  Historienklassen sind weg, Tabellen werden Text. Strg+Umschalt+V (macOS Umschalt+Cmd+V) fügt nur Text ein, mit
  maskierten Zeichen. Ein Screenshot in der Zwischenablage wird ein Bild im Text.
  **Sicherheit:** Die Seite kommt aus dem Programm (eigenes Protokoll, kein Netz, keine Datei von der Platte); ihre
  Content-Security-Policy erlaubt Skripte, Stile, Schrift und Bilder nur vom eigenen Ursprung und keine Verbindungen.
  Navigation weg von der Seite und neue Fenster sind gesperrt; Links öffnen mit Cmd/Strg-Klick im Standard-Browser
  (nur `http`, `https`, `mailto`). Die Brücke nimmt nur getypte Nachrichten vom eigenen Ursprung (höchstens 40 MiB),
  Empfänger werden im Dienst neu gelesen, das HTML wird auf `cid:`-Bilder des Dienstes umgeschrieben und vom Kern beim
  Speichern noch einmal bereinigt. Squire bekommt nur, was DOMPurify durchlässt. Geheimnisse und Rechte sind nie in
  der Seite.
  **Plattformen:** macOS (WKWebView, mit Menüleiste für ⌘C/⌘V/⌘Z), Linux (WebKitGTK `webkit2gtk-4.1`; mit NVIDIA unter
  Wayland startet das Fenster sich selbst mit `WEBKIT_DISABLE_DMABUF_RENDERER=1`, siehe [research.md](research.md)
  Abschnitt 9) und Windows (WebView2, bei Windows 10/11 meist vorhanden; fehlt es, meldet das Fenster das beim
  Start). Pakete brauchen auf Linux `webkit2gtk-4.1` und GTK 3 (Bau: `libwebkit2gtk-4.1-dev`, `libgtk-3-dev`).
  Geprüft sind die Teile in der Pull-Request-Beschreibung von #969 (macOS mit echtem Fenster); Linux (#973), Windows
  (#974), Pakete (#975) und die Bilder des echten Fensters (#976) sind dort ausdrücklich als offen gekennzeichnet.
- **Einladungen** (iMIP) zeigen oben in der Nachricht „Accept / Maybe / Decline“; die Antwort
  geht per Mail zurück (iTIP `REPLY` über das Konto, Schalter „Nach außen“ wie beim Senden), der
  Termin landet in dem Kalender, der die frühere Kopie hält, sonst im ersten beschreibbaren (E8.3b,
  Einzelheiten in [api.md](api.md), Fußnote 16). Das gehört in den Kern, weil Mail und Kalender
  dort zusammenkommen.
- **Was die App nicht hat:** eigene Kontoeinstellungen (die liegen in der Steuerzentrale),
  Plugins, eingebettete Fremd-Apps, HTML-Editor im ersten Schritt (Text und einfache
  Formatierung reichen).

## Absenderlogos

„Logos of known senders“ (`mail_sender_logos`, seit #453; Aufbereitung seit #526) zeigt in Nachrichtenliste
und Mailkopf dasselbe runde Bild. Der Dienst prüft dafür die DKIM-Signatur der Mail und deren Bezug zur
Absenderdomain. Ein Logo bedeutet **„Domain geprüft“, keine Markenbestätigung**: Weder ein Markenregister noch
das Zertifikat eines BIMI-Eintrags wird geprüft. Es gibt keine mitgelieferte Markensammlung und keinen fremden
Logo-Suchdienst. Kontaktfotos sind nicht Teil dieser Auswahl.

**Quellen, in dieser Reihenfolge:**

1. Das SVG aus `l=` des DNS-Eintrags `default._bimi.<domain>` (`v=BIMI1`), nur bei durchgesetztem DMARC
   (`p=quarantine` oder `p=reject`, `pct` fehlt oder ist 100).
2. Ein SVG-Icon aus dem Kopf der eigenen Startseite, auch nach Weiterleitung auf eine Unterdomain: Das
   veröffentlichte Markenmotiv bekommt Vorrang vor einem quadratischen App-/Touch-Symbol. Nach Größe,
   bei Gleichstand in Dokumentreihenfolge; keine Sonderregel für einzelne Marken.
3. `https://<domain>/apple-touch-icon.png`, danach die übrigen Seitenkandidaten: Touch-Icons und PNG-Icons,
   jeweils nach Größe, bei Gleichstand in Dokumentreihenfolge. Für die Seitenkandidaten zusammen (einschließlich
   SVGs) gilt ein Budget von vier. Ungültige, leere oder unsichere Bilder werden übersprungen; bleibt keines
   übrig, gibt es kein Logo.

Nur die Domain und von ihr benannte Adressen werden gefragt, auch eigene CDNs. Jeder Abruf und jede der höchstens
drei Weiterleitungen braucht HTTPS und öffentliche DNS-Adressen, ohne Proxy, mit kurzen Zeit- und Bytegrenzen.
SVGs mit Skripten, Entitäten, Fremdobjekten oder eingebetteten/externen Bildern werden abgelehnt. Rasterbilder
(PNG, JPEG, WebP, GIF) werden größen- und speicherbegrenzt dekodiert.
Vom HTML werden höchstens 512 KiB gelesen; am schließenden `head`-Tag endet das Lesen vorzeitig. Der übrige Seiteninhalt
wird nicht benötigt. Eine große Startseite kann so ihr Logo nennen, ohne das Lese-Budget zu erhöhen.
Das Kopfende wird mit dem bereits vorhandenen HTML-Tokenizer erkannt, nicht als Teilstring in Kommentaren,
Script-/Style-Text oder Attributen. Die Verarbeitung erfolgt in kleinen Portionen mit derselben absoluten
Anfragefrist (20 Sekunden, einschließlich Netzwartezeit). Der Tokenizer erhält höchstens 512 Bytes je Schritt;
ohne echten Tokenfortschritt sind höchstens 16 KiB erlaubt. Überlange einzelne Tags/Kommentare werden deshalb
konservativ abgelehnt, damit viele Attribute keine
unbegrenzte Parserarbeit verursachen. Die Bild-Lesegrenzen gelten unverändert unabhängig davon.

**Motiv statt Außenrand:** SVGs werden proportional mit längster Kante 512 Pixel transparent gerastert.
Transparente und nahezu weiße Außenränder zählen nicht zum Motiv: Ein Pixel zählt bei ursprünglichem Alpha >8
und mehr als zwölf Stufen Abstand zur Hintergrundfarbe in mindestens einem RGB-Kanal nach Verrechnung auf den
Hintergrund (bei Weiß entspricht das <243). Das begrenzende Rechteck dieses Motivs wird
zentriert; seine äußerste Pixelfläche passt proportional in Radius 57 eines weißen 128-Pixel-Kreises.
Runde Motive werden dadurch größer als flächige Quadrate; breite und hohe Rechtecke bleiben vollständig.
**Runde Trägerfläche statt Quadrat im Kreis:** Bei einem deckenden, annähernd quadratischen Bild (höchstens
zehn Prozent Seitenunterschied) kann eine eindeutig gleichmäßige äußere Randfarbe den ganzen Avatar-Kreis
füllen. Dafür wird der vollständige äußere Streifen geprüft (1/64 der kurzen Kante, mindestens ein Pixel):
Alpha mindestens 247, maximal zwölf Stufen Farbabweichung je Kanal. Außerdem muss ein deutlich abgesetztes
Motiv vorhanden sein (Kontrast >32, mindestens vier Pixel und 0,5 Prozent der Bildfläche). Dann wird nur das
Motiv proportional in den sicheren Kreis eingepasst; die Randfarbe wird als runde Trägerfläche weitergeführt.
So bleibt etwa ein heller Globus mit farbigem Ring auf Schwarz groß und vollständig, statt als schwarzes
Quadrat in einem weißen Kreis zu stehen. Kein Motiv wird freigestellt oder umgefärbt. Transparente Grafiken,
Fotos, uneindeutige Ränder, bloße Farbflächen und echte Rechteckformen fallen auf die konservative Darstellung
auf Weiß zurück. Eine schwarze rechteckige Marke auf weißem Grund bleibt deshalb rechteckig und vollständig.
Weiße Details innerhalb eines Motivs bleiben erhalten. Es gibt keine Sondergröße je Quelle; ein Bild ohne
Motiv zählt als fehlend.

**Ersatzanzeige:** Gesendete Mail zeigt weiterhin den Empfänger-Kreis, unerwünschte Mail ihr Warnsymbol.
Sonst hat ein vorhandenes Logo Vorrang vor Kategoriezeichen, Personenzeichen und Umschlag. Ohne geprüfte
Domain, während des Ladens, nach einem Fehler, bei fehlendem oder beschädigtem Bild und bei ausgeschalteter
Einstellung bleibt derselbe bisherige Ersatzkreis. API `mail.get_sender_logo` / MCP `mail_get_sender_logo`
lesen nur den lokalen Cache und liefern Base64-PNG 128×128 oder `not-found`; der Kontenzugriff wird vorher geprüft.

**Cache und Erneuerung:** Originalbilder werden nicht gespeichert. Vorhandene positive Cache-Einträge ohne
aktuelle Aufbereitungsrevision (2: Quellenfolge und runde Trägerflächen) werden beim Laden eines laufberechtigten Mailkontos im Hintergrund erneuert,
auch ohne neue Mail. Pausierte/ausgeschaltete Mail und fehlendes Passwort, Cache-Verzeichnis oder Home lösen
das nicht aus. Die vorhandene Queue fragt eine Domain nach der anderen mit einer Sekunde Abstand. Ein
verwendbares Altbild bleibt bis zum Ergebnis und offline erhalten. Offline wird frühestens nach einer Stunde
erneut versucht, ohne den Index zu ändern. Nach einer beantworteten Anfrage gilt die neue Revision auch bei
behaltenem Altbild: Erfolg wartet 30 Tage, fehlendes Logo sieben Tage, unerreichbare Website einen Tag. Ein
Logo übersteht einen erfolglosen Neuabruf, beim zweiten fehlenden Ergebnis entfällt es; eine unerreichbare
Website zählt nicht als fehlendes Ergebnis. Fehlender/kaputter Index ist leer, ungültige PNG-Dateien werden
nicht ausgegeben. Beim Lesen wird nichts abgerufen, auch keine Original-Mail. Bereits geöffnete Mailfenster
übernehmen erneuerte Logos beim erneuten Öffnen; es gibt dafür keine neue Liveaktualisierung.

## Ordner: Entscheidungen statt Optionen

**Warum TorroMail Ordner zuordnen lässt:** Bis September hat TorroMail beim Versand gar keine
Kopie in „Gesendet“ abgelegt und Entwürfe in einen fest eingetragenen Ordner „Drafts“
geschrieben. Mit 3330beb wurde „Gesendet finden“ zur Bedingung für den Versand: Lieber vorher
abbrechen, als nach dem SMTP-Versand festzustellen, dass die Kopie fehlt, und dann doppelt zu
senden. Wo ein Server keine SPECIAL-USE-Kennzeichen liefert und kein bekannter Name passt, ging
deshalb kein Versand mehr. Die manuelle Zuordnung von fünf Rollen (Entwürfe, Gesendet, Archiv,
Spam, Papierkorb) war der Ausweg. Die Erkennung selbst ist gut und bleibt; zu viel ist der
immer sichtbare Abschnitt zum Zuordnen.

**Für die Suite:**

1. Die Rollen werden immer automatisch bestimmt: `LIST`-Kennzeichen, `LIST (SPECIAL-USE)`,
   `XLIST`, dann bekannte und übersetzte Namen (Liste aus TorroMail übernehmen).
2. **Fehlt ein Ordner, legt der Kern ihn an**, mit dem Präfix aus `NAMESPACE`
   (`INBOX.Sent`). Das tun Thunderbird und Apple Mail auch. Danach blockiert nichts mehr den
   Versand. Die Regel „Kopie fehlgeschlagen → nie erneut senden“ bleibt.
3. Anbieter, die Gesendetes selbst ablegen (Gmail, Outlook.com), bekommen keine zweite Kopie.
4. Ein Auswahlfeld gibt es nur im **Ausnahmefall**: Gibt es zwei Kandidaten mit Inhalt (etwa
   „Sent“ und „Gesendete Objekte“), fragt die Kontoseite einmal, welcher gilt. Sonst kein
   Abschnitt „Ordner“.

Was wir aus TorroMail außerdem **nicht** übernehmen: Regeln je Ordner für Agenten, den Schalter
`per_folder`, Lesestufen „nur Kopfzeilen / ganze Nachricht / mit Anhängen“ für Agenten
(für sie reicht Lesen ja/nein je Konto), Dock- und Menüleisten-Schalter. Seit #263
ist die Cache-Strategie je Konto wählbar, seit #343 im Konto unter Mail-Einstellungen › Accounts › Storage & search:
nur Kopfzeilen, Mailtexte der letzten 90 Tage oder alle Mailtexte offline, seit #343 auch die Mailtexte ab einem
Datum (`since_date`) oder die neuesten bis zu einer Größe (`max_size`, Anhänge zählen mit). Der Suchindex bleibt
unabhängig vom Lesecache; Anhänge haben eigene Vorladeoption und Aufbewahrung.
Im Modus „alle Mailtexte offline“ hält der Dienst seit #267 zusätzlich die vollständigen
RFC-822-Originalbytes mit Prüfsumme in einer unabhängigen SQLite-Tabelle je Konto. Der
Cache-Auftrag ergänzt fehlende Originale auch für bereits zwischengespeicherte Texte; ein
schon vorhandenes Original wird beim erneuten Öffnen weder geholt noch neu geschrieben.
Das Originaldepot überlebt das Löschen von Textcache und veralteten Headern und benötigt
entsprechend dauerhaft Speicherplatz. Verlässt eine Mail den Server (gelöscht, verschoben,
Ordner neu nummeriert oder entfernt), wird ihr Original als „nicht mehr auf dem Server“
markiert, aus lokalen Backups ausgelassen und nach 30 Tagen beim regulären Wartungslauf
nach dem Sync gelöscht; alle übrigen Originale bleiben bis zum Entfernen des Kontos. Kann
ein Original nicht erfasst werden, laufen Sync und Suchindex trotzdem weiter. Nur diese
Originale sind Quelle eines lokalen ZIP-Backups; fehlende Originale werden ausgewiesen und
machen das Archiv unvollständig ([Konzept](mail-backup.md)).

## Architektur: Mail im Kern

Wie Kalender und Aufgaben: **Konten, Sync, Cache und Prüfung liegen im Dienst**, die App zeigt
nur an. Das beantwortet „Liegen die Mail-Konten im Kern?“ mit Ja. Neue Crates:

| Crate | Inhalt |
|---|---|
| `torro-mail` | Typen ohne Ein-/Ausgabe: Konto-Dienst Mail, Ordner, Rolle, Nachricht (Kopf/Inhalt), Flags, Entwurf. Wie `torro-pim` |
| `torro-mail-imap` | IMAP und SMTP, Ordner-Rollen, Autodiscovery (Ablauf aus TorroMail: Tabelle → MX → Autoconfig → ISPDB → SPF → SRV) |
| `torro-store` (oder in `torro-pim`) | SQLite mit FTS5 für Mail und den geplanten PIM-Cache, ein gemeinsames `rusqlite` |

**Bibliotheken statt eigenem IMAP-Client.** TorroMails Client ist bewusst klein und synchron.
Ein volles Mail-Programm braucht IDLE, CONDSTORE/QRESYNC, viele Verbindungen und tokio. Vorschlag:
`async-imap` (oder `imap-codec`/`imap-next`), `mail-parser`, `mail-builder`, `lettre` für SMTP,
alle über rustls, das schon im Baum ist. Aus TorroMail übernehmen wir das **Wissen**, nicht den
Code: Discovery-Reihenfolge, Ordnernamen, modified UTF-7, die Versandregel, die
Vertrags-Fixtures als Testfälle.

**Sync:** IDLE auf dem Posteingang je Konto, die übrigen Ordner per CONDSTORE alle paar Minuten.
Erst Kopfzeilen, Inhalte der jüngsten Nachrichten im Voraus, der Rest beim Öffnen. Neue Mail →
Benachrichtigung über den Kern (`notify-rust` ist da).

**Kontingent und Größen (#314, DS.1):** Der Sync speichert mit den Kopfzeilen die Größe jeder Mail
(`RFC822.SIZE`) in `messages.size` (Mail-Speicher Schema 12; Zeilen von vorher haben `NULL`). Fehlende
Größen füllt er je Lauf und Ordner nach, höchstens 2000 in Stapeln zu 500, auch für einen Ordner,
der sich nicht geändert hat; so bekommen alte Konten ihre Größen über einige Läufe ohne
Lastspitze. Ein Ordner nennt seine Größe auf dem Server (`server_bytes` in `mail.account_stats`)
erst, wenn alle seine Mails eine haben; nennt die Antwort des Servers für eine Mail keine Größe (ohne
`RFC822.SIZE` oder gar nicht), zählt sie mit 0 und wird nicht wieder gefragt. Einmal je Sync fragt der Dienst das Kontingent
(`GETQUOTAROOT "INBOX"`, RFC 9208, Ressource `STORAGE` in Einheiten zu 1024 Byte), nur bei Servern
mit `QUOTA`, und speichert es unter `cache_control.key = 'quota'`; ein Server ohne `QUOTA` löscht
ein altes. Die Statistik fragt den Server also nie selbst und geht auch offline. Dazu kommen
Mail je Monat (nach Datum in UTC) und die behaltenen Originale je Ordner. Die Oberfläche zeigt das
auf der Seite des Kontos (Mail › Accounts); ohne Kontingent steht dort die Summe der Ordner ohne
„of …“.

**GitHub-Mail (E5.6):** Der Mail-Speicher je Konto (Schema 4) hält neben `List-Id`,
`List-Unsubscribe`, `Precedence` und `Auto-Submitted` auch `X-GitHub-Reason`
(`MessageTraits.github`, nur Kleinbuchstaben und `_`). Eine Mail gilt als GitHub-Mail zu einem
Issue oder PR nur, wenn alle drei passen: `From: notifications@github.com` mit `X-GitHub-Reason`,
`List-Id: <repo.owner.github.com>` und `Message-ID: <owner/repo/(pull|issues)/<n>…@github.com>`
mit demselben Repo. `In-Reply-To` wird dafür nicht gespeichert und nicht gelesen: Jede Mail von
GitHub nennt Repo und Nummer schon in ihrer eigenen `Message-ID`. Der Eingang ordnet sie dann dem
GitHub-Eintrag zu ([eingang.md](eingang.md), Quelle GitHub); Erledigt dort markiert sie gelesen
(`\Seen`), wie bei einem Mail-Eintrag.

**Vorarbeit, die auch ohne Mail nötig ist:** mehrere Konten und Kontotypen. `AccountKind` bekommt
`Mail`, `PimService` wird nach Konto geschlüsselt, Sammlungs-Kennungen bekommen das Konto vorne
dran (`<account-id>/<url>`), `PimClient::account()` liefert eine Liste. Das löst auch das
Ein-Konto-Limit bei Nextcloud.

## Eigene Server und Zertifikate

Entschieden 2026-10-22 (#284, Aufgaben M11 in [tasks/mail.md](tasks/mail.md)): Ein Mail-Konto nimmt jeden Server,
den ein Mensch einträgt, wie er ist – beim Anbieter, im lokalen Netz (NAS, eigener Mail-Server) oder auf diesem
Rechner (`localhost`, etwa eine Bridge). Es gibt keinen Schalter dafür. Das ist sicher, weil Server eines
Mail-Kontos nur über `accounts.connect_mail` und `accounts.reconfigure_mail` hineinkommen, die nur der App-Schlüssel schicken darf: Kein Agent kann
ein Konto auf ein Ziel im lokalen Netz richten ([api.md](api.md), „Was nie nach außen geht“, Punkt 5). Die
Dienstsuche (`discover_services`), die Anmeldung reiner CalDAV-Konten (`connect_caldav`) an einer von ihr
gefundenen Adresse und `torro-htmlview` bleiben bei „nur öffentliche Adressen“.

- **Verbinden:** Der Host wird je Verbindung einmal aufgelöst; IMAP, SMTP und der Kalenderteil verbinden sich genau
  mit diesen Adressen, der Name dient nur TLS (wie seit M2.7b).
- **Zertifikate:** Vertraut wird dem System und, je Konto, genau den Zertifikaten, deren SHA-256 ein Mensch
  bestätigt hat (`MailAccountConfig::trusted_certificates`, Format `AB:CD:…`). Ein bestätigtes Zertifikat gilt ohne
  Prüfung von Name und Ablauf, denn selbst signierte nennen oft einen anderen Namen; die Signaturen des Handshakes
  prüft rustls trotzdem, wer nur das Zertifikat vorzeigt, kommt nicht durch.
- **Rückfrage:** Zeigt ein Server beim Verbinden ein unbekanntes Zertifikat, antwortet der Kern mit
  `untrusted-certificate` (Dienst, Host, Fingerabdruck), bevor das Passwort hinausgeht. Die Steuerzentrale fragt
  „Trust this certificate?“; liegt eine Adresse des Hosts im öffentlichen Internet (`public`), warnt sie deutlich,
  denn bei einem Anbieter heißt ein unbekanntes Zertifikat meist, dass jemand mitliest (M11.4).
- **Merken:** Gespeichert werden nur Zertifikate, die ein Server bei dieser Anmeldung gezeigt hat, höchstens acht,
  das älteste fällt heraus. Jedes erneute Verbinden („Server settings…“, „Change password…“) räumt so nicht mehr
  benutzte weg; lief CalDAV dabei nicht mit, bleiben die übrigen gespeicherten, sie können CalDAV gehören. Ein
  bestätigtes Zertifikat gilt für alle Server des Kontos; wechselt ein Mensch den Host, gilt es also auch für den
  neuen, bis ein Verbinden mit CalDAV aufräumt.
- **Wechsel:** Zeigt der IMAP- oder SMTP-Server später ein anderes Zertifikat, endet die Verbindung vor der
  Anmeldung. Das Konto zeigt „The certificate of the mail server changed. Check it in Server settings.“ als Problem, das ein Mensch lösen
  muss, und versucht es trotzdem weiter: Kein Server sperrt das Konto, weil nie ein Passwort ankommt, und ein
  zurückgesetztes Zertifikat heilt sich von selbst. Ein Versand meldet „Nothing was sent“. Der Kalenderteil scheitert
  dann wie bei einem nicht erreichbaren Server, noch ohne eigenen Hinweis auf das Zertifikat.

## Anmeldefehler (#1030)

Kommt ein Mail-Konto nicht mehr an seinen Server, weil das Passwort fehlt, nicht lesbar ist oder abgelehnt wird,
darf das nicht still bleiben.

- **Passwort lesen:** Beim Start liest der Dienst die Passwörter wie bisher, macOS darf dabei einmal fragen.
  Jedes spätere Lesen ist still (`Vault::get_quietly`, auf macOS mit abgeschalteter Abfrage des Schlüsselbunds nur
  für dieses eine Lesen). Die Abschaltung gilt für den ganzen Prozess, deshalb geht jeder Zugriff des Dienstes auf
  den Schlüsselbund durch eine Sperre (`vault::with_keychain`), auch Client-Schlüssel und TorroMails Passwörter.
  Ein Lesefehler ersetzt nie ein laufendes Konto, es behält sein Passwort.
- **Nicht lesbar:** Das Konto bekommt trotzdem einen Worker. Er liest das Passwort still nach, zuerst nach einer
  Minute, dann doppelt so lange bis 15 Minuten, und ruft ohne Neustart ab, sobald es lesbar ist. Das stille Lesen
  und die erste Anmeldung danach laufen unter derselben Sperre wie „Retry“: Wartet ein Retry auf die Frage von
  macOS, liest der Worker nicht daneben, und die Anmeldung des Retry bleibt die einzige. Auf dem Mac
  liegen alle Passwörter in einem Eintrag (`torro-vault`): Ein Lesefehler trifft alle Konten, ein „Immer
  erlauben“ heilt alle.
- **Abgelehnt:** Wie bisher kein neuer Versuch von selbst, damit kein Server das Konto sperrt. Der Worker wartet,
  bis ein Mensch „Retry“ klickt oder sich neu anmeldet.
- **Retry** (`accounts.retry_mail_sign_in`): genau ein Versuch. Ohne lesbares Passwort ein Lesen, bei dem das
  System fragen darf, und mit dem gelesenen Passwort eine Anmeldung; sonst nur die Anmeldung am IMAP-Server. Jede
  Anmeldung, die der Server annimmt, beendet die Störung sofort, nicht erst nach dem ersten vollen Abruf. Scheitert
  der Versuch, bleibt die Störung; bestätigt er sie (wieder abgelehnt, weiter nicht lesbar), sagt `last_attempt`,
  wann. Erreicht er den Server nicht, bleibt `last_attempt`, wie es war, und nur die Antwort sagt es. Wird daraus eine andere Störung (gelesen, aber
  abgelehnt), beginnt sie neu, ohne `last_attempt`. „Neu anmelden“ ist `accounts.connect_mail` und prüft wie die Einrichtung auch SMTP und CalDAV.
- **Anzeige:** `accounts.list_accounts` meldet die Störung je Konto in `mail.mail.sign_in` (Art, seit wann,
  letzter Versuch). Der Hub-Eintrag des Kerns sagt dasselbe wie die Leiste im Mail-Fenster und öffnet das
  Mail-Fenster (`torro-inbox-mail`).
- **Log:** Der LaunchAgent schreibt stdout und stderr nach `~/Library/Logs/TorroWorkplace/torroworkplace.log`
  (Ordner 0700). Der Dienst leert die Datei beim Start ab 5 MiB, ein älterer LaunchAgent wird von selbst
  umgeschrieben. Im Log stehen Kennungen und Fehlercodes, nie Passwörter oder Inhalte von Mails.

## Rechte zentral in der Steuerzentrale

Die Abschnitte API und MCP der Steuerzentrale ([api.md](api.md), A.6–A.8, seit #231 getrennt) sind die
**eine** Stelle für alle Rechte von Programmen und Agenten der Suite. TorroMails eigene Rechteverwaltung entfällt. Der Workplace-Weg ist dabei
schon besser: In TorroMail hängen die Rechte am Konto, alle Agenten mit Zugang zu einem Konto
dürfen dasselbe. Im Workplace hängen sie am Agenten.

Pro Agent (Karte je Client, eigener Schlüssel) wird eingestellt:

| Bereich | Stufen | Auswahl |
|---|---|---|
| Calendar | none / read / write / full | Kalender (gibt es) |
| Tasks | none / read / write / full | Listen (gibt es) |
| **Mail** (neu) | none / read / write / full | **Konten** (neu, `Selection`) |
| **Senden** (neu, Schalter unter Mail) | never / with approval / free | – |

- `read` = suchen, lesen, Anhänge holen. `write` = Entwurf, Flags, verschieben, Archiv.
  `full` = zusätzlich Papierkorb und endgültig löschen.
- **Senden ist kein Schreiben.** Es geht nach außen und lässt sich nicht zurückholen, darum ein
  eigener Schalter, Voreinstellung „with approval“.
- **Freigaben echt machen (A.3/A.8):** Der Request antwortet `pending`; der Mensch sieht in der
  Steuerzentrale und als Benachrichtigung Empfänger, Betreff und Anfang des Textes und entscheidet
  mit `approvals.decide`. Der Agent bekommt **keinen** Code. TorroMail gibt den Code heute dem
  Agenten mit, eine Freigabe durch den Menschen gibt es dort faktisch nicht.
- Vorlagen „Nur lesen / Lesen und schreiben / Voll“ setzen auch Mail; Senden bleibt in allen
  Vorlagen „with approval“.
- Nicht freigegebene Konten verhalten sich wie nicht vorhanden (`not-found`).
- **Schnittstellen-Änderung:** `torro_ipc::api::Rights` bekommt `mail_accounts: Selection` und
  `send: SendPolicy`, `Area` bekommt `Mail`. Neue optionale Felder sind verträglich, brauchen
  aber deine Zustimmung, weil `Rights` festgelegt ist.

## Funktionen: Oberfläche, API, MCP

Namen nach dem Muster `bereich.verb_objekt`, MCP-Tool gleich mit `_`.

| Funktion | Oberfläche | API · Zugriff | MCP |
|---|---|---|---|
| Mail-Konto einrichten | Steuerzentrale › Accounts › Add | `accounts.connect_mail` · Admin | `accounts_connect_mail`: nimmt nur die Adresse, öffnet die Einrichtung in der Steuerzentrale; das Passwort tippt der Mensch dort (wie bei `connect_nextcloud`, Geheimnisse nie über den Agenten) |
| Standard-Absender neuer Mails (#343) | Mail-Einstellungen › Reading & writing | `settings.set_setting` mit `mail_sender` · Admin; ein Client sieht und setzt nur Konten seiner Auswahl | `settings_set_setting` |
| Anmeldung erneut versuchen (#1030) | Leiste über der Mail-Liste und Kontoeinstellungen: „Retry“ | `accounts.retry_mail_sign_in` · Admin | `accounts_retry_mail_sign_in`, immer mit Freigabe; „Neu anmelden“ bleibt **Never** (`connect_mail`, ein Passwort geht hinein) |
| Zugangsdaten prüfen und speichern (#343) | Mail-Einstellungen › Accounts, im Konto › Settings: „Test credentials“, „Save connection“ | `accounts.reconfigure_mail` · Admin, nur App-Schlüssel | **Never** (Liste Punkt 5: ein Passwort geht hinein) |
| Ordner auflisten | Mail-Seitenleiste | `mail.list_folders` · Read | `mail_list_folders` |
| Vorschläge einer Mail (#603, [vorschlaege.md](vorschlaege.md)) | Karte über der Mail: Accept · Dismiss; Glühbirne in der Liste | `mail.list_suggestions` · Read; `mail.accept_suggestion`, `mail.dismiss_suggestion` · Write | `mail_list_suggestions`, `mail_accept_suggestion`, `mail_dismiss_suggestion` |
| Termin oder Aufgabe aus einer Mail auslesen (#603) | Aktionsleiste › Torro › Task/Event, „Fill in with AI“ | `mail.extract_action` · Write | `mail_extract_action` |
| Termin aus einer Mail ohne Eintrag (#603) | Aktionsleiste › Torro › Event | `calendar.create_event_from_mail` · Write | `calendar_create_event_from_mail` |
| Arten von Vorschlägen an und aus (#603) | Mail-Einstellungen › Categorization › AI › Suggestions | `mail.list_action_kinds` · Read; `mail.set_action_kind` · Admin | `mail_list_action_kinds`, `mail_set_action_kind` |
| Suchen / Liste | Mail-Liste, Suche, Filter-Icon im Suchfeld (#336), dort die Gruppe „Archive“ ohne, mit oder nur Archiv (#476: `-in:archive`, `in:inbox OR in:archive`, `in:archive`) | `mail.search_messages` · Read | `mail_search_messages` |
| Archiv aller Konten (#993) | Mail-Fenster › Ordner › „Archiv“ (neben „Entwürfe“, ohne Zahl, nur mit Archivordner eines angezeigten Kontos; die Kontenwahl schränkt ein); der Schnellfilter „Nur Archiv“ (#476) bleibt daneben und liest das leere Suchfeld dort als `in:archive` | `mail.search_messages` mit `in:archive` ohne Ordner (wie „Entwürfe“ mit `in:drafts`) · Read | `mail_search_messages` |
| Stand des Suchindex (#136) | Suchfeld: Hinweis „12 400 von 18 000 indiziert“ (Schritt 5 von #136) | `mail.index_status` · Read | `mail_index_status` |
| Bestand und lokaler Cache (#263) | Mail-Einstellungen › Accounts, im Konto › Storage & search (#343) | `mail.account_stats`, `mail.get_cache_policy`, `mail.preview_cache` · Read; `mail.set_cache_policy` · Admin | entsprechende `mail_*`-Tools |
| Cache und Index warten (#263) | Mail-Einstellungen › Accounts, im Konto › Storage & search (#343) | `mail.start_cache_job`, `mail.control_cache_job` · Write; `mail.cache_job_status` · Read | entsprechende `mail_*`-Tools |
| Stand der Synchronisierung (#422) | Mail-Einstellungen › Accounts, im Konto: Kopf („Syncing · 3 of 12“, drehende Pfeile an „Sync now“) und Reiter „Sync“ (laufender Lauf, letzter Lauf, Tabelle je Ordner, Ausstehendes) | `mail.sync_status` · Read (ohne `after` sofort, mit `after` wartend bis zur nächsten Änderung, höchstens 25 s; nur im Arbeitsspeicher, nach dem Start leer bis zum ersten Lauf) | `mail_sync_status` |
| Übersicht (#409, #485) | Mail-Fenster: Lesebereich ohne offene Mail, „Overview“ im Pfad, im breiten Fenster auch neben „All“; nur „What comes in“ mit den Kategorien, „Details ›“ und „What's new“ | `mail.overview` · Read (je Tag und Hauptkategorie, Kategorien mit Geöffnet und je Tag `days`, häufigste Absender, Posteingang nach Alter; nur erreichbare Konten) | `mail_overview` |
| Statistik (#485) | Mail-Einstellungen › Statistics: Reiter Overview (vier Kennzahlen, „What comes in“ mit „Table“), Senders („Who sends the most“ mit Show mails, Unsubscribe…, Mute), Inbox („What is in your inbox“ mit „Show them“), Categories (Säulen der gewählten Kategorie, darunter jede Kategorie mit Anzahl, Anteil, Geöffnet); Zeitraum und Konto wie die Übersicht | `mail.overview` · Read | `mail_overview` |
| Neuigkeiten (#485) | Übersicht › „What's new“: höchstens drei, mit der App ausgeliefert, nach 90 Tagen weg; ✕ blendet für immer aus | `apps.list_announcements` · Read; `apps.dismiss_announcement` · Write | `apps_list_announcements`, `apps_dismiss_announcement` |
| Nachricht lesen | Lesebereich | `mail.get_message` · Read | `mail_get_message` |
| Unterhaltung | Lesebereich | `mail.get_thread` · Read | `mail_get_thread` |
| Anhang holen | Lesebereich | `mail.get_attachment` · Read | `mail_get_attachment` |
| Text eines Anhangs lesen (Text und PDF mit Textebene, seitenweise; #893) | Mail › KI-Knopf (der Assistent liest ihn, #892) | `mail.read_attachment` · Read | `mail_read_attachment` |
| Ablageziele und Pfad-Vorschau (#290) | Dreieck-Menü am Anhang, Einstellungen › Mail › Attachments | `mail.list_save_targets` · Read | `mail_list_save_targets` |
| Ablageziel anlegen (#290) | Einstellungen › Mail › Attachments | `mail.create_save_target` · Admin | **Never** (Liste Punkt 9: setzt immer einen Ordner) |
| Ablageziel ändern (#290) | Einstellungen › Mail › Attachments | `mail.update_save_target` · Admin; anderer Ordner nur mit dem App-Schlüssel | `mail_update_save_target` (Ordner wie gespeichert) |
| Ablageziel entfernen (#290) | Einstellungen › Mail › Attachments | `mail.remove_save_target` · Admin | `mail_remove_save_target` |
| Anhänge speichern (#290) | Dreieck-Menü, „Save all ▾“, Kontextmenü der Liste, Klick auf den Namen | `mail.save_attachments` · Write; `to: file`/`folder` nur mit dem App-Schlüssel | `mail_save_attachments` (nur Downloads oder ein Ziel) |
| Mail als PDF oder Bild speichern (#501) | Gruppe „Save“ (Diskette) der Leiste: „Save as PDF“, „Save as image“; Kontextmenü der Liste: „Save mail as ▸“ (Untermenü, je Format ein weiteres, #906) | `mail.save_message_as` · Write (gezeichnet wie im Leser, immer hell; PDF aus A4-Bildseiten, höchstens 50 Seiten; PNG höchstens 30 000 Pixel hoch; externe Bilder nur nach Settings › Privacy: alle bei „Always show“, die erlaubter Anbieter bei „Ask“, keine bei „Never show“; „Show once“ des Fensters zählt nicht, #672); `to: file`/`folder` nur mit dem App-Schlüssel | `mail_save_message_as` (nur Downloads oder ein Ziel) |
| Vollständige Mail als EML speichern (#553) | Dieselben Menüs: „Save as EML“, auch bei fehlgeschlagenem Laden des Lesetexts, sobald die Zusammenfassung bekannt ist; Downloads, „Save as…“, Ablageziele | `mail.save_message_as`, `format: eml` · Write; Vorschau `mail.list_save_targets`, `export_only: true` · Read, ohne Bodyabruf | `mail_save_message_as`, `mail_list_save_targets`; nur Downloads oder Ziel-ID |
| Filter auflisten (#339) | Einstellungen › Categorization: auf der Seite der Kategorie, die er setzt, sonst unter „Other filters“ (#481) | `mail.list_filters` · Read | `mail_list_filters` |
| Filter anlegen, ändern, ein- und ausschalten (#339) | „+ Rule“ › „Filter from a search…“ auf der Seite einer Kategorie, „New filter…“ unter Other filters, Klick auf die Zeile, Schalter der Zeile; „Create filter…“ an einer Mail, „Create filter from search…“ am Suchfeld | `mail.create_filter`, `mail.update_filter` · Admin | `mail_create_filter`, `mail_update_filter` |
| Filter entfernen (#339) | Dialog › „Delete filter“ | `mail.remove_filter` · Admin | `mail_remove_filter` |
| Treffer eines Filters zeigen (#339) | Dialog des Filters, „Finds {n} mails in Inbox now.“ | `mail.preview_filter` · Read | `mail_preview_filter` |
| Filter auf vorhandene Mail anwenden (#339) | „Also apply to the {n} existing mails“ im Dialog | `mail.apply_filter` · Admin | `mail_apply_filter` |
| Vorrang zwischen Kategorien (#481) | Tab Categories, ziehen am Griff; „Move up“/„Move down“ auf der Seite der Kategorie | `inbox.move_category` · Admin | `inbox_move_category` |
| Mail als HTML (M9) | Lesebereich der Inbox (Schalter HTML/Text, Taste `v`) | `mail.get_message` mit `include_html` · Read | `mail_get_message` mit `include_html` |
| Flags setzen | Liste, Lesebereich | `mail.set_flags` · Write | `mail_set_flags` |
| Entwurf speichern | Schreibfenster | `mail.save_draft` · Write | `mail_save_draft` |
| Entwurf weiterschreiben (#502) | Mail-Fenster › Ordner › „Entwürfe“, „Weiterschreiben“ (Taste `r`) › Schreibfenster | `mail.get_draft` · Read (nur eigene Entwürfe eines Clients) | `mail_get_draft` |
| Empfänger vorschlagen (#460) | Schreibfenster, Liste unter An, Cc, Bcc | `contacts.suggest_recipients` · Read (Mail nur mit Leserecht aufs Konto) | `contacts_suggest_recipients` |
| Papier hell/dunkel (#460) | Schreibfenster, Knopf ◐ | `settings.set_setting` mit `compose_paper` · Admin | `settings_set_setting` |
| Verschieben / Archiv | Liste, Lesebereich | `mail.move_messages` · Write (nach Trash: Delete) | `mail_move_messages` |
| Löschen | Liste, Lesebereich | `mail.delete_messages` · Delete | `mail_delete_messages` |
| Entwurf senden | Schreibfenster | `mail.send_draft` · Write + Senden-Schalter | `mail_send_draft` (antwortet ggf. `pending`) |
| Einladung beantworten (E8.3b) | Leser, Karte | `mail.respond_to_invitation` · Write + Nach außen | `mail_respond_to_invitation` (antwortet ggf. `pending`) |
| Newsletter abbestellen (#416) | Aktionsleiste › Mute › „Unsubscribe…“, Übersicht „Who sends the most“ › „Unsubscribe…“, nur mit `List-Unsubscribe` | `mail.unsubscribe` · Write + Nach außen | `mail_unsubscribe` (antwortet ggf. `pending`; bei `via: web` nur die Adresse) |
| Freigabe entscheiden | Steuerzentrale › Approvals, Benachrichtigung | `approvals.decide` · Admin | **Never** (Liste Punkt 3) |
| Agenten-Rechte | Steuerzentrale › MCP (Agenten), › API (Skripte) | `clients.*` · Admin | **Never** (Liste Punkt 2) |

Statt TorroMails Paar `prepare_*` / `confirm_action` gibt es einen Request; ob er sofort läuft
oder auf eine Freigabe wartet, entscheidet der Dienst nach den Rechten des Agenten.

## Vollständige Nachricht als EML speichern

„Save as EML“ (#553) steht nach PDF und Bild in der Gruppe „Save“ und unter „Save mail as ▸“
im Listen-Kontextmenü. Es nutzt Downloads, den vorhandenen Speicherdialog oder ein Ablageziel mit
Pfadvorschau. Die Zusammenfassung genügt, auch wenn sich der Nachrichtentext nicht anzeigen lässt.

EML ist die **unveränderte Originalnachricht**: Kopfzeilen einschließlich unbekannter und gefalteter
Felder, Text/HTML, MIME-Struktur, eingebettete Bilder und Anhänge. Der Dienst prüft ein lokales
Original anhand seiner Zuordnung, einer positiven bekannten Nachrichtengröße, Länge, SHA-256 und
Dateiende. Fehlt es oder ist es beschädigt/unbeweisbar vollständig, lädt er das Original einmal
in höchstens 64-KiB-Stücken vom Server und vergleicht UID, Größe und INTERNALDATE vor/nach dem
Abruf. Flags gehören nicht zu diesen unveränderlichen Fakten. Es werden keine externen Bilder
geladen, keine Lesemarkierung gesetzt und keine Cache-Daten geändert.

Ohne vollständige Quelle wird **nichts gespeichert**, insbesondere kein aus Lesetext nachgebautes
„Original“. Netz-/Anmeldefehler sagen, dass das vollständige Original fehlt. Pro Dienst läuft nur
ein EML-Export gleichzeitig (`busy`); die Grenze je Nachricht beträgt 998951424 Bytes (knapp 1 GB).
Größere Nachrichten werden abgewiesen, niemals gekürzt. PDF und Bild bleiben unverändert.

Dateien werden über eine private temporäre Datei (Unix 0600), vollständigen Vergleich und Sync
atomar veröffentlicht. Downloads/freie Ordner nummerieren bestehende Namen bis `(99)`; Ablageziele
verwenden ihre Schemata und KeepBoth/SkipIdentical. EML hat keinen Dateityp-Vorschlag, wohl aber
Absender-/Kategorie-Vorschläge. Nur der Speicherdialog darf eine reguläre Datei ersetzen, nie Links
oder Ordner. Fehler lassen alte Dateien unverändert und entfernen temporäre/teilweise Dateien.
Die bestehende Zielordnerprüfung bleibt; gleichzeitiger lokaler Austausch von Ordnern durch Links
ist wie bisher keine abgesicherte Transaktion.

## Anhänge ablegen

**Rückmeldung beim Speichern (#560).** Das Zielmenü bleibt bis zum bewussten Schließen sichtbar.
Rechts am angeklickten Ziel erscheint sofort eine Arbeitsanzeige; erst wenn der Dienst die endgültige
Datei als reguläre Datei (kein abschließender Symlink) mit der erwarteten Länge und allen erwarteten
Bytes geprüft hat, ersetzt ein grüner Haken die Pfeile. Das gilt für einzelne Anhänge, „Alle speichern“
und die Mail als PDF/Bild – nach Downloads, Rechnungen oder in eigene Ablageziele. Identische
Bestandsdateien zählen nach derselben Prüfung als Erfolg. Die Prüfung ist eine Momentaufnahme,
keine Zusage zur Cloud-Synchronisierung.

Fehler haben ein Fehlerzeichen mit Erklärung, Teilerfolge und gekürzte Exporte ein Warnzeichen mit
Anzahl/Details statt eines pauschalen Hakens; die vollständige Erklärung steht am Eintrag als Tooltip.
„Speichern unter …“ zeigt während der Zielwahl einen ruhigen Hinweis, nach Bestätigung die
Arbeitsanzeige am selben Eintrag, nach Abbruch einen neutralen Hinweis ohne Speicherauftrag.
Mehrfachklicks und überlappende Einzel-/Alle-Aufträge derselben Mail am selben Ziel werden gesperrt;
andere Ziele bleiben unabhängig, höchstens ein Zieldialog ist offen. Schließen oder Mailwechsel
heben laufende Sperren nicht auf; Endstände verschwinden dabei. Späte Hinweise nennen die
Ursprungsmail. Nach Abschluss oder bei geschlossenem Menü gibt es keinen Speicher-Animationstakt.

Konzept und Entscheidungen: Issue #290, Aufgaben M12 in [`tasks/mail.md`](tasks/mail.md). Ein Anhang lässt sich
öffnen, nach Downloads sichern, über „Save as…“ sichern oder in ein **Ablageziel** legen: einen Ordner mit einem
Schema für Unterordner und Dateinamen (`{year}/{month}`, `{name}.{ext}` …), einer Datumsquelle (Mail oder Datum im
Dateinamen) und Bedingungen, wann es vorgeschlagen wird (Kategorie, Dateityp, Absender). Im Mail-Fenster stehen die
Anhänge unter der Mail (breit als Kacheln im Leser, mittel und schmal als Zeilen im Fuß des Paneels), jeder mit einem
Dreieck für dieses Menü (#491).

- Die Ziele gelten für alle Konten gleich und stehen in einer eigenen Datei `<data>/mail/save-targets.json` (0600),
  nicht in `settings.json`; Klick-Aktion (`mail_attachment_click`) und Downloads-Ordner (`mail_downloads_folder`)
  sind Einstellungen.
- Einen Ordner setzt nur ein Mensch (Punkt 9 in `api.md`): Ziele anlegen, einen anderen Ordner eintragen, den
  Downloads-Ordner setzen und `to: file`/`folder` gehen nur mit dem App-Schlüssel.
- Werte aus der Mail werden bereinigt, Ordner entstehen nur durch `/` im Schema, und jeder Unterordner wird nach dem
  Anlegen aufgelöst und muss unter dem Grundordner liegen (auch bei einem Symlink darin). Fehlt der Grundordner,
  meldet der Dienst das (`not-found`).
- Es wird nie überschrieben (außer bei „Save as…“, dort hat der Dialog gefragt): „Keep both“ zählt hoch
  (`Name (2).pdf`), „Skip if identical“ speichert bei gleichem Inhalt nichts. Höchstens 50 MiB je Datei; scheitert
  eine Datei, bleiben die übrigen gespeichert.
- Darf der Dienst nicht in den Ordner schreiben (macOS fragt vor Downloads, Dokumente und Schreibtisch), antwortet
  er `forbidden` mit einem Hinweis auf die Systemeinstellungen.
- Agenten speichern nach der gewöhnlichen Schreibregel; die Freigabe nennt Betreff, Zahl der Dateien und Ziel aus dem
  Speicher des Dienstes und ist an die Mail gebunden.

## Dokument-Abläufe und Automatik (#556)

Der verbindliche Umfang und der noch laufende Integrations-/Abnahmestand stehen in
[mail-workflows.md](mail-workflows.md). Ein **Ablauf** beschreibt den begrenzten Dokumentweg,
eine **Regel** Konto, Auslöser und Bedingung; das **Ablageziel** bleibt das bestehende Ziel unter
Attachments. Ein **Lauf** protokolliert den konkreten Versuch. Das sind keine zusätzlichen Aktionen
im `MailFilter` und kein Ersatz für die bestehenden Kategorie-Filter.

Im Torro-Menü des Lesers und im Rechtsklickmenü der Liste führen dieselben Aktionen zur Einrichtung
oder Wiederverwendung. KI-Entwurf und mitgelieferte Vorlagen für direkte PDFs, Stripe-Rechnungen und
Paddle/Setapp-Kopien führen in dieselbe Prüfung. Eine Vorlage braucht keine KI und erzeugt nur einen
inaktiven, ungetesteten Entwurf, ohne Abruf, Grant oder Regel. Die lokale Vorschau lädt und schreibt
nichts; der ausdrücklich bestätigte **Test hat echte Außenwirkung und legt eine Datei ab**.
Erst danach kann gespeichert werden: Das erste Speichern schaltet den Ablauf zur bewussten
manuellen Wiederverwendung ein, erteilt aber keinen Dauergrant und aktiviert keine Regel. Manuelle
App-Klicks sind einmalige Aufträge; sämtliche clientseitigen `workflows.run` benötigen eine konkrete
menschliche Freigabe mit jobgebundenem Einmalgrant. Automatik braucht zusätzlich dauerhafte
Autorisierung (nur Mensch/App-Schlüssel) und eine aktivierte eigene Regel. Deaktivierung oder
Widerruf stoppen über die Ausführungsepoche auch bereits laufende manuelle Einmalaufträge.

Mail › Settings › Automation verwaltet Workflows, Rules und Runs. Automatik kennt neue Mail und echte
Kategoriezuweisung, unabhängig von `notify`, `\Seen` und Absenderlogos. Sie braucht bestätigte Domains
und einen geprüften Absender. Eine dauerhafte Baseline schließt Erst-/Resetbestände auch nach einem
Crash aus; nach Aktivierung werden höchstens sieben Tage nachgeholt. Altbestand nur nach Vorschau
und ausdrücklicher Auswahl, nie allein durch Einschalten. Bulk, Neukategorisierung und Automation
lösen keine weiteren Läufe aus. Queue (zwei Worker, 100 offene Jobs), persistente Deduplizierung auch
für Tests und bestätigte Wiederholungs-Generationen verhindern unbemerkte Mehrfachabrufe.

„Retrieved documents“ bleibt getrennt von Originalanhängen. Herkunft unterscheidet Anbieter-PDF
und auf jeder Seite gekennzeichnete HTML-Rechnungskopie; Paddle wird vollständig, nicht im
Anbieterlayout nachgebaut. Stylesheets und Skripte der Paddle-Seite lädt der Dienst nur als Daten:
Stylesheets werden bei jedem Lauf gegen eine Erlaubnisliste geprüft, ihr Layout und die Skripte nur
mit bekannter Prüfsumme angenommen; Skripte werden nie ausgeführt. Ändert Paddle ein Skript oder das
Layout, meldet der Lauf eine geänderte Anbieterseite, und
„Ablauf mit KI erstellen…“ an derselben Mail repariert den Ablauf (#598). Der begrenzte PDF-Containerparser unterstützt klassische Xref-Tabellen,
keine komprimierten Xref-/ObjStm-Varianten, und dekomprimiert keine Streams, Fonts oder Bilder.
Fehlende/geänderte Dateien werden sichtbar statt automatisch neu geladen; Entfernen eines Ablaufs
oder einer Regel behält Dateien und Deduplizierung. Portallogins, Browser- und Skriptautomation sowie
ein Ausbau von #260/#79 gehören nicht zu diesem Umfang.

## Filter

Issue #339, seit Issue #481 auf der Seite der Kategorie unter Einstellungen › Categorization. Ein **Filter** ist eine
gespeicherte Suche mit einer Aktion, etwa „alles von news@shop.example als Werbung einordnen“. Er ersetzt das frühere Ausblenden von Mail (Ansicht „Hidden“, „Hide“, „Show again“): Ausgeblendete Mail
war weg, ohne dass man sah, wohin. Ein Filter legt sie sichtbar dorthin, wo man sie wiederfindet. Im Notification Hub
bleibt das Ausblenden für alle anderen Quellen ([eingang.md](eingang.md#stummschalten-nach-merkmalen)).

**Was ein Filter ist** (`torro_mail::MailFilter`):

- **Bedingung:** eine Suche in der Sprache des Suchfelds (`from:`, `to:`, `subject:`, `has:attachment` …), nicht leer,
  höchstens 500 Zeichen. Ohne `in:`, weil ein Filter nur den Posteingang ansieht, und ohne `filename:`, weil die
  Namen der Anhänge beim Eintreffen nicht bekannt sind.
- **Konto:** ein Mail-Konto oder alle („All accounts“, `account` fehlt).
- **Aktionen**, mindestens eine: eine Kategorie des Katalogs setzen (`category`), als gelesen markieren
  (`mark_read`), in den Papierkorb legen (`file`: nur `{"to": "trash"}`). Mail arbeitet mit Kategorien: Ins Archiv
  oder in einen Ordner verschiebt ein Filter seit Issue #454 nicht mehr. Ein Request mit Archiv oder Ordner ist `error`
  („file only takes {"to": "trash"}“). Gespeicherte Filter verlieren ein solches Verschieben beim Lesen der Datei; bleibt
  dann keine Aktion, wird der Filter ausgeschaltet und behält seinen Platz. Eine offene Freigabe für so einen Filter
  endet als `conflict`. Der Papierkorb ist ein Verschieben, das sich dort zurückholen lässt; endgültig löscht ein Filter
  nie.
- **Schalter:** Ein ausgeschalteter Filter behält seinen Platz und wirkt nicht auf neue Mail.
- **Ablage:** nur im Dienst, in einer eigenen Datei `<data>/mail/filters.json` (0600, wie die Ablageziele), nicht in
  `settings.json` und nicht als Sieve-Regel auf dem Server. Höchstens 200 Filter. Die Kennung hat die feste Form
  `f<n>` und wird nie zweimal vergeben, damit ein alter Verweis nie einen anderen Filter trifft. Fehlt die Datei, gibt
  es keine Filter; ist sie unlesbar, bleibt sie, wie sie ist, und der Dienst antwortet `error` ohne Pfad.

**Wann ein Filter wirkt:**

- Auf **neue Mail im Posteingang**, solange Torro Workplace läuft. Bevor der Abgleich neue Mail im Notification Hub
  ablegt, laufen die eingeschalteten Filter des Kontos über sie, unabhängig von der Einstellung `notify` des Kontos.
  Gefiltert wird, was der Abgleich als neu meldet, auch Mail, die kam, während Torro Workplace nicht lief.
- **Nicht** beim ersten Abgleich eines Ordners (auch nicht, wenn der Server ihn neu nummeriert hat) und nicht, wenn
  der Dienst Verpasstes nur nachholt (`catch_up`, etwa wenn die Ablage im Hub den Meldungen des Abgleichs nicht
  hinterherkam): Diese Mail legt er ab, filtert sie aber nicht. Sie erreicht ein Filter über **Anwenden**.
- Mail, deren `Message-ID` das Konto schon in einem anderen Ordner hat, bleibt unberührt. Sie wurde in den
  Posteingang verschoben oder kopiert, nicht zugestellt, und ein Filter soll sie nicht gleich wieder hinausnehmen.
  Kopien im Archiv und in den gesendeten Mails zählen dabei nicht: Gmail legt jede neue Mail auch in „All Mail“ ab,
  das für Torro der Archiv-Ordner ist, und Mail an sich selbst oder an eine Mailingliste hat eine Kopie in Sent. Diese
  Mail wurde trotzdem zugestellt und wird gefiltert. Nur eine Kopie in einem anderen Ordner (Spam, ein eigener Ordner)
  hält den Filter ab. Die Kehrseite: Holt der Mensch Mail aus dem Archiv zurück in den Posteingang, kann ein Filter sie
  erneut verschieben; dann hilft es, den Filter enger zu fassen oder auszuschalten.
  Der Dienst sieht dafür nur seinen eigenen Speicher, nicht den Server: Verschiebt der Mensch die Mail in Torro
  zurück, kennt er sie sicher. Verschiebt er sie in einem anderen Mail-Programm und gleicht der Dienst den
  Quellordner vor dem Posteingang ab, ist die Kopie dort schon fort; dann gilt die Mail als zugestellt, und ein Filter
  kann sie wieder hinausnehmen.
- Beim Eintreffen kennt der Dienst Betreff und Adressen, meist aber noch nicht den Text. Einfache Wörter einer Suche
  prüft ein Filter bei neuer Mail deshalb nur dort. Vorschau und Anwenden durchsuchen auch den Text und können mehr
  treffen.
- Vorhandene Mail erreicht ein Filter nur über **Anwenden**, nach einer Vorschau der Treffer.

**Mehrere Filter**: Jeder passende wirkt. Als gelesen markiert, sobald einer es verlangt; in den Papierkorb, sobald
einer es verlangt (`FilterActions::of`). Die **Kategorie** entscheidet der Vorrang der festen Regeln (Issue #481,
[kategorien.md](kategorien.md#vorrang)): Passen Regeln oder Filter mehrerer Kategorien, gewinnt die Kategorie, die in
der Liste weiter oben steht; eine gemerkte Regel „Always for this sender?“ geht allen vor. Ausgeführt wird in der
Folge gelesen → Kategorie → Papierkorb.

**Folgen im Notification Hub:** Mail, die ein Filter als gelesen markiert oder verschoben hat, wird kein Eintrag,
denn der Abgleich legt nur ab, was noch ungelesen im Posteingang liegt. Setzt ein Filter nur eine Kategorie, kommt
die Mail mit der Kategorie, die nach diesem Vorrang gewinnt, in den Hub, ohne das Modell zu fragen; eine von Hand
gesetzte Kategorie bleibt ([kategorien.md](kategorien.md#vorrang)). Eine Kategorie, die nicht mehr im Katalog steht,
überspringt der Filter. Scheitert eine Aktion, schreibt der Dienst Konto und Fehlercode ins Protokoll, nie Suche oder
Betreff. Die Mail bleibt dann in diesem Punkt, wie sie kam, und bekommt einen Eintrag, wenn sie noch ungelesen im
Posteingang liegt.

**Vorschau und Anwenden:**

- `mail.preview_filter { query, account? }` zählt, was eine Suche jetzt im Posteingang findet (im Konto bzw. in allen
  erreichbaren), und nennt die fünf neuesten Mails. Sie ändert nichts.
- `mail.apply_filter { id }` wendet einen gespeicherten Filter einmal auf den Posteingang an, auch einen
  ausgeschalteten. Je Aufruf nimmt er die 500 neuesten Treffer, die noch eine seiner Aktionen brauchen: ungelesene für
  „gelesen“, Mail ohne diese Kategorie (und ohne eine von Hand gesetzte) für „Kategorie“, jede für den Papierkorb.
  Die Änderungen laufen in Stücken zu 100 über dieselben Wege wie `mail.set_flags` und `mail.delete_messages` (nur in
  den Papierkorb). Antwort `applied`, `failed` und `more`: Mit `more` bleibt noch
  etwas, ein weiterer Aufruf macht weiter. Setzt der Filter eine Kategorie, bekommt auch der Eintrag der Mail im
  Notification Hub sie, wie bei den Kategorie-Läufen; ein erledigter Eintrag und eine dort von Hand gewählte
  Kategorie bleiben.

**Rechte und Freigaben:** `mail.list_filters` und `mail.preview_filter` sind Read, alles andere ist Admin. Ein Filter
wirkt dauerhaft auf die Mail des Menschen, darum wartet bei Agenten jede Änderung und jedes Anwenden auf eine Freigabe,
nicht nur das Löschen.

- **Reichweite:** Ein Client sieht den Filter eines Kontos aus seinen `mail_accounts`, einen Filter für alle Konten nur
  mit Zugriff auf alle Mail-Konten. Jeder andere Filter gilt für ihn als nicht vorhanden (`not-found`).
- Einen Filter für alle Konten anlegen oder ändern ohne Zugriff auf alle Konten ist `forbidden`. Dasselbe gilt für
  eine Kategorie ohne Admin im Bereich `inbox` (sie wirkt wie eine Sortierregel), auch beim Anwenden eines Filters mit
  Kategorie. Der Dienst prüft das vor der Freigabe und noch einmal bei der Ausführung, ebenso Suche, Aktionen,
  Ordner und Kategorie (`error`, dann gibt es nichts freizugeben).
- **Rechte der Aktionen:** Admin auf `mail` allein reicht nicht. Weil der Dienst die Aktionen eines Filters selbst
  ausführt, braucht ein Client dazu die Rechte, die sie einzeln bräuchten: Schreiben für „gelesen“ (wie
  `mail.set_flags`), Löschen für den Papierkorb (wie `mail.delete_messages`). Sonst ist Anlegen, Ändern und Anwenden `forbidden`, vor der Freigabe und
  noch einmal bei der Ausführung.
- **Fehlende Kategorie:** Beim Ändern prüft der Dienst die Kategorie nur, wenn sie neu ist. Ein Filter, dessen
  Kategorie der Mensch gelöscht hat, lässt sich so weiter ausschalten und ändern. Beim Eintreffen und Anwenden
  überspringt er die fehlende Kategorie.
- **Vorrang:** Eine Kategorie zu verschieben (`inbox.move_category`) ändert, welcher Filter gewinnt, aber keinen Filter;
  dafür reicht seit #481 Admin im Bereich `inbox` ([kategorien.md](kategorien.md#vorrang)).
- Die Freigabe nennt den gespeicherten Filter mit der Adresse des Kontos aus dem Speicher des Dienstes, nie die Worte des Clients außer der neuen Suche: beim Ändern alt und neu, beim Anwenden „up to n“. Sie
  ist an den gespeicherten Filter gebunden, beim Anwenden auch an die n Mails, die er da fand: Hat ihn jemand
  inzwischen geändert oder findet er bis zur Zustimmung andere Mail (ein ausgeschalteter Filter findet neue Mail
  weiter), endet sie mit `conflict` und ändert nichts.
- Ins Protokoll kommen Kennung und Konto, nie die Suche oder eine Kategorie.
- Filter bleiben auf dem Rechner. Nur `mail.apply_filter` ändert Mail auf dem Server; die Tools der übrigen fünf
  Befehle sind entsprechend gekennzeichnet.

**Oberfläche:**

- **Einstellungen des Mail-Fensters › Categorization** (seit #481; die Seite „Filters“, `--settings filters` und der
  Tab „Rules & filters“ gibt es nicht mehr): Ein Filter mit Kategorie steht auf der Seite dieser Kategorie unter
  „Fixed rules“ (Chip „Search“, die Suche, Schalter, ein Klick öffnet den Dialog); „+ Rule“ › „Filter from a search…“
  legt dort einen an. Filter ohne Kategorie stehen unter „Other filters“ am Ende des Tabs Categories, mit „New
  filter…“.
- **Dialog eines Filters:** die Suche, das Konto („All accounts“), was der Filter jetzt findet („Finds {n} mails in
  Inbox now.“), dann „Set category“ mit der Kategorie, „Mark as read“ und „Move to trash“, bei einem gespeicherten
  Filter „Filter is on“ und „Delete filter“ mit Rückfrage. Eine Kategorie, die es nicht mehr gibt, heißt „Unknown
  category“.
- **Speichern** („Save filter“) wartet auf den Dienst („Saving…“): Erst wenn er den Filter gespeichert hat, schließt
  der Dialog. Lehnt er ab, bleibt er mit dem Eingegebenen offen, und die Meldung steht darüber.
- **Anwenden:** Mit „Also apply to the {n} existing mails“ (angehakt, solange die Suche nicht keine Mail findet) läuft
  der gespeicherte Filter gleich einmal; das Ergebnis steht über der Liste, „Apply to more“ macht weiter.
- **Schnell anlegen:** „Create filter…“ in der Gruppe More der Aktionsleiste einer Mail öffnet den Dialog eines neuen
  Filters mit `from:<Absender>`. „Create filter from search…“ im Filter-Menü des Suchfelds (nur mit Text im Feld)
  macht die Suche zur Bedingung, mit dem Konto, wenn die Suche auf „This account“ steht, sonst für alle Konten.

**Was mit dem Ausblenden wegfiel:** die Ansicht „Hidden“, „Hide“ und „Show again“ im Mail-Fenster, die Regeln, die
Absender, Domains oder Merkmale von Mail ausblendeten, `inbox.hide_sender`, `inbox.set_mail_shown`, das Feld `hidden`
von `mail.search_messages` und die Wirkung `hide` von `inbox.mute_item` für Mail ([api.md](api.md#versionen)). Beim
Update entfernt die Migration auf Schema 17 von `inbox.sqlite` diese Regeln und ihre Markierungen. Früher
ausgeblendete Mail steht wieder in den Listen (unter „All“). Nichts wird automatisch zu einem Filter. Ein
stummgeschaltetes Konto (`inbox.mute_source`), gemerkte Spuren und die Regeln anderer Quellen bleiben.

## Rückgängig (#614, #992)

Seit #992 gibt es einen **Verlauf**: Strg+Z (⌘+Z), `u` und „Undo“ nehmen die letzten 20 Änderungen der Reihe nach
zurück, auch nachdem ihr Hinweis verschwunden ist. Die Bestandsaufnahme unten ist auf diesen Stand gebracht; wo
#992 etwas geändert hat, steht es dabei.

Bestandsaufnahme, Stand `0f4b7842` (der Stand von main bei der Erstellung; spätere Commits können Zeilen,
Namen und Verhalten ändern, dann stimmt der Abschnitt nicht mehr), nur aus dem Code gelesen (`torroinbox/src/app.rs`, `keys.rs`,
`mail.rs`, `compose.rs`, `torro-gui/src/widgets.rs`, `torro-settings-ui`). Sie gilt für das
Mail-Fenster, das Schreibfenster und die Einstellungen hinter dem Zahnrad. „Notification Hub“ und
„App Feed“ sind nicht Teil davon; ihre Regeln stehen in [eingang.md](eingang.md).

**Kurz: Versehentlich gelöschte Mail.** Strg+Z (⌘+Z) holt sie zurück, auch wenn danach schon andere Aktionen
kamen und der Hinweis „Moved to Trash“ weg ist: Jedes Strg+Z nimmt die jüngste noch offene Änderung zurück, bis zu
20 Schritte, solange das Fenster offen ist (#992). Danach bleibt der Papierkorb des Kontos.

### Die Mechanik

- **Ein Hinweis, ein Verlauf (#992).** Nach einer Aktion zeigt das Fenster unten einen Hinweis (`Hint`) mit
  „Undo“. Geht der Hinweis (Frist, Esc, ein neuer Hinweis, auch einer ohne Rückgängig), wandert sein Rückgängig
  in den Verlauf (`App::history`, höchstens 20, `HISTORY_LEN`, nur im Speicher, nicht über einen Neustart).
  Rückgängig nimmt zuerst das Rückgängig des stehenden Hinweises, sonst das jüngste des Verlaufs. Nicht in den
  Verlauf kommen die Runde von „Focus & reply“ (`Undo::Focus`, `Undo::Removed`: eine neue Runde macht sie
  ungültig) und verworfene Vorschläge (`Undo::Suggestion`: sie gehen nach der Frist an den Kern).
- **Rückmeldung (#992):** Nach jedem Rückgängig steht „Undone: {Aktion}“ (ohne Knopf), wo nichts mehr offen ist
  „Nothing to undo“. Scheitert die Gegenaktion, sagt der Hinweis „Couldn't undo “{Aktion}”: {Grund}“; die
  Änderung ist dann aus dem Verlauf genommen, das nächste Strg+Z nimmt die davor.
- **Frist einstellbar (#992):** Ein Hinweis mit „Undo“ steht so lange, wie die Einstellung `mail_undo_seconds`
  sagt (Einstellungen › Reading & writing › Undo › „Show hint for“, 5–30 s, Standard 10 s); Hinweise ohne
  Knopf 5 s (`UNDO_FOR` = `widgets::TOAST_FOR`). Verworfene Vorschläge gehen nach derselben Frist an den Kern.
  Ein Takt von 1 s (`HINT_TICK`) nimmt den Hinweis danach weg.
- **Die Frist beginnt mit der Antwort des Kerns,** nicht mit dem Tastendruck. Archivieren, Löschen,
  Spam und Verschieben setzen den neuen Hinweis erst nach `Message::MailEdited(Ok)`. Bis dahin steht der
  alte Hinweis mit seinem Rückgängig noch da und ist nutzbar, für die neue Aktion gibt es noch keins.
  Scheitert das Verschieben, kommt der neue Hinweis nie.
- **Wege:** Klick auf „Undo“ im Hinweis; `u` in der Liste, im Lesebereich und in „Focus & reply“;
  Strg+Z, auf macOS ⌘+Z oder Strg+Z, im ganzen Fenster (`widgets::undo_key`, nicht belegbar). Strg+Z
  hört zu, solange der Hinweis ein Rückgängig anbietet, der Verlauf etwas hält oder ein Textfeld mit eigenem
  Rückgängig zu sehen ist, die Einstellungen zu sind und kein Dialog offen ist (Aufgabe, Termin, Zeitwahl,
  „Delete permanently?“, „Unsubscribe“). Hat ein Textfeld den Fokus, gehört Strg+Z dem Text (siehe Sonderfälle).
- **Esc** nimmt den Hinweis weg, aber erst, wenn nichts davor zu schließen ist (Dropdown, Menü, Schublade kommen zuerst), und nicht, solange eine Antwort gesendet wird. Sein Rückgängig bleibt im Verlauf (#992).
- **Kein Wiederherstellen.** Rückgängig hat selbst kein Rückgängig; Strg+Umschalt+Z gibt es nicht (bewusst
  weggelassen, eigenes Issue, falls gewünscht).
- **Ein neuer Hinweis ersetzt den alten, nicht sein Rückgängig (#992).** Hinweise ohne Rückgängig (`App::note`),
  etwa „This message is in the trash already.“ oder „Task created in …“, verdrängen den Hinweis, sein Rückgängig
  bleibt im Verlauf. Weiter gilt: Ein Hinweis mit Rückgängig bleibt stehen, wenn ihn ein Sendehinweis überschriebe
  (`say_sent`) oder der Hinweis „Couldn't change the mail.“ eines Verschiebefehlers (`Message::MailEdited`, nur
  bei `!can_undo`).
- **Gegenaktion über dieselben Requests (#992):** Rückgängig schickt die Gegenaktion an den Kern, nichts nur
  lokal: Verschieben, Archivieren und Löschen mit `mail.move_messages` zurück in den Ursprungsordner je Mail, je
  Konto und Ordner ein Aufruf; Gelesen/Flagge mit `mail.set_flags`; Kategorie mit `inbox.set_item_category` und,
  wenn die Änderung eine Regel „Always for {sender}“ angelegt hat, `inbox.remove_rule`. Die Kennung einer Mail
  ändert sich beim Verschieben nicht (der Kern ordnet sie nach dem Verschieben wieder zu, `move_into`), deshalb
  findet die Gegenaktion die Mail auch, wenn sie inzwischen woanders liegt. Agenten machen etwas rückgängig, indem
  sie dieselbe Gegenaktion schicken (`mail_move_messages`, `mail_set_flags`, `inbox_set_item_category`,
  `inbox_remove_rule`); einen Verlauf im Kern gibt es nicht.
- **Offline:** Die Gegenaktion verhält sich wie die Aktion selbst; erreicht sie den Server nicht, kommt die
  Fehlermeldung des Kerns im Hinweis „Couldn't undo …“.

### Mail: Liste, Lesebereich, Tastenkürzel

| Aktion | Rückgängig | Weg | Dauer | Schritte |
|---|---|---|---|---|
| Archivieren ohne Archivordner, in Drafts; Löschen im Papierkorb | nichts passiert; der Hinweis ohne Rückgängig ersetzt ein stehendes | – | – | – |
| Archivieren (`e` im Ordner, `a` im Lesebereich, Knopf „Archive“, auch vom Eintrag aus) | ja, „Archived“ (mehrere: „{n} messages archived“) | Hinweis, `u`, Strg+Z | Hinweis 10 s (einstellbar), Verlauf | 20 |
| Löschen in den Papierkorb (`#`, Knopf „Delete“) | ja, „Moved to Trash“ | wie oben; danach Papierkorb | wie oben; im Papierkorb bleibt sie, bis das Konto ihn leert (ungeklärt) | 20 |
| Als Spam verschieben (Kürzel „junk“) | ja, „Moved to junk“ | wie oben | wie oben | 20 |
| In Ordner verschieben („Move to folder“) | ja, „Moved to {folder}“ | wie oben | wie oben | 20 |
| Mehrere markierte Mails löschen, archivieren, verschieben | ja, ein Rückgängig für alle; jede Mail zurück in ihren eigenen Ordner, auch über mehrere Ordner und Konten (#992) | wie oben | wie oben | 20 |
| Flagge setzen/lösen, gelesen/ungelesen von Hand, auch für mehrere markierte Mails | ja (#992): „Marked as read“, „Flagged“ …, bei mehreren „{n} messages marked as read“ …; Rückgängig dreht die Flagge nur bei den Mails zurück, bei denen die Aktion sie geändert hat | Hinweis, `u`, Strg+Z | wie oben | 20 |
| Mail beim Öffnen als gelesen markieren | automatisch, kein Hinweis | als ungelesen markieren | unbegrenzt | – |
| „Reply later“ (`w`), „Set aside“ (`b`), „Remove from …“ | ja, `Undo::Pile` mit der Zeit, die die Mail schon auf dem Stapel lag | Hinweis, `u`, Strg+Z | 5 s | 1 |
| Nachfassen („Follow up ▸“, `s`), „Cancel follow-up“ | ja, mit Zeit und Bedingung („Only if no reply“) | wie oben | 5 s | 1 |
| Erledigt (`e` am Eintrag), In andere Spur („Move to …“, `l`), Dismiss | ja (`Edit::undo`) | wie oben | 5 s | 1 |
| Spur „Always for {source}“ | **nein**: eine Regel im Kern, die nur `inbox.remove_rule` löst | Regel in den Einstellungen löschen | – | – |
| Stumm/Verbergen („Mute“, `m`) und Quelle stumm/laut | ja, `Undo::Muted` bzw. `Undo::Mute`: entfernt die neue Regel, öffnet geschlossene Einträge, holt verschobene zurück; kein Rückgängig, wenn nichts geändert wurde | wie oben | 5 s | 1 |
| Kategorie setzen („Category ▸“, mit dem Schalter „Always for {sender}“; für mehrere markierte Mails ohne den Schalter) | ja (#992): „Filed under {category}“ (mehrere: „{n} messages filed under {category}“); Rückgängig setzt je Mail die alte Kategorie und nimmt eine dabei neu angelegte Regel „Always“ zurück; hat sie eine frühere Regel für denselben Absender ersetzt, kommt diese wieder (eine inzwischen gelöschte Regel hält das Zurücksetzen der Kategorie nicht auf). Die neue Kategorie zeigt das Fenster sofort, damit eine zweite Änderung vor dem Neuladen vom richtigen Wert ausgeht; scheitert bei mehreren Mails eine, behalten die schon geänderten ihr Rückgängig. Die zurückgesetzte Kategorie gilt danach als von Hand gesetzt (`person`), auch wenn sie vorher automatisch kam; die automatische Einordnung überschreibt sie nicht mehr. **Kein Rückgängig**, wenn eine Mail vorher keine Kategorie hatte: der Kern kann eine Kategorie setzen, aber nicht entfernen | Hinweis, `u`, Strg+Z | wie oben | 20 |
| Neu einordnen („Re-categorize“) | **nein** | – | – | – |
| „Make task“, „Make event“ | **nein**: Hinweis „Task created in …“ / „Event created in …“; Zurücknehmen wäre Löschen in der Aufgaben- bzw. Kalender-App | dort löschen | – | – |
| Vorschlag auf der Karte verwerfen („Dismiss“) | ja, „Suggestion dismissed“; die Karte geht erst nach Ablauf der Frist an den Kern (`send_dismissals`) | wie oben | 5 s | 1 |
| „Delete permanently“ | **nein**, stattdessen Rückfrage „Delete permanently?“ | – | – | – |
| „Unsubscribe“ | **nein**, stattdessen Rückfrage; die Mail an den Absender ist raus | – | – | – |
| „Not fraud“ im Band einer Mail | **nein**; der Absender gilt ab jetzt als vertrauenswürdig | Absender in den Einstellungen („Phishing“) entfernen | – | – |
| Anhang speichern, Mail als EML speichern | **nein** (Hinweis mit „Show in folder“ statt „Undo“); Speichern ändert nichts an der Mail | Datei löschen | – | – |

### Fokus & Antworten

- **Antwort verwerfen:** Wer in „Focus & reply“ etwas getippt hat und die Runde verlässt, bekommt
  „Reply discarded.“ mit Rückgängig (`Undo::Focus`): die Runde kommt an ihre Stelle zurück, mit allen
  Antworten. Das gilt nicht, wenn inzwischen eine neue Runde läuft; eine neue Runde macht das alte
  Rückgängig ungültig.
- **Aus „Reply later“ entfernen** in der Runde: ja, `Undo::Removed` – die Mail kommt auf den Stapel
  und, solange die Runde läuft, mit ihrem Text an ihren Platz.
- **Während eine Antwort gesendet wird**, ist Rückgängig gesperrt (`holds_round`): `u`, Strg+Z, Klick
  und Esc tun nichts. Der Hinweis bleibt stehen und bekommt nach einem erfolgreichen Senden seine volle Frist neu. Scheitert das Senden oder gibt die Runde nach `SEND_TIMEOUT` auf, ist die Frist nicht erneuert: war sie schon um, geht der Hinweis mit dem nächsten Takt. Ein Strg+Z/`u` bei laufender Runde und gesperrtem Hinweis tut nichts. Nach einem Sendefehler mit geschlossener Runde bietet der Hinweis dasselbe Rückgängig (`Undo::Focus`) an, die Runde dieser Mail mit Text. Läuft schon eine Runde, verbraucht ein Rückgängig `Undo::Focus` wortlos.
- **Senden selbst** lässt sich nicht zurücknehmen; es gibt keine Frist „Senden rückgängig“.

### Schreibfenster

- **Strg+Z im Text (seit #969):** Squires Verlauf (Strg+Z, Umschalt+Strg+Z; macOS ⌘Z, Umschalt+⌘Z) und die Knöpfe
  „Undo“ und „Redo“ der Werkzeugzeile; er gilt für Text, Formate, Bilder im Text und Einfügungen. Er gilt nicht für die
  Felder An, Cc, Bcc und Betreff; dort tut es der Verlauf des Feldes.
- **Absichern zusätzlich:** Das Fenster speichert nach wenigen Sekunden einen Entwurf (`AUTOSAVE`) und fragt beim
  Schließen mit ungespeicherten Änderungen: „Discard changes“, „Save draft“ oder weiterschreiben.
- **Empfänger-Chip entfernen (✕), Anhang entfernen (✕):** sofort, ohne Rückfrage und **ohne**
  Rückgängig; neu hinzufügen ist der Weg zurück.
- **Bild entfernen:** ohne Rückfrage, mit Rückgängig (das Bild bleibt bis zum Schließen im Dienst).
- **Entwurf verwerfen** im Mail-Fenster ist „Löschen“ (Papierkorb, 5 s Rückgängig, siehe oben).
- **Zu großer Text:** Ein Text über `MAX_BODY_BYTES` wird nicht gespeichert und nicht gesendet; das Fenster meldet „The message is too large. Shorten it before saving or sending.“ und behält den Text. Ein Einfügen über 1 MiB wird abgelehnt („The message is too large to paste more text.“).

### Einstellungen (Zahnrad des Mail-Fensters)

Die Einstellungen kennen kein Rückgängig-Muster. Sie arbeiten mit Rückfrage vor dem Löschen und mit
Knöpfen „Save“/„Cancel“/„Discard“. Die Felder und alle Schaltflächen behalten ihre Tasten für sich
(Strg+Z des Mail-Fensters ist hier aus, `on_entries`).

| Bereich | Verhalten |
|---|---|
| Konto entfernen | Rückfrage „Remove this account?“, danach nicht rückgängig (Zugangsdaten und lokale Kopie weg) |
| Verbindung, Signatur, Lesen, Anhänge (Klickverhalten, Ordner) | gespeichert mit „Save …“ (Verbindung, Signatur); nicht Gespeichertes wirft „Discard“/„Cancel“ weg; ein gespeicherter Wert hat kein Rückgängig |
| Speicherziel löschen | Rückfrage „Delete this save target?“ |
| Kategorie entfernen | „Remove…“ fragt, wohin die Mails gehen; „Remove category“ ist erst mit gewählter Ersatzkategorie aktiv; danach nicht rückgängig |
| Regel löschen / Filter löschen | Rückfrage „Delete this rule?“ / „Delete this filter?“ („Mail it filed keeps its category.“) |
| „Remove categories from all mail“ | Rückfrage; läuft als Auftrag mit „Cancel“; bereits entfernte Kategorien kommen nicht zurück |
| „Sort existing mail“ | Auftrag mit „Pause“ und „Cancel“; was schon einsortiert ist, bleibt |
| Backup / Wiederherstellen | eigene Schritte mit Bestätigung („Restore mail“); „Cancel backup“ bricht ab |
| Abläufe, Rechte, Regeln der Dokument-Abläufe | nur Anfragen an den Kern, kein Rückgängig |
| Seite der Kategorie/Regel verlassen mit Änderungen | Rückfrage „Discard changes?“ |

### Sonderfälle

- **Mehrere Mails auf einmal (#904, #992):** Das Kontextmenü markierter Mails bietet Archivieren, Später
  beantworten, Beiseitelegen, „Move to folder…“, Löschen, „Category…“, gelesen/ungelesen und Flagge („…“: die
  Liste öffnet an Stelle des Menüs). Jede
  Sammelaktion hat **ein** Rückgängig für alle; es merkt sich je Mail den Ursprungsordner bzw. den alten Wert,
  auch über mehrere Ordner und Konten (beim Löschen fehlte es früher bei verschiedenen Ordnern). Eine Mail ohne
  bekannten Ordner (Mail eines Eintrags) liegt im Posteingang ihres Kontos und kommt dorthin zurück. Mails im
  Papierkorb fallen beim Löschen still aus der Auswahl; bleibt keine, gibt es nur einen Hinweis. Spam gibt es nur
  für eine Mail.
- **Aktion während einer laufenden Antwort:** Solange gesendet wird (`holds_round`), sind Rückgängig,
  Ansichtswechsel, neue Runde, Seitenleiste, Menüs, Tasten, Suche und Einstellungen gesperrt. Davor,
  beim Tippen, löst jede andere Aktion den Hinweis ab (siehe „Die Mechanik“).
- **Wechsel der Ansicht oder des Ordners:** Der Hinweis bleibt stehen, auch Strg+Z wirkt weiter.
  Er endet nur nach 5 Sekunden, mit Esc, durch eine neue Aktion – und der Hinweis „Reply discarded.“
  durch eine neue Runde. Rückgängig holt die Mail in ihren alten Ordner, nicht in die Ansicht, in der
  man gerade ist.
- **Hinweis überschrieben:** siehe „Die Mechanik“; archiviert man zwei Mails nacheinander, holt `u` erst die
  zweite und beim nächsten Mal die erste zurück (#992).
- **Archivieren am Eintrag:** Der Hinweis öffnet die Einträge der Mail wieder und setzt ihr
  Nachfassen zurück (`Undo::Mail` mit `reopen` und `follow`).
- **Fehler beim Verschieben:** Die Mail kommt mit dem nächsten Laden zurück; der Hinweis „Couldn't
  change the mail.“ ersetzt ein stehendes Rückgängig nicht.
- **Strg+Z in Textfeldern des Mail-Fensters (#992):** Das Fenster fragt bei Strg+Z, welches Feld den Fokus hat
  (`find_focused`). Im Suchfeld und im Antwortfeld von „Focus & reply“ nimmt Strg+Z den Text einen Schritt zurück
  (`TextBack`: was innerhalb einer Sekunde getippt wird, ist ein Schritt; ein Einfügen ebenso); die Mail-Aktion
  bleibt unberührt. Ein anderes Feld (z. B. „Ask AI“) behält die Taste; ohne Feld mit Fokus wirkt Strg+Z auf den
  Verlauf der Mail-Aktionen.
- **Strg+Z im Schreibfenster:** tut nichts (eigenes Fenster, kein `undo_key`).

### Lücken und Vorschläge

| Nr. | Aktion | Heute | Vorschlag |
|---|---|---|---|
| 1 | Alle Aktionen | **erledigt (#992):** Verlauf der letzten 20 Aktionen, Strg+Z geht rückwärts; ohne Wiederherstellen | Wiederherstellen (Strg+Umschalt+Z) als eigenes Issue, falls gewünscht |
| 2 | Hinweis überschrieben | **erledigt (#992):** das ältere Rückgängig bleibt im Verlauf, auch bei Hinweisen ohne Rückgängig | – |
| 3 | Strg+Z im Suchfeld/Antwortfeld | **erledigt (#992):** Strg+Z nimmt dort den Text zurück | – |
| 4 | Text-Editor und Felder (Schreibfenster, Suche, Antwort) | kein Strg+Z | Eigener Rückgängig-Verlauf für `text_editor::Content`; mindestens für das Schreibfenster |
| 5 | Flagge, gelesen/ungelesen | **erledigt (#992):** Hinweis mit Rückgängig, auch für mehrere | – |
| 6 | Kategorie setzen | **erledigt (#992):** „Filed under {category}“ mit Rückgängig; ohne vorherige Kategorie kein Rückgängig; die zurückgesetzte Kategorie gilt als von Hand gesetzt | Kern: Kategorie einer Mail wieder entfernen bzw. auf „automatisch“ zurücksetzen können, dann auch dafür |
| 7 | Mehrfachauswahl | **erledigt (#904, #992):** Archivieren, Verschieben, Löschen, Kategorie, Flagge, gelesen für die Auswahl; Rückgängig je Mail mit eigenem Ursprungsordner bzw. Wert | Spam für die Auswahl |
| 8 | „Always for {source}“ und „Always for {sender}“ | kein Rückgängig | Hinweis mit „Undo“, das die Regel entfernt (`inbox.remove_rule`, wie bei Mute) |
| 9 | „Delete permanently“, „Unsubscribe“, „Not fraud“ | nicht rückgängig | „Delete permanently“ lieber ganz in den Papierkorb legen; bei „Not fraud“ den Absender wieder entfernen können |
| 10 | Empfänger/Anhang entfernen (Schreibfenster) | sofort weg | Hinweis „Removed“ mit Rückgängig oder Strg+Z für die letzte Änderung (siehe 1) |
| 11 | Frist | **erledigt (#992):** Hinweis mit Rückgängig einstellbar 5–30 s (Standard 10 s), danach Strg+Z über den Verlauf; weiter ab Antwort des Kerns | – |
| 12 | Papierkorb | wie lange der Papierkorb Mail behält, regelt das Konto; die App zeigt es nicht | Ungeklärt: Aufbewahrungsdauer im Papierkorb nennen oder einstellen |
| 13 | Entwurf | Autosave, kein Verlauf der Fassungen | Ältere Fassungen des Entwurfs; erst nach 1 und 4 sinnvoll |

## Verhältnis zu TorroMail

| Weg | Folge |
|---|---|
| **A: getrennt weiterführen (entschieden 2026-10-12)** | TorroMail bleibt eigenständig mit eigenem MCP-Server. Die Suite hat Mail im Kern, `torroworkplace mcp` bietet eigene `mail_*`-Tools. Zwei Kontenspeicher, zwei Rechtemodelle, bewusst getrennt |
| B: Suite übernimmt | Mail kommt in den Kern, TorroMail wird eingestellt |
| C: TorroMail-Crates als Bibliothek | Synchroner Client, eigenes Rechtemodell, eigene Pfade: passt nicht zum Kern, bindet zwei Repos aneinander |

**Übernahme:** Findet die Steuerzentrale `~/.local/state/torromail/state.json` (macOS
`~/Library/Application Support/TorroMail`), bietet sie einmal an: „Use 3 accounts from
TorroMail?“. Übernommen werden Server, Benutzer, Anzeigename. Das Passwort holt der Kern nach
Zustimmung aus dem Schlüsselbund-Eintrag `TorroMail/<id>` und legt es unter `torroworkplace` ab.
Agenten werden **nicht** übernommen, sondern über den Assistenten (A.7) neu gekoppelt, damit
jeder mit Rechten nach dem neuen Modell startet. TorroMail behält seine Konten; nichts dort wird
geändert oder gelöscht.

## Reihenfolge

| Schritt | Inhalt | Braucht |
|---|---|---|
| **M1 Mehrere Konten** | `AccountKind::Mail`, Konten-Liste statt erstes Konto, PIM nach Konto geschlüsselt, Sammlungs-Kennungen mit Konto, Konto-Gruppen in Kalender und Aufgaben | – |
| **M7a Kalender und Aufgaben aus Mail-Konten** (vorgezogen 2026-10-11) | CalDAV-Konto mit Dienstsuche (RFC 6764, bekannte Anbieter), Assistent, Prüfung mit echten Anbietern, Übernahme aus TorroMail – ohne Mail-Kern. Aufgaben: [tasks/mail.md](tasks/mail.md) M7.1–M7.4 | M1 |
| **M2 Mail-Kern** | `torro-mail`, `torro-mail-imap`, Discovery, Ordner-Rollen, SQLite/FTS5, Sync mit IDLE | M1 |
| **M3 Befehle** | Requests, Katalog (Bereich Mail), MCP-Tools, `Rights` erweitert | M2 |
| **M4 Freigaben** | A.3 (Dienst) und A.8 (Oberfläche), Senden über Freigabe | M3 |
| **M5 Mail-App** | Breit/Mittel/Schmal/Mini, Schreibfenster, `--account` | M3 |
| **M6 Rechte von Agenten (API und MCP)** | A.6/A.7 mit Mail, TorroMail-Übernahme | M3, M4 |
| **M7 Dienste derselben Domain** | CardDAV beim Mail-Konto finden, Einladungen beantworten (CalDAV ist mit M7a vorgezogen) | M2, M7a |
| später | Sieve (Filter auf dem Server, Abwesenheit; Filter im Dienst gibt es seit #339, siehe „Filter“), Kontakte-App, OAuth Google/Microsoft (braucht registrierte Client-IDs, bei TorroMail auch noch offen), JMAP | |

Aus jedem Schritt werden Aufgaben in `docs/tasks/mail.md` (Präfix `M`), wenn das Konzept
freigegeben ist. M1 steht in [tasks/github.md](tasks/github.md), M7a schon in
[tasks/mail.md](tasks/mail.md).

## Entscheidungen (2026-10-12)

1. ~~Kontenleiste~~: keine Leiste (siehe oben).
2. **Zuschnitt:** Mail ist eine Quelle im Eingang (`torroinbox`), keine eigene App (Weg A in
   [eingang.md](eingang.md)). Ordner, Lesen und Schreiben kommen in den Eingang.
3. **TorroMail läuft parallel weiter.** Die Suite bekommt eine eigene, vollständig integrierte
   Mail-Anbindung (Kern, `mail_*`-Tools in `torroworkplace mcp`). TorroMail bleibt eigenständig mit
   eigenem MCP-Server; es gibt keinen gemeinsamen Code. Die Übernahme der Konten (M7.4) ist eine
   Abkürzung beim Einrichten, kein Abschied von TorroMail.
4. **Fehlende Ordner legt der Kern an**; ein Auswahlfeld nur bei zwei Kandidaten mit Inhalt.
5. **Senden** über den Schalter „Nach außen“ (never / with approval / free), Voreinstellung
   „with approval“ in allen Vorlagen. `Rights`, `Area` und `AccountKind` werden dafür erweitert
   (freigegeben).
6. **Lesen für Agenten** ja/nein je Konto (Stufe im Bereich Mail), ohne „nur Kopfzeilen“.
7. **Bibliotheken:** `mail-parser`, `mail-builder`, `lettre`, alles über rustls. **IMAP** ist eine eigene,
   kleine Schicht auf tokio und rustls (entschieden 2026-10-12 nach M2.3): `async-imap` kann `XLIST` und
   `NAMESPACE` nicht lesen, liefert Antwortcodes wie `[AUTHENTICATIONFAILED]` nur als Text und kann in IDLE
   abstürzen.
8. **Mail wird als HTML gezeigt** (entschieden 2026-10-14, ersetzt „HTML nur als Text“ aus M2.4/E4.2).
   Der Kern hebt den HTML-Teil bereinigt auf (ohne Skripte, Formulare, Frames, Objekte und
   Ereignis-Attribute; Stile bleiben) und gibt ihn mit `include_html` heraus. Gezeigt wurde er zuerst in einem
   **eigenen Fenster mit System-Webview** (M9.2, wry: WebKitGTK unter Linux, WKWebView unter macOS, WebView2
   unter Windows), weil Iced kein HTML zeichnet und sich unter Wayland keine Webview in ein Iced-Fenster
   einbetten lässt. *Geschichte:* Das Fenster gilt nicht mehr, Entscheidung 9 ersetzt es; mit M9.9 ist es
   samt WebKitGTK entfernt. Es bleibt: keine Skripte (Bereinigung im Kern), Links öffnen im Standard-Browser.
   *Geschichte:* Externe Bilder wurden zuerst immer geladen, wie bei Gmail oder Apple Mail. **Seit #672 lädt
   das Fenster sie nur, wie Settings › Privacy es sagt** (`docs/settings.md`, Abschnitt „Privacy“), weil das
   dem Server der Bilder verrät, dass und wann die Mail gelesen wurde: bei „Always show“ alle, bei „Never show“
   keine (auch keine neuen Absender-Logos), bei „Ask“ (Standard) die Bilder erlaubter Anbieter. Als Anbieter
   zählt der Server der Bilder, nach seiner Domain, nicht der Absender. `mail.get_message` nennt dafür im Feld
   `external`, was das HTML laden würde (`all`, `load` und die noch offenen Anbieter in `ask`, je mit ihren
   Hosts); das Fenster lädt nur von diesen Hosts, auch bei Weiterleitungen (`torro_htmlview::Web`). Für offene
   Anbieter steht unter dem Kopf der Mail eine Rückfrage: „Images from <Anbieter> are not loaded.“ mit
   „Show once“ (nur diese Mail, solange sie offen ist; nichts wird gespeichert), „Always allow …“ und „Never
   for …“ (`settings.set_setting privacy_provider`); bei mehreren Anbietern „Images from 3 providers are not
   loaded.“ mit den Namen und „Always allow these“ / „Never for these“. Was das Erkennen der Hosts übersieht,
   lädt das Fenster nicht. Eingebettete Bilder (`cid:`) liefert der Kern über
   `mail.get_attachment`. Agenten bekommen weiter den Text und das HTML nur, wenn sie es ausdrücklich
   anfordern; es bleibt `untrusted`.
9. **HTML steht im Lesebereich, nicht in einem eigenen Fenster** (entschieden 2026-10-15, ändert das Fenster
   aus Entscheidung 8). Blitz zeichnet die Mail direkt in Iced (Weg 2 aus dem Versuch M9.4), überall gleich und
   ohne Systempakete; das eigene Fenster und damit WebKitGTK sind entfernt (M9.9). Damit Blitz typisches Mail-HTML richtig
   zeichnet, schreibt die Bereinigung im Kern alte Attribute (`cellpadding`, `border`, `<font>` …) in CSS um.
   Bilder lädt die Bibliothek über rustls (`reqwest`), nicht über `blitz-net` (OpenSSL). Zwei Einstellungen:
   **Ansicht** HTML (Voreinstellung) oder Text, im Lesebereich jederzeit umschaltbar; **Farben der Mail** wie
   die App (Voreinstellung, also System/Hell/Dunkel), hell oder dunkel – nur für den Inhalt der Mail, weil
   dunkel umgefärbte Newsletter oft schlechter aussehen und man das abschalten können muss.
10. **Das Schreibfenster ist ein Webview-Fenster mit Squire** (entschieden 2026-11-23, Issue #969, nach dem Versuch
   #917 in [research.md](research.md) Abschnitt 9; ändert nichts an Entscheidung 9, denn der Lesebereich bleibt Blitz).
   Der selbstgebaute Iced-Editor (gestapelte Textfelder, sichtbare Markdown-Zeichen, Bild-Blöcke) hatte kein
   Rückgängig, keine Auswahl über Bilder und unter Wayland keine Datei-Drops; ein Rich-Text-Widget in Iced wäre ein
   Eigenbauprojekt ohne Vorbild (Weg B) gewesen. Gewählt ist Weg A: tao/wry mit der Webansicht des Systems und dem
   Editor Squire (MIT, 18 KB gzip, schreibt Mail-HTML) mit DOMPurify, beides mit dem Programm ausgeliefert. Weil sich
   unter Wayland keine Webview in ein Iced-Fenster setzen lässt, ist das ganze Schreibfenster die Seite; der Dienst
   hält den Entwurf. Verworfen: TipTap (ProseMirror-Modell, HTML nur Import/Export, mehr Umbau; erst bei Tabellen oder
   Zusammenarbeit im Editor überlegenswert). Der alte Editor wurde gelöscht, nicht hinter einem Schalter behalten.
   WebKitGTK kommt damit auf Linux zurück in `torroinbox` (Bau und Laufzeit, siehe oben); Windows braucht WebView2.
   Entwürfe und Versand ändern sich nicht (HTML mit `cid:`-Bildern, `DraftAttachment::Image`): jeder gespeicherte
   Entwurf öffnet weiter, Reintext-Entwürfe als Absätze. Keine neuen Requests, keine neuen Befehle im Katalog, keine
   neuen MCP-Tools: Das Fenster spricht dieselben Befehle wie zuvor (`docs/api.md`).

Aufgaben: [tasks/mail.md](tasks/mail.md) (M2–M5, E4, M9).
