# Interaktionsleiste (Issue #899) – Konzept v3

Stand: 26.11.2026. Grundlage sind Svens Änderungswünsche vom 26.11.2026, 22:50 Uhr. Die Version v2 (`../konzept.md`, `../mockup.html`) bleibt unverändert liegen.

> **Freigegeben:** Sven Wagener hat Entwurf v3 am 10.12.2026 um 11:03 MEZ freigegeben, einschließlich aller unten als „Vorschlag, Svens Freigabe steht aus“ markierten Entscheidungen (E1–E13), und die Umsetzung beauftragt (#899).
>
> **Im Repo liegt eine Auswahl:** `png/` enthält 18 der rund 90 Bilder (Übersichten, Mail hell und dunkel, Hover und Fokus, Markieren, KI-Knopf-Maße, Leisten-Muster, Kalender, Kontakte, kleinste Fenster, „Mehr“ mit Zähler). Die übrigen Bilder, auf die dieses Konzept verweist, erzeugt `./bilder.sh` aus `mockup.html` neu. Die v2-Dateien (`../konzept.md`, `../mockup.html`) liegen nicht im Repo.

**Dateien in `v3/`**
- `mockup.html`: Der Entwurf, eigenständig ladbar, mit eingebetteter Schrift und eingebetteten Symbolen. Die Zustände stellst du oben in der Leiste oder über die URL ein, zum Beispiel `?app=mail&ai=1&theme=dark`. Mit `?w=390&h=844` gibst du eine feste Fenstergröße vor.
- `messen.sh`: Prüft für 34 Zustände, jeweils hell und dunkel, dass nichts abgeschnitten ist. Das Ergebnis steht in `messung.json`.
- `bilder.sh`: Erzeugt alle Bilder in `png/` neu, `uebersicht.py` erzeugt die Übersichten.
- `src/`: Quelle (`mockup.src.html`) und `build.py`. Das Skript bettet Inter und die Lucide-Symbole aus TorroWorkplace ein.

## 0. Grundlage geprüft

- **Was TorroWorkplace tatsächlich nutzt:** TorroWorkplace ist eine native Rust-App mit iced 0.14 und hat ein eigenes Designsystem (Klon `mahype/TorroWorkplace`, `main` f97f394 vom 26.11.2026). Die Tokens stehen in `crates/torro-core/src/design.rs` und `designs/*/design.toml`, die Bausteine in `crates/torro-gui`. Die Schrift ist Inter. Die Symbole sind Lucide 0.469 mit Strichstärke 1,75 aus `crates/torro-gui/assets/icons`. Die Rundung beträgt 4 px. Die Akzentfarbe ist Torro-Rot `#D50C0C`. Toolwerk UI (daisyUI, Tailwind) wird dort nirgends eingebunden.
- **Folge für den Entwurf:** Optisch folgt der Entwurf TorroWorkplace, also Tokens, Schrift und Symbole von dort. Die Regeln von Toolwerk UI (`main` 1a891cd inklusive #31 Formulare/Feldplan und #33 Seitenraster) gelten für Aufbau und Verhalten: Barrierefreiheit, KI-Regeln, nichts abgeschnitten, Checkboxen statt Schaltern. Wo Toolwerk UI etwas anders festlegt, steht das in Abschnitt 9.
- **Heutiger Code der Leiste:** `widgets::action_rail` in `crates/torro-gui/src/widgets.rs`. Die Mail-Gruppen stehen in `torroinbox/src/mail.rs` (`action_groups`): Antworten (Akzentgruppe), Ablegen, Torro, Markieren und Speichern, unten Stummschalten, Anzeige und Mehr. Der KI-Knopf aus #892 ist heute ein runder, schwebender Knopf über dem Inhalt (`floating_round_button`, Taste `I`). Schon heute bleiben die Symbole beim Ausklappen an ihrer Stelle, rechts in der 60-px-Spalte. Das übernimmt v3.
- **Issue #899:** Es gibt keine Kommentare. Was im Issue steht („Rund in der Signalfarbe“), ersetzen Svens Wünsche vom 26.11.

## 1. Entscheidungen

Bisherige Entscheidungen vom 21.11., die weiter gelten:
1. Die Leiste bleibt im hellen Thema dunkel.
2. Offen oder zu wird je App gemerkt.
3. Im schmalen Fenster legt sich das KI-Paneel über den Inhalt.
4. Im Zustand „offen“ sind die Tastenkürzel sichtbar.
5. Es gelten die Größenklassen aus `layout.rs`: Mini unter 360 px Breite, flache Leiste unter 280 px Höhe, Schmal unter 600 px, Mittel unter 1024 px.

Neu (Vorschlag, Svens Freigabe steht aus):

| # | Entscheidung |
|---|---|
| E1 | **Knöpfe rechteckig über die volle Breite.** Jeder Knopf ist so breit wie die Leiste, 44 px (2,75 rem) hoch und ohne Rundung. Hover, „Menü offen“ und „gedrückt“ färben die ganze Fläche bis zum Rand. Der Fokusring liegt innen (2 px weiß), damit der Rand ihn nicht abschneidet. Es gibt weder Pillen noch Kreise. Symbole sind 18 px (1,125 rem) groß. |
| E2 | **Der KI-Assistent sitzt immer unten rechts, immer auf Rot.** Die Fläche ist quadratisch und so breit wie die Leiste, das Symbol 20 px groß und mittig. Der Abstand des Symbols nach unten ist damit gleich dem zur Seite. Ausgeklappt wird die Fläche breiter (248 × 60 px) und bekommt die Beschriftung „KI-Assistent I“. Das Symbol bleibt genau an seiner Stelle. Maße und Kontrast stehen in Abschnitt 2. |
| E3 | **Das Rot ist Torro-Rot `accent` `#D50C0C`, nicht die Fehlerfarbe.** `error` `#FF3B30` bedeutet „kaputt, abgelehnt“ und hält mit Weiß nur 3,55 : 1. `accent` ist im Theme die eine laute Stelle (Primärknopf, Heute, Logo) und hält mit Weiß 5,40 : 1. Der KI-Knopf kommt als weitere erlaubte Verwendung von `accent` dazu. Die Doku von `Palette::accent` in `theme.rs` muss dafür ergänzt werden. |
| E4 | **Die Leiste ist immer da und immer senkrecht.** Breit und Mittel: 60 px (3,75 rem) plus 1 px Linie. Schmal, Mini und flache Leiste: 48 px (3 rem). Was die Höhe nicht fasst, wandert nach Priorität in „Mehr“. Dort zeigt ein Zähler „+n“, dass etwas ausgeblendet ist (Abschnitt 4). |
| E5 | **Feste Gruppen mit Trennern:** Kopf (Ein-/Ausklappen) · App · Kontext · In anderen Apps · *(Freiraum)* · Mehr · KI. Ausgeklappt hat jede Gruppe einen Titel (Abschnitt 3). |
| E6 | **Ein Muster für jede App:** Jede App liefert nur ihre Gruppen und ihre eigenen Symbole. Kopf, Mehr und KI sind überall gleich (Abschnitt 5). |
| E7 | **Start im schmalen Fenster:** Unter 1024 px startet die Leiste immer zu, auch wenn die App „offen“ gemerkt hat. Ab 1024 px gilt die je App gemerkte Wahl. Ohne gemerkte Wahl startet sie ab 1680 px offen, darunter zu. Ausgeklappt unter 1024 px oder wenn die Lesespalte unter 360 px fiele, legt sich die Leiste mit Schatten über den Inhalt. Sie schließt nach einer Aktion, mit Esc, mit `]` oder bei einem Klick daneben. |
| E8 | **KI-Paneel beim Wechsel der Mail:** Das Paneel bleibt offen, und der Kontext wechselt mit. „Bezieht sich auf“ zeigt die neue Mail, darunter steht der Trenner „Kontext gewechselt“. Das alte Gespräch bleibt bei seiner Mail gespeichert und ist wieder da, wenn du sie öffnest. Eine laufende Antwort läuft für ihre Mail zu Ende. Mit der Stecknadel am Kontext-Chip hältst du den Kontext fest. Dann wechselt er nicht mit, auch nicht beim Wechsel in eine andere App. Das gilt genauso für Termine und Kontakte. |
| E9 | **Platz für das KI-Paneel (400 px, `size.panel`):** Es dockt links neben der Leiste an, wenn die Lesespalte danach mindestens 360 px behält. Sonst wird der Reihe nach erst die ausgeklappte Leiste eingeklappt, dann die Liste von 440 auf 364 px verkleinert. Reicht das nicht, legt sich das Paneel nicht modal über den Inhalt: mit Schatten, ohne Abdunkeln, die Leiste bleibt sichtbar. Unter 600 px ist das Paneel so breit wie das Fenster ohne die Leiste. |
| E10 | **Offen zeigt der KI-Knopf X und dunkleres Rot** (`#A50909`, `aria-expanded="true"`). Esc oder `I` schließen das Paneel, der Fokus geht zurück auf den Knopf. Beim Öffnen springt der Fokus in die Eingabe (siehe offene Frage 2). |
| E11 | **Markierungen als Checkboxen:** Gelesen und Markiert sind Checkboxen im Ausklapper von „Markieren“ (`menuitemcheckbox`). Die Umschalt-Chips aus v2 entfallen. Ein Umschalter wie „Favorit“ ist zugeklappt ein gedrückter Knopf (`aria-pressed`), ausgeklappt eine Checkbox-Zeile. Schalter gibt es nicht. |
| E12 | **Querverweise sind am Ziel erkennbar:** Das Symbol ist das Anlege-Symbol der Ziel-App, also bei „Termin daraus“ das Symbol `calendar-plus` aus dem Kalender. Dazu kommt eine 6-px-Farbmarke der Ziel-App, und der Tooltip nennt die App („Termin daraus · Kalender“). |
| E13 | **Die KI legt nichts ohne Bestätigung an.** App-übergreifende Vorschläge sind Karten mit Ziel-App, Feldern, Optionen als Checkbox sowie den Knöpfen „Verwerfen“, „Bearbeiten“ (öffnet den Dialog der Ziel-App, vorausgefüllt) und „Termin anlegen“. Nach dem Bestätigen erscheint eine Erfolgszeile mit „Im Kalender öffnen“ und „Rückgängig“ (siehe offene Frage 3). |

### Auswahl A, B oder C (flache Leiste), neu bewertet

| Variante | Unter den neuen Regeln | Urteil |
|---|---|---|
| **A · Zeile + dichte Liste** | Passt. Der KI-Knopf wandert aus der Kopfzeile in die 48-px-Leiste rechts unten. „Neu“ und „Abrufen“ kommen nach Priorität in die Leiste, die Kopfzeile behält Titel, Zähler und Suche. | **Empfehlung** (`png/flach-1200x240-*.png`, `png/flach-1200x120-*.png`) |
| **B · zweizeilig in Spalten** | Ginge mit derselben Leiste, verteilt aber Einträge auf Spalten mit wechselnder Leserichtung. Der KI-Knopf in der Kopfzeile widerspricht E2. | **zurückgestellt**. Höchstens später als Ausbau ab 900 px Breite, nicht Teil von #899. |
| **C · horizontal scrollend** | Der KI-Knopf im linken Block widerspricht E2, ebenso der runde Knopf. Die Karten zeigen nur einen Teil der Mails und lassen sich nur wischend durchsehen. | **verworfen** |

Ebenfalls verworfen sind aus v2:
- Entscheidung 7: der schwebende runde KI-Knopf in Mini und der dunkle Streifen mit Aktionen in der flachen Leiste. Beide ersetzt die 48-px-Leiste.
- Die Varianten „ohne Leiste“ und „Streifen nur KI“.
- Die Stufe „Strip-Minimal“ unter 96 px. Mehr und KI brauchen zusammen 92 px, A zeigt Kopf und Zeilen mit Scroll-Hinweis.
- Der Ring um den KI-Knopf.

Die offenen v2-Fragen sind beantwortet:
- Die Leiste bleibt unter 600 px dauerhaft sichtbar, mit 48 px.
- In Mittel ersetzt das Detail die Liste, sobald die Lesespalte unter 360 px fiele.
- Die Suche in A bleibt ein Feld, mindestens 120 px breit.

## 2. Maße des KI-Knopfs (px und rem, 1 rem = 16 px)

| Klasse | Leiste | KI-Fläche | Symbol | Abstand unten = rechts |
|---|---|---|---|---|
| Breit, Mittel | 60 px · 3,75 rem (+ 1 px Linie) | 60 × 60 px · 3,75 × 3,75 rem | 20 px · 1,25 rem | **20 px · 1,25 rem** |
| Schmal, Mini, flache Leiste | 48 px · 3 rem (+ 1 px Linie) | 48 × 48 px · 3 × 3 rem | 20 px · 1,25 rem | **14 px · 0,875 rem** |
| ausgeklappt (Breit) | 248 px · 15,5 rem | 248 × 60 px · 15,5 × 3,75 rem | 20 px · 1,25 rem | 20 px · 1,25 rem (Symbol an derselben Stelle) |

Regel: Abstand = (Leistenbreite − 20) / 2. Das gilt auch für Dense (Leiste 52 → 16 px) und Comfort (64 → 22 px). Die rechte Kante der Fläche ist der Fensterrand, die untere Kante der untere Fensterrand. `messen.sh` prüft das in jedem Zustand. Bild: `png/ki-knopf-masse-*.png`.

**Kontrast (WCAG 2.2, gerechnet und im Messskript geprüft):**

| Paar | Verhältnis | Ziel |
|---|---|---|
| weißes Symbol auf `accent` #D50C0C | 5,40 : 1 | ≥ 4,5 ✓ (sogar Textniveau) |
| Hover #BB0B0B | 6,63 : 1 | ✓ |
| offen #A50909 | 7,95 : 1 | ✓ |
| Fläche gegen Leiste #000000 / #111214 | 3,89 / 3,47 : 1 | ≥ 3 ✓ (1.4.11) |
| Fokusring weiß auf Rot | 5,40 : 1 | ≥ 3 ✓ |
| zum Vergleich: Weiß auf `error` #FF3B30 | 3,55 : 1 | ✗ für 4,5 |

Hover macht das Rot dunkler, nicht heller, damit der Kontrast steigt und nicht sinkt.

## 3. Symbolik und Struktur

**Was der Nutzer braucht:**
- Beim Lesen einer Mail sind die häufigsten Schritte Antworten und Ablegen. Seltener folgt „Später“ oder das Markieren, noch seltener Speichern oder Stummschalten.
- Querverweise wie Aufgabe, Termin oder Kontakt sind gelegentlich, aber wertvoll.
- Die KI wird oft und überall gebraucht. Deshalb sitzt sie fest unten rechts, wo man sie blind findet.

Daraus folgen die Prioritäten:
- **p1:** bleibt am längsten sichtbar.
- **p2** und **p3:** wandern bei wenig Höhe in „Mehr“.
- **p4:** wandert zuerst in „Mehr“.

**Gruppen von oben nach unten (Trenner über die volle Breite):**
1. **Kopf** (nur Breit): Ein-/Ausklappen `panel-right`, Taste `]`.
2. **App:** Werkzeuge der App, unabhängig von der Auswahl, höchstens 2. Das erste ist „Neu“ mit dem Anlege-Symbol der App.
3. **Kontext:** Aktionen zum gewählten Objekt, höchstens 6. Ohne Auswahl stehen dort die Aktionen der Ansicht, die Leiste ist also nie leer. Was es nur bei manchen Objekten gibt (Speichern bei Anhängen), steht am Ende der Gruppe, damit darüber nichts springt.
4. **In anderen Apps:** Querverweise, höchstens 4. Es gibt sie nur mit gewähltem Objekt.
5. Freiraum.
6. **Mehr** `ellipsis`: Seltenes und alles, was die Höhe nicht fasst. Das Ausgeblendete steht oben unter „Wegen der Fensterhöhe hier (n)“.
7. **KI** `sparkles` auf Rot, Taste `I`.

### Symbol-Tabelle Mail (Mail gewählt)

Die Tooltip-Texte stehen in der Spalte „Tooltip“. Das `aria-label` ist dieser Text ohne „…“, Querverweise mit „– in Kalender“ usw. Tasten in *kursiv* sind neu und nur eine Idee, die übrigen gibt es schon in `mail.rs`.

| Gruppe | Symbol (Lucide) | Tooltip | Taste | p | Verhalten, ARIA |
|---|---|---|---|---|---|
| Kopf | `panel-right` | Aktionen ausklappen / einklappen | `]` | – | `aria-expanded` |
| App | `square-pen` | Neue Mail | *N* | 1 | – |
| App | `refresh-cw` | Abrufen | *G* | 4 | – |
| Kontext | `reply` | Antworten ▸ (Antworten, Allen antworten, Weiterleiten) | R · *⇧R* · F | 1 | Klick = Antworten, Ausklapper mit `aria-haspopup="menu"` |
| Kontext | `archive` | Archivieren ▸ (Archivieren, Verschieben …, Löschen) | E · V · # | 1 | Klick = Archivieren, Löschen nie per Klick auf das Symbol |
| Kontext | `calendar-clock` | Wiedervorlage … | S | 2 | öffnet die Auswahl |
| Kontext | `flag` | Markieren ▸ ☐ Gelesen ☐ Markiert | *⇧U* · *⇧F* | 2 | Checkboxen (`menuitemcheckbox`). Ist die Mail markiert, färbt sich die Fahne in `attention` und der Tooltip sagt „Markiert“. |
| Kontext | `download` | Speichern ▸ (PDF, Bild, EML, Anhänge (2)) | – | 3 | nur wenn passend |
| Kontext | `bell-off` | Stummschalten … | M | 4 | – |
| Andere Apps | `list-todo` + Marke Aufgaben | Aufgabe daraus … · Aufgaben | T | 2 | Dialog der Ziel-App, vorausgefüllt |
| Andere Apps | `calendar-plus` + Marke Kalender | Termin daraus … · Kalender | C | 2 | dto. |
| Andere Apps | `user-plus` + Marke Kontakte | Kontakt speichern · Kontakte | *K* | 3 | dto. |
| Mehr | `ellipsis` | Mehr (bei Überlauf: „Mehr, 6 ausgeblendet“) | – | – | Anzeige Text/HTML (*⇧V*), Text kopieren, Absender kopieren, Filter für Absender …, Workflow ausführen …, Workflow mit KI erstellen …, Mail schließen (Esc) |
| KI | `sparkles` / offen `x` | KI-Assistent · mit dem Kontext dieser App | I | – | `aria-expanded`, `aria-controls="ai-panel"` |

Ohne gewählte Mail (Übersicht): App wie oben; Kontext „Posteingang“ mit `mail-open` „Alle als gelesen markieren“ (p2), `list-filter` „Filter …“ (p3) und `folder` „Ordner verwalten …“ (p4); keine Querverweise. Bilder: `png/mail-1440-ohne-auswahl-*.png`, `png/mail-390-ohne-auswahl-*.png`.

### Symbol-Tabelle Kalender (Termin gewählt)

| Gruppe | Symbol | Tooltip | Taste | p |
|---|---|---|---|---|
| App | `calendar-plus` | Neuer Termin | N | 1 |
| App | `calendar-days` | Heute | H | 2 |
| Kontext | `video` | Beitreten | J | 1 |
| Kontext | `file-pen-line` | Bearbeiten | E | 1 |
| Kontext | `circle-check` | Teilnahme ▸ (Zusagen, Vielleicht, Absagen als Optionsfelder) | – | 2 |
| Kontext | `calendar-clock` | Verschieben … | V | 2 |
| Kontext | `users` | Teilnehmer | – | 3 |
| Kontext | `bell` | Erinnerung ▸ (Checkboxen: 10 Minuten vorher, 1 Stunde vorher, Am Vortag) | – | 3 |
| Kontext | `trash-2` | Löschen | # | 4 |
| Andere Apps | `mail` + Marke Mail | Mail an Teilnehmer … · Mail | ⇧M | 2 |
| Andere Apps | `file-text` + Marke Notizen | Notiz zum Termin · Notizen | O | 3 |
| Andere Apps | `list-todo` + Marke Aufgaben | Aufgabe daraus … · Aufgaben | T | 3 |
| Mehr | `ellipsis` | Link kopieren, Als .ics speichern …, Wiederholung … | – | – |

### Symbol-Tabelle Kontakte (Kontakt gewählt)

| Gruppe | Symbol | Tooltip | Taste | p |
|---|---|---|---|---|
| App | `user-plus` | Neuer Kontakt | N | 1 |
| App | `users` | Gruppen | – | 4 |
| Kontext | `phone` | Anrufen | A | 1 |
| Kontext | `file-pen-line` | Bearbeiten | E | 1 |
| Kontext | `star` | Favorit (zugeklappt `aria-pressed`, ausgeklappt Checkbox) | – | 2 |
| Kontext | `download` | Als vCard speichern … | – | 3 |
| Kontext | `git-merge` | Zusammenführen … | – | 4 |
| Andere Apps | `mail` + Marke Mail | Mail schreiben · Mail | ⇧M | 1 |
| Andere Apps | `calendar-plus` + Marke Kalender | Termin planen … · Kalender | C | 2 |
| Andere Apps | `inbox` + Marke Mail | Letzte Mails · Mail | – | 3 |
| Andere Apps | `list-todo` + Marke Aufgaben | Aufgabe … · Aufgaben | T | 3 |
| Mehr | `ellipsis` | Adresse kopieren, Löschen (#) | – | – |

### Tastatur und Barrierefreiheit (für alle Apps)

- **Rolle:** Die Leiste ist `role="toolbar"` mit `aria-orientation="vertical"` und `aria-label="Interaktionsleiste <App>"`. Gruppen sind `role="group"` mit ihrem Titel als `aria-label`, Trenner `role="separator"`.
- **Bedienung:**
  - F6 springt in die Leiste, es gilt ein wandernder `tabindex` mit nur einem Tab-Stopp.
  - ↑ und ↓ wandern, Pos1 und Ende springen zum ersten bzw. letzten Knopf.
  - Enter und Leertaste lösen aus.
  - → öffnet den Ausklapper. Esc schließt ihn, und der Fokus geht zurück auf das Symbol.
  - `]` klappt die Leiste aus und ein, `I` öffnet und schließt die KI.
- **Tooltip:** Er erscheint links bei Hover und bei Fokus (`role="tooltip"`, `aria-describedby`) und zeigt Text, Ziel-App und Taste. Er ist eine eigene Ebene, damit ihn die Leiste nicht abschneidet. Ausgeklappt gibt es keinen Tooltip, dort stehen Text und Taste in der Zeile.
- **ARIA an den Knöpfen:** Jeder Knopf hat ein `aria-label` und `aria-keyshortcuts`. Ausklapper bekommen `aria-haspopup="menu"` und `aria-expanded`. Umschalter bekommen `aria-pressed`, ausgeklappt `role="checkbox"` mit `aria-checked`.
- **Größe:** Die Klickflächen sind mindestens 48 × 44 px groß, die Pflicht sind 24 px (WCAG 2.5.8).
- **Fokus und Farbe:** Der Fokusring ist 2 px weiß und liegt innen. Auf Schwarz hält er 21 : 1, auf Rot liegt zusätzlich ein roter Ring innen (5,40 : 1). Status steht nie nur in der Farbe: Die Farbmarke ergänzt den Tooltip, den sie nicht ersetzt.
- **Bewegung:** Bewegung gibt es nur beim Ausklappen (0,15 s) und nie bei `prefers-reduced-motion`.

## 4. Responsiv: Prioritäten je Breite und Höhe

**Platzregel:** Verfügbar ist die Fensterhöhe abzüglich Kopf (45 px, nur Breit), Trenner (je 1 px), „Mehr“ (44 px) und KI (60 bzw. 48 px). Jeder Knopf braucht 44 px. Was nicht passt, wird ausgeblendet: zuerst p4, dann p3, dann p2, innerhalb derselben Stufe von unten nach oben. Leere Gruppen verschwinden samt Trenner. „Mehr“ zeigt den Zähler „+n“ und listet das Ausgeblendete oben. Bei Mail mit gewählter Mail stehen alle 11 Knöpfe ab 636 px Fensterhöhe (Breit) bzw. 579 px (Schmal).

Gemessen mit `messen.sh` (Mail, Mail gewählt):

| Fenster | Klasse | Leiste beim Start | sichtbar | in „Mehr“ (+n) |
|---|---|---|---|---|
| 390 × 844 | Schmal | 48 px, zu | alle 11 | – |
| 768 × 1024 | Mittel (Detail statt Liste) | 60 px, zu | alle 11 | – |
| 1024 × 768 | Breit | 60 px, zu | alle 11 | – |
| 1440 × 900 | Breit | 60 px, zu | alle 11 | – |
| 1920 × 1080 | Breit | 248 px, offen | alle 11 mit Text und Taste | – |
| 1440 × 560 | Breit, niedrig | 60 px | Neu · Antworten · Archivieren · Wiedervorlage · Markieren · Speichern · Aufgabe · Termin · Kontakt | +2: Stummschalten, Abrufen |
| 1440 × 400 | Breit, niedrig | 60 px | Neu · Antworten · Archivieren · Wiedervorlage · Markieren | +6 |
| 1024 × 560, ausgeklappt | Breit, niedrig | 248 px (über dem Inhalt) | 7 mit Text | +4 |
| 390 × 480 | Schmal, niedrig | 48 px | 8 | +3: Stummschalten, Abrufen, Kontakt |
| 340 × 600 | Mini | 48 px | alle 11 | – |
| 1200 × 240 | flache Leiste (A) | 48 px, ohne Kopf | Neu · Antworten · Archivieren | +8 |
| 1200 × 120 | flache Leiste (A) | 48 px | nur Mehr und KI | +11 |

Kalender bei 1440 × 400: Neu · Heute · Beitreten · Bearbeiten · Teilnahme, +7 in „Mehr“. Kontakte bei 1440 × 400: Neu · Anrufen · Bearbeiten · Favorit · Mail schreiben, +6.

**Inhalt neben der Leiste:**
- Breit: Seitenleiste 240 px, Liste 440 px (ab 1280 px Breite, darunter 364 px).
- Mittel: Seitenleiste als 60-px-Symbolleiste. Das Detail ersetzt die Liste, wenn die Lesespalte unter 360 px fiele.
- Schmal und Mini: eine Spalte, Navigation als Schublade.
- Jede scrollende Spalte zeigt unten einen Verlauf mit „Weitere – scrollen“, solange darunter noch etwas kommt.
- Gekürzte Texte haben einen Tooltip mit dem Volltext.

## 5. Leisten-Muster für alle Apps

1. **Feste Reihenfolge:** Kopf · App · Kontext · In anderen Apps · Freiraum · Mehr · KI. Keine App ändert sie.
2. **Eigene Symbole:** Jede App hat ihre Symbolfamilie, etwa Mail: Stift, Antworten, Archiv; Kalender: Kalender, Video; Kontakte: Person, Telefon, Stern. Innerhalb einer Leiste steht kein Symbol doppelt. Das erste Symbol der App-Gruppe ist „Neu“ mit dem Anlege-Symbol der App.
3. **Querverweise** nutzen das Anlege-Symbol der Ziel-App plus deren Farbmarke. Ihr Tooltip nennt die Ziel-App. So sieht „Termin daraus“ in Mail genauso aus wie „Neuer Termin“ im Kalender.
4. **Tasten:**
   - `N` steht in jeder App für „Neu“ und `E` für „Bearbeiten“ bzw. „Archivieren“.
   - Suiteweit reserviert sind T (Aufgabe), C (Termin), K (Kontakt), O (Notiz), ⇧M (Mail an …), I (KI) und `]` (Leiste).
   - Für ihre eigenen Aktionen nimmt eine App keine dieser Tasten.
5. **Mengen:** App höchstens 2, Kontext höchstens 6, Querverweise höchstens 4. Was darüber hinausgeht, kommt in „Mehr“.
6. **Jedes Symbol hat** eine Priorität (p1–p4), einen Tooltip-Text, wenn vorhanden eine Taste und ein `aria-label`. Ohne diese Angaben wird es nicht eingebaut.
7. **Nichts verschwindet stumm:** Was die Höhe nicht fasst, steht in „Mehr“, und der Zähler „+n“ zeigt es an. Was zum Objekt nicht passt, wird ausgeblendet. Wer etwas nicht darf, sieht den Knopf ausgegraut und erfährt den Grund im Tooltip.
8. **Der KI-Assistent ist überall gleich:** gleiche Stelle, gleiches Rot, gleiches Symbol, gleiche Taste. Er arbeitet mit dem Kontext der App und zeigt ihn im Paneel als „Bezieht sich auf“ mit App-Symbol und Namen, zum Beispiel „Mail: Angebot Relaunch …“, „Kalender: Abstimmung Relaunch · Do 11:00“ oder „Kontakte: Anna Becker“. Darunter steht „Kann auch: Kalender · Kontakte · Aufgaben · Notizen“.
9. **App-übergreifende Aktionen der KI** sind Vorschlagskarten: oben das Symbol und die Farbe der Ziel-App mit „Kalender · Termin anlegen“ und „KI-Vorschlag“, darunter Felder, Optionen als Checkbox und die Knöpfe „Verwerfen“, „Bearbeiten“ und Bestätigen. Werkzeuge stehen in Klartext („Kalender gelesen · 2 freie Zeiten“). Nach dem Bestätigen folgt eine Erfolgszeile mit „Öffnen“ und „Rückgängig“.
10. **Baustein:** `widgets::action_rail` bekommt je Knopf die Priorität und den Überlauf in „Mehr“. Jede App ruft ihn mit ihren Gruppen auf, der Kopf, „Mehr“ und die KI kommen vom Baustein selbst.

Bilder zum Muster: `png/leisten-muster-*.png` (drei Apps, zu und offen), `png/kalender-*.png`, `png/kontakte-*.png`, `png/kalender-ki-1440-*.png`, `png/kontakte-ki-1440-*.png`.

## 6. Bilder (`png/`, jeweils `-hell` und `-dunkel`)

| Bild | Zeigt |
|---|---|
| `uebersicht-breiten-*` | 390, 768, 1024, 1440 und 1920 px nebeneinander im selben Maßstab |
| `uebersicht-hoehen-*` | niedrige Fenster, flache Leiste und Mini |
| `breite-390` … `breite-1920` | die einzelnen Breiten |
| `hoehe-1440x560`, `hoehe-1440x400`, `hoehe-1440x400-mehr` | Priorität und „Mehr“ mit Zähler, Ausgeblendetes oben im Menü |
| `flach-1200x240`, `flach-1200x120`, `schmal-390x480`, `mini-340x600` | kleinste Fenster |
| `mail-1440-hover-fokus`, `mail-1440-ki-hover`, `mail-1440-ausgeklappt` | Hover und Fokus bis zum Rand, Tooltips, ausgeklappt mit Hover |
| `mail-1440-markieren`, `mail-1440-antworten-menue` | Ausklapper mit Checkboxen bzw. Untermenü |
| `mail-1440-ohne-auswahl`, `mail-390-ohne-auswahl` | Leiste ohne gewähltes Objekt |
| `mail-1024x560-ausgeklappt` | ausgeklappte Leiste über dem Inhalt |
| `ki-mail-1440` | KI-Paneel mit Kontext-Chip und App-übergreifendem Vorschlag „Termin anlegen“ |
| `ki-mail-1440-bestaetigt` | nach dem Bestätigen mit „Rückgängig“ |
| `ki-mail-1440-gewechselt` | Kontextwechsel beim Wechsel der Mail |
| `ki-mail-1920`, `ki-mail-1024`, `ki-mail-768`, `ki-mail-390` | Andocken bzw. Überlagerung je Breite |
| `kalender-*`, `kontakte-*`, `leisten-muster` | das Muster in Kalender und Kontakten |
| `ki-knopf-masse` | Maßzeichnung und Kontrasttabelle |

## 7. Messung

`./messen.sh` prüft 34 Zustände, jeweils hell und dunkel (68 Messungen), mit folgenden Kriterien:
- Nichts liegt außerhalb des Fensters.
- Nichts wird von einem Behälter abgeschnitten.
- Gekürzter Text hat einen Tooltip.
- Jeder Scrollbehälter mit verborgenem Inhalt zeigt einen sichtbaren Hinweis.
- Leistenknöpfe sind rechteckig, so breit wie die Leiste und überlappen sich nicht.
- Was ausgeblendet ist, zählt „Mehr“.
- Der KI-Knopf sitzt genau unten rechts, sein Symbol hat unten und rechts denselben Abstand, und der Kontrast ist mindestens 4,5 : 1.

Ergebnis vom 26.11.2026: **0 Problemstellen** (`messung.json`). Weil Chrome ohne Fenster nicht schmaler als 500 px wird, bekommt der Entwurf seine Größe per `?w=&h=`.

## 8. Offene Fragen an Sven

1. Unter 600 px Fensterbreite wird die Leiste 48 statt 60 px breit, damit mehr Platz für den Inhalt bleibt. Ist das in Ordnung, oder soll sie überall 60 px breit sein?
2. Ist der KI-Assistent offen, zeigt sein roter Knopf ein X zum Schließen. Passt das, oder soll dort immer das KI-Symbol stehen bleiben?
3. Darf die KI nach deinem Klick auf „Termin anlegen“ den Termin direkt anlegen, oder soll vorher immer das Fenster im Kalender aufgehen?

## 9. Fehlende Bausteine in Toolwerk UI

Toolwerk UI wird von TorroWorkplace nicht eingebunden. Damit die Leiste trotzdem als gemeinsames Muster in Toolwerk UI beschrieben ist, fehlt dort Folgendes. Nach den Regeln von Toolwerk UI kommt jeder Baustein zuerst als Issue mit Entwurf.

1. **Interaktionsleiste rechts:** eine senkrechte Werkzeugleiste mit Gruppen, Trennern, Prioritäten und dem Überlauf „Mehr“ mit Zähler. Toolwerk UI kennt nur die linke Bereichsleiste (`nav.admin-rail`, höchstens 7 Einträge).
2. **Randbündiger Leistenknopf:** rechteckig, volle Breite, Hover bis zum Rand, Fokusring innen. `btn-square` ist gerundet und hat einen Außenring.
3. **KI-Knopf unten rechts in der Leiste:** Toolwerk UI legt den KI-Knopf fest „ganz rechts in der Kopfleiste“ (32 px, Glas). Es braucht eine zweite erlaubte Stelle für Apps mit Interaktionsleiste, mit der Regel „quadratisch in Leistenbreite, Abstand unten = rechts“.
4. **Angedocktes KI-Paneel** mit der Platzregel aus E9. Toolwerk UI kennt nur das schwebende Chatfenster unter der Kopfleiste (`w-[26rem]`).
5. **Kontextzeile im KI-Paneel** („Bezieht sich auf“ mit App-Symbol, Anheften und „Kann auch“). Toolwerk UI verbietet Kontext-Chips in der Eingabeleiste. Der Entwurf setzt den Kontext deshalb in den Kopf des Paneels, nicht in die Eingabe. Diese Unterscheidung muss als Regel ergänzt werden.
6. **Vorschlagskarte für App-übergreifende Aktionen:** mit Ziel-App-Symbol und Farbmarke, Feldern, Checkbox-Optionen, „Verwerfen · Bearbeiten · Bestätigen“ sowie einem Bestätigt-Zustand mit „Öffnen“ und „Rückgängig“. Freigabe-Karte und Diff gibt es schon, eine Kennzeichnung der Ziel-App fehlt.
7. **App-Farbmarken als Tokens** für Mail, Kalender, Kontakte, Aufgaben und Notizen.
8. **Ausklapper einer Leistengruppe** mit Checkbox- und Optionsfeld-Zeilen (`menuitemcheckbox`, `menuitemradio`) und dem Abschnitt „Wegen der Fensterhöhe hier“.
9. **Tooltip links** mit Ziel-App und Tastenkürzel als eigene Ebene, die nicht abgeschnitten wird.
10. **Senkrechter Scroll-Hinweis** (Verlauf und „Weitere – scrollen“) für Listen, Chat und Menüs. Die weiche Kante in toolwerk-ui #35 (noch offen) gilt nur waagrecht für Tabellen.
11. **Zähler-Abzeichen am Überlauf**, neutral und nicht in der Akzentfarbe, weil Ausgeblendetes nichts Wartendes ist.

In **TorroWorkplace** selbst fehlen dafür:
- die Tokens `size.rail_compact` (48) und Symbolgrößen für die Leiste (18 bzw. 20),
- `RailGroup`/`RailItem::priority` mit Überlauf in „Mehr“,
- die Ergänzung von `Palette::accent` um den KI-Knopf,
- ein rechteckiger Stil statt `round_floating`.
