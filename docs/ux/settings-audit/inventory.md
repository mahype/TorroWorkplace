# Inventar und Abdeckung

Stand: 2026-11-23 · Quelle der Bilder: `capture.sh`, Demo-Daten, ohne Fenster · 480 Bilder.

**Die Bilder liegen nicht im Repo** (nur in der Historie, Commit `9a5445e8`, Ordner `screenshots/`); die Hauptseiten zeigt je Bereich eine Galerie in [Issue #968](https://github.com/mahype/TorroWorkplace/issues/968).
Dateinamen: `screenshots/<bereich>/<art>-<name>_<light|dark>_<wide|medium|narrow>.png`;
Bereiche `cc`, `calendar`, `tasks`, `hub`, `mail`, `assistant`; Art `section` (Steuerzentrale), `settings` (Apps) oder `state` (Zustände).

**Veraltet seit [#1031](https://github.com/mahype/TorroWorkplace/pull/1031) (3.12.2026):** die Bilder zu Steuerzentrale › Accounts (samt Konto-Detailseiten) und zum Mail-Konto-Detail.

Jede Zeile ist eine Einstellungsseite. „✓“ heißt aufgenommen, „–“ heißt: **nicht aufgenommen** (siehe Lücken unten), nicht „ohne Befund“. Bilder sind doppelt aufgelöst (Retina), 1600×1000 (breit), 480×900 (schmal), 800×600 (mittel).


## Steuerzentrale

Galerie: [Issue #968](https://github.com/mahype/TorroWorkplace/issues/968#issuecomment-7087911298).

Aufruf: `torroworkplace ui --demo --section <abschnitt>`

| Seite | Reiter / Varianten | Breit dunkel | Breit hell | Schmal dunkel | Mittel dunkel | Bemerkung |
|---|---|---|---|---|---|---|
| Overview | – | ✓ | ✓ | ✓ | ✓ | Dienst, Konten, Apps-Katalog, Updates |
| Accounts | Anbieter links (Nextcloud · Mail · GitHub · ntfy) | ✓ | ✓ | ✓ | ✓ | Detailseiten siehe Zustände; Bilder seit [#1031](https://github.com/mahype/TorroWorkplace/pull/1031) veraltet |
| AI | – | ✓ | ✓ | ✓ | ✓ | KI-Konten; Detailseite je Konto |
| API clients | – | ✓ | ✓ | ✓ | ✓ | Schlüssel je Programm |
| MCP clients | – | ✓ | ✓ | ✓ | ✓ | Clients mit Rechten und Hooks |
| MCP servers | Built-in · Catalog · Your servers (gezeigt: Catalog) | ✓ | ✓ | ✓ | ✓ | Reiter Built-in / Your servers über Zustände |
| Approvals | – | ✓ | ✓ | ✓ | ✓ | Warteschlange der Freigaben |
| Workspaces | – | ✓ | ✓ | ✓ | ✓ | Vorlagen und Fenstermanager |
| Appearance | – | ✓ | ✓ | ✓ | ✓ | Abstände, Schrift, Farben, Zoom |
| Privacy | – | ✓ | ✓ | ✓ | ✓ | Inhalte fremder Anbieter |
| General | – | ✓ | ✓ | ✓ | ✓ | Sprache, Karten, Start, Chat |

<details><summary>Zustände und Unterseiten (89)</summary>

| Zustand (`--open`) | Breit dunkel | Schmal dunkel |
|---|---|---|
| `account-detail` | ✓ | ✓ |
| `account-detail-ai` | ✓ | ✓ |
| `accounts-empty` | ✓ | ✓ |
| `api-detail` | ✓ | ✓ |
| `api-empty` | ✓ | ✓ |
| `api-new-key` | ✓ | ✓ |
| `api-revoke` | ✓ | ✓ |
| `approvals-empty` | ✓ | ✓ |
| `apps-error` | ✓ | ✓ |
| `apps-installing` | ✓ | ✓ |
| `apps-managed` | ✓ | ✓ |
| `apps-menu` | ✓ | ✓ |
| `apps-offline` | ✓ | ✓ |
| `catalog-install` | ✓ | ✓ |
| `catalog-install-tools` | ✓ | ✓ |
| `change-password` | ✓ | ✓ |
| `connect-client` | ✓ | ✓ |
| `connect-client-done` | ✓ | ✓ |
| `connect-client-other` | ✓ | ✓ |
| `connect-client-rights` | ✓ | ✓ |
| `connect-open-webui` | ✓ | ✓ |
| `connect-opencode` | ✓ | ✓ |
| `connections-builtin` | ✓ | ✓ |
| `connections-empty` | ✓ | ✓ |
| `connections-own` | ✓ | ✓ |
| `create-key` | ✓ | ✓ |
| `create-key-done` | ✓ | ✓ |
| `custom-server` | ✓ | ✓ |
| `custom-server-choose` | ✓ | ✓ |
| `custom-server-paste` | ✓ | ✓ |
| `delete-template` | ✓ | ✓ |
| `design-fonts` | ✓ | ✓ |
| `design-schemes` | ✓ | ✓ |
| `design-switched` | ✓ | ✓ |
| `edit-template` | ✓ | ✓ |
| `extension-crashed` | ✓ | ✓ |
| `extension-detail` | ✓ | ✓ |
| `extension-folder` | ✓ | ✓ |
| `extension-review` | ✓ | ✓ |
| `extension-unbounded` | ✓ | ✓ |
| `extension-unusable` | ✓ | ✓ |
| `mail-detail` | ✓ | ✓ |
| `mail-detail-problem` | ✓ | ✓ |
| `mail-password` | ✓ | ✓ |
| `mail-servers` | ✓ | ✓ |
| `mcp-bots` | ✓ | ✓ |
| `mcp-detail` | ✓ | ✓ |
| `mcp-disconnect` | ✓ | ✓ |
| `mcp-empty` | ✓ | ✓ |
| `mcp-hooks` | ✓ | ✓ |
| `mcp-new-key` | ✓ | ✓ |
| `mcp-orphans` | ✓ | ✓ |
| `menu` | ✓ | ✓ |
| `ntfy-detail` | ✓ | ✓ |
| `ntfy-topic` | ✓ | ✓ |
| `remove` | ✓ | ✓ |
| `scopes-detail` | ✓ | ✓ |
| `search-providers` | ✓ | ✓ |
| `setup-ai` | ✓ | ✓ |
| `setup-ai-chat` | ✓ | ✓ |
| `setup-ai-download` | ✓ | ✓ |
| `setup-ai-form` | ✓ | ✓ |
| `setup-ai-keep` | ✓ | ✓ |
| `setup-ai-sort` | ✓ | ✓ |
| `setup-appearance` | ✓ | ✓ |
| `setup-cloud` | ✓ | ✓ |
| `setup-cloud-address` | ✓ | ✓ |
| `setup-documents` | ✓ | ✓ |
| `setup-done` | ✓ | ✓ |
| `setup-mail` | ✓ | ✓ |
| `setup-welcome` | ✓ | ✓ |
| `terminal` | ✓ | ✓ |
| `wizard-ai` | ✓ | ✓ |
| `wizard-ai-cloud-form` | ✓ | ✓ |
| `wizard-ai-openrouter` | ✓ | ✓ |
| `wizard-ai-server` | ✓ | ✓ |
| `wizard-mail` | ✓ | ✓ |
| `wizard-mail-advanced` | ✓ | ✓ |
| `wizard-mail-certificate` | ✓ | ✓ |
| `wizard-mail-found` | ✓ | ✓ |
| `wizard-mail-password` | ✓ | ✓ |
| `wizard-nextcloud` | ✓ | ✓ |
| `wizard-ntfy` | ✓ | ✓ |
| `wizard-ntfy-login` | ✓ | ✓ |
| `wizard-ntfy-topics` | ✓ | ✓ |
| `wizard-token` | ✓ | ✓ |
| `wizard-torromail` | ✓ | ✓ |
| `wizard-ways` | ✓ | ✓ |
| `workspaces-unsupported` | ✓ | ✓ |

</details>

Abstandsstufen der Seite Appearance (mittel): comfort, dense (`screenshots/cc/state-design_<stufe>_dark_medium.png`)

## Kalender

Galerie: [Issue #968](https://github.com/mahype/TorroWorkplace/issues/968#issuecomment-7087911531).

Aufruf: `torrocalendar --demo --settings <abschnitt>`

| Seite | Reiter / Varianten | Breit dunkel | Breit hell | Schmal dunkel | Mittel dunkel | Bemerkung |
|---|---|---|---|---|---|---|
| Calendars | – | ✓ | ✓ | ✓ | ✓ | Sichtbarkeit und Erinnerungsart je Kalender |
| Reminders | – | ✓ | ✓ | ✓ | – |  |
| Night | – | ✓ | ✓ | ✓ | – | eine Zeile |
| Working hours | – | ✓ | ✓ | ✓ | – | eine Zeile |
| Accounts | – | ✓ | ✓ | ✓ | – |  |
| API and MCP | – | ✓ | ✓ | ✓ | – |  |

## Aufgaben

Galerie: [Issue #968](https://github.com/mahype/TorroWorkplace/issues/968#issuecomment-7087911760).

Aufruf: `torrotasks --demo --settings <abschnitt>`

| Seite | Reiter / Varianten | Breit dunkel | Breit hell | Schmal dunkel | Mittel dunkel | Bemerkung |
|---|---|---|---|---|---|---|
| Lists | – | ✓ | ✓ | ✓ | – | nur Nextcloud-Listen; GitHub-Filter im Dialog |
| Accounts | – | ✓ | ✓ | ✓ | – |  |
| API and MCP | – | ✓ | ✓ | ✓ | – |  |

<details><summary>Zustände und Unterseiten (10)</summary>

| Zustand (`--open`) | Breit dunkel | Schmal dunkel |
|---|---|---|
| `filter-delete` | ✓ | ✓ |
| `filter-edit` | ✓ | ✓ |
| `filter-new` | ✓ | ✓ |
| `filter-repo` | ✓ | ✓ |
| `filter-repos` | ✓ | ✓ |
| `filter-search` | ✓ | ✓ |
| `list-created` | ✓ | ✓ |
| `more-list` | ✓ | ✓ |
| `new-list` | ✓ | ✓ |
| `new-task-list` | ✓ | ✓ |

</details>

## Notification Hub / App Feed

Galerie: [Issue #968](https://github.com/mahype/TorroWorkplace/issues/968#issuecomment-7087912018).

Aufruf: `torroinbox --demo --view notifications --settings <abschnitt>`

| Seite | Reiter / Varianten | Breit dunkel | Breit hell | Schmal dunkel | Mittel dunkel | Bemerkung |
|---|---|---|---|---|---|---|
| Notifications | – | ✓ | ✓ | ✓ | – | ein Schalter |
| Sources | Nextcloud · GitHub · Mail · ntfy (gezeigt: Nextcloud) | ✓ | ✓ | ✓ | ✓ | weitere Reiter nicht per Parameter wählbar |
| Rules | – | ✓ | ✓ | ✓ | – |  |
| Accounts | – | ✓ | ✓ | ✓ | – |  |
| API and MCP | – | ✓ | ✓ | ✓ | – |  |
| Notifications (Ansicht „Notification Hub“) | – | ✓ | – | – | – | gleiche Seite, anderer App-Name |

<details><summary>Zustände und Unterseiten (1)</summary>

| Zustand (`--open`) | Breit dunkel | Schmal dunkel |
|---|---|---|
| `sources-mail` | ✓ | ✓ |

</details>

## Mail

Galerie: [Issue #968](https://github.com/mahype/TorroWorkplace/issues/968#issuecomment-7087912238).

Aufruf: `torroinbox --demo --view mail --settings <abschnitt>`

| Seite | Reiter / Varianten | Breit dunkel | Breit hell | Schmal dunkel | Mittel dunkel | Bemerkung |
|---|---|---|---|---|---|---|
| Accounts | Konto-Detail mit 6 Reitern (Zustände) | ✓ | ✓ | ✓ | – | Konto-Detail: Bilder seit [#1031](https://github.com/mahype/TorroWorkplace/pull/1031) veraltet |
| Reading & writing | – | ✓ | ✓ | ✓ | – | inkl. Signatur-Editor |
| Attachments | – | ✓ | ✓ | ✓ | – |  |
| Categorization | Categories · AI (gezeigt: Categories) | ✓ | ✓ | ✓ | – | AI-Reiter über Zustand |
| Automation | Workflows · Rules · Runs (gezeigt: Workflows) | ✓ | ✓ | ✓ | – | weitere über Zustände |
| Statistics | Overview · Senders · Inbox · Categories (gezeigt: Overview) | ✓ | ✓ | ✓ | – | weitere über Zustände |
| AI | – | ✓ | ✓ | ✓ | – |  |
| API and MCP | – | ✓ | ✓ | ✓ | – |  |

<details><summary>Zustände und Unterseiten (37)</summary>

| Zustand (`--open`) | Breit dunkel | Schmal dunkel |
|---|---|---|
| `account` | ✓ | ✓ |
| `account-folders` | ✓ | ✓ |
| `account-question` | ✓ | ✓ |
| `account-storage` | ✓ | ✓ |
| `account-sync` | ✓ | ✓ |
| `account-writing` | ✓ | ✓ |
| `automation` | ✓ | ✓ |
| `backup` | ✓ | ✓ |
| `backup-done` | ✓ | ✓ |
| `backup-error` | ✓ | ✓ |
| `backup-plan` | ✓ | ✓ |
| `categorization` | ✓ | ✓ |
| `categorization-category` | ✓ | ✓ |
| `categorization-filter` | ✓ | ✓ |
| `categorization-network` | ✓ | ✓ |
| `categorization-phishing` | ✓ | ✓ |
| `categorization-running` | ✓ | ✓ |
| `categorization-sort` | ✓ | ✓ |
| `mail-accounts` | ✓ | ✓ |
| `mail-accounts-many` | ✓ | ✓ |
| `mail-accounts-selected` | ✓ | ✓ |
| `statistics-categories` | ✓ | ✓ |
| `statistics-empty` | ✓ | ✓ |
| `statistics-error` | ✓ | ✓ |
| `statistics-full` | ✓ | ✓ |
| `statistics-inbox` | ✓ | ✓ |
| `statistics-loading` | ✓ | ✓ |
| `statistics-senders` | ✓ | ✓ |
| `statistics-table` | ✓ | ✓ |
| `workflow-documents` | ✓ | ✓ |
| `workflow-error` | ✓ | ✓ |
| `workflow-result` | ✓ | ✓ |
| `workflow-rule` | ✓ | ✓ |
| `workflow-rule-preview` | ✓ | ✓ |
| `workflow-setup` | ✓ | ✓ |
| `workflow-template` | ✓ | ✓ |
| `workflow-test` | ✓ | ✓ |

</details>

## Assistent

Galerie: [Issue #968](https://github.com/mahype/TorroWorkplace/issues/968#issuecomment-7087912435).

Aufruf: `torroassistant --demo --settings <abschnitt>`

| Seite | Reiter / Varianten | Breit dunkel | Breit hell | Schmal dunkel | Mittel dunkel | Bemerkung |
|---|---|---|---|---|---|---|
| General | Chats · Profile · History (gezeigt: Chats) | ✓ | ✓ | ✓ | – | Profile über Zustand |
| Voice | Read aloud · Conversation · Models (gezeigt: Read aloud) | ✓ | ✓ | ✓ | ✓ | Conversation über Zustand |
| Skills | – | ✓ | ✓ | ✓ | – |  |
| Bots | – | ✓ | ✓ | ✓ | – | Bot-Editor über Zustand |
| Access | Access · Selections (gezeigt: Access) | ✓ | ✓ | ✓ | – | Selections über Zustand |
| AI | – | ✓ | ✓ | ✓ | – |  |
| API and MCP | – | ✓ | ✓ | ✓ | – | lange Seite: Clients, „Used by the assistant“, eingebaute Werkzeuge |

<details><summary>Zustände und Unterseiten (9)</summary>

| Zustand (`--open`) | Breit dunkel | Schmal dunkel |
|---|---|---|
| `access-bots` | ✓ | ✓ |
| `access-selections` | ✓ | ✓ |
| `bot-editor` | ✓ | ✓ |
| `bot-new` | ✓ | ✓ |
| `no-engines` | ✓ | ✓ |
| `profile-changed` | ✓ | ✓ |
| `profile-editor` | ✓ | ✓ |
| `setup` | ✓ | ✓ |
| `voice-conversation` | ✓ | ✓ |

</details>


## Lücken: nicht erreichbar oder nicht aufgenommen

Nichts davon wurde gefälscht oder aus dem Code „abgeleitet“. Wo ein Bild fehlt, steht der Grund hier.

| Was | Grund | Folge |
|---|---|---|
| **Reiter innerhalb einer Seite**, die nicht der erste sind (Quellen: GitHub/Mail/ntfy, Automation: Rules/Runs, Statistics: Senders/Inbox/Categories, Assistent General: Profile/History, MCP servers: Built-in/Your servers, Konto-Detail Mail: Backup) | `shots.sh` kennt keinen Parameter, der einen Reiter wählt; nur benannte Zustände (`--open`) zeigen einzelne Reiter | Wo es einen Zustand gibt, ist er im Inventar; sonst **nicht belegt**. Vorschlag: Parameter `--tab <n>` (Folge-Issue FI-09, [#1016](https://github.com/mahype/TorroWorkplace/issues/1016)) |
| **Mail-Konto › Backup** | Die Zustände `backup`, `backup-plan`, `backup-error`, `backup-done` öffnen die Seite des Kontos auf dem Reiter Overview, nicht auf Backup | nicht belegt; vermutlich Demo-Fehler, in FI-09 mit prüfen |
| **Suite-Seiten innerhalb einer App** (Appearance, Privacy, General einer App *ohne* Hauptanwendung) | Die Demo geht von installierter Hauptanwendung aus; `--settings appearance` fällt auf die Startseite zurück (Bilder entfernt, da identisch mit Calendars bzw. Accounts) | In den Apps nur die Verweise „Appearance ↗“ und „All settings ↗“ belegt; die eingebetteten Varianten nicht |
| **Chat und Kontakte** | Haben **keine Einstellungsseite** (im Code geprüft: weder `torro-settings-ui` noch Zahnrad); ihre Einstellungen stehen in Control centre › General (Chat, Maps) und Privacy | Befund F-13, keine Aufnahme möglich |
| **Tray-Menü / „Hauptmenü“** | Natives Betriebssystem-Menü, kein Iced-Fenster, daher nicht in `shots.sh`. Aus `crates/torroworkplace/src/tray/menu.rs` gelesen: Control centre · Workspaces (Manage, Save, Vorlagen) · Apps (Mail, App Feed, Calendar, Tasks, Assistant, Chat) · Reminders pausieren · Presence · Quit | nicht visuell belegt |
| **Hover, Fokusring, Tastaturbedienung, Tab-Reihenfolge** | `shots.sh` zeichnet ohne Fenster (laut Skill: nicht im Bild) | Befunde dazu nur, wo sie aus dem Layout folgen; sonst als offene Prüfung in `findings.md` |
| **Echtes Fenster (macOS-Ampel, Ziehen der Spalten, Zoom)**, Mini, Mini hoch, Leiste | Einstellungen erscheinen dort nicht; Fenster nicht gestartet, um laufende Arbeit nicht zu stören | nicht geprüft |
| **Echte Konten, Schlüssel, Mail-Inhalte** | Bewusst nur Demo-Daten (keine privaten Daten in Bildern) | Zustände mit echten Fehlern (Netz, Zertifikate) nur als Demo-Zustand |
| **Light Mode der Zustände**, Mittel (800×600) außer Hauptseiten | Aufwand gegen Nutzen; Light Mode ist für alle Hauptseiten belegt, mittel für Steuerzentrale und je eine App-Seite | Lücke bewusst |
| **Deutsche Texte (`TORRO_LANG=de`)** | Nicht aufgenommen; Textlängen deutscher Beschriftungen sind ein Risiko für die schmale Ansicht | offene Prüfung E-08 |
