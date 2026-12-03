# UX-Audit der Einstellungen (Issue #968)

> **Stand 3.12.2026:** Sven hat am 26.11.2026 die Entscheidungen **E-01 bis E-09 in der empfohlenen Option** übernommen. Die Folge-Issues FI-01 bis FI-14 sind [#1008](https://github.com/mahype/TorroWorkplace/issues/1008) bis [#1021](https://github.com/mahype/TorroWorkplace/issues/1021) (alle offen, Stand 3.12.2026).
> Screenshots und Mockups liegen in [Issue #968](https://github.com/mahype/TorroWorkplace/issues/968) und in der Git-Historie des Branches (Commit `9a5445e8`), nicht mehr im Repo.

Visuelles Audit **aller Einstellungsseiten** der Steuerzentrale und der Apps, mit Befunden, Regelvorschlag und priorisierten
Empfehlungen, aufgenommen aus der laufenden Demo. Stand: 2026-11-23, `main` bei `7789963d`. **Es wurde kein Produktcode geändert**; alles hier ist Dokumentation.

Nachgezogen am 2026-11-25 auf `main` bei `3b01d52b`: Seit dem Audit kam unter Mail › Categorization der Abschnitt
„Always for this sender“ hinzu (#577). Die Zustände `categorization-category` und `categorization-phishing` sind neu
aufgenommen; alle anderen Mail- und Hub-Bilder sind gleich geblieben (Abweichungen nur bei Datum, Uhrzeit und
Lade-Symbol). Die Übersichtsbögen (`sheets/`, nur in der Historie, Commit `9a5445e8`) zeigen noch den Stand vom 23.11.;
die beiden neu aufgenommenen Zustände und die letzte Fassung von `capture.sh` stehen in Commit `3db6e178`. Steuerzentrale, Kalender, Aufgaben und
Assistent wurden nicht neu aufgenommen, weil die Änderungen an `torro-settings-ui` nur Mail und Hub betreffen.

## Lesereihenfolge

| Datei | Inhalt |
|---|---|
| [recommendations.md](recommendations.md) | **Zuerst lesen.** Entscheidungen E-01 bis E-09, priorisierte Maßnahmen, Folge-Issues, Reihenfolge |
| [findings.md](findings.md) | 28 Querschnittsbefunde, Befunde je Seite, was gut ist, Abgleich mit bestehenden Issues, offene Prüfungen |
| [design-rules.md](design-rules.md) | Zielstruktur (Sitemap) und Regeln R1–R14 als Vorschlag |
| [inventory.md](inventory.md) | Vollständiges Inventar aller Seiten und Zustände, **Lücken** (was nicht erreichbar war) |

## Bilder, Mockups und Werkzeuge

Nicht mehr im Repo. Eine Auswahl der Bilder und alle Mockups zeigt [Issue #968](https://github.com/mahype/TorroWorkplace/issues/968); alles Weitere ist nur in der Historie, Commit `9a5445e8`:

- `screenshots/` – alle Bilder, nach Bereich: `cc` (Steuerzentrale), `calendar`, `tasks`, `hub`, `mail`, `assistant`
- `sheets/` – Übersichtsbögen (6 bis 9 Seiten auf einem Bild): `pages-<bereich>-<dunkel/hell>-<breit/schmal>-<n>.png` für die Hauptseiten, `states-<bereich>-<n>.png` für die Zustände
- `evidence/` – Ausschnitte der Fehlerstellen (F-08, F-09, F-10)
- `mockups/` – Vorher-nachher-Mockups M1–M5 und die Sitemap M0 (HTML-Quelle + PNG)
- `capture.sh`, `compress.py` – so entstanden die Bilder

## Methode

- **Bilder**: `torroworkplace ui` und die Apps mit `--demo --settings <abschnitt>` bzw. `--section`/`--open <zustand>` und `--shots`: Die App zeichnet ihre Oberfläche im Speicher
  (kein Fenster, kein Netz, keine echten Daten; Anleitung im Skill `torro-design`, Abschnitt 9). Jede Datei heißt `<seite>_<hell|dunkel>_<breit|mittel|schmal>.png`, doppelt aufgelöst.
- **Umfang**: 40 Hauptseiten (dazu die Hub-Ansicht „Notification Hub“; dunkel breit/schmal, hell breit, ausgewählt mittel) und 146 Zustände und Unterseiten (dunkel breit/schmal). Gesamt 480 Bilder und 44 Übersichtsbögen.
- **Bewertung**: Kriterien aus Issue #968 (Informationsarchitektur, Progressive Disclosure, kognitive Last, Konsistenz, Gruppierung, Defaults, Suche, Rückmeldung, Barrierefreiheit, Responsivität)
  gegen den Skill `torro-design` und `docs/settings.md`.
- **Mockups**: sind als solche gekennzeichnet („Mockup, kein Bildschirmfoto“); „Vorher“ ist immer ein echtes Bildschirmfoto.
- **Ressourcen**: Ein Build (`CARGO_BUILD_JOBS=4`, `nice`), danach nur das Starten der fertigen Programme. Es lief kein zweiter Rust-Build des Audits.
  Die Build-Ordner anderer Arbeiten wurden nicht angetastet (der Zielordner dieses Worktrees ist eine Kopie auf APFS).

## Ergebnis in Kürze

- Das System trägt: Bausteine, Detailseiten, hell/dunkel, schmale Ansicht, „API and MCP“ in allen Apps gleich.
- Die Probleme liegen im **Gerüst**: zwei Navigationsspalten in Apps, Mini-Seiten, doppelte Konten, volle Breite ohne Lesebreite, fehlende Suche, ungruppierte Zentrale.
- **Drei echte Fehler** (P1): überlappende Kopfzeile in schmalem Mail-Fenster, abgeschnittener Text bei Freigaben, gekürzter Abschnittsname im Kalender.
- **Neun Entscheidungen** (E-01 bis E-09): am 26.11.2026 in der empfohlenen Option übernommen.
- **Nicht gesehen**: Reiter außer dem ersten (kein Aufrufparameter), Tastatur/Hover, deutsche Texte, echtes Fenster, Chat und Kontakte (haben keine Einstellungen) – siehe [Inventar › Lücken](inventory.md#lücken-nicht-erreichbar-oder-nicht-aufgenommen).

## Mockups

Bilder: [Issue #968, „Mockups und Vorher-nachher“](https://github.com/mahype/TorroWorkplace/issues/968#issuecomment-7087910815); Quellen nur in der Historie, Commit `9a5445e8`.

| Mockup | Zeigt |
|---|---|
| **M0** | Zielstruktur (Sitemap) |
| **M1** | Steuerzentrale: Gruppen und Suche |
| **M2** | General: Reiter und „Advanced“ |
| **M3** | Kalender: eine Navigation, Zeit auf einer Seite |
| **M4** | Hub: Quellen und Konten |
| **M5** | Schmale Kopfzeile |
