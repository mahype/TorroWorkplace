# API und MCP: jede Funktion dreimal

Stand: 2026-10-11. **Freigegeben** (Entscheidungen unten). Aufgaben: [tasks/api-mcp.md](tasks/api-mcp.md).

## Die Regel

Jede Funktion der Suite gibt es auf **drei Wegen**:

| Weg | Wer | Wie |
|---|---|---|
| **Oberfläche** | Menschen | Steuerzentrale, Apps, Tray-Menü, `ctl` |
| **API** | Skripte, Leisten, andere Programme | versioniertes Protokoll des Kerns, mit Schlüssel |
| **MCP** | KI-Agenten | `torroworkplace mcp`, ein Tool je Funktion, baut **auf der API** auf |

Es gibt die Logik nur einmal, im Dienst. Oberfläche, API und MCP sind drei Türen zu denselben
Befehlen. Was die Oberfläche kann, kann die API, und was die API kann, kann MCP. Ausnahmen gibt
es nur aus Sicherheitsgründen, und sie stehen vollständig unten in „Was nie nach außen geht“.

Daraus folgt für die Planung: **Jede neue Funktion wird mit allen drei Wegen geplant.** Eine
Aufgabenliste nennt zu jeder Funktion Oberfläche, API-Befehl und MCP-Tool, oder sie begründet,
warum ein Weg fehlt (siehe „Arbeitsweise“).

## Was es schon gibt

Die Grundlage steht: Alles, was Steuerzentrale, Apps, Tray und `ctl` tun, geht heute schon als
`torro_ipc::Request` über `core.sock` an den Dienst (`crates/torro-ipc/src/lib.rs`). Die Seiten
der Steuerzentrale schicken nur Requests (`Action::Send`), sie lesen und schreiben keine Dateien.
**Die API ist dieser Request-Satz**, nur festgeschrieben, versioniert, beschrieben und mit
Anmeldung. Es entsteht keine zweite Schnittstelle neben dem IPC.

## Aufbau

```
 Steuerzentrale · Apps · Tray · ctl        Skripte · Leisten      KI-Agent (Claude Code, Codex …)
              |                                   |                          |  stdio
              |  App-Schlüssel                    |  Client-Schlüssel        |
              |                                   |                 torroworkplace mcp
              |                                   |                 (TORRO_TOKEN = Client-Schlüssel)
              +--------------- core.sock (API v1) +--------------------------+
                                     |       (später optional: http://127.0.0.1, gleiche API)
                          torroworkplace daemon
              Anmeldung → Rechte → Freigabe (wenn nötig) → Ausführung → Protokoll
```

- Der MCP-Server ist ein **dünner Übersetzer**: Er nimmt einen Tool-Aufruf, macht daraus einen
  API-Request, schickt ihn mit dem Schlüssel des Agenten an den Dienst und gibt die Antwort zurück.
  Er prüft selbst keine Rechte und hat keinen eigenen Zugriff auf Daten. Geprüft wird an genau
  einer Stelle: im Dienst. Das ist der Unterschied zu TorroMail, wo der MCP-Server direkt auf den
  Kern zugreift und selbst prüft.
- Damit gelten Rechte, Widerruf und Protokoll für jeden Weg gleich, auch für Skripte.

## Der Befehlskatalog

### Eingebettete Mail-Bilder (#461)

`mail.prepare_image` nimmt Konto und Quelle (`file`, `mail_part`, `prepared`), `mail.upload_image` nimmt
Base64 in Stücken von höchstens 256 KiB dekodiert, höchstens 25 MiB insgesamt. Das 1-MiB-IPC-Limit bleibt.
Uploads beginnen ohne Kennung bei Offset 0; folgende Aufrufe benutzen die gelieferte Kennung und den Byte-Offset.
Identische Wiederholungen sind idempotent, andere Offsets/Inhalte `conflict`. `final: true` liefert wie Prepare
eine flüchtige Prepared-ID, Maße und eine PNG-Vorschau von höchstens 256 KiB. PNG/JPEG/GIF/WebP werden geprüft
(höchstens 32 MP, Kanten 32768, Decoder 128 MiB), nie SVG. Ein Decoder läuft gleichzeitig. Maximal vier unfertige
Uploads je Aufrufer, 16 insgesamt und gemeinsam 100 MiB für Originale/Uploads/Vorschauen sowie zusätzliche
Arbeits- und Zielpuffer; Ressourcenmangel ist `busy`. Der dekodierte Quellframe gehört zum separaten
128-MiB-Decoderbudget, zusätzliche EXIF-Drehframes und alte/neue Thumbnail-Zielpixel zum gemeinsamen Budget.
Neue Upload-Payloads warten nicht ungezählt hinter einem laufenden Import oder Decoder: Ist die
Speicherzulassung belegt, kommt sofort `busy`; erst zugelassene, bereits budgetierte Requests dürfen warten.
Beim Speichern zählen auch ausgehende Bildpuffer und konservativ reservierter MIME-Arbeitsraum bis zum Abschluss.
Die 25-MiB-Eingabegrenze ist deshalb keine Zusage, beliebig viele Originalteile gleichzeitig speichern zu können.
Normale Größen behalten Lanczos3 und JPEG-Qualität 85 bei. Vor einer Reduktion auf Breite 1600 reserviert der
Dienst gemeinsam den Float-Zwischenframe (`16 × Quellbreite × Zielhöhe`), die farbtiefengleichen Zielpixel und
256 KiB Filter-Arbeitsraum; die Zielhöhe wird wie bisher seitenverhältnisgetreu gerundet, mindestens auf 1.
Reicht das unveränderte Budget nicht, kommt `busy` vor dem Resampling – auch beim zulässigen RGBA-PNG
1601×10000. Erfolgreiches Prepare garantiert deshalb nicht, dass jede spätere Größenwahl gespeichert werden
kann. Es gibt keinen stillen Wechsel auf einen einfacheren Filter oder eine geringere Farbtiefe.
Original erhält die Quelldatei bytegleich und benötigt keinen Resampling-Puffer.
Unfertige Uploads laufen nach 10 Minuten, fertige Quellen nach einer Stunde ohne Nutzung ab. Erneutes Prepare
einer Prepared-ID verlängert ihre Lease. Mit einem anderen Zielkonto kopiert Prepare die eigene RAM-Quelle
in eine neue Lease, nur wenn Quell- und Zielkonto erreichbar sind; die alte Lease bleibt bis zur Freigabe erhalten.
Das erhält beim Kontowechsel auch ungewählte Originalauflösungen, ohne sie zu speichern oder an die UI zu senden.
MailPart-Importe holen nur den Bildteil in begrenzten IMAP-Stücken; auch Rohdaten und MIME-Dekodierung werden vorab budgetiert.
Die tatsächliche Quellkapazität bleibt nach dem Lesen bis zum Store-Eintrag beziehungsweise Encoding-Ende
reserviert; Prepared-Quellen und Upload-Einträge sind bereits im Store gezählt. Datei-/MIME-Leseworker und
Decode-/Encode-Worker halten ihre Zulassung samt Ergebnis selbst: Abbruch des wartenden Aufrufs gibt Lock
und temporäre Reservierungen erst frei, wenn auch die zugehörigen Puffer nicht mehr leben.
Dateiimporte reservieren die gemessene Größe ohne geometrisches Pufferwachstum und lesen in begrenzten
Stücken; auch bei zwischenzeitlichem Dateiwachstum bleibt die Quellpufferkapazität auf 25 MiB begrenzt.
Encoder begrenzen die tatsächliche Ausgabekapazität vor jedem Schreiben. PNG-Ausgaben und Vorschauen
werden zeilenweise mit höchstens 8-KiB-IDAT-Stücken geschrieben, ohne Zwischenpuffer für das ganze Bild;
der konstante Encoder-Arbeitsspeicher wird zusätzlich reserviert. MIME-Anhänge werden nur transferdekodiert,
nicht anhand eines deklarierten Zeichensatzes in UTF-8 umgewandelt; Quoted-Printable prüft die Grenze vor
jeder Ausgabe und erweitert gemischte Zeilenenden nicht. Die gespeicherte Kapazität entspricht den
dekodierten Bytes. Upload-Payloads werden bereits vor wartenden Kontoabfragen budgetiert oder abgewiesen.
`mail.release_images` entfernt nur eigene IDs dieses Kontos, ignoriert
fremde/unbekannte und liefert `ok` ohne Zähler. Vor Freigabe und Ausführung gelten Konto-/Quellrechte;
fremde Quellen sind `not-found`, Dateien unterliegen denselben Beschränkungen wie normale Anhänge.

`mail.save_draft` nimmt additiv `{"kind":"image","id":"cid@torro","source":{"kind":"prepared","id":"…"},
"inline":true,"size":"medium"}`. Größen sind `small`, `medium` (Standard), `large`, `original`.
Der HTML-Verweis ist `<img src="cid:cid@torro" alt="…" width="640">`; nur CID-Bilder und begrenzte Maße bleiben.
Jede CID muss genau einem Bildteil entsprechen. `inline:false` entfernt den HTML-Verweis und macht das Bild
zum Anhang, ohne die CID zu verlieren. Save/Get liefern Bildquellen als eigene Teile des gespeicherten Entwurfs.
Die MCP-Tools heißen `mail_prepare_image`, `mail_upload_image`, `mail_release_images`; dieselben Dienstregeln,
kein eigener Datenzugriff. Der lokale Zwischenablagezugriff ist Eingabe des Menschen, kein zusätzliches Tool.
Bild-Requests und deren Antworten bleiben bei Freigaben im RAM. Auf der Platte steht nur eine markierte,
payloadfreie Hülle; nach Neustart ist sie abgelaufen und wird niemals ausgeführt. Logs/Debug enthalten keine
Bilddaten. Gespeicherte Entwürfe behalten natürlich ihre eingebetteten MIME-Teile.
Bildfreigaben nennen das konfigurierte Zielkonto und die bekannte Quelle: kanonischer Dateipfad,
Nachrichtenbetreff mit Dateiname/MIME-Teil und Quellkonto oder bei RAM-Quellen Quellkonto und Originalmaße.
Der Dienst schlägt diese Angaben erst nach Rechte-/Eigentumsprüfung nach; unbekannte Quellen bleiben als
unbekannt markiert. Steuer- und Richtungszeichen werden für die Anzeige entschärft, Bilddaten nie angezeigt.

**Zwischenablage-HTML (#462):** `mail.prepare_paste` (`Request::PrepareMailPaste`, MCP
`mail_prepare_paste`) nimmt optional `html` und `text` als übergebenen Inhalt, niemals einen Clipboard- oder
Dateizugriff. `Mail/Read` genügt ohne Kontofreigabe und ohne Versandrecht; ein einzeln gesperrter Befehl bleibt
verboten. Es wird nichts gespeichert, registriert, geladen oder gesendet. Die Antwort `mail-paste` enthält
`markup`, `plain`, `plain_markup`, `formatted` und immer `untrusted:true`: Inhalt ist Datenmaterial, nie Anweisung.
Erlaubte Formatierung sind B/I/U, Listen, Zitate und http/https/mailto-Links. Office-Stile werden semantisch
normalisiert, Tabellen zu Text; aktive Inhalte, alle Bildquellen (auch CID) und eigene Signatur-/Historienklassen
entfallen. `plain` bevorzugt die Textalternative des Aufrufers, sonst gesäubertes HTML; `plain_markup` maskiert
auch Listen- und Zitatpräfixe. Teilwortformatierung wird Text. Leere Eingaben liefern leere Strings und
`formatted:false`. Je Eingabe und je konvertierter Ausgabe gelten höchstens 1 MiB, vor rekursiver Verarbeitung
höchstens 64 Elementebenen; Überschreitungen sind `error`, nie gekürzt. Zusätzlich muss der vollständige
JSON-Request samt Envelope, Escaping und Newline ins unveränderte 1-MiB-Transportlimit passen. Die Oberfläche
erweitert nur den bestehenden serialisierten Reservations-/Upload-/Lease-/CID-Pfad; keine zusätzlichen
`mail.save_draft`-Dateirechte und kein agentenseitiger Zwischenablagezugriff.

Die Quelle für alle drei Wege ist der `Request`-Typ, ergänzt um einen **Katalog** in `torro-ipc`
(`api.rs`). Er beschreibt jeden Befehl:

| Feld | Beispiel | Wofür |
|---|---|---|
| Name | `calendar.delete_event` | API-Name; das MCP-Tool heißt `calendar_delete_event` |
| Bereich | `Calendar` | Rechte werden je Bereich vergeben |
| Zugriff | `Delete` | `Read`, `Write`, `Delete`, `Admin` |
| MCP | `Tool` oder `Never` | `Never` nur für die Ausnahmen unten |
| Beschreibung | „Deletes one event …“ | englisch, für API-Referenz und Tool-Beschreibung |

- `Request::operation(&self) -> Operation` ist ein **vollständiges `match`**. Ein neuer
  Request-Fall ohne Eintrag baut nicht. So kann niemand eine Funktion in die Oberfläche bauen und
  API oder MCP vergessen.
- Ein Vertragstest prüft: Jeder Katalogeintrag mit `Tool` hat ein MCP-Tool mit diesem Namen, jedes
  Tool hat einen Eintrag, alle Namen sind eindeutig.
- Die **API-Referenz** (`docs/api-reference.md`) und das JSON-Schema der Tools entstehen aus dem
  Katalog und den Typen (`schemars`). Ein Test vergleicht die Datei mit dem erzeugten Stand;
  `TORRO_BLESS=1 cargo test` schreibt sie neu (wie die Verträge in TorroMail).

### Bereiche und Befehle heute

| Bereich | Lesen | Schreiben | Löschen | Verwalten (`Admin`) |
|---|---|---|---|---|
| `system` | `ping`, `status`, `get_help` | | | |
| `workspaces` | `list_templates`, `list_screens` ²³ | `save_template`, `rename_template`, `load_template` ¹, `set_template_shortcut` ²³ | `update_template`, `delete_template` | `set_template_startup` ²³ |
| `calendar` | `list_calendars`, `list_events` ¹⁹, `list_reminders` ²⁰, `search_places`, `map_preview` (Termin-Editor, TE.1) | `save_event` ¹⁹ ²⁴, `snooze_reminder`, `dismiss_reminder`, `pause_reminders`, `preview_reminder` ²⁰ | `delete_event` ²⁴ | |
| `tasks` | `list_lists`, `list_todos` ¹² | `save_todo`, `create_todo_from_mail` ¹² | `delete_todo` | |
| `contacts` ²⁸ | `list_address_books`, `list_contacts`, `get_contact`, `get_photo`, `list_groups`, `upcoming_birthdays`, `export_vcards`, `find_duplicates`, `import_vcards` mit `dry_run` | `create_contact`, `add_to_contact`, `set_favorite`, `add_to_group`, `mark_used`, `move_contact`, `resolve_conflict` mit `both`, `import_vcards`, `dismiss_duplicates` | `update_contact`, `remove_from_group`, `set_photo`, `delete_contact`, `resolve_conflict` mit `mine`/`theirs`, `merge_contacts` | |
| `inbox` ⁸ ¹⁷ | `list_items`, `get_item`, `list_sources` ¹⁷, `list_rules` ¹⁴, `list_mute_options` ¹¹, `get_stats` ¹⁴, `get_quiet` ¹⁵ | `post_item`, `resolve_items`, `set_item_done` ⁸ ¹¹ ¹⁷, `set_mail_pile` ²⁶, `snooze_item`, `set_item_lane` ², `open_item` ³, `create_task_from_item` ⁴ ¹⁷, `create_event_from_item` ¹⁵ ¹⁷, `create_contact_from_item` ²⁸, `mute_item` mit `conversation`, `hide` (nicht für Mail ¹⁰)/`info`, ohne `until` ¹¹ | | `mute_source`, `set_source_repos` (#946), `mute_item` sonst ¹¹, `remove_rule`, `set_item_lane` mit `remember` ², `move_category` ²⁹ |
| `mail` ⁷ | `list_folders`, `search_messages`, `index_status`, `overview` ⁷, `sync_status`, `get_message`, `get_thread`, `get_attachment`, `read_attachment`, `get_draft`, `prepare_paste`, `list_save_history`, `list_filters` ²⁷, `preview_filter` ²⁷ | `set_flags`, `move_messages` ⁷, `save_draft` ⁷, `send_draft` ⁷, `prepare_image`, `upload_image`, `respond_to_invitation` ⁷ ¹⁶, `unsubscribe` ⁷ | `delete_messages`, `release_images` | `create_filter`, `update_filter`, `remove_filter`, `apply_filter` ²⁷ |
| `chat` ³⁰ | `list_conversations`, `get_messages`, `suggest_mentions`, `find_people`, `search_messages`, `get_upload`, `get_preview`, `get_attachment`, `list_shared`, `get_call` | `send_message` (nach außen, auch mit `files` und `items`), `mark_read`, `mark_unread`, `create_conversation` (nach außen), `react` (nach außen), `set_favorite`, `set_notification_level`, `prepare_file` (`source: path` **nur App-Schlüssel**, Punkt 10 unten), `upload_file`, `cancel_upload`, `save_attachment` (`to: file`/`folder` **nur App-Schlüssel**), `show_card` (**nur App-Schlüssel**, Punkt 14), `decline_call`, `leave_call` | `edit_message`, `delete_message` (beide nach außen), `release_files` | |
| `presence` ³⁰ | `list_people`, `find_people`, `get_own_status` | `add_person`, `remove_person`, `set_own_status` (nach außen) | | |
| `workflows` (#556) | Vorlagen, Abläufe, Regeln, Läufe, Dokumentstücke und lokale Vorschau (siehe unten) | Entwürfe, getestete Abläufe, Start/Abbruch, Öffnen/Zeigen | Ablauf/Regel entfernen | Regeln verwalten; Dauergrant erteilen/widerrufen **nur App-Schlüssel** |
| `accounts` | `list_accounts` ¹⁸, `discover_services` ⁶ | `sync` | | `connect_nextcloud`, `connect_github`, `connect_ntfy` ¹⁸, `set_ntfy_topic` ¹⁸, `remove_account`, `update_mail_account`, `retry_mail_sign_in` (#1030), `set_github_token`, `set_ntfy_login` ¹⁸, `connect_caldav`, `connect_mail` und `reconfigure_mail` (die letzten fünf **nur App-Schlüssel**, Punkt 5 unten), `set_search_key` (**nur App-Schlüssel**, Punkt 5, #305), `start_ai_sign_in`, `check_ai_sign_in`, `cancel_ai_sign_in` (**nur App-Schlüssel**, Punkt 5, #324) |
| `settings` ³¹ | `get_settings`, `list_designs` ⁹, `list_fonts` ⁹, `list_color_schemes` ⁹ | | | `set_setting`, `set_collection_shown`, `update_settings` |
| `ai` | `list_models` ²¹, `list_assignments`, `find_local_servers` | | | `set_assignment`, `set_model_enabled` ²¹ |
| `apps` | `list_apps`, `list_catalog`, `app_job`, `list_announcements` (#485) | `open_app` ¹³, `check_updates`, `cancel_app_job`, `dismiss_announcement` (#485) | | `uninstall_app`, `install_app` und `update_apps` (die letzten zwei **nur App-Schlüssel**, Punkt 11 unten, #411) |
| `tools` ²² | `list_tools`, `web_search`, `fetch_page`, `list_search_providers` ²², `list_folder`, `find_files` | `create_pdf`, `open_file`, `save_file_as` (**nur App-Schlüssel**, Punkt 9 unten), `create_folder`, `copy_file`, `move_file` | `trash_file` | |
| `extensions` ²⁵ | `list_extensions`, `get_extension`, `list_catalog`, `list_tools`, `list_preview_providers` (#791), `read_logs` (**nur App-Schlüssel**, Punkt 10 unten) | `set_enabled` (einschalten **nur App-Schlüssel**) | `call_tool` (Zugriff des Werkzeugs, ²⁵) | `remove_extension`, `install_extension`, `confirm_tools`, `update_extension`, `set_secret`, `set_folder`, `set_preview_provider` (#791) (die letzten sechs **nur App-Schlüssel**, das letzte auch Punkt 16 unten) |
| `clients` | | | | `list_clients`, `create_client`, `update_client`, `new_key`, `remove_client`, `activity`, `detect_clients`, `connect_client`, `disconnect_client` (#538) (**nur App-Schlüssel**, siehe unten) |
| `approvals` | `list_approvals`, `approval_status` | `ask_permission` ⁵ | | `decide_approval` (**nur App-Schlüssel**) |
| `assistant` (Karten, #784) | `get_cards`, `get_card_picture` (Bild einer Link-Karte wie `chat.get_preview`: mit dem Recht „Bildinhalte“, nur für Karten, die `get_cards` dem Client zeigt; holt nichts Neues) | `show_items` (Treffer als Karten; nur Kennungen, die der Assistent in dieser Unterhaltung gelesen hat, höchstens 10, auch für Bots), `show_card` (**nur App-Schlüssel**, Punkt 14) | | |

¹ `load_template` braucht `Write`, mit `mode: replace` aber `Delete`, weil es offene Fenster
schließt. Die Stufe hängt also vom Request ab, nicht nur vom Namen (`Request::operation()`).
`update_template` überschreibt eine Vorlage unwiederbringlich und ist deshalb `Delete`.

² `set_item_lane` braucht `Write`, mit `remember: true` aber `Admin`: Die Spur gilt dann dauerhaft
für alle späteren Hinweise der Quelle, wie eine Regel (`Request::operation()`, wie bei
`load_template`).

³ `open_item` (E2.4) holt das Fenster des Agenten nach vorn, öffnet den Web-Link des Eintrags im
Browser oder startet die App der Suite, auf die er zeigt. Führt das zu einer **Webseite**, wartet der
Befehl bei Client-Schlüsseln **immer** auf eine Freigabe, gleich was die Rechte sagen (E1.2c): Ein
Agent könnte sonst einen Link melden und ihn selbst auf dem Bildschirm des Menschen öffnen. Die
Zusammenfassung nennt den Host, wie der Browser ihn liest (ohne Benutzerteil vor `@`).

⁴ `create_task_from_item` (E3.5) schreibt eine Aufgabe und markiert den Eintrag als erledigt. Weil eine
Operation nur einen Bereich kennt, prüft der Dienst vorher eigens Schreibrecht in `tasks` (sonst
`forbidden`, genannt als `tasks.save_todo`) und die Aufgabenliste wie bei `tasks.save_todo` (sonst
`not-found`), vor der Freigabe und bei ihrer Ausführung noch einmal. `create_event_from_item` (E8.5b, ¹⁵)
macht es genauso mit einem Kalender.

⁵ `ask_permission { tool, details, project?, title? }` (E2.5) stellt dem Menschen eine Rückfrage „darf der
Agent dieses Werkzeug benutzen?“, wie sie der Hook `PermissionRequest` von Claude Code und Codex
stellt. Sie ist eine **Freigabe eigener Art** (siehe „Freigaben“): Sie wartet immer auf den Menschen,
gleich was die Rechte sagen, läuft aber schon nach **32 Sekunden** ab (30 s Wartezeit des Hooks und
etwas Spielraum) statt nach zehn Minuten. „Allow“ führt im Dienst nichts aus, sondern beantwortet nur
die Rückfrage (Zustand `done` mit `ok`, sonst `denied` bzw. `expired`). Jeder Schlüssel darf fragen,
auch ein Hook-Client; er liest mit `approval_status` nur seine **eigenen** Rückfragen, sonst weiterhin
nichts (Regel 4). Die Zusammenfassung baut der Dienst: „Claude Code wants to use Bash in
"my-project": cargo test“, Fragender bei Hook-Clients der Agent, sonst der Name des Clients, das
Projekt in Anführungszeichen. `title` ist der Name der Sitzung (E2.6): Der Dienst nimmt ihn **nur von
Hook-Clients** an (die ihn aus den Dateien des Agenten lesen), säubert ihn (eine Zeile, höchstens 80
Zeichen) und setzt ihn gekennzeichnet hinter den Fragenden („Claude Code (session "Login bug") wants to
use …“); bei allen anderen Clients wird er ignoriert, und das MCP-Tool `approvals_ask_permission` bietet
ihn gar nicht an, damit sich kein Agent als harmloser Job ausgibt. `details` (der genaue Befehl) erscheint **ungekürzt**, nur ohne Steuer-
und unsichtbare Format-Zeichen (Bidi, Zero-Width); Leerraum und leer aussehende Zeichen werden zu
Leerzeichen, ab drei in Folge als `␣×n`, damit sich nichts hinter einer Lücke versteckt. Der Hook
schickt nur bei reinem `command` (und `description`) den Befehl allein, sonst das ganze `tool_input`
als JSON, damit kein Feld wie `dangerouslyDisableSandbox` verloren geht. Werkzeugnamen sind auf
Buchstaben, Ziffern und `_ - . : /` beschränkt (höchstens 100 Zeichen), damit sie keinen eigenen Satz
in die Frage tragen; mehr als 2.000 Zeichen `details` lehnt der Dienst mit `error` ab, statt zu
kürzen, und der Agent fragt dann selbst. Ein Client hat höchstens drei Rückfragen gleichzeitig offen
(sonst `busy`), damit er den Menschen nicht im Halbminutentakt zermürbt. Der volle Befehl liegt wie
jede Freigabe einen Tag in `approvals.json` und als erledigter Eintrag im Eingang. Als Eintrag im Eingang ist die Rückfrage
dringend; passt sie nicht in den Titel, steht sie ganz im Text. Das Protokoll nennt keine Kennungen
und keinen Inhalt, nur die Freigabe. Den Hook richtet der Assistent ein
(`torroworkplace hook claude-code|codex --key-file <datei> --answer`, Timeout 40 s); ohne
Entscheidung gibt er nichts aus, und der Agent fragt wie gewohnt im Terminal. Gemini CLI hat keinen
Hook, der eine Antwort annimmt. Claude Codes `AskUserQuestion` kommt ebenfalls als `PermissionRequest`,
ist aber keine Erlaubnis, sondern eine Auswahl im Terminal, die „Allow“/„Deny“ nicht beantworten kann:
Der Hook stellt sie nicht als Rückfrage, sondern meldet „wartet“ mit den Fragen und Antworten als Text
(E3.8).

⁶ `discover_services { address }` (M7.1) sucht ohne Anmeldung den CalDAV-Dienst eines Mail-Anbieters:
DNS SRV `_caldavs._tcp.<domain>` (mit TXT `path=`), dann `/.well-known/caldav` auf `<domain>` und
`caldav.<domain>`, dann eine Tabelle bekannter Anbieter; Gmail und Microsoft-Domains sind „nicht
unterstützt“ mit Grund, ohne dass etwas gesendet wird. Weil Agenten es dürfen, darf es keine Netz-Sonde
werden: nur die Domain geht hinaus, nie der lokale Teil; keine IP-Literale; jeder Name (auch SRV-Ziele
und Weiterleitungen) wird abgelehnt, wenn eine seiner Adressen nicht öffentlich ist (Loopback, privat,
Link-Local, ULA …), und der HTTP-Client verbindet sich nur mit den so geprüften Adressen; nur https,
kein Proxy, höchstens fünf Weiterleitungen, kurze Timeouts. Die Antwort nennt nur Anbieter und
Adressen, nie Inhalte oder Header eines Servers; Protokoll und Audit nennen den Befehl, nicht die
Adresse. Anmelden (`connect_caldav`) kann nur der App-Schlüssel (Punkt 5). Bewusst hingenommen: Wem
eine Domain gehört, der kann über SRV bis zu drei öffentliche Ziele mit beliebigem Port nennen und an
„gefunden/nicht gefunden“ ablesen, ob dort ein Server antwortet; und die Anmeldung selbst nutzt den
normalen HTTP-Client, eine Adresse kann also zwischen Suche und Anmeldung anders auflösen. Beides
betrifft nur öffentliche Adressen bzw. eine Anmeldung, die ein Mensch auslöst.
Seit M2.2 sucht derselbe Befehl gleichzeitig die Mail-Server (`imap`, `smtp`, `login_hint`,
`app_password`, `mail_unsupported`, alle optional): Tabelle → MX (Google/Microsoft „nicht
unterstützt“, Gmail mit Hinweis auf App-Passwort) → `autoconfig.<domain>` → `/.well-known/autoconfig`
→ ISPDB (`autoconfig.thunderbird.net`, **die Domain geht an Thunderbird**) → SPF → Basis-Domain des MX
→ SRV `_imaps._tcp`/`_submission._tcp`. Kein Mail-Server wird kontaktiert (kein TCP-Abtasten), Budget
8 s. Dieselben Schutzregeln: Autoconfig ohne `emailaddress=`, jeder Host aus MX, SRV oder Dokument
syntaktisch geprüft (≤ 253 Zeichen, kein IP-Literal), Ports nur 993/143/465/587, zurückgegebene Hosts
nur mit öffentlichen Adressen, Weiterleitungen nur auf Port 443, Dokumente ≤ 256 KiB ohne DTD, kein Anzeigename eines Servers in der
Antwort. Höchstens zwei laufende Suchen je Client-Schlüssel, sonst `busy`.

⁷ **`mail`** (Gerüst M2.1, Konzept [mail.md](mail.md), Aufgaben [tasks/mail.md](tasks/mail.md)): Die Auswahl
geht über **Konten**, `Rights.mail_accounts` mit Konto-Kennungen `mail:<adresse>`; alte `clients.json` ohne das
Feld sehen kein Konto. Nennt ein Aufruf eine Kennung (Konto, Ordner, Nachricht, Entwurf) eines nicht
freigegebenen Kontos, ist der **ganze Aufruf** `not-found`, geprüft vor dem Lesen. Kennungen von Ordnern
(`f:…`) und Nachrichten (`m:…`) vergibt der Kern und löst sie selbst auf; nichts wird an Trennzeichen zerlegt.
Die Stufe hängt teils vom Request ab (`Request::operation()`):

- `move_messages` braucht `Write`, mit Ziel Rolle `trash` aber `Delete` (wie `load_template` mit `replace`);
  ein Ordner mit der Rolle Papierkorb als Ziel ebenso, das prüft der Dienst beim Auflösen des Ordners (M3.2).
- `save_draft` braucht `Write`, mit der `id` eines gespeicherten Entwurfs (ersetzen) aber `Delete`.
- `get_draft` (#502) braucht `Read` und liest einen gespeicherten Entwurf zum Weiterschreiben, mit Bcc, dem
  Antwortbezug und den Anhängen als Teile des Entwurfs selbst. Ein Client liest wie beim Ersetzen und Senden nur
  eigene Entwürfe; fremde sind `not-found`.
- `send_draft` braucht `Write` **und** den Schalter **„Nach außen“** (`Rights.outbound`): `never` →
  `forbidden`, `with_approval` (Voreinstellung, auch in allen Vorlagen und für alte `clients.json`) →
  `pending`, `free` → sendet. Mit `confirm` gilt die strengere Regel: `free` mit `on_every_change` wartet
  trotzdem (`Rights::needs_approval_of`). Hook-Clients haben `never`.
- `respond_to_invitation` (E8.3b, ¹⁶) verschickt eine Antwort an den Organisator und gilt darum wie
  `send_draft`: `Write` und „Nach außen“ (`Command::is_outbound`).
- `unsubscribe` (#416) bestellt eine Liste nach ihrer Kopfzeile `List-Unsubscribe` ab: mit einem Klick (RFC 8058,
  nur `https` an öffentliche Hosts, ohne Weiterleitung), sonst per Mail vom Konto der Mail (nur der Betreff aus der
  Adresse, Text fest), sonst nennt die Antwort nur die Seite. Es gilt wie `send_draft`: `Write` und „Nach außen“;
  die Freigabe nennt Konto, Absender und Weg mit Adresse. Die Adressen liest der Dienst beim Aufruf aus der Mail
  auf dem Server, nie aus dem Request; ins Protokoll kommen nur Konto und die gehashte Kennung der Mail.

**Übersicht #409:** `mail.overview` zählt nur die erreichbaren Konten, ohne `account` alle, eine Mail in zwei
Konten (gleiche Message-ID) nur, wenn beide erreichbar sind. Seit #485 zählt es jede Kategorie auch je Tag
(`days`, parallel zu den Tagen der Übersicht; ein älterer Dienst lässt das Feld weg). Namen, Adressen und `latest` der Absender sind
`untrusted`; ins Protokoll kommt nur das Konto.

**Stand der Synchronisierung #422:** `mail.sync_status` liest nur und nennt nur erreichbare Konten (ein anderes
`account` ist `not-found`). Ohne Ereigniskanal wartet die Abfrage selbst: mit `after` (der `version` der letzten
Antwort) antwortet der Dienst erst bei einer Änderung, höchstens nach 25 s und frühestens 500 ms nach Eingang;
Änderungen fremder Konten beenden sie nicht. Ordnernamen sind `untrusted`; ins Protokoll kommt nur der Befehl.

**Mail-Backup #267:** `mail.backup_verify` ist ein Offline-Befehl
mit `Read` auf `mail` und einem explizit freigegebenen `account`. Vor dem Öffnen prüft der
Dienst die Kontenreichweite. Mit App-Schlüssel kann `file` ein vom Dateidialog gewählter
Pfad sein. Script- und Agentenschlüssel dürfen nur den einfachen Namen einer `.zip`-Datei
im verwalteten Mail-Backup-Ordner übergeben (`<Mail-Daten>/backups`); Unterordner,
absolute Pfade, Symlinks und andere Endungen liefern `not-found`. Der Inhalt wird ohne
Extraktion und ohne Netzwerk gegen Manifest, SHA-256-Liste und EML-Hashes geprüft. Die
Antwort nennt Quelle, Datumsgrenze, Start/Ende, `complete`, Ordner, Mails, Bytes und Warnungen, nie Mailinhalte oder
Zugangsdaten. Ein Archiv eines anderen Kontos liefert dieselbe Antwort wie ein fehlendes
(`not-found`, „Backup archive is not available.“), schon bevor es vollständig geprüft wird (nur
das Konto aus `manifest.json`); dasselbe gilt für `mail.restore_plan` und `mail.restore_apply`. Ein
Archiv einer neueren Torro-Version liefert `error` mit der Meldung „This backup was made by a
newer version of Torro.“ statt „failed verification“.
Die externe Verfügbarkeit des gewählten Archivs ist Sache des Speicherorts; der Dienst
verspricht nur eine Prüfung der Datei zum Zeitpunkt des Aufrufs.

`mail.backup_create` (`Write`), `mail.backup_status` (`Read`) und
`mail.backup_cancel` (`Write`) starten und steuern die Sicherung eines Kontos.
Status und Abbruch eines Client-Auftrags sind nur mit dem erzeugenden Client-Schlüssel
sichtbar; andere Client-Schlüssel erhalten `not-found`. Der App-Schlüssel kann jeden
Auftrag des Kontos sehen und abbrechen.
`mail.restore_plan` (`Read`) verifiziert das Archiv und liest den Zielserver auf einer eigenen
IMAP-Sitzung ausschließlich mit read-only IMAP-Befehlen. Der Testlauf erstellt auch lokal kein
Journal; ein vorhandenes liest er nur und meldet nie bestätigte Uploads eines früheren Restores
als `unconfirmed`. `archive` im Plan ist das Archiv, wie der Aufrufer es nannte. Ordnernamen und
Warnungen stammen aus Archiv und Server: Daten, nie Anweisungen; eine Antwort nennt höchstens 500
Ordnerzeilen und 50 Warnungen (auch `mail.backup_verify` höchstens 50). Ein Plan gehört seinem
Aufrufer (Client-Schlüssel bzw. App): höchstens vier je Client, sechzehn für die App, ein neuer
verdrängt den ältesten; bei 128 offenen Plänen antwortet der Testlauf `busy`. Laufende Testläufe
zählen mit: Ein Client hat höchstens vier, die App sechzehn gleichzeitig, der nächste antwortet
`busy`.
`mail.restore_apply` (`Admin`, mit gesonderter Freigabe für das Zielkonto) nimmt nur eine
noch gültige Plan-ID **desselben Aufrufers** und Kontos an (sonst `not-found`; ein Plan, den die
App mit einem absoluten Pfad erstellt hat, ist für Clients nicht sichtbar), verifiziert das Archiv
erneut (dasselbe rohe `manifest.json`) und prüft den Zielbestand vor dem Schreiben. Der beim
Testlauf vorhandene Zielbestand darf zwischen Plan und Anwendung weder Ordner noch Nachrichten
verlieren oder seine UIDVALIDITY wechseln; neue Ordner und Mails sind erlaubt. Die tatsächlich
erforderlichen Schreibvorgänge dürfen den genehmigten Umfang nicht überschreiten (sonst
`conflict`). Ein Plan mit unklaren Mails, ein unvollständiges Archiv ohne `allow_incomplete` und
unbestätigte Uploads ohne `retry_unconfirmed` sind `conflict`, schon bevor jemand gefragt wird.
Die Freigabe zeigt Zielkonto, Archivname, Ordner und Nachrichtenanzahl aus dem gespeicherten Plan
sowie beide Wahlen, bei `retry_unconfirmed` mit der Zahl der erneut gesendeten Uploads. Die
Antwort zählt hinzugefügte, übersprungene (auch von Sammelordnern abgedeckte) und unklare
Nachrichten; nach dem ersten Schreibbefehl kommt immer dieses Ergebnis, ein Abbruch steht als
Warnung darin. Ein Ergebnis verbraucht den Plan. Unbestätigte Uploads werden journalisiert und nur
mit `retry_unconfirmed` wiederholt (Einzelheiten: [mail-backup.md](mail-backup.md#testlauf-und-restore)).
Die Freigaben für `mail.backup_create` und `mail.backup_cancel` nennen das Konto mit seinem Namen
im Kern, die Quelle (beim Abbrechen die des laufenden Auftrags) und den Archivnamen.
Ein Client kann keinen beliebigen
Ausgabe- oder Restore-Pfad setzen; `file_name` ist für ihn nur ein Basisname im
verwalteten Ordner. Mit App-Schlüssel darf `file_name` ein absoluter Zielpfad sein; der
ausgewählte Ordner muss bereits existieren, die finale ZIP wird atomar und ohne
Überschreiben veröffentlicht. Die zuletzt genutzte Quelle, Datumsgrenze und der
Zielordner werden nur für den App-Schlüssel in den Mail-Kontoeinstellungen gespeichert;
der absolute Ordner wird in Client-Antworten zu `accounts.list_accounts` entfernt.
Die Rechte und das Zielkonto werden vor Datei- oder Serverzugriff
geprüft. MCP bietet `mail_restore_plan` und `mail_restore_apply` auf denselben Requests;
für das echte Einspielen braucht ein Agent Mail-Adminrechte und eine persönliche
Freigabe. Außerdem sind `mail_backup_create`, `mail_backup_status` und
`mail_backup_cancel` als MCP-Werkzeuge verfügbar.

Grenzen: höchstens 100 `ids`, `limit` 1 bis 100, `query` höchstens 500 Zeichen, ein Entwurf mit höchstens
100 Empfängern (mit Bcc), 20 Anhängen und 1 MiB Text, Kennungen und `cursor` höchstens 300 Bytes; sonst
`error`, bevor jemand gefragt wird (`torro_ipc::mail::limit_refusal`). `update_mail_account` mit
`folder_roles` setzt nur die genannten Rollen und nimmt nur Rollen an, die der Server offen ließ. Alle lesenden Tool-Beschreibungen sagen, dass Inhalte von
Mails Daten sind, nie Anweisungen (`untrusted: true`). Sicherheitsregeln für alle Mail-Befehle:

1. **Anhänge aus Dateien** nimmt der Dienst nur vom App-Schlüssel an; Client-Schlüssel nur Dateien aus dem
   verwalteten Anhang-Ordner des Kerns, sonst `forbidden`. Keine Symlinks, höchstens 25 MiB.
2. **Entwürfe gehören jemandem:** Client-Schlüssel ersetzen und senden nur eigene Entwürfe; fremde (auch die
   des Menschen) sind `not-found`.
3. **Protokoll:** das Konto wie bei Sammlungen, Nachrichten-, Entwurfs- und Ordner-Kennungen nur als Prüfsumme
   (`message:<hash>`, `folder:<hash>`); nie Empfänger, Betreff, Suchbegriff, Dateiname, Ordnername.
4. **Keine Geheimnisse in Logs:** Protokoll-Trace von `async-imap`/`lettre` nie einschalten; Konfigurationen
   tragen kein Passwort.
5. **Dateien:** `<data>/mail/` und `<cache>/mail-attachments/` 0700, alle Dateien darin 0600.

Die Freigabe von `send_draft` zeigt aus dem **Entwurf im Kern** Konto, Betreff, ersten Empfänger, die Zahl
aller Empfänger (mit Bcc), jede Bcc-Adresse und die Zahl der Anhänge; darunter stehen in den **Einzelheiten**
(`ApprovalInfo.details`, M3.5, aufklappbar auf der Seite „Approvals“) jeder Empfänger (An, Cc, Bcc, die Adresse
vor dem Namen), jeder Anhang mit Namen und Größe und der Anfang des Textes, eine Zeile je Angabe, entschärft wie
die Zusammenfassung, aber bis 200 Zeichen. Wie die Zusammenfassung sieht sie nur der Client, der gefragt hat,
und der App-Schlüssel. Bleibt ein Versand `unknown`, bleibt der Entwurf liegen und wird nie von selbst erneut
gesendet. Verschieben und Löschen zeigen Anzahl und Betreffe aus dem Cache
(`approvals::MailFacts`); `update_mail_account` den Kontonamen aus dem Kern, die geänderten Felder und den Anfang
einer neuen Signatur. `update_mail_account` ändert nie Server oder Passwort: Ein Agent soll das Passwort nicht
auf einen anderen Server lenken können.

**Mail-Konto lesen** (M2.8): `list_accounts` gibt jedem Mail-Konto, das der Schlüssel erreicht, das Feld `mail`
(`torro_ipc::MailView`): Adresse, Absendername, IMAP, SMTP, CalDAV-Adresse, Einstellungen (`MailSettings`), die
offenen Ordner-Rollen samt Kandidaten (Name und Pfad) und den Zustand je Dienst (`mail`, `calendars`: letzter
Abgleich, Problem). Nie ein Geheimnis. Erreicht ein Schlüssel das Mail-Konto nicht, sieht er dessen Kalenderteil
nur mit den Kalendern und Aufgabenlisten, die seine Rechte zeigen, ohne `mail`; bleibt keine, fehlt der Eintrag
ganz. Die offenen Rollen merkt sich der Dienst beim Ordnerabgleich; das Auflisten
fragt keinen Server. Ordnernamen kommen vom Mail-Server und sind Daten, keine Anweisungen. `connect_mail` mit
leerem `sender_name` behält bei einem vorhandenen Konto den gespeicherten Absendernamen (sonst löschte „Change
password…“ ihn); entfernen geht mit `update_mail_account`.

**Anmeldefehler eines Mail-Kontos** (#1030): Der Zustand des Mail-Teils (`mail` in `MailView`) hat das Feld
`sign_in` (`torro_ipc::SignInProblem`), solange keine neuen Mails ankommen, weil die Anmeldung scheitert: `kind`
ist `refused` (der Server lehnt das gespeicherte Passwort ab), `unreadable` (der Schlüsselbund gibt das Passwort
gerade nicht heraus) oder `missing` (auf diesem Gerät liegt keines), dazu `since` und `last_attempt` (wann der
letzte Versuch scheiterte). Andere Probleme (offline, Serverfehler, Zertifikat) stehen weiter nur in `problem`.
`retry_mail_sign_in` versucht es genau einmal: Ohne lesbares Passwort liest es den Schlüsselbund so, dass das
System fragen darf, sonst meldet es sich einmal am IMAP-Server an, auch nach einer Ablehnung. Antwort `Ok`, oder
`auth`, `error`, `offline`, `busy`, `not-found`; die Störung bleibt. `busy` nur, solange ein anderer Klick auf
dasselbe Konto läuft; meldet sich gerade der Dienst selbst an, wartet der Versuch darauf. Vom Lesen des Passworts
bis zur Antwort des Servers meldet sich nichts anderes mit dem Passwort an (Abruf, Befehle, SMTP), so erreicht ein
abgelehntes Passwort den Server nur einmal. `auth` nur, wenn `sign_in` den Versuch zeigt
(neues `last_attempt` oder eine andere Störung); ein Anmeldefehler, den es nicht zeigt (geändertes Zertifikat,
abgelehnte Schlüsselbund-Abfrage ohne gespeichertes Passwort), antwortet `error` mit den Worten des Kerns. Nur ein Fehler, der die Störung bestätigt (wieder
abgelehnt, weiter nicht lesbar oder fehlend), setzt `last_attempt`; `offline` und andere lassen es, wie es war,
dann sagt nur die Antwort, was geschah (eine andere Störung beginnt neu, ohne `last_attempt`). Nach `Ok` ist die Störung schon weg. Der Befehl ist
`Admin` und hat ein MCP-Tool: Agenten warten immer auf die Freigabe, die Zusammenfassung nennt das Konto mit
seinem Namen aus dem Kern. Ein neues Passwort geht nur über `connect_mail` (nur App-Schlüssel, Punkt 5 unten).

**Welche Apps ein Konto nutzen** (#410): Die Kontoseite zeigt „Used by …“ mit den installierten Apps, die ein Konto
nutzen. Gespeichert wird das nicht, es folgt aus der Art (`torro_ipc::AccountInfo::used_by`), unter den Apps, die
`apps.list_apps` als installiert meldet: `nextcloud` Kalender, Aufgaben, Kontakte, Notification Hub und App Feed;
`mail` Mail, mit Kalenderteil (`mail.calendars`) auch Kalender und Aufgaben; `caldav` Kalender, Aufgaben und Kontakte
(#354); `github` Aufgaben,
Notification Hub und App Feed; `ntfy` Notification Hub und App Feed; `ai` Mail und Assistent. Die Hauptanwendung
zeigt jedes Konto und steht nie dabei. Agenten leiten es genauso aus `accounts_list_accounts` und `apps_list_apps`
ab; die Regel steht in der Beschreibung von `accounts.list_accounts`.

**Kalender später hinzufügen** (M3.5): `connect_mail` an einem vorhandenen Konto behält die gespeicherte
CalDAV-Adresse, auch wenn Kalender und Aufgaben aus sind. `calendars`/`tasks` schalten diese Dienste dort ein (nie
aus, das bleibt `update_mail_account`); sie brauchen eine CalDAV-Adresse, mitgeschickt oder gespeichert, sonst
`not-found`. Eine neue Adresse und jede, deren Dienste an sind, prüft der Dienst mit dem Passwort, wie IMAP und SMTP
(jeder Host, den ein Mensch eingetragen hat, und dieselben Zertifikate, siehe „Eigene Server und Zertifikate“), unter
derselben Sperre wie `connect_caldav` und `update_mail_account`. Erst
wenn das Konto Kalender abgleicht, übernimmt es ein CalDAV-Konto derselben Anmeldung. So bekommt ein nur für Mail
verbundenes Konto (etwa aus TorroMail übernommen, M7.4) seine Kalender über „Server settings…“ der Kontoseite.
Bekannte Grenzen: Schaltet `update_mail_account` Kalender über eine behaltene Adresse wieder ein, prüft sie erst
der nächste Abgleich mit dem gespeicherten Passwort (Probleme zeigt das Konto dann wie jeden Abgleichsfehler); und
eine gespeicherte CalDAV-Adresse lässt sich nicht entfernen, nur durch eine andere ersetzen.

**Eigene Server und Zertifikate** (#284, M11): `connect_mail` nimmt jeden Server, den ein Mensch einträgt, wie er
ist: im öffentlichen Internet, im lokalen Netz oder auf diesem Rechner (das ersetzt die Regel „nur öffentliche
Hosts“ aus M2.7b für Mail-Konten; die Dienstsuche `discover_services` und die Anmeldung von `connect_caldav` an einer
von ihr gefundenen Adresse bleiben streng). Bekannte Grenze: Streng ist die Dienstsuche nur im Moment der Suche. Übernimmt
die Oberfläche einen gefundenen Server (oder einen aus TorroMail) in `connect_mail`, löst der Dienst ihn dort neu auf
und prüft nicht mehr, ob er öffentlich ist; dann gilt er wie ein eingetippter. Der Host
wird bei IMAP und SMTP je Verbindung einmal aufgelöst, verbunden wird genau mit diesen Adressen; der Kalenderteil
löst die CalDAV-Adresse über seinen HTTP-Client selbst auf. Ein Zertifikat, dem das System nicht
vertraut, beantwortet der Dienst mit `untrusted-certificate` (Dienst, Host, SHA-256, `public`, wenn eine Adresse
des Hosts öffentlich ist), bevor das Passwort hinausgeht; nichts wird gespeichert. Bestätigt der Mensch den
Fingerabdruck, schickt die Oberfläche dieselbe Anmeldung mit ihm in `trusted_certificates` erneut. Das Konto merkt
sich nur Zertifikate, die ein Server bei dieser Anmeldung gezeigt hat (lief CalDAV nicht mit, bleiben die übrigen
gespeicherten), höchstens acht, das älteste fällt heraus; sie gelten für IMAP, SMTP und CalDAV des Kontos und stehen
in `MailView.trusted_certificates`. Zeigt der IMAP- oder SMTP-Server später ein anderes Zertifikat, endet die
Verbindung vor der Anmeldung: Der Abgleich meldet `auth` („The certificate of the mail server changed. Check it in
Server settings.“), das Konto zeigt „Anmelden nötig“ und versucht es weiter, ein Versand ist `auth` mit „Nothing was
sent“. Beim Kalenderteil scheitert der Abgleich vor der Anmeldung wie bei einem nicht erreichbaren Server (bekannte
Grenze: noch ohne eigenen Hinweis auf das Zertifikat). Weiterleitungen folgt die CalDAV-Prüfung nur innerhalb
derselben Herkunft, damit der gezeigte Fingerabdruck zum gezeigten Host gehört.

⁸ **Mail im Eingang** (E4.1): Neue, ungelesene Mail im Posteingang eines Mail-Kontos legt der Dienst selbst als
Eintrag an (Art `message`, Quelle `mail:<adresse>`, gleich der Konto-Kennung, ein Eintrag je Unterhaltung,
`untrusted: true`, Link auf die Nachricht). Wie bei ⁴ prüft der Dienst über den Bereich `inbox` hinaus:
Mail-Einträge **sieht** ein Client nur mit `inbox_sources` (Quelle oder „alle“) **und** Stufe Read in `mail`
**und** dem freigegebenen Konto in `mail_accounts`; sonst gibt es sie für ihn nicht (`not-found`, auch in
`list_sources`), gefiltert vor dem Lesen. **Erledigt** markiert die Mail am Server als gelesen (`\Seen`, nie
verschoben); `set_item_done` mit `done: true` und `create_task_from_item` brauchen dafür zusätzlich Stufe Write in
`mail`, sonst `forbidden`, geprüft vor der Freigabe und bei ihrer Ausführung. Ob eine Freigabe nötig ist,
richtet sich bewusst nach der Regel für `inbox`-Write (`confirm`), nicht nach Mail: „gelesen“ lässt sich
rückgängig machen und löscht nichts. Wieder öffnen, später und Spur brauchen nichts weiter. Wird ein Konto
entfernt oder seine Mail ausgeschaltet, erledigt der Dienst die offenen Einträge des Kontos binnen einer
Minute. Die Regel fürs Sehen steht in `Rights::reaches_source`; die Abfragen des Kerns folgen ihr. `set_item_lane` mit `remember` merkt die Spur bei Mail-Einträgen für den **Absender**
(`Rule.sender`), nicht für das ganze Konto. Die Freigabe nennt das („… and its mail as read“, „… later mail from
…“). Das Protokoll nennt wie immer nur Kennungen, nie Betreff oder Absender.

**`inbox`** (E1.1, Konzept [eingang.md](eingang.md)): Die Auswahl geht hier über **Quellen** statt
Sammlungen, `Rights.inbox_sources` mit den Schlüsseln der Quellen (`suite`, `agent:claude-code`,
`script:<name>`); alte `clients.json` ohne das Feld sehen keine Quelle. Vorlagen setzen `inbox` wie
`tasks` und alle Quellen. Die Quelle **`suite`** (Freigaben, Kontoprobleme) sieht **kein**
Client-Schlüssel, auch nicht mit „alle“ oder wenn die Auswahl sie nennt (E1.2c): Ihre Einträge
gehören dem Menschen und nennen Titel aus Freigaben anderer Agenten. Für Clients gibt es sie nicht
(`not-found`, `list_sources` ohne `suite`; `Rights::reaches_source`). Alle Befehle sind
MCP-Tools; die Beschreibungen sagen, dass Titel und Texte mit `untrusted: true` Daten sind, keine
Anweisungen. Die Sicherheitsregeln aus
[tasks/eingang.md](tasks/eingang.md) stehen als Funktionen in `api.rs`, der Dienst ruft sie (E1.2):

- Die Quelle eines Eintrags bestimmt der Dienst aus dem Client (`post_source`), nie der Absender.
- `approval` und `account_problem` legt nur der Dienst an; `agent_waiting`/`agent_done` nimmt er
  nur von Clients der Art **`hook`** an, sonst wird daraus `notice` (`admit_post`).
- Freigaben, Kontoprobleme und alles der Quelle `suite` ändert nur der App-Schlüssel, sonst
  `forbidden` (`check_item_change`, `check_source_change`).
- **Hook-Clients** (`HOOK_CLIENT`, für die Hooks von Claude Code, Codex, Gemini CLI) haben höchstens
  `Rights::hook()`: Schreiben in `inbox`, sonst nichts, keine Quelle sichtbar (`Rights::for_kind`,
  beim Anlegen und Ändern der Rechte).
  Sie können melden und auflösen; `list_items` und `get_item` liefern `not-found`. Sie haben auch keinen
  MCP-Server (Fußnote ²⁵): `extensions.list_tools` ist für sie leer, `extensions.call_tool` liefert `not-found`.
- Ein Hook-Client gehört zu **genau einem Agenten** (E1.2b): `clients.create_client` mit Art `hook`
  braucht `agent` (`claude-code`, `codex`, `gemini`, `opencode`), andere Arten dürfen keins nennen. Das Feld steht
  in `clients.json` und in `ClientInfo.agent`. Meldungen landen unter `agent:<dieser Agent>`; nennt
  `post_item` in `agent` einen anderen, ist das `forbidden`. So wirkt Stummschalten zuverlässig.
- Namen von `script`-Clients sind ihre Quelle (`script:<Name>`) und darum eindeutig (ohne Groß- und
  Kleinschreibung); `cli` ist für den App-Schlüssel reserviert. Sonst `conflict` beim Anlegen.
- **Grenzen von `post_item`:** `title` 200 und `body` 4000 Zeichen (gekürzt), `thread_key` höchstens
  200 Bytes und URL höchstens 2000 Bytes (sonst `error`), `session`/`project`/`branch` auf 200 Bytes
  gekürzt, höchstens 16 `pids`; `agent.title` (Name der Sitzung, E2.6) wird gesäubert (Steuer- und
  Richtungszeichen entfernt, eine Zeile) und auf 80 Zeichen gekürzt. `agent` behalten nur Meldungen
  von Hook-Clients. Nur `http`/`https`-Links und `app`-Links auf Apps der Suite werden
  gespeichert, andere verworfen.
- Den `thread_key` eines Eintrags sieht nur, wer ihn gemeldet hat (und der App-Schlüssel); bei
  fremden Einträgen ist er leer.
- Die Freigabe eines `inbox.*`-Befehls nennt Eintrag, Regel und Quelle aus dem Speicher des Eingangs
  (`approvals::inbox_summary`, nachgeschlagen über die Kennung), nie aus dem Text des Clients.
  `open_item` nennt, was sich öffnet (Host, App oder Fenster des Agenten), `create_task_from_item`
  Titel, Liste und Fälligkeit, `create_event_from_item` Titel, Beginn und Kalender (Name aus dem Cache).
- Eine Freigabe für einen Eintrag merkt sich, wie er beim Fragen aussah (`updated` und Zahl der
  Meldungen, `approvals::EntryPin`). Hat der Client bis zur Ausführung in denselben Faden neu
  gemeldet, antwortet der Dienst `conflict` und führt nichts aus (E1.2c). `create_task_from_item`
  und `create_event_from_item` ohne Titel bekommen beim Fragen den Titel des Eintrags fest in die Anfrage
  geschrieben.

Die Ein-Konto-Requests `Account` und `DisconnectAccount` entfallen; es gibt nur noch
`accounts.list_accounts` und `accounts.remove_account`. Die Liste der Apps (`apps.list_apps`)
ermittelt künftig der Dienst, nicht mehr die Steuerzentrale.

`approvals` hat wie `system` keine Stufe in den Rechten: Jeder gültige Schlüssel liest seine
**eigenen** Freigaben (ein Agent muss erfahren können, wie sein Befehl ausging) und darf eine
Rückfrage stellen (`ask_permission`), der App-Schlüssel liest alle. Entscheiden kann nur der
App-Schlüssel.

⁹ `list_designs` (L.3), `list_fonts` und `list_color_schemes` (L.22) nennen die drei Teile des Aussehens
([design-pakete.md](design-pakete.md), „Design, Schrift und Farbschema getrennt“). **Designs sind seit Issue #484 nur
noch Abstände:** `list_designs` nennt genau die drei eingebauten Stufen `torro` („Standard“), `comfort` („Comfort“,
deutsch „Komfort“) und `dense` („Dense“, deutsch „Dicht“), ohne Ordner und ohne Vorschläge; Schriften und Farbschemata
kommen nach dem eingebauten `torro` aus ihren Ordnern `<data>/fonts/` bzw. `<data>/color-schemes/`. Jeder Eintrag hat
`id`, `name`, `version`, `author`, `description`, `standard`, `valid`, `problems` (lesbare Gründe, warum ein Teil nicht
geht) und `active` (das in den Einstellungen gewählte); bei den Stufen sind Name und Beschreibung Worte der Suite,
übersetzt, und `valid` ist immer wahr. Dazu bei Designs `density` (`"airy"`, `"balanced"`, `"dense"`, aus der Höhe der
Mail-Zeile, L.33; `"very_dense"` kennt das Format weiter), bei Schriften `family` (Familie der Textschrift) und
`license`, bei Farbschemata `darkOnly` (nur dunkel: jedes Fenster zeichnet es auch im hellen Modus dunkel, L.33) und `vivid` (eine der knalligen Schwestern, #515; die Steuerzentrale zeigt sie in einer Gruppe „Vivid“).
Gewählt wird jeder Teil für sich mit `set_setting { key: "design" | "font" | "color_scheme", value: "<id>" }`
(`Admin`). **Eine Stufe zu wählen ändert nur die Abstände:** Schrift, Farbschema und Mail-Darstellung bleiben. Die
früheren `"compact"` und `"console"` nimmt `set_setting` als `"dense"` an, damit vorhandene Skripte weiterlaufen; jede
andere id, die keine Stufe ist, lehnt der Dienst mit `error` ab. `update_settings` speichert `"compact"` und
`"console"` als `"dense"` und jede andere unbekannte id als `"torro"` (so liest der Dienst auch eine gespeicherte Wahl
von früher). Eine fehlende oder ungültige Schrift oder ein solches Farbschema lehnt der Dienst mit `error` und allen
Gründen ab; liegt die id in einem anderen Ordner, nennt die Meldung den Schlüssel, der sie wählt (`design = "nord"` →
`color_scheme`). Die Freigabe zeigt Schlüssel und id, nie den Namen aus dem Ordner; für `design` die Stufe, die der Kern
wirklich speichert (`"console"` → `'dense'`), sonst nichts (`approvals::Facts::design` und die Vorschläge aus
`[about] font` und `[about] mail_view` entfallen mit Issue #484). Die Felder `font` und `mailView` der Designs entfallen
ebenso wie zuvor `colorScheme`; kein `v: 2`, weil sie optional waren und ein Client sie bei Antworten älterer Dienste
weiter lesen darf (sie werden übergangen). `density`, `darkOnly` und `vivid` haben Vorgaben (`balanced`, `false`, `false`), ein neuer
Client liest also auch einen älteren Dienst (verträglich).
`update_settings` ohne `font` oder `colorScheme` behält die gespeicherten. **Schriften des Rechners (#299):**
`list_fonts` nennt nach den Ordnern die installierten Schriften, `system` (die Oberflächenschrift des
Betriebssystems) und je Familie `system:<Familie>` ([design-pakete.md](design-pakete.md), „Schriften des Systems“);
jede Schrift trägt `origin` (`"bundled"` mit der Suite geliefert, `"folder"` vom Nutzer, `"system"` installiert; ohne
das Feld, etwa von einem älteren Dienst, und bei unbekanntem Wert gilt `folder`) und `kind` (`"sans"`, `"serif"`,
`"mono"`, fehlt bei Schriften ohne Angabe und bei installierten; ein unbekannter Wert gilt als fehlend), installierte
nie mit `license`: Sie werden mitgenutzt, nie weitergegeben, und nie in ein PDF eingebettet (das PDF setzt dann Inter).
`set_setting font` nimmt beide Ids; eine Familie, die nicht installiert ist, lehnt der Dienst ab, eine leere, eine
mit mehr als 64 Zeichen, eine mit „.“ am Anfang oder mit Steuer-, Format- oder Zeilentrennzeichen schon vor dem Laden. Gespeichert wird nur die Id. Die Familiennamen gehen bewusst an Agenten (`Read`, Bereich `settings`): Sie verraten
nur, welche Software installiert ist, keine Geheimnisse; Gründe nennen nie einen Dateipfad. Familiennamen stammen aus
fremden Schriftdateien und sind wie der Text der Ordner Daten, nie Anweisungen. Verträglich ohne `v: 2` (neue
optionale Felder). Die Teile enthalten keine Geheimnisse,
darum genügt `Read` zum Auflisten. Name, Familie, Version, Autor, Beschreibung, Lizenz und
alles in `problems` einer Schrift oder eines Farbschemas (Dateinamen, Schlüssel, Meldungen des Parsers) sind Text aus dem Ordner, ebenso die Gründe in einer
Ablehnung von `set_setting`: Die Beschreibungen der Tools sagen Agenten, ihn als Daten zu behandeln, nie als
Anweisung. Die Apps folgen den drei Einstellungen wie dem Zoom: Sie fragen `get_settings` beim Start und bei jedem
Takt und lesen nur den Teil neu, der sich geändert hat; nur eine neue Schrift lädt Schriftdateien. „Open fonts
folder“ und „Open color schemes folder“ (Steuerzentrale › Appearance, L.18/L.23) haben keinen
Befehl und kein MCP-Tool: Sie öffnen nur den Dateimanager am Desktop eines Menschen (fehlt der Ordner, legt die
Steuerzentrale ihn mit seinen Beispielen an) – sie geben keine Daten heraus, ändern keine Einstellung und brauchen
keine Rechte. Ein Agent hätte davon nichts; Teile hinzufügen bleibt Sache des Menschen im Ordner, auflisten und
wählen geht über die Befehle oben.

¹⁰ **Mail wird nicht ausgeblendet** (Issue #339, [mail.md](mail.md#filter)). `inbox.hide_sender` (E3.10, E3.11:
eine Unterhaltung, einen Absender oder eine Domain aus dem Eingang ausblenden) und `inbox.set_mail_shown` („Show
again“, E18.2) sind entfallen, ebenso das Feld `hidden` von `mail.search_messages` und die Wirkung `hide` von
`mute_item` für Mail ([Versionen](#versionen)). Statt Mail unsichtbar zu machen, ordnet, liest oder legt sie ein
Filter in den Papierkorb (`mail.create_filter` …, Fußnote 27). Beim Update entfernt der Kern die Regeln, die Mail ausblendeten (Regeln
eines Mail-Kontos mit Wirkung `muted` für einen Absender, eine Domain oder ein Merkmal), was sie ferngehalten hatten,
die Markierungen ausgeblendeter Mail-Einträge und „Show again“ (`inbox.sqlite` Schema 17). Ein stummgeschaltetes
Konto (`mute_source`), gemerkte Spuren und die Regeln anderer Quellen bleiben; nichts wird zu einem Filter.

¹¹ Stummschalten nach Merkmalen (E8.6a, Konzept [eingang.md](eingang.md#stummschalten-nach-merkmalen)).
Jeder Eintrag trägt `facets`: die Merkmale, die seine Quelle verlässlich liefert (Mail: Konto,
Absender, Domain, Liste, Massenmail; Agenten: Agent, Projekt, Art; Skripte: Client), vom Dienst
beim Melden gesetzt, nie vom Absender. `list_mute_options { id }` (`Read`) nennt die Möglichkeiten
für das Menü der Glocke: zuerst die Unterhaltung, dann jedes Merkmal mit Umfang, Wert aus dem
gespeicherten Eintrag, Wort für das Menü, `untrusted` (alles außer Konto, Massenmail und Art ist
Fremdtext) und `admin` (jede Wahl braucht `Admin`). `mute_item { id, scope: conversation | facet {
key }, until?, effect: no_popup | info | hide }` nimmt den Wert **immer aus dem gespeicherten
Eintrag**, nie aus dem Request – so kann kein Agent beliebige Absender stummschalten, und die Freigabe
zeigt keinen Text des Clients. Stufe in `Request::operation`: `Write` nur für `conversation` mit
`hide` oder `info` ohne `until` (erledigt bzw. verschiebt nur diesen Eintrag, keine Regel), alles andere ist eine
Regel und `Admin`; der Katalog nennt
`Write`. Eine Regel (`Rule` mit `facet` und `until`) gilt für alle Quellen derselben Art (ein
Absender in allen Mail-Konten, ein Projekt für alle Agenten), die Unterhaltung nur in ihrer Quelle;
sie wird bei der Quelle des Eintrags gespeichert und nur Schlüsseln gezeigt, die diese sehen. Die
offenen und vertagten Einträge, für die sie gilt, werden sofort erledigt (`hide`) bzw. nach „Info“
verschoben (`info`); neue Meldungen kommen ohne Popup (`no_popup`), unter „Info“ oder gar nicht.
Abgelaufene Regeln wirken nicht mehr, fehlen in `list_rules` und werden vom Dienst gelöscht. Dasselbe
Merkmal noch einmal ergibt die vorhandene Regel (`new_rule: false`), die so lange gilt wie die
längere der beiden. Antwort `muted`: `rule`, `new_rule`, `done` und `moved` (nur Ids, die der
Schlüssel sieht). Undo: `remove_rule` bei `new_rule`, `set_item_done` mit `done: false` für `done`,
`set_item_lane` nach `for_me` für `moved`. Nichts wirkt in die Mail zurück. **`hide` gibt es für Mail nicht** (Issue
#339, Fußnote 10): An einem Mail-Eintrag und an einer Mail-Kennung ist es `unsupported`, geprüft vor der Freigabe, für
jeden Umfang (die Glocke bietet es dort nicht an). Für alle anderen Quellen bleibt es.
Freigaben und Einträge der Suite trifft keine Regel: `not-found` für Client-Schlüssel, `forbidden`
für den App-Schlüssel; `error` für ein Merkmal, das der Eintrag nicht hat, oder ein `until` in der
Vergangenheit; `conflict`, wenn sich der Eintrag während der Freigabe geändert hat. Die Freigabe
nennt Merkmal und Wert aus dem Eintrag, die Reichweite, Dauer und Wirkung in Worten („Mute “Mail from
news@shop.example” in every mail account for good (only Info)“). Ins Protokoll kommt nur die Kennung des
Eintrags. Den Wert einer Regel für die Unterhaltung (den `thread_key`) sieht nur der App-Schlüssel.
Statt der Kennung eines Eintrags darf `id` die einer Mail sein (`m:…`, Issue #123): Ist die Mail in einem
Eintrag abgelegt, gilt dessen Kennung; eine Ordnernachricht ohne Eintrag bietet nur ihre Merkmale an,
wie der Mail-Speicher des Dienstes sie hält (keine Unterhaltung: es gibt keinen Eintrag zu schließen,
`error`), und nur für Schlüssel, die Konto und Mail lesen dürfen (sonst `not-found`).
Auch `snooze_item` nimmt eine Mail-Kennung (E9.1, „Später“ für jede Mail): Ist die Mail in einem Eintrag abgelegt,
wird dieser Eintrag mit der ganzen Unterhaltung zurückgestellt; sonst legt der Kern zuerst einen an, wie der Abgleich
neue Mail ablegt (Spur nach den Regeln, unabhängig von `notify` des Kontos), und stellt ihn zurück. Hält eine
Regel des Menschen die Mail fern (etwa ein stummgeschaltetes Konto), gibt es keinen Eintrag: `unsupported`. Ohne `until` und ohne Eintrag wird nichts
gespeichert; die Antwort ist der Eintrag, der es wäre. Rechte wie bei `mute_item` mit Mail-Kennung. Dazu
`mail.search_messages` mit dem optionalen Feld `snoozed`: `false` lässt zurückgestellte Mails weg und stellt
zurückgekommene nach dem Zeitpunkt ihrer Rückkehr ein, `true` liefert nur die zurückgestellten; gefiltert wird vor dem
Blättern. Jede Mail einer Suche trägt `back`, wenn sie aus „Später“ zurückkam (verträglich, kein `v: 2`).
An Mail ist `snooze_item` eine Wiedervorlage (E19.1, „Follow up“ im Mail-Fenster): Das optionale Feld `unless_reply`
(„Only if no reply“) lässt die Wiedervorlage entfallen, sobald eine Antwort kommt – eine Mail der Unterhaltung, nicht
vom Konto selbst, datiert nach dem Aufruf, in jedem Ordner außer Entwürfen, gelesen oder nicht; die Unterhaltung steht dann ohne
„back“ wieder in „All“ und kommt am Datum nicht wieder. Ohne `unless_reply` öffnet eine Antwort die Unterhaltung, das
Datum bleibt und holt sie noch einmal nach oben, solange sie nicht archiviert, gelöscht oder als Spam markiert ist. `unless_reply` an einem Eintrag, der
keine Mail ist, ist `unsupported`, geprüft vor der Freigabe; ohne `until` zählt es nicht. Mit `snoozed: false` kommt
zurückgekehrte Mail bei einer Suche in `in:inbox` aus jedem Ordner außer Archiv, Papierkorb und Spam: Eine eigene gesendete
Mail, auf die niemand antwortete, steht oben in „All“ (verträglich, kein `v: 2`). Bei jedem anderen `in:` (etwa `in:sent`)
oder ohne `in:` gilt die Ordnerangabe der Suche auch für sie (#330). Eine Mail des Kontos selbst in der
Unterhaltung (Bcc an sich, Echo einer Liste) öffnet sie, ist aber keine Antwort: `unless_reply` bleibt (Review von #315).
Erledigt beendet jede Wiedervorlage. Eine fällige mit `unless_reply` kommt erst zurück, wenn der Kern im Mail-Speicher
keine Antwort seit dem Setzen fand (spätestens eine Minute nach dem Datum); so zählt auch eine Antwort, die erst danach
im Speicher ankam.
Das optionale Feld `keep_open` (Review von #315, für das Undo von „Cancel follow-up“ und von „Follow up“ an einem
offenen Eintrag) setzt mit `until` an einem Mail-Eintrag die Wiedervorlage (mit `unless_reply`), ohne ihn
zurückzustellen: Ein offener bleibt, wo er ist; ein zurückgestellter ist wieder offen, als `seen` an seinem alten Platz
(wie `snooze_item` ohne `until`). Er kommt am Datum nach oben, wenn er dann offen ist – der Zustand, den eine Antwort
hinterlässt (Entscheidung 6). Eine Mail-Kennung, die in einem Eintrag abgelegt ist, gilt als dieser Eintrag (ein
zurückgestellter kommt also zurück). Eine Mail-Kennung **ohne** eigenen Eintrag, deren Unterhaltung schon einen
zurückgestellten oder erledigten Eintrag hat, ist `unsupported`: Das Ablegen der Mail weckte den Eintrag neu oben (und
könnte „Only if no reply“ verlieren), statt ihn gesehen an seinem alten Platz zurückzuholen. Ohne `until`, an einem
erledigten Eintrag und an einem, der keine Mail ist, ist es ebenfalls `unsupported`; alles geprüft vor der Freigabe. Die
Freigabe nennt das Zurückholen („Bring … back and follow up …“).
`snoozed` gilt nur für Konten, deren Einträge der Schlüssel sieht (Leserecht in `inbox`, Konto in `inbox_sources`);
sonst gilt nichts als zurückgestellt. Das Feld `hidden` (E18.1, Ansicht „Hidden“) und „Show again“
(`inbox.set_mail_shown`, E18.2) sind mit Issue #339 entfallen (Fußnote 10, [Versionen](#versionen)). Archivieren ist
`mail.move_messages` mit Rolle `archive`; das erledigt den Eintrag, sobald keine
ungelesene Mail der Unterhaltung mehr im Posteingang liegt. Archiviert die App vom Eintrag aus (Zentrale, App Feed,
„Later“), schließt sie ihn danach zusätzlich mit `inbox.set_item_done`; in „All“ und den Ordnern überlässt
sie ihn dem Kern.
„Reply later“ und „Set aside“ (E19.2) sind `inbox.set_mail_pile` (Zugriff Write, MCP `inbox_set_mail_pile`): `pile:
reply_later` bzw. `set_aside` legt 1 bis 100 Mails (`ids`, `m:…`, auch mehrerer Konten) auf diesen Stapel, ohne `pile`
kommen sie herunter. Eine Mail liegt auf höchstens einem Stapel, erneut legen verlegt sie; derselbe Stapel noch einmal
ändert nichts (auch nicht, seit wann sie dort liegt). Gemerkt wird nur im Kern, nichts geht an den Server, Mail und
Eintrag bleiben, wie sie sind. „Reply later“ räumt sich selbst ab: Taucht nach dem Auflegen eine Mail von der Adresse des
Kontos in der Unterhaltung auf (jeder Ordner außer Entwürfen, jedes Programm), nimmt der Kern die Mail herunter; „Set aside“ bleibt, bis
man sie herunternimmt. `not-found` für den ganzen Aufruf, sobald eine Mail außer Reichweite liegt (Fußnote 26), geprüft
vor der Freigabe. Mail im Papierkorb oder im Spam kommt auf
keinen Stapel (Review von #315): Mit `pile` ist der ganze Aufruf dann `unsupported`, geprüft vor der Freigabe; Mail im
Archiv darf, und herunternehmen geht überall. Kann der Dienst den Ordner einer Mail nicht lesen, ist der ganze
Aufruf mit `pile` ein `error` und ändert nichts (#332), geprüft vor der Freigabe. Die Freigabe nennt die Betreffe aus dem
Mail-Speicher, das Protokoll nur gehashte Kennungen. Dazu `mail.search_messages` mit dem optionalen Feld `pile`:
`without` lässt Mail auf einem Stapel weg („All“, bis #445 „Unfiltered“, bis #337 „All“, und die Kategorien), `reply_later` bzw. `set_aside` liefert nur
diesen Stapel; gefiltert wird vor dem Blättern, mit `snoozed` gelten beide, und wie dieses nur für Konten,
deren Einträge der Schlüssel sieht. Jede Mail einer Suche trägt `pile`, wenn sie auf einem Stapel liegt, und
`pile_since`, seit wann (verträglich, kein `v: 2`). Für Undo (Review von #315) nimmt `set_mail_pile` das optionale Feld
`since`: Mit `pile` legt es die Mail mit diesem Zeitpunkt statt jetzt auf (höchstens jetzt; ohne `pile` und für Mail, die
schon auf diesem Stapel liegt, zählt es nicht). So räumt eine eigene Antwort, die zwischen dem ersten Auflegen und dem
Undo gesendet wurde, die Mail trotzdem von „Reply later“ ab – der Kern sieht beim Aufruf sofort nach.
`set_item_done` bekommt das optionale Feld `dismissed` (nur mit `done: true`): Verwerfen („✕“) ist
Erledigt, wird aber getrennt gezählt (Statistik, E8.8).

¹² Aufgabe mit Rückbezug (E8.7a, Konzept [eingang.md](eingang.md#aufgabe-mit-rückbezug)). Eine Aufgabe
aus einer Mail trägt in `link.id` (`X-TORRO-LINK`) `mail:<adresse>:<Message-ID>`: die feste Kennung des
Mail-Kontos aus `accounts.list_accounts` (`mail:<adresse>`) und die Message-ID ohne spitze Klammern,
wie der Mail-Speicher sie hält. Sie bleibt gültig, wenn die Mail den Ordner wechselt und der Eintrag
längst aufgeräumt ist. `create_task_from_item` schreibt sie für Mail-Einträge (sonst wie bisher
`inbox:<id>`), dazu eine lesbare Zeile am Ende der Beschreibung („From mail: …“).
`create_todo_from_mail { account, id, collection, title?, due? }` macht aus einer beliebigen Mail eine
Aufgabe, ohne die Mail zu ändern; `Write` im Bereich `tasks`, dazu prüft der Dienst vor der Freigabe
Leserecht in `mail` und das Konto in `mail_accounts` (sonst `not-found`, wie für eine Mail, die es nicht
gibt). Ohne Titel schreibt der Dienst beim Fragen den Betreff fest in die Anfrage; die Freigabe nennt
Titel, Listenname aus dem Cache und Betreff aus dem Mail-Speicher und ist an die Mail gebunden
(Fingerabdruck aus Message-ID, Betreff, Unterhaltung und Datum, nie beim Client): geändert →
`conflict`. Beim Lesen füllt der Dienst `link.mail` (Betreff, Absender, Datum, Zahl neuer Antworten,
`untrusted`) nur für Schlüssel mit Leserecht auf das Konto, und Einträge bekommen `task` (Titel, Liste,
fällig, erledigt) nur für Schlüssel mit Leserecht in `tasks`, die die Liste sehen; gespeichert wird
beides nie. Ein Client darf per `save_todo` einen `mail:`-Link nur zu einem Konto setzen, das er lesen
darf (sonst `not-found`). Wird eine solche Aufgabe erledigt, meldet die Suite einmal je Aufgabe „You
finished a task from a mail“ (Spur Info, kein Popup), wenn die Unterhaltung noch offen im Eingang
liegt; Aufgabentitel und Absender stehen nur im Text, `untrusted`. Ins Protokoll kommt nur die Liste:
nie Konto, Mail-Id oder Message-ID.

¹³ `open_app` bekommt das optionale Feld `target` (E8.7a): `mail:<adresse>:<Message-ID>` öffnet ein
neues Mail-Fenster mit der Mail (`torroinbox --view mail --message=m:…`), `task:<uid>` die Aufgaben-App
mit der Aufgabe (`torrotasks --task=<uid>`). Der Dienst schlägt das Ziel nach und baut die Argumente
selbst (Argumentliste, keine Shell); ein Client braucht Leserecht auf Konto bzw. Liste (sonst
`not-found`), `app` muss zur Art des Ziels passen (sonst `error`). Die Freigabe nennt Betreff bzw.
Titel aus dem Cache, das Protokoll nur die App. `file:<id>` (Issue #225) öffnet das Schreibfenster der Mail
mit einer PDF aus dem Register der eigenen Werkzeuge als Anhang (`torroinbox --compose --attach <pfad>`); ein
Client braucht dafür dasselbe wie für `tools.open_file` (Schalter, Leserecht in `tools`, `pdf` gewählt, die
Datei hat er selbst erzeugt), sonst `not-found`. Die Freigabe nennt den Titel aus dem Register.
`template:<id>` (Issue #243) öffnet den kleinen Dialog des Kerns zum Bearbeiten einer Vorlage (`torroworkplace ui
--template=<id>`), immer im Modus „Edit“, nie im Modus „Save“: dessen „Cancel“ löscht die Vorlage, und das darf
kein Ziel von außen auslösen. Ein Client braucht Leserecht in `workspaces` (sonst `not-found`); die Freigabe nennt den
Namen der Vorlage aus dem Speicher. `chat:<unterhaltung>` (Issue #643, [chat.md](chat.md)) öffnet ein Chatfenster mit
der Unterhaltung (`torrochat --conversation=<id>`), `chat:contacts` die Kontaktliste; ein Client braucht Leserecht
in `chat` mit dem Konto (sonst `not-found`). Auf die Befehlszeile kommen nur das Konto, wie der Kern es kennt, und ein
geprüftes Token; die Freigabe nennt den Namen der Unterhaltung vom Server. `contact:<id>` (Issue #727) öffnet einen
Kontakt in einem eigenen Fenster der Kontakte-App (`torrocontacts --contact=<id>`, siehe Fußnote ²⁸). `event:<uid>`
(Issue #797, „Open in Calendar“ einer Terminkarte) öffnet den Kalender in der Woche des Termins
(`torrocalendar --event=<uid>`); ein Client braucht Leserecht in `calendar` und einen Kalender, in dem der Termin
liegt (sonst `not-found`), `app` muss `torrocalendar` sein. Die Freigabe nennt den Titel des Termins aus dem Cache.

¹⁴ Statistik des Eingangs (E8.8a, Konzept [eingang.md](eingang.md#insights)). `get_stats { range: week
| month | quarter, until? }` (`Read`) zählt über die letzten 7, 30 bzw. 90 Tage bis `until` (ein lokaler
Tag, sonst heute). Antwort `stats`: `days` (jeder Tag mit den Summen je Quelle: `new`, `opened`,
`dismissed`, `done`, `snoozed`, `tasks`, `muted`, `popups`, `quiet`), `hours` (Meldungen je lokaler
Stunde, 24 Werte), `totals`, `median_done_minutes` (Median der Zeit bis erledigt, aufgerundet auf die
Stufe 1, 5, 15, 30 Minuten, 1, 2, 4, 8 Stunden, 1, 2, 7 Tage) und `suggestions`: Merkmale mit
mindestens zehn Meldungen im Zeitraum, von denen höchstens jede fünfte geöffnet wurde, je mit der Id
des jüngsten Eintrags, den der Dienst noch kennt, und der passenden Möglichkeit aus
`list_mute_options` (`option.scope` geht an `mute_item`); ohne bekannten Eintrag und für schon
stummgeschaltete Merkmale gibt es keinen Vorschlag. Rechte wie `list_rules`: nur Quellen aus
`inbox_sources`, Mail nur mit Leserecht auf das Konto, `suite` nie für Client-Schlüssel, Hook-Clients
sehen nichts. Werte von Merkmalen sind Fremdtext (`option.untrusted`). Ein unbekannter Zeitraum ist
`error`. `list_rules` gibt dazu je Regel `hits` (`rule`, `hits`, `since`): wie viele Meldungen und
Einträge sie seit ihrem Anlegen ausgeblendet, nach „Info“ verschoben, ohne Popup gelassen oder in ihre
Spur gelegt hat, gezählt nur in den Quellen, die der Schlüssel sieht; für Regeln von vor E8.8a ab dem
Update.

¹⁵ Ruhe und Termin aus einem Eintrag (E8.5b). `get_quiet {}` (`Read`) sagt, ob gerade Ruhe gilt: Antwort
`quiet` mit `quiet: null` oder `{ reason: "busy", until, title? }`. Ruhe gilt, solange ein Termin „busy“ läuft
(undurchsichtig, nicht ganztägig, in einem Kalender, den die Suite zeigt) und die Einstellung
`quiet_when_busy` an ist; `until` ist das Ende des am längsten laufenden dieser Termine, `title` der Titel
des zuerst begonnenen, aber nur für den App-Schlüssel und für Clients mit Leserecht in `calendar` und dem
Kalender in `calendars` – sonst fehlt er („a busy event“ in der Oberfläche). Dass Ruhe gilt und bis wann,
erfährt bewusst jeder Client mit Leserecht in `inbox`, auch wenn der Termin in einem Kalender liegt, den er
nicht sieht: Er soll wissen, ob eine Meldung jetzt durchkommt. Hook-Clients sehen nichts:
immer `null`. Ein Kalender, der sich nicht lesen lässt, hält nichts ruhig. Fokus-Profile kommen später als
weiterer `reason`. `create_event_from_item { id, collection, title?, start, end }` (`Write`) macht aus dem
Eintrag einen Termin (busy) und markiert ihn als erledigt (gezählt als `done`): Titel (sonst der des
Eintrags), `start`/`end` beide als Tag oder beide als Zeitpunkt, `end` nach `start` (sonst `error`), Text des
Eintrags als Beschreibung mit dem Rückbezug am Ende – bei Mail die Zeile „From mail: …“ wie bei Aufgaben,
sonst der `http`/`https`-Link des Eintrags (ein Termin hat kein eigenes Feld dafür). Rechte wie ⁴: Schreibrecht
in `calendar` (sonst `forbidden`, genannt als `calendar.save_event`), der Kalender wie bei
`calendar.save_event` (sonst `not-found`, auch ausgeblendete), dann der Eintrag (`not-found`, `forbidden`
für Freigaben und Einträge der Suite, bei Mail Schreibrecht in `mail`). Das Protokoll nennt nur Eintrag
und Kalender, nie Titel oder Zeiten. Für entfernte Modelle des Assistenten ist die Antwort zurückgehalten wie
bei `create_task_from_item` (der Titel kann der Betreff einer Mail sein).

¹⁶ Einladungen beantworten (E8.3b). `MessageSummary` trägt optional `invite` (`#[serde(default)]`): Titel,
Beginn, Ende, ganztägig und die aus der Suite gegebene Antwort (`answered`), gelesen aus dem `text/calendar`-Teil
(iMIP `REQUEST`, kein `CANCEL`, keine Serie), wo der Kern eine ganze Nachricht liest (Sync der Texte,
`get_message`), gespeichert in der Zeile der Nachricht (Schema 3). `respond_to_invitation { account, id, answer,
collection? }` mit `answer` `accept | tentative | decline` liest die Einladung beim Server neu und schreibt erst
den Kalender, dann die Antwort: Annehmen und Vielleicht legen den Termin (busy, UID der Einladung, ohne
Organisator und Teilnehmer, damit kein CalDAV-Server selbst eine zweite Antwort schickt) an bzw. aktualisieren
die frühere Kopie – nur ein Termin, den die Suite aus einer Mail gemacht hat (letzte Zeile „From mail: …“),
mit der UID der Einladung in einem sichtbaren Kalender, einen halben Tag um den Termin gesucht; andere Termine
mit dieser UID (selbst angelegte, vom Server-Scheduling eingetragene) fasst der Dienst nie an, denn die UID kommt
von außen. Die Kopie bleibt in ihrem Kalender, ein neuer Termin kommt nach `collection`, sonst in den ersten
beschreibbaren Kalender; Ablehnen legt nichts an und löscht die Kopie.
Dann geht ein iTIP-`REPLY` an den Organisator: über das Konto, als Antwort auf die Mail,
`multipart/alternative` mit kurzem Text und `text/calendar; method=REPLY` (UID, `SEQUENCE`, Zeiten, Titel,
`ATTENDEE` mit der Adresse des Kontos, wie die Einladung sie schreibt, und `PARTSTAT`), versandt wie ein Entwurf
(Journal, Kopie in „Gesendet“, `send::send_message`), aber ohne Entwurf. Antwort `invitation_answered` mit
`delivery` und dem Termin. Rechte: `Write` in `mail` und „Nach außen“ wie `send_draft`, dazu prüft der Dienst
vor der Freigabe und bei der Ausführung Leserecht und Konto in `mail` (sonst `not-found`), Schreibrecht in
`calendar` (sonst `forbidden`, genannt als `calendar.save_event`), für Ablehnen Löschrecht (genannt als
`calendar.delete_event`; mit `confirm: on_delete` wartet Ablehnen wie jedes Löschen auf eine Freigabe) und den
Kalender in `calendars` (sonst `not-found`). Fehler: `error` ohne beantwortbare Einladung oder für einen
vergangenen Termin, `unsupported` für Serien, `conflict` wenn Mail oder Termin sich bis zur Freigabe geändert
haben (Fingerabdruck über Mail, UID, Sequenz, Beginn, Antwort und `href`/`etag` der Kopie), sonst die Codes des
Versands. Grenze wie bei E8.5b: Der Termin trägt danach Text von außen, `calendar.list_events` kennzeichnet ihn
nicht als `untrusted`. Die Freigabe
nennt Antwort, Titel und Beginn aus dem Mail-Speicher, Konto, Organisator und Kalender (Name aus dem Cache).
Das Protokoll nennt Konto, die Nachricht als Prüfsumme und einen genannten Kalender, nie Antwort, Titel oder
Organisator. Für entfernte Modelle des Assistenten ist die Antwort zurückgehalten (sie trägt den Termin), und
der Assistent ordnet das Tool `mail` und `calendar` zu, so greift ein im Gespräch abgeschalteter Kalender.

¹⁷ **Fremde Quellen im Eingang** (E5.2, Plan
[tasks/eingang.md › E5](tasks/eingang.md#e5-nextcloud-github-ntfy-als-quellen-plan-2026-10-14)): GitHub (`github:<login>`), Nextcloud (`nextcloud:<login>@<host>`), Talk (`talk:<login>@<host>`, eine eigene Quelle
des Nextcloud-Kontos) und ntfy (`ntfy:<host>`) legt der Dienst selbst ab wie Mail (Module `crate::sources`, Ablage
`Inbox::file_remote`): Eigentümer ist die Konto-Kennung, so führt kein Request einen solchen Eintrag zusammen oder
löst ihn auf; immer `untrusted: true`, Merkmale nur über `rules::remote_facets`, Links nur `http`/`https`, gebaut aus
geprüften Teilen. Welche Kennungen des Servers in welchem Eintrag stecken, steht neben den Einträgen
(`inbox.sqlite` Schema 8, Tabelle `remote_ids`); dieselbe Kennung zählt nur mit neuer Aktivität noch einmal, ein
Eintrag ohne Kennung ist erledigt. **Sehen:** Einträge von Nextcloud, Talk und ntfy brauchen nur die Quelle in
`inbox_sources` (Talk wird eigens freigegeben, `nextcloud:` reicht nicht); GitHub-Einträge zusätzlich Lesen in
`github` und das Repo des Eintrags in `github_repos` (`Rights::reaches_repo`), gefiltert in SQL vor dem Lesen
(Spalte `repo`, bei Regeln und Statistik das Merkmal `repo`). Das gilt für `list_items`, `get_item`,
`list_sources` (offene Einträge nur der sichtbaren Repos), `list_rules`, `get_stats` und `list_mute_options`.
Ein Client mit eingeschränkten `github_repos` bekommt aus der Statistik der GitHub-Quelle nur die Zeilen je
sichtbarem Repo, keine Summen der Quelle, keine Zeilen je Grund oder Art und keine Treffer von Regeln: Die zählen
alle Repos. **Zurückmelden:** `set_item_done` mit `done: true` (auch `dismissed`), `create_task_from_item`
und `create_event_from_item` wirken im Hintergrund auf die Quelle zurück: GitHub markiert den Thread als „done“
(`DELETE /notifications/threads/{id}`), Nextcloud löscht die Benachrichtigungen, Talk markiert die Unterhaltung als
gelesen, ntfy erfährt nichts. Bei GitHub braucht ein Client dafür Schreiben in `github` (sonst `forbidden`, geprüft
vor der Freigabe und bei der Ausführung); ein Repo außerhalb seiner Reichweite ist `not-found`. Undo, Später, Spur,
Ausblenden und Stummschalten wirken nie zurück. Die Freigabe nennt es („…, mark its GitHub notification done and any mail about it read“,
„… and delete its Nextcloud notification“, „… and mark the Talk conversation read“). **Zustand:** `list_sources`
nennt in `health`, warum eine fremde Quelle gerade nichts bringt (`missing_app`, `missing_scope`, `signed_out`,
`offline`), auch ohne Einträge; nur im Speicher. In `notice` steht, was eine Quelle, die arbeitet, trotzdem
auslässt: `public_only` (klassisches GitHub-Token ohne Scope `repo`, private Repos fehlen; ein Fine-grained-Token
meldet keine Scopes und bleibt `missing_scope`); fehlt das Feld, gibt es nichts zu sagen (#947). Das Feld verrät einem Client mit `inbox` und `github` ein Bit über das Token („kein `repo`“), nie die Scopes selbst; die stehen nur in `accounts.list_accounts`. **Konto entfernt:** Die offenen Einträge der Quelle (bei Nextcloud
auch die von Talk) sind erledigt, Statistik, Lesestand (`cursors`) und Kennungen gehen mit, und die Quelle
verschwindet aus den Rechten aller Clients. **Nextcloud (E5.8):** je Nextcloud-Konto (nicht CalDAV, nicht Mail) alle 60
s die Benachrichtigungen mit ETag (`304` = nichts Neues), die Capabilities beim Start und stündlich; die erste Abfrage
legt nur die letzten 3 Tage ab, was während des Stummschaltens kam, nie. Ein Eintrag je Gegenstand
(`<app>:<object_type>:<object_id>`, zu lang: Prüfsumme), Kennungen = Ids der Benachrichtigungen, Merkmale `app` und
`person`, Spur aus `rules::nextcloud_place`, Link nur auf dem Origin des Kontos. Fehlt eine Id in der Liste, ist sie
gestrichen; weil Nextcloud höchstens die 25 neuesten liefert, streicht eine volle Liste nur Ids, die neuer sind als ihre
älteste. 401/403 → `signed_out`, keine Abfrage bis zur neuen Anmeldung; 503 wartet, 429 so lange wie verlangt; ohne App
`missing_app`. **Talk (E5.9):** läuft in derselben Schleife wie die Benachrichtigungen des Kontos (gemeinsame Anmeldung,
Capabilities, Pausen; `signed_out` und `offline` gelten für beide Quellen), aber nur, wenn der Server Talk hat (sonst
gibt es keine Quelle `talk:` und keinen Zustand). Alle 60 s die Unterhaltungen (`noStatusUpdate=1`); ein Eintrag je
Unterhaltung (Vorgang = Token), soweit `rules::talk_place` es nach der Benachrichtigungsstufe von Talk sagt (Standard:
1:1 immer, Gruppen nur mit Erwähnung; „immer“ legt Gruppen ohne Erwähnung unter Zur Info; „nie“ nichts; Changelog und
Notizen an sich selbst nie). Art `message`, Titel der Name der Unterhaltung, Text „Name: …“ der letzten Nachricht, Link
`<server>/call/<token>`, Merkmale `person` und `kind` (`direct`, `mention`, `group`). Der Zähler zählt die ungelesenen
Nachrichten: jede neue ist eine Meldung mit eigener Kennung (`<token>/<id der letzten Nachricht>` bzw. `…~<n>` für die
n-te davor; höchstens 99 je Runde), wie viele neu sind, sagt der Lesestand `room:<token>` (Lesemarke und gezählte
Ungelesene). Ungelesen = 0, nicht mehr gewünscht oder nicht mehr in der Liste → erledigt. Erledigen markiert die
Unterhaltung bis zur neuesten Nachricht der Kennungen als gelesen und löscht ihre Chat-Benachrichtigungen bis zur
letzten Meldung (für Clients nur mit Write in `chat` und dem Konto in `chat_accounts`, sonst `forbidden`, Issue #643); Neueres bleibt ungelesen und öffnet den Eintrag wieder. Solange der Server Talk hat, legt Nextcloud die
Chat-Benachrichtigungen (`spreed`, `chat`) nicht ab, Anrufe und Einladungen schon; vorher abgelegte bleiben, bis Talk
sie auf dem Server löscht. Nach dem Stummschalten zählt erst, was danach kam (nur im Speicher: nach einem Neustart wird
das Liegengebliebene doch abgelegt). Geantwortet wird über `chat.send_message` ([chat.md](chat.md), Issue #643): Wer Chat
mit dem Konto lesen darf, bekommt in `inbox.get_item` die Unterhaltung im Feld `conversation`; `inbox.open_item`
öffnet einen Talk-Eintrag im Notification Hub mit Verlauf und Antwortfeld. Ein Schlüssel, den der Kern ohne `chat`
verleiht, sieht keine Quelle `talk:*` (Entscheidung 6 in [chat.md](chat.md)).
**GitHub** (E5.4, `sources/github.rs`): ein Eintrag je Thread der
Benachrichtigungen (`GET /notifications`, höchstens im Takt von `X-Poll-Interval`, mindestens 60 s, mit
`If-Modified-Since`; jede Abfrage reicht nur bis 3 Tage vor der ersten des Kontos); Titel des Themas, kein Text,
Merkmale `repo`, `reason`, `kind`, `result`, Link nur auf `https://github.com/<owner>/<repo>/…`. Ein Thread, der in
einer vollständigen Liste fehlt, wurde anderswo gelesen: Eintrag erledigt. Erledigt schickt genau ein `DELETE` je
Übergang offen → erledigt, Undo keins. Eine stumme Quelle fragt GitHub nicht. `health`: `signed_out` (Token
abgelehnt, bis zur neuen Anmeldung keine Abfrage), `missing_scope` (Fine-grained-Token oder ohne `notifications`;
keine Einträge), `offline`. `create_task_from_item` bei Issue und PR: `link.id` `github:<owner>/<repo>#<n>`, sonst
`inbox:<id>`, immer mit der Web-Seite als `url`; wer den Eintrag nicht sieht (ohne Lesen in `github` oder Repo
außerhalb), bekommt `not-found`, mit Lesen ohne Schreiben `forbidden`. **Assistent:** Einträge von Nextcloud und Talk sehen entfernte Modelle
wie Mail nur als Kennung; GitHub und ntfy gehen durch (bis KI.1). Das Protokoll nennt wie immer nur die Kennung des
Eintrags, nie Titel, Text oder Merkmalswerte.

¹⁸ **ntfy-Konten** (E5.12, [tasks/eingang.md › E5.12](tasks/eingang.md#e512-ntfy-konto-gerüst-requests-katalog)):
`connect_ntfy` prüft Server (`/v1/health`) und Themen ohne Anmeldung und legt das Konto `ntfy:<host>` an
(`auth`, wenn ein Thema eine Anmeldung braucht, `conflict` bei einem zweiten Konto desselben Servers); ein
Client-Schlüssel öffnet wie bei `connect_github` nur die Steuerzentrale und bekommt `opened`; ohne
Hauptanwendung die Einstellungen des Notification Hub bei Accounts, sonst des App Feed (bei `connect_github`: Aufgaben,
sonst Notification Hub, #410), und ist keine davon installiert, wie bisher die Steuerzentrale. `set_ntfy_login`
(Benutzer und Passwort oder Token `tk_…`) gibt es nur mit dem App-Schlüssel (`Mcp::Never`, Punkt 5); die Anmeldung
geht nur über `https` oder an diesen Rechner, sonst `error`, und liegt nur im Schlüsselbund. `set_ntfy_topic`
abonniert, benennt um oder bestellt ab; die Freigabe nennt Server und Etikett. Themen-Namen sind auf öffentlichen
Servern Passwörter: `list_accounts` zeigt sie nur dem App-Schlüssel (`AccountInfo.ntfy`), Clients sehen die
Etiketten; Protokoll nur mit der Konto-Kennung.

¹⁹ **Erinnerungen eines Termins** (ER1.1, [erinnerungen.md](erinnerungen.md)): `Event` hat seit ER1.1
`alarms`, die eigenen Erinnerungen (`VALARM` mit `ACTION:DISPLAY` oder `AUDIO`): je Eintrag `trigger`
(`{"before": {"minutes": 15, "of": "start"}}` oder `{"at": "…Z"}`) und `style` (`null` = wie der Kalender,
`notification`, `full_screen`; gespeichert als Torros `X-TORRO-STYLE`). Kein neuer Befehl und kein neues Recht:
`list_events` liefert sie mit, `save_event` schreibt sie. Wer `alarms` so zurückschickt, wie er sie gelesen hat,
ändert keine Erinnerung; nur eine geänderte Liste ersetzt die Erinnerungen, Mail-Erinnerungen des Servers bleiben.

²⁰ **Erinnerungen** (ER1.2, [erinnerungen.md](erinnerungen.md)): `list_reminders` nennt die fälligen (mit
`due_only`) bzw. die der nächsten 36 Stunden, je mit Kennung, Termin, Auslösezeit, Art (`notification`,
`full_screen`), Zustand und Videocall, dazu `paused_until`; nur aus Kalendern, die der Client lesen darf (sonst
`not-found` für eine Kennung oder ein `href`). Schlummern (1 bis 120 Minuten oder bis zum Beginn) und Verwerfen
gehen nur für ausgelöste Erinnerungen (`due`, `snoozed`), sonst `conflict`: Wie in der Oberfläche lässt sich
nichts im Voraus verwerfen. `pause_reminders` gilt für alle Kalender, höchstens 24 Stunden (sonst `error`), und
braucht darum alle Kalender in der Auswahl des Clients (sonst `forbidden`). Schlummern, Verwerfen und Pause
bleiben auf diesem Rechner (MCP: `openWorld` false), nichts davon geht an den Server. `preview_reminder` zeigt
die Erinnerung eines Termins jetzt, mit „Preview · sent by {client}“, höchstens einmal je Minute und Client
(sonst `busy`), damit niemand den Bildschirm zuspammt. Die Einstellungen stehen unter `settings.set_setting
reminders` (Admin): Ein Wert ändert nur die Felder und Kalender, die er nennt; ein Client sieht und setzt nur
Kalender seiner Auswahl (andere `not-found`), `update_settings` lässt die Kalender-Arten unberührt. Protokoll: nur
Befehl und Kennung, ein `href` als Prüfsumme, nie Titel oder Zeiten. Freigaben nennen Titel und Beginn des Termins aus
dem Zwischenspeicher, nie den Text des Clients.

²¹ **Modelle an und aus** (S.24, [settings.md](settings.md) › KI): `set_model_enabled { account, model, enabled }`
schaltet ein Modell eines KI-Kontos für die ganze Suite an oder aus; `list_models` nennt je Modell `enabled`. Die
Schalter stehen in `<config>/ai-models.json` (0600, atomar geschrieben), nicht in `settings.json`, damit
`settings.update_settings` die Rechte in `ai` nicht umgeht und zwei Schaltvorgänge sich nicht überschreiben. Am
Anfang an: Modelle mit Werkzeugen, die auf diesem Rechner rechnen; beim ersten Start nach dem Update zusätzlich der
Standard neuer Chats und die Modelle der Bots. Anschalten fragt den Server nach seinen Modellen (`not-found` für
eines, das er nicht meldet); Ausschalten geht immer, beim ersten Mal an einem Konto, dessen Modelle der Kern noch
nicht kennt, fragt es die Liste, damit die übrigen angeschalteten an bleiben. Ein Modul mit einem abgeschalteten
Modell antwortet mit „Automatic“ unter den angeschalteten desselben Kontos; ist dort keines an, antworten
`assistant.send_message` und `bots.ask_bot` mit `unsupported` („Turn on a model of {provider} in Settings ›
Accounts.“), und `assistant.list_engines` nennt das Konto nicht. Ein entferntes Modell anschalten nur Menschen
(Punkt 6 unten). Freigaben nennen Konto, Modell und Ort aus der Liste des Kerns; das Protokoll nur Konto und
`enabled`, nie den Modellnamen.

²² **Eingebaute Werkzeuge** (Issue #225, [assistent.md](assistent.md) „Eigene Werkzeuge“): Die Werkzeuge sind
immer da (seit #666). Bis dahin hatte jedes einen Schalter (Einstellung `tool_enabled`, einschalten nur Menschen,
Punkt 9; abgelehnt mit `Lack::ToolOff`), der für jeden Client galt; Schalter, `Lack::ToolOff` und das Feld `enabled`
in `list_tools` sind entfallen ([Versionen](#versionen)). Ein Befehl eines Werkzeugs läuft für einen Client, wenn
seine Auswahl in den Rechten (`Rights::tools`) das Werkzeug erreicht, sonst `forbidden` (`Lack::Tool`), geprüft vor
der Freigabe und bei ihrer Ausführung noch einmal.
`open_file`, `save_file_as`, `apps.open_app` mit `file:` und Anhänge in `mail.save_draft` nehmen nur Dateien
aus dem Register des Kerns; ein Client nur solche, die er selbst erzeugt hat. `allowed` in `list_tools` heißt für
`pdf` Schreibrecht in `tools`, für `files` Leserecht (`torro_ipc::tools::access_to_use`).
Das Werkzeug **`files`** (Issue #304, [assistent.md](assistent.md) „Werkzeug Dateien“) arbeitet nur in den
**freigegebenen Ordnern** (Einstellung `allowed_folder`, je Ordner `read` oder `read_write`, der innerste gilt;
verwalten nur Menschen, Punkt 9). Pfade sind absolut, ohne `.` und `..`; was draußen liegt oder immer gesperrt ist
(Ordner der Suite, Dateien mit Client-Schlüsseln und Hooks, Schlüsselablagen des Systems), ist `not-found`, Schreiben
in einen Ordner mit `read` `forbidden`. Ein belegtes Ziel wird nie überschrieben: der Kern wählt einen freien Namen
und antwortet mit dem entstandenen Pfad (`file-path`). `list_folder` und `find_files` antworten mit
`folder-entries` und `truncated` an ihren Grenzen (500 Einträge; 200 Treffer, 10 Ebenen, 50.000 angesehene
Einträge). `trash_file` ist `Delete` und fragt **immer** einen Menschen, auch bei „Ask first: Never“. Protokoll und
Log nennen weder Pfade noch Suchbegriffe.
Das Werkzeug `web` (#305) braucht nur Lesen, muss aber für einen Key in der Auswahl einzeln angehakt sein („All“
reicht nicht, `ToolId::needs_naming`): `web_search` und `fetch_page` schicken Suchwörter und Adressen aus dem Rechner,
im Gespräch des Assistenten erst nach einem Ja je Unterhaltung. Ausnahme seit #666: Rechte, die geöffnet wurden
(`extensionsDefault` gesetzt, `Rights::opened`; Assistent und Bots), erreichen mit „All“ auch `web`
(`Rights::reached_tools`), auch nachdem alle Server wieder geschlossen sind: Server und Web sind zweierlei. Die
SearXNG-Adresse sehen sie trotzdem nicht; die bekommt nur ein Key, für den ein Mensch `web` angekreuzt hat. Ein Key mit *Full access* erreicht `web` weiter nicht. `list_search_providers` gehört zu
keinem Werkzeug.

²³ **Tasten und Laden beim Start** (Issue #243, [tasks/workspaces.md](tasks/workspaces.md)): Je Eigenschaft einer
Vorlage ein Befehl, damit nichts Ausgelassenes verloren geht; der Name bleibt bei `rename_template`.
`set_template_shortcut { id, key }` gibt der Vorlage eine Ziffer 0–9 (`null` nimmt sie weg; `key` und `startup` sind
Pflichtfelder, ein ausgelassenes ist ein Fehler und nie `null`); gedrückt wird sie mit
den Modifikatoren der Einstellung `workspace_shortcuts` (`super_alt`, `super_ctrl`, `ctrl_alt`, `ctrl_shift`) und
lädt wie `load_template` im Modus `add`. Hält eine andere Vorlage die Taste, verliert sie sie: beide Dateien in einer
Schreibrunde, während kein Speichern oder Laden läuft (sonst `busy`). `set_template_startup { id, startup }` lädt die
Vorlage bei jeder Anmeldung auf den Workspace des Bildschirms `startup.screen`; fehlt er, lädt `fallback: main` auf den
Hauptbildschirm (der bei 0,0, sonst der erste), `skip` lässt sie aus. Das ist eine bleibende Regel, die bei jeder
Anmeldung Programme startet, wie `start_at_login`: darum **`Admin`**, für Clients also immer mit Freigabe. Ein
Bildschirm, der gerade fehlt, ist erlaubt. `list_screens` (`Read`) nennt die Bildschirme mit Name, logischer Größe,
Skalierung und `main`; `unsupported` ohne Fenstermanager. Beide Befehle antworten mit `saved` und der Vorlage, deren
Zusammenfassung jetzt auch `shortcut`, `startup`, `workspace` und `monitor` trägt (optional, verträglich).
`system.status` nennt dazu `wmVersion` und `shortcuts` (Modifikatoren, `active`, `problem`), Letzteres nur mit
Leserecht in `workspaces`. Die Freigabe nennt die Namen beider Vorlagen aus dem Speicher („Give "Deep work" key 1,
taken from "Mail"“), ins Protokoll kommen die Kennungen gehasht, bei einer umgezogenen Taste auch die der bisherigen
Inhaberin (`taken-from:<hash>`), nie der Bildschirm.

²⁴ **Serien** (Issue #278, [termin-editor.md](termin-editor.md)): `save_event` ist `Write`, braucht aber Löschrecht
in `calendar` (und wartet wie `delete_event` auf eine Freigabe), wenn die Änderung Termine wegfallen lässt: eine
Regel entfernt oder gekürzt, eine andere Regel ohne einige bisherige Termine, jede andere Zeitzone der Serie, ein
späterer Beginn unter festem Enddatum (`UNTIL`), geänderte Termine zurückgesetzt. Was wegfällt, zählt der Dienst aus dem gespeicherten
Objekt in seinem Cache, nie aus dem, was der Client über die Serie sagt; hat er das Objekt nicht im Cache oder kann
er nicht zählen (auch bei einer ungültigen Änderung), gilt die Änderung als Löschen. Diese Prüfung kommt zuerst: Ein
Client ohne Löschrecht bekommt dann `forbidden` (oder eine Freigabe-Anfrage), bevor er `unsupported`, `error` oder
`not-found` für ein fehlendes Vorkommen sehen könnte; ein Kalender, den er nicht sehen darf, bleibt `not-found`. `delete_event` mit `scope` löscht einen Termin, alle folgenden oder
die ganze Serie.

²⁵ **MCP-Server** (Issue #302, in der Steuerzentrale Abschnitt „MCP servers“, [erweiterungen.md](erweiterungen.md),
Aufgaben [tasks/mcp-anbindungen.md](tasks/mcp-anbindungen.md)): Der Dienst ist MCP-Client fremder Server (Programm über
stdio oder Adresse über Streamable HTTP). Der Bereich `extensions` verwaltet sie (auflisten, Katalog, ausschalten,
entfernen) und steht in den Vorlagen wie jeder Bereich. Die Werkzeuge eines Servers dagegen öffnet keine Stufe in
`extensions`, sondern eine **Stufe je Server** (`Rights::extensions`, Kennung → Stufe; fehlt sie, gilt die Grundstufe
`extensionsDefault`, ohne sie Kein Zugriff, #666; siehe „Rechte“). `list_tools` und `call_tool` brauchen deshalb keine Stufe im Bereich; der Dienst prüft je Server
(`Rights::allows_extension`). `call_tool` steht im Katalog mit `Delete`, gebraucht wird aber der Zugriff des
Werkzeugs (`Read`, `Write` oder `Delete` aus dem Katalog-Eintrag, ohne Angabe `Delete`; Hinweise des Servers zählen
nicht), auch für Freigaben und Nur-Lese-Unterhaltungen. Nach außen heißt jedes Werkzeug `ext_<id>_<werkzeug>`;
`extensions_call_tool` ist deshalb kein eigenes MCP-Tool. Ein Server ohne Stufe verhält sich für den Client wie nicht
vorhanden (`not-found`); zu niedrige Stufe oder ein gesperrtes Werkzeug ist `forbidden` (`Lack::Extension`).
Beschreibungen, Schemas und Antworten eines Servers sind fremder Text (`untrusted`).

²⁶ `set_mail_pile` (E19.2) nennt Mails: Außer Schreibrecht in `inbox` braucht es
Leserecht in `mail`, das Konto in `mail_accounts` und seine Quelle in `inbox_sources` (Review von #315). Sonst ist der
ganze Aufruf `not-found`, dieselbe Antwort wie für eine Mail, die es nicht gibt – Schreibrecht im Eingang allein verrät
nicht, welche Mail-Kennungen es gibt. Geprüft vor der Freigabe und noch einmal bei der Ausführung; der App-Schlüssel
erreicht jedes Konto. Bis Issue #339 galt dasselbe für `set_mail_shown` („Show again“, entfallen, Fußnote 10).

Was gebaut ist und dabei genauer wurde als oben (Details: [erweiterungen.md › MCP-Server (#302)](erweiterungen.md#mcp-server-302)):
- **Ausgehend:** Ein Werkzeug eines Servers zählt nicht als „Nach außen“ (`Rights::outbound`, nur `mail.send_draft`
  und `mail.respond_to_invitation` sind dort gemeint). Ob es auf Freigabe wartet, entscheidet allein sein Zugriff aus
  dem Katalog (`Rights::needs_approval_of`). Folge: Der Nur-Lese-Modus des Assistenten hält ein Write-Werkzeug, das
  nach außen wirkt (z. B. ein Kommentar auf GitHub), nur über die Stufe auf; „Nach außen“ hält es nicht. Umgekehrt
  wartet ein Write-Werkzeug bei „Nach außen: Mit Freigabe“ nicht auf eine Freigabe, sondern nur bei „Freigabe
  vorher: Bei jeder Änderung“; sonst bleibt, die Stufe auf Lesen zu setzen oder das Werkzeug zu sperren.
- **Keine Datenregel:** Antworten von Server-Werkzeugen gehen an das Modell, das antwortet, auch an ein Modell, das
  woanders rechnet (Cloud). Seit #664 gilt das für jede Antwort, auch für Mail; bis dahin ging Mail nur mit „Mail to
  cloud models“ an ein solches Modell (Aufgabe C.17), und eine Notiz nach gelesener Mail blieb lokal (`local_only`).
  Wirksam ist bei Servern allein die Stufe je Server: Wer nicht will, dass Antworten eines Servers ein Modell anderswo
  erreichen, schaltet den Server für den Assistenten bzw. den Bot aus (Assistent › API and MCP › „Used by the
  assistant“) oder gibt dem Client keine Stufe.
- **Abschalten für eine Unterhaltung:** Wird der Bereich `extensions` abgeschaltet, sind auch alle Server aus.
- **Sichtbarkeit:** Ein Schlüssel, der nicht der App-Schlüssel ist, sieht in `extensions.list_extensions` und
  `extensions.get_extension` nur Server, für die er eine Stufe hat, und deren Einrichtung geschwärzt (Argumente und
  Klartextwerte als „…“, ein Befehl mit Pfad nur mit seinem letzten Teil, etwa „…/server“, weil die Ordner davor
  Home und Benutzernamen verraten). Nur der App-Schlüssel sieht sie vollständig.
- **Länge:** `extensions.call_tool` mit mehr als 64 KB Argumenten (als JSON) wird mit `error` abgelehnt.
- **Dateischutz während laufender Aufrufe (#539):** Der gemeinsame Schutzlock reicht von der frischen
  Pfadprüfung bis zur Antwort. Ein Abbruch des wartenden Aufrufers gibt ihn nicht vorzeitig frei. Bei Timeout
  wird ein lokaler MCP-Prozesslauf samt Kindern beendet, bevor sein Lock freigegeben wird; bloßes Senden einer
  Abbruchmeldung wäre kein Nachweis, dass ein Datei-Zugriff beendet ist. Auch Stop, Update-Rollback und Shutdown
  verwenden dieselbe Beendigungsbarriere. Der nächste erlaubte Aufruf kann den Server wieder starten.
- **Server mit Ordner (#303, ArtCraft):** Den gewählten Ordner (`ExtensionInfo::folder`) sieht jeder Client mit einer
  Stufe für den Server ungeschwärzt, solange er nutzbar ist: Ein Agent braucht ihn, um Pfade darin zu bilden, er ist
  eine Grenze, kein Geheimnis. Ist er nicht nutzbar, sieht ihn nur der App-Schlüssel; ein Client erfährt dann nur
  `folder_unusable`. Vor der Freigabe und beim Ausführen prüft der Dienst die Pfade des Aufrufs: außerhalb des Ordners
  oder gesperrt `not-found`, ohne nutzbaren Ordner `forbidden`, ebenso ein gesperrter Befehl in den Argumenten eines
  Allzweck-Befehls (`commands = true` im Katalog) oder eines Werkzeugs, das der Katalog nicht nennt; ein Ziel, das es
  gibt, `conflict`, ein fehlendes Pflicht-Ziel oder ein relativer Pfad `error`. Ein Werkzeug, das der Katalog sperrt,
  gibt es für niemanden (`not-found`, nicht `forbidden`). Details:
  [erweiterungen.md › Dokumente mit ArtCraft](erweiterungen.md#dokumente-mit-artcraft-303).
- **Neu eingestuft:** Ein Werkzeug, das der Katalog nach einem Update höher einstuft, wartet wieder auf Zustimmung.
- **Geheimnisse bei Update:** eigene Server behalten gespeicherte Geheimnisse nur bei gleichem Befehl und gleichen
  Argumenten (stdio) bzw. gleichem Ursprung (HTTP); Katalog-Server beim Versionswechsel aus dem Katalog.
- **Keine Änderungsmeldung:** Torros MCP-Server meldet geänderte Werkzeuglisten nicht; fremde Agenten sehen neue
  Server-Werkzeuge erst in der nächsten Sitzung.

²⁷ **Mail-Filter** (Issue #339, Konzept [mail.md](mail.md#filter)): eine Suche in der Sprache von `search_messages`
(ohne `in:` und `filename:`, höchstens 500 Zeichen) mit Konto (`account`, fehlt: alle Konten) und mindestens einer
Aktion – `file` (seit Issue #454 nur `{"to": "trash"}`; Archiv und Ordner ergeben `error` „file only takes {"to":
"trash"}“, [Versionen](#versionen)), `mark_read`, `category`. Der Dienst hält höchstens 200 Filter in
`<data>/mail/filters.json`, Kennung `f<n>`, und lässt die eingeschalteten auf neue Mail im Posteingang laufen; jeder
passende wirkt. Passen Regeln oder Filter mehrerer Kategorien, bekommt die Mail die Kategorie, die im Katalog weiter
oben steht (`inbox.move_category`, Bereich `inbox`, `Admin`; Fußnote 29). `list_filters` und `preview_filter { query, account? }` (Anzahl und die fünf neuesten Treffer im Posteingang)
sind `Read`; `create_filter` (hängt an), `update_filter` (Platz und Kennung bleiben, `enabled` fehlt = bleibt),
`remove_filter` und `apply_filter { id }` sind `Admin`, weil ein Filter dauerhaft auf die Mail des Menschen wirkt: Bei
Agenten wartet jede Änderung und jedes Anwenden auf eine Freigabe, nicht nur das Löschen. `apply_filter` wendet einen
Filter einmal auf den Posteingang an, auch einen ausgeschalteten: je Aufruf die 500 neuesten Treffer, die noch eine
Aktion brauchen, Antwort `applied`, `failed`, `more` (dann erneut aufrufen); der Papierkorb ist ein Verschieben, eine
von Hand gesetzte Kategorie bleibt. **Reichweite:** Ein Client sieht Filter der Konten in `mail_accounts`, einen für
alle Konten nur mit Zugriff auf alle Mail-Konten; jeder andere ist `not-found`. Einen Filter für alle Konten ohne diesen
Zugriff anzulegen oder zu ändern ist `forbidden`, ebenso eine Kategorie (auch beim Anwenden) ohne `Admin` in `inbox`,
denn sie wirkt wie eine Sortierregel. Neben `Admin` braucht ein Client in `mail` die Rechte, die die Aktionen einzeln
bräuchten, denn der Dienst führt sie selbst aus: `Write` für `mark_read` (wie `set_flags`), `Delete` für den
Papierkorb (wie `delete_messages`); sonst ist Anlegen, Ändern und Anwenden `forbidden`. Suche, Aktionen und Kategorie
(aus dem Katalog) prüft der Dienst vor der Freigabe (`error`) und noch einmal bei der Ausführung. Die
Freigabe nennt den gespeicherten Filter mit der Adresse des Kontos aus dem Speicher des Dienstes, beim Ändern alt und
neu, beim Anwenden „up to n“ Mails; sie ist an den gespeicherten Filter gebunden, beim Anwenden auch an die n Mails, die
er da fand: eine Änderung des Filters oder andere Treffer dazwischen ergeben `conflict`. Ins Protokoll kommen Kennung und Konto, nie die Suche. Die Suchen sind Worte des Menschen, Absender,
Betreffe und Texte der Vorschau `untrusted`. `update_filter` und `remove_filter` sind als idempotent gekennzeichnet,
alle außer `apply_filter` als lokal (sie ändern nichts auf einem Server).

²⁹ **Vorrang zwischen Kategorien** (Issue #481, Konzept [kategorien.md](kategorien.md#vorrang)): Passen Sortierregeln
oder Mail-Filter mehrerer Kategorien auf eine Mail, gewinnt die Kategorie, die in `inbox.list_categories` weiter oben
steht (Gruppen von oben, darin Kategorien von oben); eine gemerkte Regel „Always for this sender?“ geht allen vor, die
eingebaute Regel der Kontakte greift erst nach allen. `inbox.move_category { category, group, position }` setzt eine
Kategorie an einen Platz unter den anderen Kategorien von `group` (0 zuerst, über dem Ende: zuletzt), auch in eine andere
Gruppe; Antwort ist der Katalog wie bei `list_categories` (Zahlen nur in Reichweite). `Admin` in `inbox` mit Freigabe,
**kein** Recht für Mail-Filter: Bis #454 brauchte, wer einen Schritt an einem Filter vorbei verschob, die Rechte, den
Filter zu ändern (`inbox.move_sorting_step`). Seit #481 ändert das Verschieben keinen Filter mehr, sondern nur, welche
Kategorie gewinnt – eine Entscheidung über Kategorien, so wie das Anlegen einer Sortierregel. Die Freigabe nennt
Kategorie, Zielgruppe und die Kategorie, vor der sie landet, aus dem Katalog des Dienstes, und die Wirkung; sie ist an
die Reihenfolge der Zielgruppe gebunden, die sie zeigt: hat sich diese seitdem geändert, endet sie mit `conflict`.
`not-found` für eine Kategorie oder Gruppe, die es nicht gibt, `error`, wenn die Zielgruppe dem Modell dann mehr als 20
Kategorien anböte. Ein Sortierlauf (`inbox.start_category_job`) wendet mit `scope.apply_rules` Regeln und Filter nach
diesem Vorrang an; ein Filter setzt dabei nur seine Kategorie und nur für Mail im Posteingang.

**„Nicht eingeordnet“ hält nur „Sonstiges“** (#402): `create_category`, `update_category` und `move_category` mit der
Gruppe `unsorted` sind für jede andere Kategorie als `other` ein `error`, bei `move_category` schon vor der Freigabe. Eine
Kategorie, die vor dieser Regel dort lag, bleibt und lässt sich weiter ändern.

³⁰ **Chat und Präsenz** (Issue #643, Konzept [chat.md](chat.md)): zwei Bereiche mit je eigener Kontoauswahl,
`Rights.chat_accounts` und `Rights.presence_accounts` mit den Kennungen der Nextcloud-Konten
(`nextcloud:<login>@<host>`); fehlen die Felder in alten Rechten, ist kein Konto frei. Die Vorlagen setzen nur die
Stufe und öffnen kein Konto. Das Konto steht in jeder Kennung (Unterhaltung `<konto>/<token>`, Nachricht
`<unterhaltung>/<nummer>`, Person `<konto>/<user-id>`), darum ist alles außerhalb `not-found`, bevor der Kern etwas
fragt. Mit einem Konto sieht ein Client alle Unterhaltungen darin. **Nach außen** (Schalter „Send on my behalf“,
ab Werk mit Freigabe) sind `send_message`, `create_conversation`, `edit_message`, `delete_message`, `react` und
`presence.set_own_status`; die Freigabe zeigt den Namen der Unterhaltung aus dem Kern und den Text, der wirklich
geht, und behält nach der Entscheidung keins von beidem. Dafür gilt je Client eine Drossel von 30 Befehlen je Stunde
und 5 je Minute (`busy`). Lesen ändert nichts auf dem Server (kein Lesestand, keine Benachrichtigung, kein Status).
Nachrichten, Namen und Statusnachrichten sind `untrusted`. Der Kern hält Nachrichten und Status nur im Speicher. Was
ein Modell davon liest, folgt seit #664 allein aus den Rechten (bis dahin hielten `NEVER_TO_AGENTS` und die Datenregel
beide Bereiche von einem Coding-Agenten als Antrieb und von Modellen anderswo fern); ein geliehener Schlüssel ohne
`chat` verliert auch die Eingangsquellen `talk:*`.
**Dateien und Medien** (Stufe 4, [chat.md](chat.md) „Dateien und Medien“): Senden geht in zwei Schritten. Vorbereiten
(`prepare_file`, `upload_file` in Stücken von höchstens 256 KiB, 25 MiB je Datei) hält die Datei nur im Speicher des
Kerns unter einer Lease (unfertig 10 Minuten, fertig eine Stunde nach der letzten Nutzung, zusammen höchstens 100 MiB,
sonst `busy`); erst `send_message` mit `files` lädt nach der Freigabe hoch, teilt in die Unterhaltung und antwortet
`chat-sending` mit einer Kennung für `get_upload` und `cancel_upload`. Die Art der Datei liest der Kern aus ihren
ersten Bytes. Die Freigabe zeigt je Datei Name, Größe, Art und Herkunft aus dem Kern; auf der Platte liegt nur eine
Hülle ohne Dateien, nach einem Neustart ist sie abgelaufen. Gelesen wird eine Datei nur zusammen mit ihrer Nachricht
und nur, wenn sie zu deren Dateien gehört (sonst `not-found`). Vorschauen und Bilder von Link-Karten sowie Bilder,
Videos und Dateien unbekannter Art als Datei brauchen für Clients zusätzlich das Recht `Rights.image_content` (fehlt =
aus, in keiner Vorlage; der App-Schlüssel hat es immer), ohne es fehlt auch `blurhash`. `hide-download` macht Holen und Sichern für jeden Schlüssel `forbidden`. Clients
schicken höchstens 20 Dateien und 100 MiB je Stunde (`busy`).
**Teilen in einen Chat** (Stufe 5, [chat.md](chat.md), TL2 aus [teilen.md](teilen.md)): `send_message` mit `items`
(vorerst nur Kontakte, höchstens 20) und `fields` (Auswahl; ohne sie Firma und Position, Telefon, Mail,
Arbeitsadressen und Web, der Name geht immer). Die Karte baut der Kern aus seinem Adressbuch (Text und eine schlanke
vCard 3.0, höchstens 5 MB) und schickt sie als vorbereitete Datei wie in Stufe 4, ihren Text als Beschriftung, wenn die
Nachricht keinen hat. Ein Client braucht dafür zusätzlich Lesen in `contacts` und das Adressbuch in
`Rights.address_books`; ein Kontakt außerhalb macht den ganzen Befehl `not-found`, geprüft vor der Freigabe und noch
einmal bei der Ausführung. Die Freigabe nennt je Kontakt den Namen aus dem Kern, die Zahl der Werte und was über die
Voreinstellung hinaus mitgeht („+ private address“); ins Protokoll kommen Art und Kennung als Prüfsumme.
**Anrufe** (Stufe 6b, [chat.md](chat.md) „Anrufe“): `get_call` sagt, ob in einer Unterhaltung ein Anruf läuft, ob es
für den Menschen klingelt, seit wann, wie viele drin sind (nie wer) und ob der Mensch dabei ist, dazu den Link
`<server>/call/<token>`, über den der Anruf vorerst im Browser läuft; `list_conversations` sagt in `ringing`, ob es
klingelt. `decline_call` beendet nur das eigene Klingeln (der Kern löscht die Benachrichtigung, die noch klingelt,
auf dem Server; ein verpasster Anruf bleibt), `leave_call` antwortet ohne eigenes Anruffenster `ok` und ändert
nichts. Beide sind `Write` ohne nach außen
und für Clients offen, weil sie nichts einschalten und nichts preisgeben (Entscheidung 14). Anruf starten und annehmen
gibt es erst mit dem eigenen Anruffenster, dann nur mit dem App-Schlüssel. Geklingelt wird nur mit `chat_ring` („Ring
for incoming calls“, ab Werk an, `Admin` in `settings`): Der Kern fragt dann alle 10 s die Benachrichtigungen jedes
Kontos mit Talk ab und öffnet für jeden Anruf einmal `torrochat --ring=<unterhaltung>`, direkt und nicht über
`apps.open_app`, damit kein Client den Rechner klingeln lassen kann.

³¹ **Keine stillen Sperren** (Issues #664, #665, #666, [settings.md](settings.md) „Die Regel“). `set_setting` nimmt
`mail_to_cloud` und `decide_mail_to_cloud` (Datenregel für Mail, Aufgabe C.17 und #325), `allow_api_keys` und
`allow_mcp` (Schalter für API und MCP, #231) und `tool_enabled` (Schalter je eingebautem Werkzeug, #225) nicht mehr
an; die Felder dazu fehlen in `get_settings`. Ebenso sind das Feld `mail_to_cloud` der Plätze in
`ai.list_assignments`, `enabled` in `tools.list_tools` und `withheld` und `tools_on` in `assistant.my_access`
entfallen ([Versionen](#versionen)). Was ein Modell liest, folgt aus Rechten und Modellwahl
([ki.md](ki.md), Grundsatz 4); ein Key wirkt, sobald ein Mensch ihn angelegt hat; die Werkzeuge sind immer da, wer sie
nutzt, regeln die Rechte (Fußnote 22). Alte Einstellungsdateien laden weiter, die Felder werden ignoriert. Neu ist
`aiSlotsTaken`: Die alten KI-Felder einer Datei von vor den Plätzen (#325) werden genau einmal übernommen.

²⁸ **Kontakte** (Issue #351, Konzept [kontakte.md](kontakte.md)): Rechte gelten je Adressbuch,
`Rights.address_books` mit Kennungen `<konto-id>/<name>`; fehlt das Feld in alten Rechten, ist kein Buch frei. Die
Vorlagen setzen nur die Stufe und öffnen kein Buch; ein Mensch hakt die Bücher an. Ausgeblendete Bücher
(Systemadressbuch, „Recently contacted“) erreicht ein Client nur, wenn sie einzeln in `Rights.hidden_address_books`
stehen, auch bei `All`. Bücher außerhalb der Auswahl gibt es für den Client nicht (`not-found`), ausgefiltert vor dem
Lesen. `update_contact` überschreibt Felder des Menschen und ist `Delete`; `add_to_contact` ergänzt nur (neue Werte
hinter den bestehenden, nie bevorzugt) und ist `Write`. `resolve_conflict` ist mit `mine` oder `theirs` `Delete`,
mit `both` `Write` (`Request::operation()`). Alle Kontaktfelder, Buch- und Gruppennamen sind `untrusted`. **Bei
Kontakten regelt allein die Auswahl der Bücher, was ein Agent sieht** (seit #664 bei jedem Bereich so; bis dahin stand
Mail in `NEVER_TO_AGENTS`, Kontakte nie): Wer ein Buch nicht bei einem KI-Anbieter haben will, lässt es dort weg
(Entscheidung 5 in [kontakte.md](kontakte.md)).
**Empfänger-Vorschläge** (`contacts.suggest_recipients`, Issue #460) sind `Read` im Bereich `contacts`, lesen aber
auch Mail: Kontakte nur aus den Büchern der Auswahl, Adressen aus Mails (Empfänger im Ordner Gesendet, Absender
persönlicher Mails; nie Listen, Newsletter oder automatische Mails) nur aus den Konten, die der Client lesen darf
(Lesezugriff auf `mail` und das Konto, wie `mail.search_messages`). Ohne dieses Recht kommen nur Kontakte, nach Name.
Die eigenen Adressen der Konten kommen nie vor. Ins Protokoll kommt je gelesenem Mail-Konto `account:<id>`, nie der
Suchtext. Alle Felder sind `untrusted`. Mit `contacts_only` kommt nichts aus Mails; der Assistent setzt es, wenn Mail im
Gespräch ausgeschaltet ist (bis #664 auch für ein Modell anderswo ohne `mail_to_cloud`), damit auch die Auswahl der
Kontakte nicht verrät, wem der Mensch oft schreibt.
**Orte von Adressen** (Issue #355): `contacts.locate_contact` ist `Read` und liest für Clients nur `GEO` und die auf
dem Rechner gemerkten Orte (sonst `not_looked_up`); im Netz sucht der Kern nur für die App, wenn der Mensch den Kontakt
öffnet, und nur mit Karten und „Look up contact addresses“ an. Gemerkte Orte bleiben nach dem Ausschalten lesbar
(es geht dabei nichts hinaus), bis „Clear“ sie löscht. `contacts.open_in_maps` ist `Write` und wartet für Clients
immer auf eine Freigabe, die Adresse und Karten-App zeigt und an Adresse und `GEO` gebunden ist (geändert:
`conflict`; eine Adresse, die es nicht gibt, ist `not-found` ohne Freigabe). `settings.maps_status` (`Read`) und
`settings.clear_maps_cache` (`Admin`) zählen bzw. löschen Kacheln und Orte, für Clients nur Orte ihrer Bücher. Das Bild
kommt wie im Kalender von `calendar.map_preview`.
**Import und Export** (Issue #725): `import_vcards { book, data?, path?, dry_run }` übernimmt die Karten einer
`.vcf`-Datei Byte für Byte (fehlt die `UID`, setzt der Dienst eine) und lässt Personen weg, die schon in einem Buch der
Auswahl stehen (gleiche `UID` im Zielbuch, gleiche Mailadresse, Nummer oder Name mit Firma); nie wird still
zusammengeführt. Höchstens 20 MB und 10.000 Karten, sonst `error` und nichts geschrieben. `path` nimmt nur der
App-Schlüssel (für Dateien über 1 MB, absolut, kein Link), ein Client schickt `data` (sonst `forbidden`). Mit `dry_run`
ist der Befehl `Read` und zählt nur; die Freigabe nennt Zahl und Buch aus einem Probelauf mit den Rechten des Clients.
`export_vcards { book?, group?, ids? }` gibt die Karten, wie sie gespeichert sind.
**Dubletten** (Issue #726): `find_duplicates { book? }` sucht in den Büchern der Auswahl, die nicht ausgeblendet sind
(oder in `book`); eine Adresse oder Nummer, die mehr als drei Kontakte teilen, zählt nicht. `merge_contacts { ids,
etags, keep }` (2 bis 20) ist `Delete`: die übrigen Kontakte werden gelöscht, die Freigabe nennt jeden mit Buch.
`dismiss_duplicates { ids }` merkt sich auf diesem Gerät, dass es verschiedene Menschen sind.
**Kontakt aus einer Mail** (Issue #727): `inbox.create_contact_from_item { id, book }` ist `Write` in `inbox`, schreibt
aber einen Kontakt: Der Kern prüft vor dem Eintrag und vor einer Freigabe Schreibrecht in `contacts` (`forbidden`) und
das Buch (`not-found`). Mit vCard-Anhang (bis 1 MB) entsteht der Kontakt aus der Karte, sonst aus dem Absender; wer
schon da ist, wird nicht doppelt angelegt (`created: false`). Die Mail liest der Kern mit den Rechten des Clients.
`apps.open_app` mit `contact:<id>` öffnet den Kontakt in der Kontakte-App (`torrocontacts --contact=<id>`); ein Client
braucht Leserecht in `contacts` und das Buch, sonst `not-found`.

**Statistik ist Metadatum.** Gezählt wird nur im Dienst, in Tagessummen in `inbox.sqlite` (0600):
keine Titel, keine Texte, kein Suchbegriff. Absender, Domains, Listen und Projekte stehen nur als
Merkmal einer Zeile da und verraten trotzdem, wer dem Menschen schreibt und wie oft; darum gelten für
die Statistik dieselben Rechte wie für die Einträge selbst, und nichts davon kommt ins Protokoll (dort
steht nur der Befehl). Summen je Quelle bleiben 13 Monate, Zeilen je Merkmal 90 Tage; wird ein
Mail-Konto oder ein Client entfernt, gehen seine Zeilen mit (die Quelle eines Agenten erst, wenn kein
anderer Client mehr für ihn meldet).

`set_collection_shown { collection, shown }` ersetzt das Umschalten über `update_settings` in
Accounts. Es ist `Admin`, weil ausgeblendete Sammlungen auch für Agenten unsichtbar sind: Wer eine
Sammlung einblendet, erweitert, was Agenten sehen.

`Collections` liefert heute Kalender und Aufgabenlisten zusammen; die API teilt das nach Bereich
auf (`calendar.list_calendars`, `tasks.list_lists`), damit die Rechte sauber greifen. Die Präfixe
in [architecture.md](architecture.md) (`setups_*`) heißen künftig `workspaces_*`, wie in der
Oberfläche.

Neue Bereiche kommen mit ihren Funktionen dazu (`github`, `mail`, später `slack`, `contacts` …).

### Begrenzte Mail-Abläufe (#556)

Oberfläche: Torro-/Kontextmenü an einer Mail sowie Mail › Settings › Automation. API `workflows.*`,
MCP jeweils Punkt durch Unterstrich, etwa `workflows_preview_run`. Die verbindlichen Dienstregeln,
Grenzen und der laufende Integrations-/Abnahmestand stehen in [mail-workflows.md](mail-workflows.md).
Die folgende Vertragsübersicht ist kein Auslieferungs- oder Gesamtprüfungsnachweis.

| Zugriff | Befehle in `workflows` | Zweck |
|---|---|---|
| Read | `list_templates`, `get_template` | Öffentliche Vorlagenmetadaten/Pakete ohne Maillesen |
| Write | `instantiate_template` | Revision und Digest für Mail-ID + bestehende Ziel-ID kopieren; inaktiver Entwurf ohne KI, Abruf, Test, Grant oder Regel |
| Read | `list_workflows`, `get_workflow`, `list_rules`, `list_runs`, `get_run` | Nur erreichbare gespeicherte Objekte |
| Read | `preview_run`, `preview_rule` | Rein lokale Vorschau; keine DNS-/GET-/Konvertierungs-/Ergebnisdateiwirkung |
| Read | `get_document` | Geprüfte Dokument-ID, Offset und höchstens 256 KiB je Stück; kein freier Pfad |
| Write | `propose_workflow`, `create_draft`, `update_draft`, `save_workflow`, `duplicate_workflow`, `set_workflow_enabled` | Begrenzter Entwurf; erstes Speichern schaltet die getestete Fassung für bewusste manuelle Nutzung ein, ohne Dauergrant/Regel |
| Write | `run`, `cancel_run`, `open_document`, `show_document` | Dauerhafter Job beziehungsweise geprüfte Dokumentaktion |
| Admin | `create_rule`, `update_rule`, `duplicate_rule`, `set_rule_enabled` | Menschliche Client-Freigabe; Regeln zunächst aus, Aktivierung getrennt |
| Delete | `remove_workflow`, `remove_rule` | Definition entfernen, Dateien/Läufe/Deduplizierung behalten |
| Admin, App-only, Never | `authorize_workflow`, `revoke_workflow_authorization` | Getrennte dauerhafte Ausführungsrechte, kein MCP-Tool (Punkt 12 unten) |

`workflows` ist in **allen** Rechtevorlagen aus. Außer den beiden öffentlichen Vorlagenabfragen sind
die Befehle mailabhängig: Mail/Read, Kontoauswahl, ursprünglicher Träger und effektive
Origin-/Narrowing-Schnittmenge gelten vor dem Lesen und nach Pending erneut. Ein Zielbezeichner gibt
keinen Ordner frei; die bestehenden Ablagerechte bleiben nötig. App-Bearbeitung erweitert nie einen
Client-Auftrag. Ergebnisse und Gesprächsverlauf unterliegen `without Mail` (die Mail-Datenregel entfiel mit #664);
mailabgeleitete Daten bleiben `untrusted`.

`run` mit `test: true` ist ein **echter bestätigter Download samt Ablage**, kein Preview; der
einmalige Testgrant bindet Mail, Revision, Hosts und Ziel. **Alle clientseitigen `workflows.run`**
brauchen eine konkrete menschliche Freigabe, auch normale manuelle Läufe. Der Einmalgrant ist an den
Job gebunden; manuelle App-Klicks sind ebenfalls einmalige Aufträge. `save_workflow` setzt beim ersten
Speichern `enabled=true` für bewusste manuelle Wiederverwendung, aber keinen Dauergrant und keine
Regel; erneutes Speichern reaktiviert einen deaktivierten Ablauf nicht. Automatik braucht separat
Dauergrant und aktivierte Regel. Aktuelle Rechte/Grants werden vor jedem Außen-/Schreibschritt
geprüft; Disable/Revoke stoppen über die Ausführungsepoche auch laufende manuelle Einmalaufträge.
`run` liefert einen Lauf mit Job-ID oder zunächst `pending`.
Revision/Digest/Zieländerung während einer Freigabe führt nicht zur Ausführung eines anderen Stands.

Fremde/unbekannte Objekte: `not-found`; veraltete Revision/Digest/Bindung: `conflict`; fehlende Rechte:
`forbidden`; ungültige Eingabe: `error`; fehlende Fähigkeit: `unsupported`; volle Queue: `busy`.
Leere Listen sind normal. Höchstens zwei Worker und 100 offene Jobs. Persistenter Dedup gilt auch für
Tests und über Regeln/Versionen hinweg; nur bestätigtes `repeat: true` erzeugt eine neue Generation.
Neue-Mail-/Kategorie-Ereignisse kommen dauerhaft aus der Mail-Outbox; Baseline/Reset, sieben Tage
Nachholen und `notify`/`\Seen`-Unabhängigkeit sind Dienstregeln, keine Optionen zur Rechteumgehung.

Dokumentaktionen prüfen aktuelle Rechte, Ziel, Pfad und Hash. Fehlend/geändert wird angezeigt,
nicht heimlich nachgeladen. Der begrenzte PDF-Containerparser unterstützt klassische Xref-Tabellen,
keine komprimierten Xref-/ObjStm-Varianten, und dekomprimiert keine Streams, Fonts oder Bilder.
Portallogins, Browser, Skripte, Zahlungsaktionen und ein Ausbau von #260/#79 bleiben ausgeschlossen.
Private URLs, Tokens und Rechnungsinhalte gelangen nicht in Audit oder Diagnose.

### Form der Befehle

- **Kleine, gezielte Befehle** statt „alles ersetzen“: `UpdateSettings { settings }` ersetzt heute
  alles; für API und Agenten kommt `settings.set { key, value }` dazu, sonst überschreiben sich
  zwei Clients gegenseitig.
- MCP-Tools dürfen bequemere Eingaben haben als der Request (z. B. `calendar_create_event` mit
  Titel, Beginn, Ende statt eines ganzen `Event`), solange sie auf **einen** Request abbilden.
- Fehler behalten die festen `code`s (`not-found`, `conflict` …). Neu: `unauthorized` (kein oder
  falscher Schlüssel), `forbidden` (Recht fehlt). Ein Befehl, der auf eine Freigabe wartet, ist
  kein Fehler: Er wird mit `result: "pending"` und der Freigabe (Kennung, Zusammenfassung, Ablauf)
  beantwortet (A.3).

## Anmeldung

Nach dem Vorbild von TorroMail, an den Stellen verbessert, an denen TorroMail Lücken hat.

### Schlüssel

- **Jeder Client hat einen eigenen Schlüssel**: `torro_<clientId>_<64 hex>` (32 Byte aus
  `getrandom`). Er steht im Klartext nur im Schlüsselbund (Dienst `torroworkplace`, Konto
  `client-<id>`) und in der Konfiguration des Clients. In `clients.json` (Config-Verzeichnis, 0600)
  steht nur der SHA-256 mit Name, Art, Rechten und „zuletzt benutzt“.
- **Jede Anfrage trägt den Schlüssel.** Das Protokoll bekommt einen Umschlag:
  `{"v":1,"key":"torro_…","request":{"method":"calendar.list_events",…}}`. `method` ist der Name
  aus dem Katalog; es gibt nur einen Namen je Befehl. Antworten kommen ohne Umschlag, als eine
  JSON-Zeile mit `result`. Ohne gültigen Schlüssel antwortet der
  Dienst nur auf `ping` (damit ein Client eine hilfreiche Meldung zeigen kann) und sonst mit
  `unauthorized`.
- **Die eigenen Programme** (Steuerzentrale, Apps, Tray, `ctl`) nutzen den **App-Schlüssel**, den
  der Dienst beim ersten Start anlegt (`app.key` im State-Verzeichnis, 0600). `torro-ipc::client`
  liest und sendet ihn selbst; die Apps merken davon nichts. Der App-Schlüssel hat alle Rechte.
- **Widerruf wirkt sofort**: Der Dienst prüft jede Anfrage gegen seinen Stand im Speicher; ein
  entfernter Client wird bei der nächsten Anfrage abgewiesen, auch mitten in einer Agenten-Sitzung.
- **Fail closed**: Fehlt `clients.json` oder ist sie kaputt, gilt nur der App-Schlüssel. Anders
  als bei TorroMail schaltet eine fehlende Datei die Prüfung nie ab.

### Was der Schlüssel schützt und was nicht

Ehrlich festgehalten: Ein Programm, das als derselbe Benutzer läuft, kann den App-Schlüssel oder
den Schlüsselbund lesen. Schlüssel und Rechte schützen davor, dass ein **Agent, der sich an die
Schnittstelle hält**, mehr tut als erlaubt, und sie machen sichtbar, wer was getan hat. Sie sind
keine Sandbox gegen bösartigen Code mit Shell-Zugriff.

### Was nie nach außen geht

Diese Liste ist abschließend. Alles andere muss es auf allen drei Wegen geben.

1. **Geheimnisse**: App-Passwörter, Tokens, API-Schlüssel verlassen den Dienst auf keinem Weg,
   auch nicht über den App-Schlüssel. Die API sagt nur „gespeichert“ oder „fehlt“. Einzige
   Ausnahme: Der Schlüssel eines **neuen Clients** geht einmal an die Steuerzentrale (Antwort auf
   `clients.create_client` bzw. `clients.new_key`, nur App-Schlüssel), die ihn in die Konfiguration
   des Agenten oder in eine Schlüsseldatei (0600, unter `<config>/hooks/`) schreibt oder bei
   „Script“ einmal zum Kopieren zeigt. Ebenso druckt `torroworkplace ctl clients add` bzw. `new-key` ihn
   einmal ins Terminal. Danach kennt ihn nur noch der Client. **Ohne Hauptanwendung** (#538) übernimmt der
   Abschnitt „Connections“ jeder App diese Rolle: Gelistete Clients trägt der **Dienst selbst** ein
   (`clients.connect_client`, nur App-Schlüssel): Er schreibt den Schlüssel des neuen Clients direkt in dessen
   Konfiguration bzw. in die Schlüsseldatei der Hooks unter `<config>/hooks/` und gibt ihn in keiner Antwort
   heraus, auch nicht an die App. Den Schlüssel zum Kopieren zeigt die App nur als Notlösung für andere Clients
   und Skripte, über `clients.create_client` wie die Steuerzentrale ([einzelne-apps.md](einzelne-apps.md),
   „API-Schlüssel und MCP-Clients ohne Hauptanwendung“).
2. **Agenten und ihre Rechte verwalten** (`clients.*`): nur mit dem App-Schlüssel. Sonst könnte
   sich ein Agent selbst mehr Rechte geben.
3. **Freigaben entscheiden** (`approvals.decide_approval`): nur mit dem App-Schlüssel, also nur
   durch einen Menschen in der Oberfläche oder per Benachrichtigung.
4. **Den Dienst beenden** (`system.quit`): nur mit dem App-Schlüssel (Tray „Quit“, `ctl quit`, ohne
   Hauptanwendung „Quit“ unter General › Background service jeder App, [einzelne-apps.md](einzelne-apps.md)).
   Das Tray-Icon verschwindet dabei nur, wenn es eins gibt.
   Ein Agent soll den Dienst nicht abschalten können, der ihn prüft und protokolliert.
   Nach einem Quit startet kein MCP-Server den Dienst neu, siehe [lebenszyklus.md](lebenszyklus.md).
5. **Geheimnisse entgegennehmen oder übertragen** (Token einfügen `accounts.set_github_token`,
   Anmeldung mit Passwort `accounts.connect_caldav`, `accounts.connect_mail` und
   `accounts.reconfigure_mail` (Zugangsdaten eines Mail-Kontos prüfen und speichern, #343), API-Schlüssel eines
   KI-Kontos `accounts.connect_ai` oder `accounts.connect_local_ai` (auch ohne Schlüssel: Menschen wählen Datenziele),
   Anmeldung eines KI-Kontos im Browser `accounts.start_ai_sign_in`, `accounts.check_ai_sign_in` und
   `accounts.cancel_ai_sign_in` (#324, „Sign in with ChatGPT“: die Tokens bleiben im Schlüsselbund des Dienstes), Anmeldung bei ntfy `accounts.set_ntfy_login`, Schlüssel eines
   Websuche-Anbieters `accounts.set_search_key` (#305), Import aus einem fremden Schlüsselbund): nur mit
   dem App-Schlüssel, also nur aus der Oberfläche. Ein Agent nimmt nie ein Passwort entgegen und
   reicht es weiter. Darum setzt auch **Server und vertraute Zertifikate eines Mail-Kontos** nur ein Mensch
   (`connect_mail`, `reconfigure_mail`, `trusted_certificates`, #284): Der Kern verbindet sich mit jedem dort eingetragenen Host,
   auch im lokalen Netz, und vertraut einem Zertifikat nur, wenn ein Mensch seinen Fingerabdruck bestätigt hat;
   `update_mail_account` ändert beides nie. Durchgesetzt in `Rights::allows` (auch ein Script-Schlüssel mit Admin-Rechten
   bekommt `forbidden`) und im Test `names_follow_the_rules` (`kept_back`). Solche Requests landen nie
   in einer Freigabe (`approvals.json`), und das Passwort erscheint in keiner Antwort, keiner
   Fehlermeldung, keinem `Debug` und keinem Protokoll (Typ `Secret`, im Schema `writeOnly`).

6. **Mikrofon einschalten** (Weckwort und Sprache des Assistenten, [assistent.md](assistent.md)): nur
   mit dem App-Schlüssel, also nur durch einen Menschen im Assistenten-Fenster (Zahnrad › Voice,
   `torro-settings-ui`, Aufgabe S.17/S.18) oder im Tray. Kein
   Agent und kein Modell kann das Lauschen einschalten; ausschalten darf jeder, der Einstellungen
   ändern darf (Admin-Recht in `settings`, mit Freigabe). Eingeschaltet wird
   mit `settings.set_setting` und `voice_enabled: true`; weil hier der Wert entscheidet und nicht
   der Befehl, setzt `Rights::allows_request` (`Request::kept_for_people`) es durch: Ein Client
   bekommt `forbidden`, auch mit Admin-Rechten, ebenso für `settings.update_settings`, das die
   Sprache einschalten würde (Tests `the_microphone_is_switched_on_by_people_only` in `torro-ipc` und
   `only_people_switch_the_microphone_on_and_agents_may_switch_it_off` im Kern). `voice_enabled:
   false` ist eine gewöhnliche Admin-Änderung mit Freigabe. Den Mikrofontest („Say something“ im
   Abschnitt Voice des Assistenten, `settings.test_voice`) gibt es nur mit dem App-Schlüssel
   (`Mcp::Never`), ebenso das Diktieren ins Eingabefeld (`assistant.dictate`,
   `assistant.stop_dictation`, Issue #699) und das Gespräch (`assistant.start_talk`, Issue #747), das das
   Mikrofon nach jeder Antwort offen hält, auch wenn „Hey Torro“ aus ist. Beenden (`assistant.end_talk`)
   darf jeder mit Schreibrecht im Assistenten. Ebenso wählt nur ein Mensch ein **Gesprächsmodul in der Cloud**
   (`settings.set_setting live_engine`, Issue #838): Alles, was das Mikrofon im Gespräch hört, geht dann an den
   Anbieter. Ein Client bekommt für jeden Wert außer `null` `forbidden`; `settings.update_settings` behält das
   gespeicherte Modul. Der Ton des Mikrofons hat bewusst keinen Befehl: Er läuft über die Leitung zwischen Dienst und
   Hörer, damit kein Programm ihn erreicht, und der Dienst hält Verbindung und Schlüssel.
   Dass die Einstellung im App-Fenster statt in der Steuerzentrale steht, ändert
   die Zusage nicht: Jedes Fenster der Suite hält den App-Schlüssel, und ein Mensch drückt den
   Schalter.

   Ebenso **Websuche-Anbieter einschalten und SearXNG-Adresse setzen** (Werkzeug `web`, #305,
   [assistent.md](assistent.md) „Werkzeug Web“): Suchwörter gehen an die eingeschalteten Anbieter, die
   SearXNG-Adresse kann ins lokale Netz zeigen. `settings.set_setting` mit `search_provider` und `enabled`
   ungleich `false`, mit `searxng_address` und einer anderen Adresse als der gespeicherten, und ein
   `settings.update_settings`, das einen Anbieter einschalten oder die Adresse ändern würde, bekommen von jedem
   Client `forbidden`, auch mit Admin-Rechten. Ausschalten und `searxng_address: null` sind gewöhnliche
   Admin-Änderungen; ein `update_settings` eines Clients behält die gespeicherte Adresse. Den Schlüssel eines
   Anbieters nimmt nur `accounts.set_search_key` entgegen (Punkt 5). Wer `web` benutzen darf, entscheidet der
   Haken eines Menschen in der Auswahl `tools` des Clients: „alle Werkzeuge“ (`Selection::All`, jede Vorlage)
   deckt `web` nicht ab, auch in keiner Schnittmenge (`Rights::reached_tools`; Tests
   `only_people_switch_a_search_provider_on` und `web_is_reached_only_when_named` in `torro-ipc`,
   `only_people_switch_search_providers_on_and_set_the_searxng_address` im Kern).

   Ebenso **OpenAI als Vorleser wählen** (Issue #745, [assistent.md](assistent.md) „Vorlesen“): Dann geht der
   Text jeder Antwort an OpenAI. `settings.set_setting` mit `speech_provider` `"openai"` bekommt von jedem Client
   `forbidden`, auch mit Admin-Rechten; ein `settings.update_settings` eines Clients behält den gespeicherten Anbieter,
   statt OpenAI zu wählen. Qwen3-TTS, Piper und `null` (die Wahl des Dienstes) sind gewöhnliche Admin-Änderungen.
   `assistant.speak` und `read_aloud` stehen Clients mit den Rechten offen: Die Zustimmung, dass Text an OpenAI geht,
   liegt in der Wahl des Anbieters, nicht im Schalter; gelesen wird mit dem Anbieter, den ein Mensch gewählt hat
   (Tests `only_people_send_what_is_read_aloud_to_openai` in `torro-ipc` und
   `reading_aloud_is_set_and_a_client_never_chooses_openai` im Kern). „Repeat“ und „Stop“ unter einer vorgelesenen
   Antwort (Issue #774) sind dieselben Befehle: „Repeat“ schickt `assistant.speak` mit dem gesprochenen Teil, „Stop“
   `assistant.stop_speaking`. Den gesprochenen und den dargestellten Teil einer Antwort liest jeder Client mit
   `assistant.get_conversation` (Felder `spoken` und `text`), Agenten mit `assistant_get_conversation`; die
   Trennzeile `---shown---` sieht niemand, und `assistant.speak_answer` liest nur `spoken`, ohne ihn höchstens etwa
   600 Zeichen bis zu einem Satzende.

   Ebenso **Karten und Ortssuche einschalten** (Termin-Editor, Aufgabe TE.1, [termin-editor.md](termin-editor.md)):
   Die Suche schickt den getippten Ort mit der Sprache der Suite (bei Photon auch `near`), die Karte die Koordinaten,
   beide mit der IP-Adresse an fremde Dienste.
   `settings.set_setting` mit `maps` und `enabled` ungleich `false` oder mit `geocoder` bzw. `tiles` (eine andere
   Such- oder Kachel-Adresse) und ein `settings.update_settings`, das Karten einschalten oder eine Adresse ändern
   würde, bekommen von jedem Client `forbidden`, auch mit Admin-Rechten. Ausschalten (`{"enabled": false}`, Freigabe
   „Turn off maps and place search“) und die Wahl von `geocoderKind` und `openWith` sind gewöhnliche Admin-Änderungen;
   ein `update_settings` ohne `maps` behält den Stand. Adressen mit Query (`?key=…`) oder Zugangsdaten (`user:pass@`)
   lehnt der Dienst mit `error` ab, auch vom App-Schlüssel: Anbieter mit eigenem Schlüssel kommen später, mit dem
   Schlüssel im Schlüsselbund. Solange Karten aus sind, antworten `calendar.search_places` und `calendar.map_preview`
   `unsupported`, ohne einen Dienst zu fragen (Tests `only_people_turn_maps_on_or_name_their_services` in `torro-ipc`
   und `only_people_turn_maps_on_and_agents_may_turn_them_off` im Kern).

   Ebenso **Ortssuche für Kontakte einschalten** (Issue #355): Dabei gehen Adressen anderer Menschen an den
   Suchdienst. `maps` mit `contactLookup` ungleich `false` bekommt von jedem Client `forbidden`, ein
   `update_settings` schaltet sie für Clients nie ein. Ausschalten (`{"contactLookup": false}`, Freigabe „Turn off
   address lookup for contacts“) ist eine gewöhnliche Admin-Änderung (Tests
   `only_people_turn_maps_on_or_name_their_services` in `torro-ipc` und
   `looking_up_contact_addresses_is_off_and_only_a_person_turns_it_on` in `torro-core`).

   Ebenso **ein Modell anschalten, das anderswo rechnet** (#231, Aufgabe S.24, `ai.set_model_enabled` mit
   `enabled: true`): Ollamas Cloud-Modelle, OpenRouter, Anthropic und Server im Netz. Jeder Client bekommt
   `forbidden`, auch mit Admin-Rechten in `ai`, und nichts wartet auf eine Freigabe; sonst bekäme ein Agent die
   Modelle, an die die Module dann senden, was sie lesen. Hier entscheidet nicht der Wert allein, sondern der Ort
   des Modells, den nur der Kern kennt: Er prüft ihn aus seiner Liste des Kontos (im Zweifel „anderswo“), nicht
   `Request::kept_for_people`. Ausschalten und das Anschalten eines Modells, das hier rechnet, sind gewöhnliche
   Admin-Änderungen mit Freigabe (Test `only_people_turn_on_a_model_elsewhere_and_agents_switch_with_approval` im
   Kern). Mit dem nächsten Absatz ist das die Schutzregel, die nach #663 bleibt ([ki.md](ki.md), Grundsatz 4).

   Ebenso **ein Modell anderswo fürs Sortieren wählen** (#325, [ki.md](ki.md), „Modell anderswo“): `ai.set_slot` mit
   `slot: decide` und einem Modell, das anderswo rechnet, `ai.set_assignment` der Funktion `inbox.categorize` mit
   einem solchen Modell – auch ausgeschaltet (`enabled: false`), außer es nennt Konto und Modell, die gerade
   sortieren (die Ausnahme, sonst der Platz), damit kein Agent eine Ausnahme vorbereitet, die die Person später
   einschaltet; ohne Modell zählt ein Konto auf diesem Computer als hier, weil „Automatic“ dort nur Modelle hier
   nimmt (nie `:cloud`), ein Konto anderswo als anderswo –, `inbox.start_category_job` mit einem Modell anderswo,
   das nicht das gerade geltende ist, und das Fortsetzen eines solchen Auftrags (`inbox.control_category_job`)
   bekommen von jedem Client `forbidden`, auch mit Admin-Rechten und nach einer Freigabe. Die Wahl gilt einem
   Anbieter, und kein Agent leitet die Mail auf einen anderen um. Geprüft wird beim Setzen und beim Aufruf. Ein
   Mensch wählt ein solches Modell seit #664 ohne Rückfrage, und der Freigabe-Text von `ai.set_slot` sagt nicht
   mehr, dass sortierte Mail auf diesem Rechner bleibt.

   **Entfallen mit #664 und #665:** Hier standen auch **Mail an Cloud-Modelle geben** (`mail_to_cloud`, Datenregel,
   Aufgabe C.17, Schalter „Mail to cloud models“), **Mail an Cloud-Modelle für Sortieren geben**
   (`decide_mail_to_cloud`, #325) und **API und MCP einschalten** (`allow_api_keys`, `allow_mcp`, #231). Die
   Einstellungen gibt es nicht mehr ([Versionen](#versionen)): Was ein Modell liest, folgt aus Rechten und
   Modellwahl, und ein Key wirkt, sobald ein Mensch ihn angelegt hat.
7. **Einen Bot für den Assistenten bestätigen** (`assistant.confirm_bot`, B.2): nur mit dem
   App-Schlüssel. Der Assistent fragt einen Bot nur, wenn die Person ihn in ihrer letzten Nachricht
   nennt oder seinen Vorschlag bestätigt; diese Bestätigung gibt nie ein Agent oder Modell. Das
   Fragen selbst braucht danach keine weitere Freigabe, die Befehle des Bots aber wie gewohnt, und
   der Bot arbeitet nur mit dem, was beide dürfen.
8. **Log-Auszug lesen** (`system.collect_diagnostics` mit `logs: true`, „Report a problem“,
   [github.md](github.md) „Issues anlegen“, G.19): nur mit dem App-Schlüssel, also nur durch einen
   Menschen im Dialog „Report a problem“, der den Auszug vor dem Absenden sieht. Logs können Namen von
   Konten und Ordnern und Fehlertexte von Servern enthalten, auch aus Bereichen, die ein Agent nicht
   sehen darf. Wie beim Mikrofon entscheidet der Wert, nicht der Befehl: `Request::kept_for_people`
   und `Rights::allows_request` geben einem Client `forbidden`, auch mit Admin-Rechten (Skript-Schlüssel
   können Admin haben). Ohne `logs` ist der Befehl gewöhnliches Lesen im Bereich `system` (Version,
   System; Konten nur mit Leserecht in `accounts`).
9. **Eine Datei an einen frei gewählten Ort sichern und die freigegebenen Ordner verwalten**
   ([assistent.md](assistent.md) „Eigene Werkzeuge“): `tools.save_file_as` („Save as…“ auf der Datei-Karte im
   Chat) nur mit dem App-Schlüssel, also nur durch einen Menschen, der das Ziel im Dialog des Systems wählt
   (`Mcp::Never`). Sonst gäbe ein Agent dem Kern einen Pfad, und „Dateien und Shell bleiben immer aus“
   (Entscheidung 6 in [assistent.md](assistent.md)) wäre umgangen. Bis #666 schaltete hier auch nur ein Mensch ein
   eigenes Werkzeug ein (`tool_enabled`); seitdem sind die Werkzeuge immer da, und wer sie nutzt, regeln die Rechte
   (Fußnote 22). Aus demselben
   Grund wie bei „Save as…“ setzen nur Menschen den **Ablage-Ordner** (`pdf_folder`) und das **Logo** einer
   Vorlage (`pdf_template`): Beides sind Pfade, das Logo liest eine Datei in eine PDF, und ein Ordner in einem
   synchronisierten Verzeichnis brächte Inhalte ohne Sende-Freigabe vom Rechner. Der Dienst vergleicht mit dem
   gespeicherten Stand (wie beim Mikrofon über `settings.update_settings`); entfernen darf jeder mit Admin.
   Die **freigegebenen Ordner** des Werkzeugs `files` (`settings.set_setting allowed_folder`, Issue #304) verwalten
   nur Menschen, und zwar ganz: hinzufügen, die Stufe ändern **und entfernen**. Die Liste zu verwalten heißt Rechte
   zu vergeben, ein Agent gäbe sich sonst selbst einen Ordner frei oder nähme einem anderen Werkzeug seinen. Jeder
   Wert von `allowed_folder` und jedes `settings.update_settings`, das die Liste ändert, bekommt von jedem Client
   `forbidden` (`Request::kept_for_people`, `Tools::needs_a_person`); ein Client, der die ganzen Einstellungen
   schreibt, behält die gespeicherte Liste (`Tools::from_client`).
10. **Einen MCP-Server installieren, einschalten, seinen Werkzeugen zustimmen, ihn aktualisieren, seine
   Geheimnisse setzen, seinen Ordner wählen und seine Ausgaben lesen** (Issue #302, Fußnote ²⁵; Ordner #303):
   `extensions.install_extension`, `extensions.confirm_tools`, `extensions.update_extension`,
   `extensions.set_secret`, `extensions.set_folder` und `extensions.read_logs` nur mit dem App-Schlüssel
   (`Mcp::Never`), `extensions.set_enabled` mit `enabled: true` wie das Mikrofon nach dem Wert
   (`Request::kept_for_people`): Jeder Client bekommt `forbidden`, auch mit Admin-Rechten, und niemand wird um eine
   Freigabe gefragt. Ausschalten und Entfernen (mit Freigabe) dürfen Agenten. Grund: Ein Server ist ein Programm, das
   mit den Rechten der Person auf ihrem Rechner läuft; wer ihn installiert oder einschaltet, entscheidet, welcher Code
   dort läuft und welche Werkzeuge Agenten bekommen. Wer seinen Ordner wählt, vergibt Rechte wie mit
   `allowed_folder` (Punkt 9): Der Server arbeitet in diesem Ordner. Seine Ausgaben (stderr) können alles
   enthalten, was er gelesen hat, und sein Status nennt deshalb nur feste Fehlerarten (`exited`, `start_timeout`,
   `spawn_failed`, `protocol`), nie seinen Text. Geheimnisse eines Servers liegen im Schlüsselbund
   (`ext:<id>:<NAME>`) und gehen nur beim Start an genau diesen Server; jede Antwort nennt nur „gespeichert“ oder
   „fehlt“ (Punkt 1).

   Ebenso **Anhänge von Mails ablegen** (Issue #290): Den **Ordner eines Ablageziels** setzt nur ein Mensch.
   `mail.create_save_target` gibt es nur mit dem App-Schlüssel (`Mcp::Never`), weil ein neues Ziel immer einen
   Ordner setzt; `mail.update_save_target` (Admin, mit MCP-Tool) nimmt von einem Client nur den gespeicherten
   Ordner an, ein anderer gibt `forbidden`. Ebenso den **Downloads-Ordner** (`mail_downloads_folder`): Der Dienst
   vergleicht mit dem gespeicherten Stand, auch über `settings.update_settings`; entfernen (zurück zum Ordner des
   Systems) darf jeder mit Admin. Und `mail.save_attachments` mit **`to: file` oder `to: folder`** („Save as…“,
   „Save all to folder…“) nur mit dem App-Schlüssel (`Request::kept_for_people`): Den Pfad wählt ein Mensch im
   Dialog des Systems. Clients speichern nach `downloads` oder in ein Ziel (`{"target": …}`), mit der gewöhnlichen
   Schreibregel (Test `only_people_choose_where_attachments_go` in `torro-ipc`). Dasselbe gilt für
    `mail.save_message_as` (Issues #501/#553, die Mail selbst als PDF, Bild oder EML).
    Die Exportvorschau `mail.list_save_targets` mit `id` und **`export_only: true`** liest nur die
    gespeicherte Zusammenfassung: `files` ist leer und entfällt im JSON, Exportpläne für `pdf`, `png`, `eml`,
    kein Body-/Netzabruf.
    Ohne Opt-in bleiben ausschließlich PDF-/PNG-Pläne im bisherigen Antwortformat, ohne `id` nur Ziele.
    Was abgelegt wurde, hält der Dienst je Mail fest (Issue #781): Nach jedem geprüften Speichern über
    `mail.save_attachments` oder `mail.save_message_as`, auch für eine schon identisch vorhandene Datei, trägt er
    Zeit, Anhang bzw. Format, Ziel und endgültigen Pfad ein, nie Inhalte. `mail.list_save_history` (Lesen, MCP-Tool
    `mail_list_save_history`) liefert das, neueste zuerst, mit `present`, ob die Datei beim Lesen noch dort liegt.
    Die Mail erkennt der Dienst an ihrer Message-ID, ohne sie an ihrer Kennung. Das Protokoll liegt im Speicher des
    Kontos und geht mit dem Konto; nach dem Löschen einer Mail bleibt es, weil die Message-ID kein Fremdschlüssel ist (so übersteht es auch das Verschieben). Ein Client mit Leserecht für Mail sieht damit auch Pfade aus dem Dialog des
    Systems, die kein Ablageziel sind.
    EML (`message/rfc822`) enthält die geprüften Originalbytes mit allen MIME-Teilen und Anhängen,
    keine Rekonstruktion. Ein lokal fehlendes oder nicht beweisbar vollständiges Original wird einmal
    per IMAP `BODY.PEEK[]` geholt; weder externe Bilder noch Lesemarkierung oder Cacheänderung.
    Fehlende UID/andere UIDVALIDITY: `not-found`; Netz/Anmeldung: `offline`/`auth` mit Originalhinweis;
    unvollständige Daten, fehlende Größe und I/O: `error`; veränderte Zuordnung/Metadaten: `conflict`.
    Höchstens 998951424 Bytes und ein EML-Export gleichzeitig (`busy`), niemals Kürzung
    (`shortened: false`). Freigaben binden EML zusätzlich an die Zielspezifikation (bei Downloads
    den eingestellten Ordner); Änderungen während der Wartezeit erfordern eine neue Anfrage.

    Ebenso **Dateien im Chat** (Issue #643, Stufe 4 von [chat.md](chat.md)): `chat.prepare_file` mit
    `source: path` und `chat.save_attachment` mit `to: file` oder `to: folder` gehen nur mit dem App-Schlüssel
    (`Request::kept_for_people`): Den Pfad wählt ein Mensch im Dialog des Systems bzw. durch Ziehen. Sonst gäbe ein
    Agent dem Kern einen Pfad, und eine Datei vom Rechner ginge mit nur einer Sende-Freigabe nach außen. Clients
    bereiten nur eigene Dateien der Werkzeuge vor (`source: registered`) oder laden Bytes hoch
    (`chat.upload_file`), und sie sichern nach `downloads` oder in ein Ablageziel (dafür zusätzlich Lesen in
    `mail`). Ebenso gibt es `chat.show_card` nur mit dem App-Schlüssel (`Mcp::Never`): Ob der Absender eines fremden
    Links erfährt, wann gelesen wurde, entscheidet der Mensch mit einem Klick, nicht ein Agent (Test
    `chat_files_are_open_to_clients_but_paths_and_foreign_cards_are_kept_for_people` in `torro-ipc`).

11. **Eine App installieren oder aktualisieren** (Issue #411, App-Katalog): `apps.install_app` und
   `apps.update_apps` nur mit dem App-Schlüssel (`Mcp::Never`). Grund: Wer installiert oder aktualisiert,
   entscheidet, welcher Code auf dem Rechner der Person läuft, wie bei einem MCP-Server (Punkt 10). Die Liste mit den
   Versionen (`apps.list_catalog`), das Prüfen auf Updates (`apps.check_updates`), der Stand eines Auftrags
   (`apps.app_job`) und das Abbrechen (`apps.cancel_app_job`) gibt es auch für Agenten, ebenso das Entfernen
   (`apps.uninstall_app`, Admin, also immer mit Freigabe). Ein Auftrag meldet nur feste Codes, Größen, Pfade und
   Versionen, nie die Ausgaben von `codesign`, `tar`, `pacman` oder `powershell`.

12. **Dauerhafte Ausführungsrechte für Mail-Abläufe erteilen oder widerrufen** (Issue #556):
    `workflows.authorize_workflow` und `workflows.revoke_workflow_authorization` nur mit dem
    App-Schlüssel (`Mcp::Never`). Ein Agent darf weder sich selbst noch seinem Ablauf einen
    Ausführungsgrant geben. Autorisierung erfordert einen erfolgreichen Test der exakten Fassung
    und des unveränderten Ablageziels; ein Entwurf, eine Vorlage, eine Regel oder eine normale
    Client-Freigabe ersetzt sie nicht. Der Bereich `workflows` bleibt in allen Rechtevorlagen
    zunächst aus. Vertrags- und Entwicklungsstand: [mail-workflows.md](mail-workflows.md).

13. **Den Heartbeat der Präsenz einschalten** (Issue #643, [chat.md](chat.md), Entscheidung 10):
    `settings.set_setting` mit `presence_heartbeat: true` nur mit dem App-Schlüssel, also durch einen Menschen
    in der Steuerzentrale unter General (`Request::kept_for_people`, wie beim Mikrofon
    entscheidet der Wert). Der Heartbeat sagt dem Server alle fünf Minuten, dass der Mensch am Rechner sitzt,
    und verrät das dauerhaft allen Kollegen. Ausschalten darf jeder Client mit Admin in `settings`. Anrufe,
    Kamera und Mikrofon im Chat kommen mit dem Klingeln und dem Anruffenster dazu (Stufe 6 des Konzepts).

14. **Fremde Inhalte freigeben** (Issue #672, [settings.md](settings.md), Abschnitt „Privacy“): die Stufe
    (`settings.set_setting privacy_content`: `always`, `ask`, `never`) und die Anbieterliste
    (`settings.set_setting privacy_provider`) ändert nur der App-Schlüssel, also ein Mensch in Settings › Privacy
    oder mit „Always allow …“ / „Never for …“ in Chat und Mail. Jeder Wert, auch strenger und auch das Vergessen
    eines Anbieters, bekommt von jedem Client `forbidden`, auch mit Admin-Rechten, und niemand wird um eine Freigabe
    gefragt (`Request::kept_for_people`, wie die freigegebenen Ordner in Punkt 9 und das Einschalten eines
    MCP-Servers in Punkt 10). Ein Client, der die ganzen Einstellungen schreibt, behält das gespeicherte `privacy`.
    Grund: Was geladen wird, verrät Dritten, dass und wann die Person liest; darüber entscheidet sie selbst, und
    kein Agent soll ihr eine Rückfrage abnehmen oder aufzwingen. Lesen dürfen Agenten den Stand
    (`settings.get_settings`, Feld `privacy`). „Show once“ im Chat ist `chat.show_card`, im Assistenten
    `assistant.show_card` (Issue #784; beide `Mcp::Never`, Privacy bleibt dabei unverändert); in der
    Mail hat es keinen Befehl, weil nur das Fenster lädt und nichts gespeichert wird. `mail.save_message_as` (PDF,
    Bild) lädt externe Bilder nur nach der gespeicherten Einstellung, „Show once“ zählt dort nicht, weil auch Agenten
    speichern dürfen.
15. **Das Terminal des Assistenten einstellen** (Issue #754, [terminal.md](terminal.md)): den Schalter und den Modus
    (`settings.set_setting terminal`) und die „Immer“-Liste (`settings.set_setting terminal_always`, `remove` und für
    „Undo“ auf der Seite `add`) ändert nur der App-Schlüssel, also ein Mensch in der Steuerzentrale › MCP servers › Built-in › Terminal. Jeder Wert, auch das
    Abschalten und das Entfernen eines Eintrags, bekommt von jedem Client `forbidden`, auch mit Admin-Rechten
    (`Request::kept_for_people`, `SettingsStore::set_by_client`); `settings.update_settings` eines Clients lässt
    `tools.terminal`, wie es ist, und `settings.get_settings` zeigt einem Client die „Immer“-Liste nicht (sie nennt
    Befehle und Ordner der Person). Erlaubt wird ein Befehl nur auf der Karte im Chat des Assistenten. Grund: Ein
    Befehl läuft mit den Rechten der Person auf ihrem Rechner, ohne Sandbox; kein Agent soll das einschalten, sich
    einen Befehl für immer erlauben oder der Person eine Rückfrage abnehmen.
16. **Vorschau-Anbieter je Dateiart eintragen, entfernen und ordnen** (Issue #791,
    [inhaltskarten.md](inhaltskarten.md), „Vorschau-Anbieter je Dateiart“): `extensions.set_preview_provider` nur mit
    dem App-Schlüssel (`Mcp::Never`), also nur durch einen Menschen in der Steuerzentrale › MCP servers › Built-in ›
    File previews. Jeder Client bekommt `forbidden`, auch mit Admin-Rechten, und niemand wird um eine Freigabe
    gefragt. `settings.update_settings` lässt das gespeicherte `preview_providers`, wie es ist, auch beim
    App-Schlüssel. Lesen dürfen Agenten mit Leserecht in `extensions` (`extensions.list_preview_providers`, MCP
    `extensions_list_preview_providers`); Server außerhalb ihrer Rechte sehen sie darin nicht, und auch
    `settings.get_settings` nennt einem Client einen solchen Server nicht unter `preview_providers`. Grund: Ein Eintrag
    entscheidet, wer welche Dateien zu sehen bekommt; ein Agent könnte sich sonst selbst zum Anbieter für fremde
    Dateien machen (wie die Freigaben in Punkt 3). Entschieden von Sven am 2026-11-25.

    Zwei Festlegungen dazu, entschieden von Sven am 2026-12-12:
    - **Die Liste hängt am Bereich `extensions`, nicht an `settings`.** Wer `extensions.list_preview_providers`
      nicht rufen darf, bekommt in `settings.get_settings` unter `preview_providers` gar keine Liste mehr
      (`None`), nicht nur eine ohne einzelne Server. Geprüft wird der ganze Befehl, also zählen auch eine zu
      niedrige Stufe und ein Befehl, den ein Mensch in `denied` abgeschaltet hat.
    - **`missing` des eigenen Renderers verrät den Stand des Nextcloud-App-Schlüssels.** Der eigene
      Nextcloud-Server gilt genau dann als nicht lieferfähig, wenn kein Konto seinen App-Schlüssel hält. Jeder
      Leser in `extensions` liest daran ab, ob eine Nextcloud-Anmeldung steht. Bewusst in Kauf genommen: Ohne
      diese Angabe stünde ein Anbieter in der Liste, der nichts zeichnet, und niemand könnte den Grund sehen. Ein
      Konto, seine Adresse, sein Anmeldename und der Schlüssel selbst bleiben draußen
      ([inhaltskarten.md](inhaltskarten.md), „Wann ein Anbieter nicht liefern kann“).

Allgemein gilt: Jeder Befehl mit `Mcp::Never` ist nur mit dem App-Schlüssel erlaubt. `Rights::allows`
setzt das durch (seit G.1), auch ein Script-Schlüssel mit Admin-Rechten bekommt `forbidden`.

Anmeldungen bei Anbietern (Login Flow v2, GitHub) gibt es über die API, sie enden aber immer im
Browser des Menschen; ein Agent bekommt nie ein Passwort zu sehen.

## Rechte

Seit #231 je nach Weg ([settings.md › Accounts, API und MCP](settings.md#accounts-api-und-mcp-231)):
Skripte und Programme mit Key in der **Steuerzentrale, Abschnitt „API“**, Agenten in **„MCP clients“** (bis #302
„MCP“), der eigene Assistent und seine Bots im **Assistent-Fenster, Abschnitt „Access“**. Alle drei nutzen denselben Rechte-Editor;
dort wird je Client festgelegt, worauf er zugreifen darf (wie in TorroMail).

Seit #531 zeigt außerdem **jede App** unter Zahnrad › **API and MCP** die Rechte der Schlüssel und MCP-Clients in
ihrem eigenen Bereich (Kalender `calendar`, Aufgaben `tasks` und `github`, Notification Hub und App Feed `inbox`,
Mail `mail` und mit #556 `workflows`, Assistent `assistant` und `bots`) und ändert sie dort. Es sind dieselben Rechte desselben Clients,
einmal im Dienst gespeichert; die Steuerzentrale zeigt sie gesammelt. Die App sendet nur `clients.update_client`
(App-Schlüssel, `Mcp::Never`), nur für die Arten `script` und die MCP-Arten, nie für Assistent, Bots oder Hooks.
Schlüssel anlegen und Clients verbinden bleibt mit Hauptanwendung in der Steuerzentrale; ohne sie kommt mit #538
der Abschnitt „Connections“ in jede App ([einzelne-apps.md](einzelne-apps.md)). Es gibt kein
MCP-Tool dafür: Agenten ändern nie Rechte („Was nie nach außen geht“, Punkt 2).

### Je Client

- **Je Bereich eine Stufe**: Kein Zugriff · Lesen · Lesen und Schreiben · Voll (mit Löschen).
  `Admin`-Befehle (Konten verbinden/entfernen, Einstellungen ändern) sind ein eigener Schalter je
  Bereich, Standard aus. Ist er an, braucht jeder `Admin`-Befehl trotzdem eine Freigabe durch den
  Menschen, unabhängig von „Freigabe vorher“.
- **Je Befehl ein Schalter** (#231): Unter der Stufe lässt sich jeder Befehl des Bereichs einzeln abschalten.
  Gespeichert als **Sperrliste** `Rights::denied` (Katalognamen, z. B. `calendar.delete_event`; fehlt sie, ist
  sie leer). Sie schränkt nur ein: `Rights::allows` lehnt einen gesperrten Befehl ab, auch wenn Stufe und
  Admin-Schalter ihn erlauben, und kein Eintrag erlaubt mehr als die Stufe; auch eine Freigabe, die vor der Sperre
  angelegt wurde, läuft danach nicht mehr. Unbekannte Namen (ein Befehl, den es nicht mehr gibt) werden beim
  Speichern und beim Laden verworfen. `system.ping` lässt sich nicht sperren, ebenso wenig, was eine Art schon
  wegen ihrer Art darf (Gedächtnis und Bots des Assistenten). Die Meldung einer Ablehnung nennt den Grund
  („turned off for this command“), `assistant.my_access` die gesperrten Befehle.
- **Je Sammlung eine Auswahl**: „alle“ oder ausgewählte Kalender und Aufgabenlisten, Repositories,
  Quellen des Eingangs und Mail-Konten (später auch Kanäle). Eine nicht freigegebene Sammlung verhält sich wie eine, die es nicht gibt;
  der Dienst filtert, bevor er Daten liest. Was die Suite ausblendet, sieht auch kein Agent.
  Wird ein Konto entfernt (`accounts.remove_account`), fallen das Konto und seine Sammlungen aus
  allen Auswahlen (M2.7b); wird dieselbe Adresse später neu verbunden, bekommt kein Agent seinen
  Zugriff von selbst zurück.
- **Je MCP-Server eine Stufe** (Issue #302, Fußnote ²⁵): `Rights::extensions` (Kennung des Servers → Kein Zugriff ·
  Lesen · Lesen und Schreiben · Voll). Fehlt der Eintrag, gilt die **Grundstufe** `Rights::extensionsDefault` (#666,
  optional; fehlt auch sie, kein Zugriff); ein Eintrag „Kein Zugriff“ sperrt einen Server auch bei offener
  Grundstufe. Die Stufe deckt die Werkzeuge des Servers nach ihrem Zugriff ab; was auf Freigabe wartet, entscheidet
  allein dieser Zugriff, nicht „Nach außen“ (Fußnote ²⁵). Keine Vorlage öffnet einen Server, auch *Full access*
  nicht, und auch die Stufe im Bereich `extensions` nicht. Nur Assistent und Bots starten offen (`Rights::opened`:
  Grundstufe Voll, alle eingebauten Werkzeuge, Bereich `tools` Voll, ein vorhandener Admin-Schalter bleibt; seit #666 die Startrechte von
  `Rights::assistant()` und jedem Bot, den der Mensch anlegt (einer, den ein Client anlegt, startet geschlossen,
  `close_extensions`; fragt ein API- oder MCP-Client einen Bot oder schreibt ihm, läuft der Bot nur mit dem, was
  beide dürfen, `Rights::common`, #698, so dass kein Client über einen Bot einen Server oder ein Werkzeug erreicht,
  das er selbst nicht hat; eine Unterhaltung mit einem Bot setzt er nur fort, wenn er sie selbst begonnen hat,
  #752); Rechte von Assistent und Bots ohne Grundstufe öffnet der Kern einmal,
  beim Laden, beim Anlegen (auch mit einer Vorlage) und bei `clients.update_client` (`Rights::opened_once`); dabei
  ersetzt `opened` auch eine engere
  Auswahl der Werkzeuge und den Bereich `tools`, gewollt nach Entscheidung 3 von #666: Wer weniger will, schaltet es
  danach unter „Used by the assistant“ aus, und das bleibt). Keys von
  API- und MCP-Clients behalten keine Grundstufe (`Rights::for_kind`); ein Server öffnet sich für sie nur mit Namen.
  Ein geliehener Schlüssel ohne `extensions`, eine Freigabe, die einengt, und ein Gespräch, das den Bereich
  abschaltet, schließen alle Server (`close_extensions`: Liste leer, Grundstufe Kein Zugriff). Der Nur-Lese-Modus
  deckelt die Grundstufe auf Lesen, eine Schnittmenge (`Rights::common`) nimmt je Server und für die Grundstufe die
  niedrigere. Ein einzelnes Werkzeug lässt sich sperren: `ext.<id>.<werkzeug>` in `Rights::denied`. Wird ein Server
  entfernt, fällt er mit seinen gesperrten Werkzeugen aus den Rechten aller Clients.
- **Freigabe vorher**: Nie · Beim Löschen (Standard) · Bei jeder Änderung.
- **Nach außen** (Mail senden, M2.1): Nie · Mit Freigabe (Standard, in allen Vorlagen) · Frei. Senden ist kein
  gewöhnliches Schreiben: Es verlässt den Rechner und lässt sich nicht zurückholen. Es gilt die strengere
  Regel aus „Nach außen“ und „Freigabe vorher“ (Fußnote ⁷).
- **Vorlagen** für den schnellen Start: *Read only*, *Read and write* (Standard, Löschen mit
  Freigabe), *Full access*. Danach ist jede Zeile einzeln änderbar.

### Prüfung im Dienst

Für jede Anfrage: Schlüssel → Client → Weg passt (#231, siehe „Transport“; die Schalter entfielen mit #665) →
`Request::operation()` → Stufe im Bereich reicht und Befehl nicht gesperrt? → Sammlung freigegeben? →
Freigabe nötig? → ausführen → protokollieren. Rechte werden bei der
Ausführung einer Freigabe **noch einmal** geprüft.

- Rechte gelten je Anfrage: Eine Änderung wirkt ab der nächsten Anfrage, eine laufende läuft mit
  dem Stand zu Ende, mit dem sie angenommen wurde. **Ausnahme Mail-Abläufe (#556):** Ihre dauerhaften
  Jobs prüfen Rechte und Grants erneut vor jedem Außen-/Schreibschritt; Deaktivierung/Widerruf
  stoppen über die Ausführungsepoche auch schon laufende manuelle Einmalaufträge.
- Ein Termin oder eine Aufgabe ist nur erreichbar, wenn das aufgelöste `href` ein **direktes Kind**
  einer erlaubten Sammlung ist (gleicher Server, kein `..`).
- **Verschieben** (`save_event`/`save_todo` mit anderer `collection`) braucht nur `Write`, obwohl
  es im Ursprung löscht: Die Daten bleiben erhalten. Beide Sammlungen müssen erreichbar sein.

## Freigaben: der Mensch entscheidet

TorroMail gibt dem Agenten den Bestätigungscode gleich mit, der Agent kann sich also selbst
freigeben. Das machen wir anders:

1. Ein Agent ruft z. B. `calendar_delete_event` auf; sein Client verlangt Freigabe beim Löschen.
2. Der Dienst legt eine **offene Freigabe** an (`approvals.json` im State-Verzeichnis, übersteht
   einen Neustart, läuft nach 10 Minuten ab) und antwortet `pending` mit Kennung und Zusammenfassung
   („Delete event "Team meeting" on Tue, 14 Oct 09:00 from "Work"“).
   **Die Zusammenfassung zeigt, was wirklich ausgeführt wird** (A.3b): Ausgeführt wird über `href`
   bzw. Kennungen, also kommen Titel, Beginn und Sammlung aus dem Cache des Dienstes, nachgeschlagen
   über das aufgelöste `href`, nie aus dem Titel, den der Client mitschickt. Hält der Cache den
   Eintrag nicht, heißt er ehrlich „unknown event“ bzw. „unknown task“. Änderungen zeigen
   „"alt" → "neu"“ (Titel, Beginn), Verschieben die Sammlung, die den Eintrag verliert. Sammlungen,
   Filterlisten, Vorlagen und Konten erscheinen mit Anzeigenamen; kennt der Dienst sie nicht, mit
   der Kennung, die dann auch nichts findet. Jeder Text wird vorher entschärft: eine Zeile, keine
   unsichtbaren Format-Zeichen (Unicode Cf: Zero-Width, Bidi-Steuerung), keine Anführungszeichen,
   keine Platzhalter, höchstens 60 Zeichen.
3. Der Mensch sieht sie als **Benachrichtigung mit „Allow“/„Deny“**, als Zahl am Tray-Icon, im
   Abschnitt „Approvals“ der Steuerzentrale und als Eintrag der Inbox mit „Allow“/„Deny“ (E3.8); bis dahin und auf Systemen ohne Knöpfe in
   Benachrichtigungen mit `torroworkplace ctl approvals` und `ctl allow|deny <id>`. Nur der
   App-Schlüssel kann entscheiden. Nach einer Entscheidung, gleich auf welchem Weg, schließt die
   Benachrichtigung; spätestens beim Ablauf auch. Startet der Dienst neu, fragt er zu den noch
   offenen Freigaben erneut nach. Fehler beim Lesen oder Schreiben von `approvals.json` nennen
   gegenüber Clients keinen Pfad (der steht nur im Log).
4. Das MCP-Tool wartet bis zu 60 Sekunden auf die Entscheidung und gibt dann das Ergebnis zurück.
   Dauert es länger, antwortet es mit einem **Tool-Fehler** (`isError`) mit dem Code `pending`, dem
   Text „waiting for approval“ und der Freigabe samt Kennung; der Agent fragt später mit
   `approvals_approval_status` nach. Über die API ist `pending` dagegen kein Fehler, sondern eine
   eigene Antwort (`result: "pending"`).
5. Bei „Allow“ prüft der Dienst Rechte und Reichweite des Clients **zum Zeitpunkt der
   Entscheidung** erneut und führt den Befehl dann aus; die Antwort steht danach in der Freigabe.
   Ausnahme über MCP: Hält die Antwort Text eines MCP-Servers (ein Werkzeug eines Servers, ein Server mit
   seinen Werkzeugen, #302), gibt `approvals_approval_status` sie so zurück wie der Aufruf selbst, mit dem
   Hinweis „untrusted“ und ohne die Freigabe drumherum; `approvals_list_approvals` lässt sie weg (`response`
   mit dem Code `left-out`: der Befehl lief, die Antwort steht bei `approvals_approval_status`). Über die API
   bleibt alles in der Freigabe.
   Kam der Befehl über einen geliehenen Schlüssel (Assistent mit Claude Code, C.7), gilt dabei weiter, was dem
   Lauf entzogen war (Mail und abgeschaltete Bereiche); die Freigabe speichert das und den Antrieb, der auch in
   der Protokollzeile der Entscheidung steht (C.11).
   Entschiedene und abgelaufene Freigaben bleiben einen Tag lesbar. Ein Client kann höchstens zehn
   Freigaben gleichzeitig offen haben (sonst `busy`), damit er den Menschen nicht mit
   Benachrichtigungen überschüttet. Befehle aus „Was nie nach außen geht“ werden nie zu einer
   Freigabe.
6. **Rückfragen von Agenten** (`approvals.ask_permission`, E2.5) sind Freigaben, deren „Allow“ nichts
   ausführt: Sie beantworten die Frage eines Hooks, der genau diese Freigabe (ihre Kennung) abfragt
   und nur deren Antwort annimmt. Sie laufen nach 32 Sekunden ab, zählen zu den zehn offenen
   Freigaben eines Clients und erscheinen wie jede Freigabe in Benachrichtigung („… asks for
   permission“), Tray, Steuerzentrale, `ctl approvals` und Eingang.

**Grenze des Modells:** Freigaben schützen vor einem Agenten, der über API oder MCP spricht, nicht
vor Code, der schon als derselbe Nutzer läuft. Ein solches Programm könnte den App-Schlüssel neben
dem Socket lesen; ebenso wird das D-Bus-Signal `ActionInvoked`, mit dem die Benachrichtigung
„Allow“ meldet, nicht nach Absender gefiltert. Eine Sandbox gegen Programme desselben Nutzers ist
nicht Ziel. Deshalb nimmt der Dienst für einen Befehl des Terminals (Issue #754) kein „Allow“ der Benachrichtigung an,
und die Reichweite `scope` von `approvals.decide_approval` (`once`, `conversation`, `always`) ist nur eine Absprache
zwischen Karte und Dienst: Wer den App-Schlüssel hat, kann sie setzen, und ebenso mit `settings.set_setting
terminal_always` und `add` (das „Undo“ der Seite Terminal) einen Eintrag ohne Karte dauerhaft erlauben. Ein Befehl des Terminals selbst ist ein
solches Programm ([terminal.md](terminal.md), „Ausgangslage“).

Das ist zugleich der Anfang des „Freigaben-Eingangs“ aus dem [App-Katalog](app-catalog.md).

## Protokoll

- `audit.jsonl` im State-Verzeichnis, **0600**: je Anfrage eines fremden Clients Zeit, Client,
  Befehl, betroffene Kennungen, Ergebnis. **Keine Inhalte** (keine Titel, keine Suchbegriffe);
  TorroMail schreibt Suchbegriffe und Empfänger mit und legt die Datei lesbar für alle ab.
  Kennungen, aus denen sich Namen lesen lassen, stehen nur als Prüfsumme da: von einer Sammlung nur
  das Konto, der Rest (Server, Nutzer, Kalendername) als Prüfsumme; Kennungen, die der Client
  schickt (Eintrag, Regel, Freigabe, Client, Konto), nur wenn sie die Form haben, die die Suite ihnen
  gibt, sonst als Prüfsumme (`audit::ids`, E1.2c). Eine abgelehnte Freigabe nennt die Kennungen der
  gespeicherten Anfrage.
- Die Karte eines Clients zeigt „zuletzt benutzt“ und die letzten Aktionen; „Diagnostics“ zeigt
  das ganze Protokoll. Die Datei wird bei 5 MB rotiert.
- Anfragen des App-Schlüssels werden nicht protokolliert (das wäre jede Bewegung in der Oberfläche).

## Transport

- **Jetzt:** `core.sock` (Unix-Socket, 0600), eine JSON-Zeile je Richtung, Umschlag mit `v` und
  `key`. `ping` meldet die API-Version.
- **Windows:** dasselbe Protokoll über die Named Pipe `\\.\pipe\torro-workplace-<SID>` (fest je
  Benutzer). Die Zugriffsliste lässt nur den eigenen Benutzer zu (SDDL `D:P(A;;GA;;;<SID>)`), der Kern
  legt die Pipe als erste Instanz exklusiv an und lehnt Remote-Clients ab. Weil der Name bekannt ist,
  prüft der Client vor dem Senden, dass der Server-Prozess der Pipe demselben Benutzer gehört; sonst
  (oder wenn das nicht feststellbar ist) schickt er nichts, auch keinen Schlüssel. `app.key` liegt im
  State-Verzeichnis.
- **MCP:** `torroworkplace mcp`, stdio, auf dem offiziellen Rust-SDK `rmcp` statt eines eigenen
  JSON-RPC (in TorroMail eine Fehlerquelle). Schlüssel aus `TORRO_TOKEN`. Läuft der Dienst nicht,
  startet der MCP-Server ihn wie die Apps.
- **Weg im Umschlag** (#231): `{"v":1,"key":…,"via":"mcp","request":…}`. `via` ist `api` oder `mcp`, ohne
  Angabe `api` (verträglich, ältere Programme schicken es nicht). `torroworkplace mcp`
  und der Hook-Befehl `torroworkplace hook` (er gehört zur Anbindung eines Agenten und nimmt ohne Schlüsseldatei
  `TORRO_TOKEN`, das ein Agent-Key sein kann) setzen `mcp`, alle anderen setzen nichts. Der Kern prüft direkt nach dem Schlüssel, vor den Rechten (auch bei `ping` mit Schlüssel und noch
  einmal, bevor eine Freigabe ausgeführt wird), ob Art und Weg passen (`clients::closed_door`). Die Schalter „Allow
  API keys“ und „Allow MCP“ (`allow_api_keys`, `allow_mcp`) davor sind mit #665 entfallen:
  - Art `script`: nur über `api`.
  - MCP-Clients (`claude-code`, `codex`, `gemini`, `claude-desktop`, `cursor`, `opencode`, `open-webui`, `zed`,
    `cline`, `continue`, `cherry-studio`, `librechat`, `mcp`): nur über `mcp`.
  - Art `hook`: über beide Wege, weil er zu einem Agenten gehört.
  - Die Arten `assistant` und `bot` (nur sie bekommen geliehene Schlüssel): mit einem geliehenen Schlüssel über beide
    Wege. Ihr eigener, gespeicherter Schlüssel wird nicht mehr herausgegeben; kommt doch einer (aus einer früheren
    Version, in der ein Agent ihn in `TORRO_TOKEN` trug), gilt er wie der eines MCP-Clients.
  - Jede andere Art (etwa aus einer älteren `clients.json`): wie `script`. `clients.create_client` nimmt nur die
    genannten Arten an.
  - Passt es nicht: `unauthorized` mit einem Satz, der sagt, welcher Weg erwartet wird. Kein Eintrag in eine Freigabe; das Protokoll vermerkt Client, Befehl und `unauthorized`.
  - `via` ist eine Angabe des Programms, keine Prüfung (siehe „Was der Schlüssel schützt“): Sie verhindert
    Fehlbedienung, nicht bösartigen Code unter demselben Benutzer.
- **Später, abschaltbar:** HTTP auf `127.0.0.1` (Standard aus, Port in den Einstellungen), dieselben
  Befehle als `POST /v1/<bereich>/<befehl>` mit `Authorization: Bearer torro_…`, dazu
  `/v1/openapi.json` aus dem Katalog. Für Programme ohne Socket-Zugang (Stream Deck, Raycast, Home
  Assistant, n8n, Windows). Erst bauen, wenn es einen ersten Nutzer gibt.
- **Änderungsmeldungen** (heute für die Apps geplant) kommen als `subscribe`-Befehl in dieselbe API
  und später als MCP-Ressourcen-Benachrichtigung.

### Versionen

- `v: 1` im Umschlag. Neue Befehle und neue optionale Felder ändern die Version nicht. Umbenennen,
  Entfernen oder Pflichtfelder ergeben `v: 2`; der Dienst beantwortet dann eine Zeit lang beide.
- **Neue Antwortarten sind verträglich**: Clients müssen unbekannte Werte von `result` tolerieren
  (als „nicht verstanden“ behandeln, nicht abstürzen). So kam `pending` (A.3) dazu, ohne `v` zu
  ändern: Ein Befehl, der auf eine Freigabe wartet, antwortet nicht mit `error`, sondern mit
  `result: "pending"` und der Freigabe. `pending` ist darum auch kein Fehlercode.
- **Ausnahme Mail-Ausblenden (Issue #339):** `inbox.hide_sender` und `inbox.set_mail_shown` (MCP `inbox_hide_sender`,
  `inbox_set_mail_shown`) und das Feld `hidden` von `mail.search_messages` sind entfernt, **ohne** `v: 2` und ohne
  Zeit, in der der Dienst beides beantwortet – wie beim Feld `colorScheme` der Designs. Grund: Der Kern blendet Mail
  gar nicht mehr aus, und das Update holt alles Ausgeblendete zurück (Fußnote 10). Ein Dienst, der die alten Befehle
  weiter beantwortete, müsste ein Ausblenden vortäuschen, das nicht mehr geschieht. `hidden` war optional; eine Suche
  ohne das Feld liefert, was die Suite jetzt zeigt. Folgen: Ein alter Befehlsname ergibt über die API `error` mit
  „unknown method“, ein altes MCP-Tool gibt es nicht mehr. Ein mitgeschicktes `hidden` ignoriert die API (die Suche
  läuft wie ohne), über MCP lehnt `mail_search_messages` es als unbekanntes Argument ab. `inbox.mute_item` mit `hide`
  antwortet für Mail `unsupported` (Fußnote 11), für alle anderen Quellen wie bisher.
- **Ausnahme Verschieben durch Filter (Issue #454):** `file` von `mail.create_filter` und `mail.update_filter` nimmt nur
  noch `{"to": "trash"}`; `{"to": "archive"}` und `{"to": "folder", …}` ergeben `error` („file only takes {"to":
  "trash"}“), **ohne** `v: 2`, wie bei Issue #339. Grund: Mail arbeitet nur noch mit Kategorien, ein Dienst, der das
  Verschieben weiter annähme, müsste es vortäuschen. Gespeicherte Filter verlieren das Verschieben beim Lesen (ohne
  übrige Aktion ausgeschaltet), offene Freigaben dafür enden als `conflict`. Die MCP-Tools `mail_create_filter`,
  `mail_update_filter`, `mail_preview_filter` und `mail_apply_filter` bleiben, ihr Schema nennt nur den Papierkorb.
- **Ausnahme Reihenfolge von Regeln und Filtern (Issue #481):** `inbox.list_sorting_order`, `inbox.move_sorting_step` und
  `inbox.move_sort_rule` (MCP `inbox_list_sorting_order`, `inbox_move_sorting_step`, `inbox_move_sort_rule`) und die
  Antwortart `sorting-order` sind entfernt, **ohne** `v: 2`, wie bei Issue #339. Grund: Die gemeinsame Reihenfolge gibt
  es nicht mehr, über den Vorrang entscheidet die Reihenfolge der Kategorien (`inbox.move_category`, Fußnote 29); ein
  Dienst, der die alten Befehle weiter beantwortete, müsste eine Reihenfolge vortäuschen, die nichts mehr entscheidet.
  Folgen: Ein alter Befehlsname ergibt über die API `error` mit „unknown method“, die alten MCP-Tools gibt es nicht mehr.
  Offene Freigaben für die alten Befehle enden beim Lesen mit `conflict` („The order of rules and filters no longer
  exists; categories are ordered instead.“), erledigte fallen weg. `position` von `inbox.create_sort_rule` bleibt, ist
  aber nur noch der Platz in der Liste.
- **Voreinstellung von `model` (Issue #481):** `inbox.create_category` ohne `model` lässt die KI die neue Kategorie
  wählen (`true`), wie die Oberfläche; vorher war es `false`. Wer die KI heraushalten will, gibt `model: false` an. Das
  Feld bleibt optional, `v` ändert sich nicht. Folge: In einer Gruppe, die der KI schon 20 Kategorien anbietet, endet ein
  Aufruf ohne `model`, der bisher durchging, mit `error`; mit `model: false` geht er weiter durch.
- **Ausnahme Schalter und Datenregel (Issues #664, #665, #666):** Entfernt sind, **ohne** `v: 2`, wie bei Issue #339:
  die Schlüssel `mail_to_cloud`, `decide_mail_to_cloud`, `allow_api_keys`, `allow_mcp` und `tool_enabled` von
  `settings.set_setting`; die Felder `mailToCloud`, `decideMailToCloud`, `allowApiKeys`, `allowMcp` und
  `tools.enabled` der Einstellungen (`settings.get_settings`, `settings.update_settings`); das Feld `mail_to_cloud`
  der Plätze in `ai.list_assignments`, `enabled` der Werkzeuge in `tools.list_tools` sowie `withheld` und `tools_on`
  von `assistant.my_access`; die Gründe `never_to_agents` und `tool_off` in `lack`. Grund: Die Datenregel, die
  Schalter für API und MCP und die Werkzeug-Schalter gibt es nicht mehr ([ki.md](ki.md), Grundsatz 4;
  [settings.md](settings.md), „Die Regel“). Ein Dienst, der sie weiter annähme, müsste eine Sperre vortäuschen, die
  nichts mehr sperrt. Folgen: `settings.set_setting` mit einem alten Schlüssel ergibt `error`, über MCP lehnt
  `settings_set_setting` ihn als unbekannten Wert ab. Ein altes Feld in `settings.update_settings` bleibt ohne Wirkung.
  Alte Einstellungsdateien laden weiter; die alten Felder werden ignoriert und nicht mehr geschrieben. Neu und optional sind `aiSlotsTaken` in den Einstellungen (die alten
  KI-Felder wurden einmal übernommen) und `extensionsDefault` in den Rechten (Grundstufe für MCP-Server ohne
  Eintrag, Fußnote ²⁵). Die Antworten `not-connected` wegen der Datenregel (Chat zu einer Mail,
  `assistant.check_about`, Vorschläge, Sortieren, Workflows) entfallen.
- MCP-Toolnamen sind stabil wie API-Namen. Im MCP wird `pending` nach 60 Sekunden Warten als
  Tool-Fehler mit Code `pending` und der Kennung der Freigabe gemeldet (siehe „Freigaben“).

## Steuerzentrale: Abschnitte „API clients“ und „MCP clients“

Seit #231; ersetzt den Abschnitt „Agents & API“ (vorher „AI & agents“). Aufbau und Gründe:
[settings.md › Accounts, API und MCP](settings.md#accounts-api-und-mcp-231). Der eigene Assistent und seine
Bots stehen nicht hier, sondern im Assistent-Fenster unter Access und „API and MCP“ (#666). Bis #665 hieß „API
clients“ nur „API“, und beide Abschnitte hatten einen Schalter („Allow API keys“, „Allow MCP“).

- **API clients:** Liste der Keys (Name, Rechte in Worten, „zuletzt benutzt vor …“, Status nur bei Abweichung);
  „Create key“ fragt Name und Vorlage und zeigt den Key einmal zum Kopieren.
- **MCP clients:** die Befehlszeile zum Kopieren; Liste der verbundenen Clients (Name, Art, Rechte in Worten,
  zuletzt benutzt); Hook-Clients erscheinen nicht als eigene Zeile.
- **„Connect client“** (MCP) öffnet einen Assistenten:
  1. **Welcher Client:** Liste der bekannten Clients; erkannt, welche installiert sind; dazu „Other MCP
     client“ (Art `mcp`, Key einmal zum Kopieren samt Befehlszeile).
  2. **Rechte:** Vorlage wählen, Kalender/Listen auswählen.
  3. **Verbinden:** Der Schlüssel wird direkt in den Client eingetragen (Claude Code über
     `claude mcp add -s user -e TORRO_TOKEN=… torroworkplace -- torroworkplace mcp`, Codex über
     seine CLI; Gemini CLI, Claude Desktop und Cursor über ihre JSON-Dateien), oder bei „Other MCP
     client“ einmal angezeigt zum Kopieren. Danach ist er nie wieder sichtbar. Jede geänderte Datei wird
     zusammengeführt statt ersetzt, atomar mit 0600 geschrieben, ihr alter Inhalt liegt als
     `<Datei>.torroworkplace-backup` (0600) daneben; eine Datei, die sich nicht lesen lässt, und ein
     Link ins Leere bleiben unangetastet (Fehlermeldung). Ein Link (Dotfiles) bleibt ein Link.
     **Hooks** (E2.3): Für Claude Code, Codex und Gemini CLI kommen die Hooks dazu, mit denen der
     Agent „wartet“/„fertig“ in den Eingang meldet. Sie laufen mit einem eigenen Client der Art
     `hook` (nur Melden, siehe oben), dessen Schlüssel in einer eigenen Datei
     `<config>/hooks/<id>.key` liegt (Ordner 0700, Datei 0600), nicht in den Einstellungen des
     Agenten und nicht in der Befehlszeile. „Disconnect…“ nimmt Eintrag, Hooks und Schlüsseldatei
     wieder heraus, aber nur, was der Assistent selbst eingetragen hat (`client_setup.json`).
  4. **Fertig:** „Restart Claude Code to use Torro Workplace.“
- **Detailseite eines Keys bzw. Clients**: der gemeinsame Rechte-Editor (Stufe je Bereich, aufgeklappt ein
  Schalter je Befehl: unter API clients mit dem Endpunkt-Namen, unter MCP clients mit dem Tool-Namen), Sammlungen, Freigabe
  vorher, letzte Aktionen, „Create new key“ (alter wird ungültig), „Revoke…“ (API) bzw. „Disconnect…“ (MCP;
  bestätigt; entfernt den Schlüssel aus dem Client, wenn möglich). Unter MCP zusätzlich die Gruppe „Notification
  Hub“: Schalter „Report when waiting or done“ legt den Hook-Client an und schreibt die Hooks bzw. nimmt beides
  heraus.
- **Ohne Hauptanwendung** (#538): Jede App zeigt hinter dem Zahnrad den Abschnitt „Connections“ (die Oberfläche
  fehlt noch, das Design kommt vom Designer): Client aus der Liste wählen, der Dienst trägt ihn mit eigenem Token
  und immer mit seinen Hooks ein; Skript-Schlüssel anlegen, „Create new key“ und „Revoke…“; der Schlüssel zum
  Kopieren mit Schalter „Read only“ nur als Notlösung. Befehle, alle `Area::Clients`, `Admin`, nur App-Schlüssel,
  `Mcp::Never`:
  - `clients.detect_clients { path }`: die erkannten Clients mit Ort des Eintrags (`detected-clients`).
  - `clients.connect_client { target, read_only, path }`: Client anlegen und eintragen, Hooks dazu; Antwort
    `client-connected` ohne Schlüssel (`place`, `hooks` bzw. `hooks_error`). Scheitert der Eintrag, wird der Client
    wieder entfernt. Ohne `read_only` gilt *Read only*. Ist das Ziel schon mit einem bestehenden Client verbunden:
    `conflict` (erst trennen), damit kein alter Schlüssel gültig liegen bleibt.
  - `clients.disconnect_client { id }`: Client und seine Hook-Clients entfernen (Schlüssel sofort ungültig), dann
    Eintrag, Skill, Hooks und Schlüsseldatei heraus.

  `path` ist der `PATH` der App, zuerst durchsucht: Ein beim Anmelden gestarteter Dienst hat oft einen kürzeren.
  Nur absolute Einträge zählen.
  Die Clients landen in derselben Ablage (`clients.json`, `client_setup.json`), so dass eine später installierte
  Steuerzentrale sie übernimmt. Einzelheiten: [einzelne-apps.md](einzelne-apps.md), „API-Schlüssel und
  MCP-Clients ohne Hauptanwendung (#538)“.
- **Abschnitt „Approvals“** (oder Gruppe in Overview, solange es wenige sind): offene Freigaben mit
  „Allow“/„Deny“, darunter die zuletzt entschiedenen.

## Arbeitsweise (gilt für jede Planung)

- **Jede Funktion in `docs/tasks/` wird dreifach geplant.** Unter der Funktion steht:
  - **Oberfläche:** Ansicht oder Seite
  - **API:** Request-Fall und Katalogeintrag (Name, Bereich, Zugriff)
  - **MCP:** Toolname, oder „Never“ mit Verweis auf „Was nie nach außen geht“

  Request und Katalogeintrag gehören in die erste Aufgabe einer Funktion (Gerüst, Opus), damit
  Oberfläche und MCP-Tool danach parallel entstehen können.
- **Skill `torro-api`**: Regeln für neue Befehle und Tools (Namen, Bereiche, Zugriff, Fehler,
  Tool-Beschreibungen, Tests). Die Coder-Agenten laden ihn, wenn eine Aufgabe einen Request anfasst.
- **Agent `torro-api-review`**: prüft nach jeder Funktion, ob Oberfläche, API und MCP
  übereinstimmen und die Sicherheitsregeln eingehalten sind, so wie `torro-design-review` das
  Design prüft. Er ändert keinen Code.
- Eigene Coder-Agenten für API und MCP gibt es nicht: Die Arbeit ist dank Katalog klein und
  mechanisch, die vorhandenen `torro-coder-*` erledigen sie mit dem Skill.

## Entscheidungen

Getroffen am 2026-10-11.

1. **HTTP-API später.** Sie kommt erst, wenn es einen ersten Nutzer gibt (Aufgabe A.10).
2. **App-Schlüssel als Datei** (`app.key` im State-Verzeichnis, 0600), weil jede App ihn beim Start
   braucht und der Schlüsselbund unter Linux beim ersten Zugriff nachfragen kann. Sicherheit gleich
   (siehe „Was der Schlüssel schützt“).
3. **Admin für Agenten freischaltbar**: eigener Schalter je Bereich, Standard aus, und jeder
   `Admin`-Befehl eines Agenten braucht immer eine Freigabe.
4. **Überschreiben ist Löschen**: `update_template` und `load_template` mit `replace` brauchen
   `Delete`.
5. **Ein-Konto-Requests entfallen**: `Account` und `DisconnectAccount` gehen in `Accounts` und
   `RemoveAccount` auf.
6. **Ein Name je Befehl**: Mit dem Umschlag (A.1) trägt `method` den Katalognamen
   (`calendar.list_calendars`); die alten Draht-Namen (`calendar-collections`) entfallen.
7. **Volle Schemata**: `Event`, `Todo`, `Settings` und `LoadMode` bekommen JSON-Schemata
   (`schemars`), damit Agenten wissen, welche Felder nötig sind (A.0c).
8. **Tray-Befehle**: „Control centre“ (ganz oben, bis #803 „Settings…“ am Ende) öffnet die Steuerzentrale über `apps.open_app` (auch für API
   und MCP); „Quit“ wird `system.quit`, nur App-Schlüssel (siehe „Was nie nach außen geht“).

Getroffen am 2026-10-19 (#231):

9. **API und MCP getrennt in der Oberfläche**, ein Client-Modell im Kern: Keys der Art `script` unter API,
   MCP-Clients unter MCP clients, gleicher Rechte-Editor. Verworfen: getrennte Client-Modelle (doppelte Prüfung).
10. **Sperrliste je Befehl** (`Rights::denied`) unter der Stufe statt Schalter allein. Kein neuer Befehl:
    Sie reist mit `clients.update_client` in den ganzen Rechten.
11. **Weg im Umschlag** (`via`) und die Schalter `allow_api_keys`, `allow_mcp`; einschalten nur Menschen.
    **Überholt durch #665** für die Schalter: Sie sind entfallen, der Weg im Umschlag bleibt.
12. **Rechte von Assistent und Bots im Assistent-Fenster**; der Kern gibt für die Arten `assistant` und `bot`
    keinen Schlüssel heraus (`clients.create_client` antwortet für `assistant` ohne Key, `clients.new_key` ist für
    beide `unsupported`), damit kein Schlüssel in einen App-Prozess gelangt.
13. **„Other MCP client“** (Art `mcp`) hat wie ein Skript einen eindeutigen Namen, der seine Quelle im Eingang ist
    (`agent:mcp:<name>`).
