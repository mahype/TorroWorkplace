# TorroWorkplace · Inhaltskarten: drei Beispiellayouts

Stand 26.11.2026, Entwurf des Designers. Nichts gepusht, nichts kommentiert. Beispieldaten und Bilder sind Platzhalter, Oberflächentexte englisch wie in der App (`tr()`).

## 1. Was die Issues verlangen

Quellen (read-only gelesen): `docs/inhaltskarten.md`, `docs/prototypes/inhaltskarten/index.html` (Linear-Stil-Entwurf), Issues #784, #791–#795, #799, #800.

- **#784 (Themen-Issue):** Webseiten, Mails, Termine, Aufgaben, Notizen, Kontakte, Fotos, Dateien, Links auf eigenen Server, GitHub, Videos, Landkarten, PDFs und MCP-Ergebnisse erscheinen im Assistenten, bei Bots und im Chat mit Leuten **überall gleich** als Karte. Erste Welle (#785, #786, #797, #789, #790) ist laut Plan gebaut, #791–#795, #799, #800 sind zweite Welle oder warten.
- **Feste Bausteine (Doku „Gemeinsame Gestalt“), gelten für jede Variante:** Kopf (Symbol der Art, Quelle, `untrusted`; Quelle nie weglassen) · Bild (höchstens eines, 16:9 Video, sonst 3:2, fehlt es: Symbol der Art) · Titel (eine Zeile) · höchstens drei Zusatzzeilen mit Symbol · ein Haupt-Knopf (`Open …`) und höchstens drei weitere · Kurzform (eine Zeile, 40 hoch) · Zustände (Laden, Nicht erreichbar, No longer available, Privacy-Frage).
- **Grenzen:** 1–3 Treffer volle Karten, 4–10 Kurzformen, ab 11 ein Satz mit „Show all“. Im Chat mit Leuten bis zu 3 Karten je Nachricht, nur Knöpfe, die nichts schreiben.
- **Inhalt je Art („Zeigt“):**
  - #791 Datei/Vorschau-Anbieter: Name, Größe, Art, Bild oder Symbol der Art.
  - #792 Video: 16:9-Bild, Abspielzeichen, Titel, „Open on YouTube“, Player.
  - #793 Landkarte: Ort, Bild nur mit Schalter `maps`, sonst Ort und Symbol.
  - #794 PDF: Titel, Seitenzahl, Größe; erste Seite erst nach Renderer-Entscheidung, bis dahin Symbol.
  - #795 MCP-Bild: nur Titel, Kurztext, ein Bild, Kopf „From <Name> (external, untrusted)“.
  - #799 Notiz: Titel, Kategorie, Textanfang. Foto/Album: Bild, Datum, Ort (ohne Recht „Bildinhalte“ kein Bild). Wartet auf Notizen/Fotos im Kern.
  - #800 geteilt im Chat: Termin, Aufgabe, Mail, Kontakt als empfangene Karte.
  - Weitere Zeilen der Liste: Mail (Absender, Betreff, Datum, Textanfang), Mail-Vorschlag (Accept/Dismiss), Mail-Entwurf (Review/Send), Termin (Kalenderblatt, Ort, Teilnehmer, Überschneidung), Aufgabe (Fälligkeit, Priorität, Liste, Done), Kontakt (Foto, Name, Firma, eine Angabe), Nextcloud-Datei, GitHub (Nummer, Titel, Repo, Zustand), Zitat (Absender, Unterhaltung, Zeit, Textanfang).
- **Nicht geändert:** Prinzip (Rahmen, Reihenfolge der Bausteine, Bildregel, Zeilen- und Knopfgrenzen), Kartenbreite folgt dem Fenster wie bisher (Entwurf zeigt 460 / 400 / 320 px).

## 2. Die drei Varianten

Gleicher Rahmen (raised, Rand `line_strong`, Innenrand `panel_padding`, Teileabstand wie `card_gap`), Inter, Rot nur als Akzent, Radius 4, Dichtestufen Comfort/Standard/Dense über die Werte aus `design.toml` (Innenrand 20/16/12, Knopfhöhe `control_sm` 40/36/30). Bei den Varianten ändert sich, **was** auf der Karte steht und **wo**.

| | A · Minimal | B · Informationsreich | C · Handlungsorientiert |
|---|---|---|---|
| Idee | Eine ruhige Zeile: Kachel, Titel, genau eine Zusatzzeile, Quelle klein darunter. | Alles Wichtige auf einen Blick: Kopf mit Quelle und Zeit, bis zu drei Zeilen mit Symbol, Status-Marke. | Die Karte ist ein Angebot zum Handeln: wenig Text, darunter eine abgesetzte Knopfleiste. |
| Kopf | Quelle (+ `untrusted`) als graue Zeile unter dem Titel | eigene Zeile oben, Zeit rechts | eigene Zeile oben, Zeit rechts |
| Bild | nur ein echtes Bild (Webseite, Video, Landkarte, Foto, MCP, Nextcloud) oben; sonst Kachel mit Symbol links | wie Prinzip, Bild oben im Innenrand, Symbol-Fall als Bildfläche | Bild randlos ganz oben; Symbol-Fall als Bildfläche |
| Zeilen | 1 | bis 3 | bis 2 (+ Hinweisband bei Termin-Überschneidung) |
| Knöpfe | nur Haupt-Aktion als Pfeil-Knopf (Tooltip „Open in mail“); Rest im Detail | Haupt-Knopf + bis zu 2 leise Knöpfe | Haupt-Knopf über die ganze Breite in der Fußleiste; Entscheidungen (Send, Accept) in Rot |
| Aufgabe | Kachel + Fälligkeit/Priorität | Zeilen für Fälligkeit, Priorität, Liste, Knopf „Done“ | Checkbox „Mark as done“ direkt am Titel |
| Höhe (Mail, Standard) | ca. 112 px | ca. 206 px | ca. 219 px |

## 3. Dateien

Im Repo liegen die HTML-Dateien neben dieser Datei, die gerenderten Bilder im Zweig `pr-assets/791` mit dem Präfix
`791-mock-` (sie gehören nicht in den Quellbaum). Die Namen unten sind die des Entwurfs, ohne Präfix.

- HTML (hier im Ordner): [`variante.html`](variante.html)`?v=a|b|c&theme=dunkel|hell&density=dicht|standard|luftig&w=460`,
  [`vergleich.html`](vergleich.html)`?theme=…&w=400&ids=mail,event,…`
- Vergleich (alle drei nebeneinander, 6 Arten): `vergleich-dunkel.png`, `vergleich-hell.png`
- Vergleich Dichtestufen: `vergleich-dicht-dunkel.png` (Dense), `vergleich-luftig-hell.png` (Comfort)
- Schmale Fenster (Karte 320 px): `vergleich-schmal-hell.png`
- Karten mit Entscheidung und Sonderfälle: `vergleich-aktionen-dunkel.png`
- Alle Arten je Variante (17 Karten, Zustände, Kurzform, Chat mit Leuten), hell und dunkel: `a-minimal-{hell,dunkel}.png`, `b-informationsreich-{hell,dunkel}.png`, `c-handlungsorientiert-{hell,dunkel}.png`
- Prüfskript `shots.py` (Playwright) und `build_sprite.py` liegen beim Designer und nicht im Repo: es sind seine
  Werkzeuge, keine Prototyp-Dateien.

## 4. Regeln, wie eingehalten

- Nichts abgeschnitten: nichts ragt aus der Karte; Titel und Zeilen sind eine Zeile mit „…“ erst, wenn sie nicht passen, jede mit vollem Text im Tooltip; Textanfänge laufen über höchstens zwei Zeilen mit Tooltip. Der Textanfang einer Mail endet im Beispiel selbst auf „…“, weil der Kern nur den Anfang liefert; das Ganze steht hinter „Open in mail“.
- Kein versteckter Inhalt: es gibt keine Scrollbereiche in den Karten.
- Checkbox statt Schalter (Aufgabe in C). Der Landkarten-Schalter `maps` kommt in den Karten nicht vor.
- Bei schmaler Karte (320 px) rutschen Kennzeichnung `untrusted` und Zeit unter die Quelle statt sie zu verdrängen.

## 5. Abweichungen und Annahmen (bitte beachten)

1. **Radius:** Der bestehende Entwurf `index.html` zeichnet Karten mit Radius 10 (Linear-Stil), `design.toml` und die Vorgabe sagen 4. Ich habe 4 genommen, auch für Marken (statt Pillen) und Knöpfe.
2. **Knopfhöhe:** Statt 28 px des alten Entwurfs `control_sm` aus den Dichtestufen (36 Standard).
3. **Symbol-Fall bei A:** A zeigt bei fehlendem Bild (PDF, Landkarte ohne `maps`) die Kachel links statt einer leeren Bildfläche, das ist die einzige Abweichung vom Bildbaustein; B und C halten sich strikt daran.
4. **Zeilenhöhen** der Zusatzzeilen (24/28/32) und die Fußleiste in C sind Annahmen des Mockups, nicht aus dem Code gelesen.
5. Nicht gezeigt, weil die Doku sie nicht festlegt: Issue-Entwurf (geplant), Album-Titelbild-Raster, Player-Fenster.

## 6. Empfehlung

**C als Grundlage, mit der Kurzform von A für Listen.** Eine Karte im Assistenten soll etwas auslösen; C hält den Knopf immer an derselben Stelle (unten, volle Breite) und zeigt trotzdem nur zwei Zeilen, damit es nicht voll wirkt. Rot bekommt nur der Knopf, bei dem ein Mensch etwas entscheidet (Send, Accept). B liefert das meiste, wird aber bei Aufgabe und Termin vier Zeilen hoch und passt schlecht, wenn im Chat drei Karten nebeneinander stehen. A ist am ruhigsten und passt zu den Listen mit 4–10 Treffern.

## 7. Fragen an Sven – am 26.11.2026 beantwortet

Beide Fragen hat Sven am 26.11.2026 um 23:34 Uhr entschieden (Kommentar an Issue #791):

1. Soll der Knopf auf jeder Karte immer sichtbar sein (C), oder reicht dir ein kleiner Pfeil und ein Klick auf die ganze Karte (A)?
   → **C als Grundlage**, für Listen die Kurzform von A.
2. Darf der Knopf rot sein, wenn du etwas entscheiden sollst (zum Beispiel „Send“ bei einem Mail-Entwurf oder „Accept“ bei einem Terminvorschlag)? Alle anderen Knöpfe bleiben grau.
   → **Ja**, rot nur dort; alle anderen Knöpfe grau. Dazu: Radius 4, Knopfhöhe 36 px im Standard.
