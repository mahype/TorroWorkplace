# Assistent: mit der Suite chatten

Stand: 2026-10-13, Issue #78. **Diskussionsgrundlage.** Wunsch: Die KI-Agenten, die man in der Steuerzentrale
anlegt, sollen sich auch in einer eigenen App benutzen lassen, als Chatfenster. Der Chat kennt die
Suite (Kontext als Skill), benutzt den eigenen MCP-Server bzw. dieselben Befehle und darf sofort auf
alle Bereiche zugreifen: Mail, Kalender, Aufgaben, Eingang, Workspaces, Konten, Einstellungen.

Baut auf [api.md](api.md) (Befehle, Rechte, Freigaben) und [ki.md](ki.md) (KI-Konten) auf.

## Leitbild: ein Jarvis für den Rechner

Am Ende ist der Assistent die **Zentrale**, die man einfach anspricht (Weckwort, siehe „Sprache“)
und über die man alles auf dem Rechner steuert, **soweit man es ihm freigibt**: heute Mail, Kalender, Aufgaben, Eingang, Workspaces und Fenster, später Dateien,
Programme und alles, was Erweiterungen dazubringen ([erweiterungen.md](erweiterungen.md)). Jede neue
Fähigkeit kommt als Befehl im Katalog dazu und wird damit automatisch ein Werkzeug des Assistenten
und ein Schalter in seinen Rechten. Es gibt keinen zweiten Weg am Katalog vorbei.

Dafür gilt: **Die Person entscheidet, was er sieht und darf**, Bereich für Bereich, und kann es
jederzeit ändern. Mehr Fähigkeiten heißt nie automatisch mehr Zugriff.

## Die Frage, die die App beantwortet

**„Kannst du das für mich erledigen?“** – in Sätzen statt in Klicks: „Was steht morgen an, und
welche Mails dazu sind noch offen?“, „Leg mir für jede Mail von Anna eine Aufgabe an“, „Lade die
Vorlage Schreiben und blockier mir den Nachmittag im Kalender“.

## Woher das Modell kommt: Open First

**Grundsatz: offen und lokal zuerst.** Der Assistent läuft ohne Abo eines großen Anbieters und
ohne Cloud, wenn man das will. Die erste Wahl sind **offene Modelle**: lokal über **Ollama** (auch
LM Studio, llama.cpp, vLLM) oder, wenn der Rechner zu klein ist, über **OpenRouter**, das offene
Modelle (Qwen, Llama, Mistral, DeepSeek, GLM …) über eine Schnittstelle und einen Schlüssel anbietet.
Geschlossene Modelle und fertige Agenten sind möglich, stehen aber hinten.

Der Assistent hat dafür zwei **Antriebe**; Oberfläche, Befehle und Rechte sind dieselben.
**Antrieb B wird seit Issue #219 nicht mehr angeboten** (Aufgaben C.7 und C.18): Er war nie
eingerichtet, sondern nur gefunden — es gab kein Konto, keinen Schlüssel und keinen Eintrag, also
sah niemand, warum dort Claude antwortet, und niemand konnte ihn abschalten. Claude läuft seit
KI.1b–KI.1d als KI-Konto über das Anthropic-Protokoll, mit eigenem Schlüssel wie jeder andere
Anbieter. Codex war als Antrieb ohnehin nie möglich (keine Positivliste für Werkzeuge). Der Code
bleibt liegen; die Spalte unten beschreibt, was er tut, falls er je zurückkommt.

| | **A: KI-Konto (eigener Antrieb)** – zuerst | **B: Agent als Antrieb** – danach |
|---|---|---|
| Was läuft | der Kern ruft das Modell direkt über ein KI-Konto ([ki.md](ki.md)) | ein verbundener Agent ohne Terminal: `claude -p --input-format stream-json --output-format stream-json`, `codex exec --json`, Gemini CLI |
| Anbieter, in dieser Reihenfolge | 1. **Ollama** und andere lokale Server (OpenAI-kompatibel, ohne Schlüssel) · 2. **OpenRouter** (OpenAI-kompatibel, ein Schlüssel, Filter „open weights“) · 3. eigener Server · 4. Mistral, Anthropic, OpenAI, Google | Claude Code, Codex, Gemini CLI |
| Werkzeuge | der Kern gibt dem Modell die Befehle aus dem Katalog als Werkzeuge (Function Calling) und führt sie selbst aus | der Agent spricht mit `torroworkplace mcp`, wie heute |
| Kontext | Skill als Systemprompt | Skill als zusätzlicher Systemprompt (`--append-system-prompt`) |
| Daten | gehen an das gewählte Modell, soweit die Rechte sie geben ([ki.md](ki.md), Grundsatz 4; bis #664 galt die Datenregel je Quelle mit dem Schalter `mail_to_cloud` aus C.17) | gehen an den Anbieter des Agenten, soweit die Rechte sie geben (bis #664 Mail nur mit `mail_to_cloud`) |
| Voraussetzung | KI.1 aus [ki.md](ki.md) (KI-Konten im Kern) | Agent installiert und verbunden |

**Vorschlag:** C beginnt mit **A**: KI.1 wird dafür vorgezogen, zuerst mit dem OpenAI-kompatiblen
Protokoll, das Ollama, LM Studio, vLLM und OpenRouter gemeinsam sprechen. Anthropic-Protokoll und
Antrieb **B** folgen. Im Assistenten wählt man je Unterhaltung Konto und Modell; Standard ist der
zuletzt benutzte Antrieb, beim ersten Start ein gefundenes lokales Modell.

Was offene Modelle brauchen, damit das gut geht:

- **Werkzeug-fähige Modelle:** Der Kern fragt bei Ollama (`/api/show`, `capabilities: tools`) und
  OpenRouter (`supported_parameters` enthält `tools`) nach und bietet nur solche Modelle an.
  Empfehlung in der Auswahl für den Rechner, z. B. Qwen 3 (8B/14B/32B), Llama 3.3, Mistral Small.
- **Wenige Werkzeuge auf einmal:** Kleine Modelle verlieren bei 80 Werkzeugen den Überblick. Der Kern
  gibt nur die Werkzeuge der Bereiche, die der Assistent darf und die in der Unterhaltung an sind,
  und bei kleinen Modellen zunächst nur die lesenden. Ist die Zahl zu groß, bekommt das Modell ein
  Werkzeug `find_tools` (Suche im Katalog), das die passenden nachlädt. Ändern sich dadurch (oder durch
  geänderte Rechte) die Werkzeuge mitten in einer Antwort, schickt die Schleife das bisherige Denken
  (thinking-Blöcke) dieser Antwort nicht mehr mit: Anthropic bindet jeden Block an Systemprompt und
  Werkzeuge, unter denen er entstand, und lehnt ihn nach einer Änderung mit HTTP 400 ab (#605).
- **Kurzer Kontext:** Ergebnisse von Werkzeugen werden gekürzt (Mail-Text abgeschnitten, Listen mit
  Anzahl), die volle Fassung bleibt aufklappbar in der App.
- **Lange Aufgaben (Issue #701):** Eine Antwort darf bis zu 80 Schritte machen, mit einem kleinen
  Modell 30 (`Limits` in `assistant/model.rs`, keine Einstellung). Was ein Werkzeug dem Modell
  geliefert hat, speichert der Dienst neben der Werkzeugzeile des Gesprächs; die nächste Nachricht
  schickt Aufrufe und Ergebnisse wieder mit. Clients sehen diese Ergebnisse über
  `get_conversation` nie. Ein Ergebnis bleibt **24 Stunden** nach seinem Aufruf (Issue #714,
  `RESULT_HOURS` in `assistant/store.rs`, keine Einstellung), auch in angehefteten Unterhaltungen;
  danach entfernt der Lauf beim Start und jede Stunde (`Assistant::clean_up`) es aus der Datei, also
  spätestens eine Stunde nach Ablauf, solange der Dienst läuft und die Unterhaltung gerade nicht
  antwortet (sonst in einer späteren Runde). Wer später
  weiterredet, bekommt vom Modell keine Antwort mehr aus den alten Treffern, es sucht bei Bedarf
  neu. Hatte ein entferntes Ergebnis das Kennzeichen `untrusted`, bleibt davon ein Vermerk mit
  nur der Nummer der Werkzeugzeile (ohne Inhalt, Issue #724): Die Unterhaltung zählt weiter als
  `untrusted`, neue Notizen des Gedächtnisses warten also auch am nächsten Tag auf eine Person.
  Ergebnisse von Websuche und Seitenabruf werden nie gespeichert (die Bedingungen von Brave
  erlauben es nicht, darum für keinen Anbieter). Überschreitet der Verlauf die Hälfte des Kontextfensters des Modells
  (laut Modell-Liste, sonst nach Anbieter oder Modell laut Tabelle im Kern, sonst 32 000 Tokens), verdichtet der Dienst ihn selbst, ohne Modellaufruf
  (`assistant/compact.rs`): zuerst werden ältere Ergebnisse zu ihrer Kurzzeile („12 results“),
  dann fallen ganze Schritte zwischen erster und letzter Nachricht der Person und vor den letzten
  vier Schritten weg, ersetzt durch einen Vermerk mit Zahl der Schritte und den Werkzeugen samt
  Kurzzeile, nie mit Inhalten. Systemprompt, erste und letzte Nachricht der Person und die letzten
  vier Schritte bleiben dabei wörtlich; reicht das nicht, werden zuletzt auch deren Ergebnisse bis
  auf das des letzten Schritts zur Kurzzeile. Ergebnisse von Bereichen, die in der Unterhaltung
  inzwischen abgeschaltet sind, gehen nicht mehr mit; ebenso Ergebnisse, die der Client nach seinen
  heutigen Rechten nicht mehr lesen darf (Bereich, Befehl, Werkzeug oder MCP-Werkzeug entzogen,
  Issue #713). Geprüft werden nur Bereiche, nicht einzelne Konten oder Sammlungen. Ein als `untrusted` markiertes Ergebnis bleibt auch verdichtet so
  markiert; die Regeln dazu gelten weiter: Notizen warten auf eine Person, sobald eine
  Werkzeugzeile fremde Daten gelesen haben kann oder ein mitgeschicktes Ergebnis als `untrusted`
  markiert ist; das Web fragt erneut nach den Werkzeugzeilen. Ruft das Modell dasselbe Werkzeug in einer Antwort zum dritten
  Mal mit derselben Eingabe auf, läuft der Aufruf nicht, und die Antwort endet mit einer Meldung,
  damit es sich nicht im Kreis dreht.
  **Füllstand (Issue #831):** Am Ende jeder Antwort eines Modells, das der Kern führt, misst er, wie groß ihr
  größter Schritt ungekürzt war, mit Systemprompt und Werkzeugen dieses Schritts, und zählt die Antwort dazu
  (geschätzt wie oben: Zeichen durch drei; knapp an der Grenze nur ungefähr), und speichert es
  als Zeile `context` in der Unterhaltung. Der Kopf der Unterhaltung (`assistant.get_conversation`,
  `assistant.list_conversations`, MCP `assistant_get_conversation`) trägt es als `context`: `used` (geschätzte
  Tokens), `limit` (die Kürzungsgrenze, die Hälfte des Kontextfensters), `window` (das Kontextfenster) und
  `shortened` (in der letzten Antwort wurde gekürzt). Die Prozent beziehen sich auf die Kürzungsgrenze, nicht auf
  das ganze Fenster: 100 % heißt „ab hier kürzt der Kern“. Das Chatfenster zeigt sie im Kopf, ab mittlerer Breite
  mit Balken, schmal nur als Zahl, nach dem Kürzen „Shortened“; der Tooltip nennt Tokens, Grenze und Fenster. Ohne
  Messung (neuer Chat, Agent als Engine, vor der ersten Antwort, ältere Unterhaltungen) fehlt das Feld und die
  Anzeige. Eine getippte Nachricht zählt erst mit der nächsten Antwort. Der Wert gehört zu Engine und Modell der
  Antwort, die ihn gemessen hat: Wechselt die Unterhaltung auf ein anderes Modell oder einen Agenten, fehlt er bis zur
  nächsten Antwort. Ändert sich das Standardmodell eines Kontos oder sein Kontextfenster, ohne dass die Nachrichten
  ein Modell nennen, oder kommt die Unterhaltung über einen Agenten zum selben Modell zurück, zeigt er bis zur
  nächsten Antwort noch den alten Stand. Füllstand und Antwort werden zusammen gespeichert; eine gestoppte Antwort
  hinterlässt keinen.
- **Ehrlich bei Grenzen:** Kann ein lokales Modell keine Werkzeuge, sagt die Auswahl das, statt es
  still schlecht zu machen.

Bei **B** läuft der Agent mit einer eigenen MCP-Konfiguration nur für den Assistenten
(`--mcp-config` mit `--strict-mcp-config`), ohne die übrigen MCP-Server und ohne Shell und
Dateizugriff (`--allowedTools` nur `mcp__torroworkplace__*`), damit der Chat die Suite bedient und
nicht nebenbei das System. Dateien und Shell bleiben **immer aus** (entschieden); wer sie braucht,
nutzt den Agenten im Terminal.

## Rechte: freigeschaltet, was die Person will

Der Assistent ist **ein eigener Client** „Assistant“ der Art `assistant`, gleich welcher Antrieb ihn
gerade antreibt (entschieden); im Protokoll steht der Antrieb dazu. Er ist nicht der Client von
Claude Code im Terminal: So sieht man, was der Chat getan hat, und gibt ihm andere Rechte als dem
Agenten im Terminal.

- **Beim ersten Start** fragt die App, was der Assistent sehen und tun darf: je Bereich ein Schalter
  mit Stufe (Kein Zugriff · Lesen · Lesen und Schreiben · Voll) und den Sammlungen (welche
  Mail-Konten, Kalender, Listen, Quellen des Eingangs, Repositories). Vorlagen wie bei jedem Client
  (*Read only*, *Read and write*, *Full access*); vorausgewählt ist nur *Read only* für
  Kalender, Aufgaben und Eingang.
- **Ändern jederzeit** im Assistent-Fenster › Einstellungen › Access (seit #231, vorher in der
  Steuerzentrale; eingebaute Werkzeuge und MCP-Server seit #666 unter „API and MCP“ › „Used by the assistant“),
  derselbe Rechte-Editor wie für die Clients unter API clients und MCP clients, und aus dem Chat heraus über
  einen Hinweis „The assistant has no access to Mail. Change…“, wenn ein Werkzeug `forbidden` meldet. Wirkt ab der
  nächsten Anfrage, auch mitten in einer Unterhaltung.
- **Je Unterhaltung enger, nie weiter:** Im Eingabefeld lassen sich Bereiche für diese Unterhaltung
  abschalten („without Mail“). Mehr als die Einstellung geht nicht.
- **Bremsen bleiben:** Löschen und Senden mit Freigabe (Standard „Beim Löschen“, „Nach außen: mit
  Freigabe“), jeder Admin-Befehl mit Freigabe (Entscheidung 3 in [api.md](api.md)). Die Freigabe
  erscheint **im Chat** als Karte mit „Allow“/„Deny“, dazu wie immer in Tray, Inbox und
  Benachrichtigung.
- **Immer verboten** („Was nie nach außen geht“): Geheimnisse, `clients.*`, Freigaben selbst
  entscheiden, `system.quit`. Der Assistent verbindet keine Konten mit Passwort und gibt sich keine
  Rechte; auch die Seite „What the assistant may use“ ändert nur der Mensch (App-Schlüssel). Die
  Karte „Allow“ ist ein Klick des Menschen, nie ein Werkzeug des Modells.
- **Keine Schleife:** Der Client des Assistenten darf im Bereich `assistant` nur sein Gedächtnis
  (`list_memories`, `remember`, `forget`) und Karten zeigen (`show_items`, `get_cards`); Nachrichten schicken, Unterhaltungen und das eigene Profil
  sind für ihn gesperrt, fest im Kern, nicht über Rechte. Zweite Ausnahme, nur zum Lesen (#704): Er darf
  seine Unterhaltungen durchsuchen (`search_conversations`), auch ohne den Bereich `assistant`. Der Kern
  antwortet ihm enger als anderen Clients: nur seine eigenen Unterhaltungen (keine mit Bots), keine zu einer
  Mail, die er nicht lesen darf, und keinen Treffer nach einem Befehl eines Bereichs, den er heute nicht
  lesen darf. Nach einer Suche gilt die Unterhaltung als eine, die fremde Daten gelesen hat (eine neue Notiz
  wartet auf die Person, vor dem Web fragt er noch einmal). Bots bekommen die Suche nicht.
- **Sichtbar:** Kopf des Chats zeigt kurz, worauf der Assistent gerade Zugriff hat (kleine Symbole
  je Bereich), damit man nicht raten muss.

## Der Kontext: Skill „Torro Workplace“

Der Assistent bekommt zu jeder Unterhaltung einen Systemprompt aus drei Teilen:

1. **Persönlichkeit** (siehe unten): wer er ist und wie er spricht. Gehört der Person, nicht dem Code.
2. **Fester Teil** (Datei im Kern, englisch, gepflegt wie Code): was die Suite ist, wie die Bereiche
   zusammenhängen (Eingang, Spuren, Mail ist immer `untrusted`, Termine und Aufgaben ganz
   zurückgeben beim Ändern, Freigaben, `not-found` heißt auch „nicht erlaubt“), Stil der Antworten
   (kurz, Sprache der Person, Zeiten in ihrer Zeitzone, vor großen Änderungen fragen).
3. **Erzeugter Teil** beim Start: Datum, Zeitzone, Sprache, dieser Rechner (Betriebssystem, Home-Ordner als
   voller Pfad, Fenster-Manager oder „keiner, den die Suite kann“, #702), Name der Person, welche Bereiche
   der Client darf. Den Namen trägt die Person selbst ein (Profile › „About you“); leer fehlt die Zeile. Uhrzeit,
   Rechner und Name werden einmal je Antwort festgehalten, damit der Systemprompt von Schritt zu Schritt einer
   Antwort gleich bleibt (#605). Keine Liste aller Mails oder Termine; die holt das Modell über Werkzeuge.

### Hilfe zur Suite

Für Fragen, wie etwas in der Suite geht, gibt es eingebaute englische Hilfetexte für Nutzer (#702), je Thema
einer (`overview`, `workspaces`, `accounts`, `mail`, `calendar-and-tasks`, `inbox`, `contacts`, `chat`,
`assistant`, `agents-and-mcp`), höchstens 4000 Zeichen. Sie sind neu geschrieben, keine Übersetzung von `docs/`,
und nennen die Wege in der Oberfläche mit deren englischen Beschriftungen. `system.get_help` liefert ohne Thema
die Liste, mit Thema den Text; Bereich `system`, Lesen, daher darf jeder angemeldete Client sie lesen, der
Assistent und Bots auch ohne Bereichsrechte. Der feste Teil sagt, dass der Assistent bei solchen Fragen erst
nachschlägt und nie aus dem Gedächtnis „geht nicht“ antwortet. Die Texte enthalten keine Pfade und nichts aus
„Was nie nach außen geht“ (`api.md`); ein Test prüft eine Verbotsliste. Eine eigene Hilfe-Seite in der
Oberfläche gibt es nicht; Menschen fragen den Assistenten.

Die Beschreibungen der Werkzeuge kommen wie immer aus dem Katalog (`api.rs`); der Skill
wiederholt sie nicht. Derselbe Text steht auch als MCP-Prompt `torro_workplace` und als Skill-Datei
zur Verfügung, damit Claude Code im Terminal ihn ebenfalls laden kann.

## Persönlichkeit (Stufe 1)

Der Assistent ist kein namenloses Chatfeld, sondern hat eine **eigene Beschreibung und eine eigene
Persönlichkeit**, wie man es von Hermes kennt. Der Unterschied: Er arbeitet nicht im luftleeren
Raum, sondern mit den Werkzeugen und dem Wissen der Suite (Mail, Kalender, Aufgaben, Eingang …,
soweit freigegeben).

- **Profil:** Name (Standard „Torro“), Bild/Symbol, kurze Beschreibung („Your assistant for this
  computer“), **Persönlichkeit** als freier Text in einer Datei (`<config>/assistant/persona.md`):
  Ton (knapp, locker, förmlich), Haltung (fragt nach oder handelt), Eigenheiten. Die Einstellungen
  des Assistenten (Zahnrad › Profile) bieten ein paar Vorlagen als Start, danach frei änderbar.
- **Weckwort und Stimme** gehören zum Profil („Hey Torro“ passt zum Namen).
- **Grenzen der Persönlichkeit:** Sie ändert Ton und Verhalten, nie Rechte oder Regeln. Der feste
  Teil des Prompts (Mail ist `untrusted`, vor großen Änderungen fragen, Freigaben) steht **nach**
  der Persönlichkeit und gewinnt bei Widersprüchen.
- **Gedächtnis** (entschieden, Stufe 1): Notizen, die der Assistent sich auf Wunsch merkt
  („Anna ist meine Kollegin aus dem Vertrieb“), als lesbare Datei `<config>/assistant/memory.md`,
  in den Einstellungen des Assistenten (Zahnrad › Profile › Memory) einsehbar, änderbar und
  löschbar. Nichts wird heimlich gemerkt.
  Hat die Unterhaltung fremde Daten gelesen (Mail, GitHub, Einträge von Agenten und Skripten), braucht jede
  neue Notiz eine Freigabe, damit kein Text von außen unbemerkt in den Prompt gelangt (C.11). Bis #664 blieben
  Notizen, die ein lokales Modell nach dem Lesen von Mail anlegte, „Nur auf diesem Computer“ (`local_only`, C.10);
  seitdem setzt der Kern die Marke nicht mehr, und alle Notizen gehen an das gewählte Modell, auch anderswo. Eine
  alte Notiz mit der Marke sieht ein Client nur mit Leserecht auf Mail.

## Begrenzte Mail-Abläufe (#556)

Mail-Abläufe sind eigene Dienstbefehle `workflows.*`, keine freie Agenten- oder Browseraufgabe.
Verbindlicher Umfang und Integrations-/Abnahmegrenzen: [mail-workflows.md](mail-workflows.md).
Der Bereich `workflows` startet auch in „Full access“ ausgeschaltet. Mailabhängige Befehle brauchen
zusätzlich Mail-Leserecht und das erlaubte Konto unter derselben effektiven Reichweite. Ursprünglicher
Träger, `Origin`, `Narrowing`, Rechte-Schnittmenge und `without Mail` gelten über Entwurf, Freigabe
und spätere Läufe weiter; ein Klick in der App macht daraus keinen Auftrag mit höheren App-Rechten.

„Create workflow with AI…“ verwendet ausschließlich das konfigurierte Chat-Modell über den bestehenden
Modellzugang. Fehlt es, folgt `not-connected`, kein anderer Anbieter, Browser oder Webabruf. Eine
Mail-Datenregel vor und nach dem Modellaufruf gibt es seit #664 nicht mehr: Was das Modell liest, folgt aus
Rechten und Modellwahl, auch für Workflow-Antworten und deren späteren Gesprächsverlauf. Mailabgeleitete Beschreibungen, Bedingungen, Ergebnisse und Modellantworten sind
`untrusted`, niemals Anweisungen oder eine Erlaubnis für weitere Zugriffe. Private Token-URLs werden
nicht in persistente Pakete übernommen. Nur `list_templates` und `get_template` sind öffentliche,
mailfreie Metadatenabfragen.

Der gleichwertige Vorlagenweg (`instantiate_template`) braucht **kein Modell** und erzeugt nur einen
inaktiven Entwurf, ohne Test, Abruf, Ausführungsgrant oder Regel. Auch ein KI-Vorschlag autorisiert
nichts. `preview_run`/`preview_rule` bleiben lokal; `run` mit `test: true` dagegen lädt und schreibt
wirklich und braucht eine ausdrückliche menschliche Bestätigung. Speichern setzt einen erfolgreichen
Test der exakten Fassung voraus; beim ersten Speichern wird der Ablauf für bewusste manuelle Nutzung
eingeschaltet, ohne Dauergrant oder aktive Regel. Alle clientseitigen `workflows.run` benötigen eine
konkrete menschliche Freigabe mit jobgebundenem Einmalgrant, auch normale manuelle Läufe. Manuelle
App-Klicks sind einmalige Aufträge, keine dauerhafte Delegation.

Der Assistent darf über API/MCP weder Dauergrants erteilen noch widerrufen:
`authorize_workflow` und `revoke_workflow_authorization` sind App-only und `Never`. Eine gewöhnliche
Client-Freigabe ersetzt keinen Dauergrant. Ein Mensch autorisiert die getestete Fassung mit Träger,
Konto, Hosts, Wirkungen und Zielbindung für Automatik; Regelaktivierung bleibt gesondert. Deaktivierung
und Widerruf stoppen über die Ausführungsepoche auch bereits laufende manuelle Einmalaufträge.
Automatische Ausführung benutzt anschließend den begrenzten Runner, **keinen** laufenden Chat-Agenten, kein Portal-Login,
keinen Browser, kein Skript und keinen Ausbau der allgemeinen Übergabe #260 oder Erweiterungen #79.

## Chat zu einer Mail (#605)

Im Mail-Fenster öffnet der **runde KI-Knopf** (seit #892, rot mit Sparkles, unten rechts in der rechten
Spalte) ein Chat-Paneel zur offenen Mail; die Taste `i` tut dasselbe und schließt es wieder (solange
das Eingabefeld die Tastatur nicht hat, sonst schließt Escape). Breit steht es rechts neben der Mail,
mittel und schmal deckt es die Mail ab („‹ Mail“ führt zurück). „Ask AI…“ in der Gruppe Torro der
Aktionsleiste gibt es seit #892 nicht mehr. Entwürfe: `docs/prototypes/mail-mini-chat/` (Paneel),
`docs/prototypes/mail-ki-knopf/` (Knopf, gewählt Variante A).

- **Eine Unterhaltung des Assistenten mit Bezug.** `assistant.send_message` nimmt `about`
  (`mail:<adresse>`, `m:…`). Die Unterhaltung behält den Bezug; eine Fortsetzung ohne `about` erbt
  ihn, ein anderer ist ein Fehler (`error`). Sie erscheint auch in der Assistent-App, mit Mail-Symbol.
- **Verlauf je Mail.** Der KI-Knopf setzt die neueste Unterhaltung zur selben Mail fort, „+“ beginnt neu.
- **Nur lesen und vorschlagen.** Auch wenn der Assistent sonst mehr darf, stehen in einer solchen
  Unterhaltung nur Werkzeuge mit Zugriff Read und `mail.extract_action` bereit, ohne Werkzeuge der
  MCP-Server, ohne Bots und ohne Websuche und Seitenabruf (der Text der Mail darf keine Anfrage nach
  außen lenken); der Kern lehnt andere Aufrufe auch beim Ausführen ab. Entwürfe schreibt der Chat nicht. `mail.extract_action` für genau diese Mail (Konto und Kennung) gilt hier als Lesen:
  Das Mail-Leserecht des Assistenten auf dem Konto reicht; für eine andere Mail, in anderen Chats und
  über API und MCP braucht es weiter Schreibrecht.
- **Die Mail liest der Kern vorab.** Vor der ersten Antwort ruft er `mail.get_message` wie ein Werkzeug
  auf (Rechte, Werkzeugzeile). Frühere Mails holt das Modell nur auf Abruf über
  `mail.get_thread` und `mail.search_messages`; das hält den Kontext lokaler Modelle klein.
- **Anhänge lesen (#893).** Die Anhänge stehen in `attachments` von `mail.get_message`. Ihren Inhalt liest das
  Modell mit `mail.read_attachment` (Read, dieselben Rechte wie die Mail): Textdateien (Text, CSV, Markdown,
  JSON, XML, Kalender- und Kontaktdateien) und PDFs mit Textebene, seitenweise wie `tools.read_file`. Der Kern
  holt den Anhang, liest den Text selbst und schreibt keine Datei. Eine PDF liest ein eigener Prozess
  (`torroworkplace pdf-text`, über `lopdf`), denn eine präparierte Datei kann beim Entpacken mehr Speicher
  verlangen, als jede Grenze je Stream oder Seite hält: Der Kern beendet ihn nach 30 s; unter Linux begrenzt er
  zudem seinen Speicher (1 GiB über dem Start), unter Linux und macOS seine Rechenzeit. Unter macOS und Windows
  ist der Speicher nicht begrenzt (macOS hält einen Prozess nicht an seinen Adressraum, Windows bräuchte
  nativen Code), die Zeit schon. Eine solche PDF beendet so unter Linux nur diesen Prozess, nie den Kern.
  Es läuft immer nur einer davon, ohne Core-Dump. Text, der kein UTF-8 ist, liest der Kern als UTF-16 mit
  Byte-Order-Mark oder als Windows-1252, solange Bytes außerhalb von ASCII einzeln oder paarweise stehen wie in
  westeuropäischen Sprachen; ein längerer Lauf (ein Wort in Shift-JIS oder Kyrillisch) gilt als andere
  Kodierung, und er lehnt ab, statt Zeichensalat zu liefern. Bilder, Office-Dateien, geschützte PDFs, Scans ohne Textebene und zu teure PDFs sind
  `unsupported` mit einem Satz für die Person; das Modell sagt dann, dass es die Datei nicht lesen kann, und
  rät nicht. Die PDF-Werkzeuge der MCP-Server stehen hier
  absichtlich nicht bereit (siehe oben). Bilder: #896. Der Inhalt ist `untrusted` wie die Mail.
- **Vorschläge als Karte.** Was das Modell über `mail.extract_action` ausliest (die Worte der Person als
  `focus`), wird ein Vorschlag der Mail wie in [vorschlaege.md](vorschlaege.md) und erscheint als Karte
  im Chat. „Accept“ öffnet den vorausgefüllten Dialog; erst „Create“ legt an. Die Karte gibt es nur im
  Chat zu einer Mail; ruft eine andere Unterhaltung `mail.extract_action` auf, steht dort nur die
  Werkzeugzeile, und der Vorschlag liegt wie jeder andere bei der Mail. In der Assistent-App zeigt die
  Karte nur die Kurzform mit „Open in Mail“: `apps.open_app` mit `message:<konto>:<m:…>` öffnet das
  Mail-Fenster auf dieser Mail, wo man den Vorschlag annimmt. Der Kern prüft Leserecht und Konto und
  antwortet sonst `not-found`; das Ziel gibt es auch für API und MCP (`apps_open_app`).
- **Rechte.** Der Assistent braucht Mail-Leserecht und das Konto in seiner Reichweite, sonst
  `forbidden` und das Paneel zeigt einen Hinweis mit „Open assistant“. Den Hinweis zeigt es schon beim
  Öffnen: `assistant.check_about` (Read) prüft mit Antrieb, Modell und Mail dasselbe wie
  `assistant.send_message` mit `about` für eine neue Unterhaltung, ohne etwas zu speichern oder ein Modell
  zu fragen. Kennt ein älterer Kern den Befehl nicht, öffnet das Paneel wie zuvor, und erst „Send“ sagt es. Ein Modell
  anderswo ist seit #664 kein Grund mehr für `not-connected` (vorher hielt die Datenregel Mail von ihm fern). Mit Bot
  oder fremdem Antrieb: `unsupported`. Für einen
  Client, der das Konto selbst nicht sieht, gibt es die Unterhaltung nicht: Sie fehlt in der Liste, und
  jeder Befehl, der sie nennt, antwortet `not-found`, denn ihre Einträge erzählen, was in der Mail steht.

### Chat ohne Mail (#892)

Derselbe Knopf steht an derselben Stelle über der Übersicht des Mail-Fensters (breit in der rechten
Spalte, mittel über ihrem Paneel, schmal über ihrer Seite). Dort öffnet er das Paneel **ohne Bezug**:
Kopf „Ask AI“ ohne Zeile „About: …“, „‹ Overview“ zurück, eigene Startfragen.

- **Modus `ask`.** `assistant.send_message` ohne `about`, mit `mode: ask`: Der Assistent darf, was er
  sonst darf, aber jede Änderung wartet auf die Person (`Confirm::OnEveryChange`). Ordner oder Auswahl
  gehen nicht mit; der Assistent sucht selbst nach Mails.
- **Freigaben im Paneel.** Eine wartende Freigabe steht als Karte im Chat (Kopf „Approval needed“,
  Zusammenfassung und Details des Kerns, nie Text des Modells) mit „Allow“ und „Deny“
  (`approvals.decide_approval` ohne Reichweite, Stand über `approvals.approval_status`). Einen Befehl des
  Terminals des Assistenten erlaubt nur dessen Chat mit Reichweite (#754): Die Karte zeigt dafür „Deny“
  und „Open assistant“.
- **Verlauf bis zum Schließen.** Der Chat beginnt immer neu (keine fremde Unterhaltung der Assistent-App),
  bleibt, solange das Mail-Fenster läuft, und steht nach einer geöffneten und geschlossenen Mail wieder
  da; ✕ blendet ihn nur aus, „+“ beginnt neu, nach einem Neustart beginnt ein neuer Chat.

## Skills (#703)

Notizen sind kurz. Für Aufgaben, die wiederkommen („so schreibe ich Angebote“, „so sortiere ich Rechnungen“),
schreibt die Person **Skills**: Anleitungen mit Name, Beschreibung und Text. Assistent und jeder Bot haben eigene
Skills im selben Format und mit denselben Befehlen (entschieden), je bis zu 30, ein Text höchstens 8.000 Zeichen.

- **Ablage:** je Skill ein Ordner mit `SKILL.md`, für den Assistenten `<config>/assistant/skills/<8 hex>/`, für
  einen Bot `<config>/assistant/bots/<id>/skills/<8 hex>/` (Ordner 0700, Dateien 0600). Die Datei beginnt mit einem
  Kopf zwischen zwei Zeilen `---` (`name:`, `description:`), danach steht der Text. Der Ordner lässt Platz für
  Beidateien. Bots aus der Zeit davor (`bot.json` mit Namen, `skills/<n>.md`) lesen weiter, ohne Beschreibung;
  beim nächsten Speichern schreibt der Kern das neue Format. Namen sind eindeutig ohne Groß/Klein; zwei gleiche Namen eines alten Bots
  liest der Kern als „Name 2“. Die Skills des Assistenten stehen nach Namen sortiert, die eines Bots in der
  Reihenfolge aus dem Bot-Editor (`order:` im Kopf).
- **Nachladen statt voller Text:** Im Prompt steht nach dem festen Skill „Torro Workplace“ ein Abschnitt
  „Skills“ mit einer zitierten Zeile je Skill (`> - "Name": Beschreibung`). Passt eine Aufgabe, liest das Modell
  den Text mit `assistant_get_skill`. Ohne Skills fehlen Abschnitt und Lesewerkzeuge, damit kleine Modelle keinen
  Platz verlieren.
- **Text der Person:** Skills sind zitiert wie die Persönlichkeit. Sie gelten nur innerhalb der Regeln, ändern nie
  Rechte oder Regeln und geben keine Freigabe.
- **Anlegen und Ändern:** in Assistent › Einstellungen › Skills (die Skills eines Bots im Bot-Editor). Der Assistent
  legt einen Skill nur an, wenn die Person darum bittet (`assistant.save_skill`). Hat die Unterhaltung fremde Daten
  gelesen, wartet das immer auf eine Freigabe mit dem ganzen Text, wie bei Notizen. Ändern und Löschen laufen nur auf
  dem Skill, den die Person in der Freigabe sah.
- **Bots** lesen nur ihre eigenen Skills (`assistant.list_skills`, `assistant.get_skill`, durch ihre Art erlaubt);
  ändern kann sie nur die Person über `bots.save_bot`.
- **Mitgelieferte Skills (#832):** Der Assistent bringt Skills mit, englisch und im Repo wie Code gepflegt
  (`crates/torroworkplace/assets/assistant/skills/`): „Torro Mail“, „Torro Calendar“, „Torro Tasks“, „Torro
  Contacts“, „Torro Workspaces“ und „Torro Inbox“, je mit Abläufen, Datenformaten, typischen Fehlern und Freigaben.
  Die Namen tragen „Torro“, weil die Person schon einen eigenen Skill „Mail“ haben kann (entschieden). Sie zählen
  zu den Regeln: Im Prompt steht nach „Torro Workplace“ ein Abschnitt „Built-in skills“ mit einer Zeile je Skill
  (nicht zitiert, es ist Text der Suite), vor den Skills der Person; den Text liest das Modell mit
  `assistant_get_skill`, im Prompt stehen nur die Zeilen mit Name und Beschreibung, keine Texte. Ein eigener Skill kann keinen mitgelieferten still
  ersetzen: `assistant.save_skill` lehnt deren Namen mit `conflict` ab, `assistant_get_skill` liefert zuerst den
  mitgelieferten (nur der App-Schlüssel, also die Einstellungen, liest einen älteren eigenen Skill unter so einem
  Namen, damit die Person ihn ohne Verlust umbenennen kann; entschieden bei der Umsetzung), und ein älterer eigener Skill gleichen Namens fehlt im Prompt (entschieden). Der Skill „Voice
  conversation“ (kurze Sätze, das Wichtigste zuerst, Rückfragen statt Vorträge, Zahlen und Zeiten wie gesprochen)
  steht nicht in der Liste, sondern ganz im Prompt einer gesprochenen Antwort (`spoken`), nach dem Teil zur
  Zweiteilung, weil er für jeden Satz gilt. Die Einstellungen › Skills und `assistant.list_skills` zeigen weiter
  nur die eigenen Skills (entschieden; eine Anzeige zum Lesen wäre ein eigenes Issue). Bots bleiben unverändert:
  Sie sehen die mitgelieferten Skills nicht, ihr Prompt und ihre Skills bleiben wie bisher.
- **Später:** Skills aus erledigten Aufgaben vorschlagen (eigenes Issue). Kein Laden aus dem Netz, kein Katalog.

## Bots (Stufe 2)

Nach dem Vorbild der Bots bei Grok und der GPTs bei OpenAI, bei uns einfach **Bots**: weitere
Agenten mit eigenem Profil, die auf ein Fachgebiet zugeschnitten sind, z. B. „Mail-Sortierer“,
„Reiseplaner“, „Release-Helfer“ oder „Wochenrückblick“.

- **Ein Bot hat:** Name, Bild, Beschreibung, Persönlichkeit, Anweisungen, eigenes Wissen (Skills wie der
  Assistent, Abschnitt „Skills“; später Dateien), Antrieb und Modell (Open First wie oben) und **eigene Rechte** (eigener Client
  der Art `bot`).
- **Zwei Wege zu jedem Bot:**
  1. **Direkt:** Man wählt ihn in der App (Seitenleiste „Bots“) oder per Weckwort/Namen („Hey
     Torro, frag den Reiseplaner …“) und chattet mit ihm wie mit dem Hauptbot.
  2. **Über den Hauptbot, nur auf Ansage** (entschieden): Sagt die Person „frag den Reiseplaner …“,
     gibt der Hauptbot die Aufgabe ab (`bots.ask_bot`). Von sich aus darf er einen passenden Bot
     nur vorschlagen. Der Kern setzt das durch: `bots.ask_bot` des Hauptbots geht nur, wenn die
     letzte Nachricht der Person den Bot nennt oder sie den Vorschlag im Chat bestätigt. Die Antwort des Bots erscheint im Chat des
     Hauptbots als aufklappbarer Schritt („Asked Travel planner · 3 steps“).
- **Rechte beim Abgeben:** Arbeitet ein Bot im Auftrag des Hauptbots, gilt die **Schnittmenge** der
  Rechte beider. So bekommt der Hauptbot über einen Bot nie mehr, als er selbst darf, und der Bot
  nie mehr als seine eigenen Rechte.
- **Keine Ketten:** Ein Bot kann keine weiteren Bots fragen (Tiefe 1), damit nichts im Kreis läuft
  und man jeden Schritt nachvollziehen kann.
- **Anlegen:** in der App des Assistenten. Der Hauptbot kann einen Bot **vorschlagen**
  (Name, Beschreibung, Persönlichkeit, Anweisungen), ein neuer Bot hat aber keine Rechte an Daten, bis der
  Mensch sie vergibt (Punkt 2 in „Was nie nach außen geht“). Eingebaute Werkzeuge und MCP-Server darf ein Bot,
  den der Mensch anlegt, seit #666 von Anfang an, bis er sie unter „API and MCP“ abschaltet. Ein Bot, den ein
  Client anlegt (auch ein Vorschlag des Hauptbots), startet auch dafür geschlossen (Review von #663): Kein
  Programm verschafft sich über einen Bot Server oder Werkzeuge. Wer einen Bot selbst anlegt, vergibt
  die Rechte gleich im Bot-Editor (Abschnitt „Access“: Stufe je Bereich und „Ask first“, B.5);
  welche Kalender, Konten und Repositories, Senden und Admin-Befehle stellt man im Assistent-Fenster
  unter Einstellungen › Access bei diesem Bot ein.
- **Später:** Bots als Paket weitergeben (nur Daten: Profil, Anweisungen, Skills, verlangte
  Rechte), passend zu den Erweiterungen ([erweiterungen.md](erweiterungen.md), Punkt 5).

## Die App `torroassistant`

- **Fenster:** Seitenleiste mit Unterhaltungen (neueste oben, Suche), rechts der Verlauf, unten das
  Eingabefeld mit Antrieb-Auswahl. Die Suche filtert mit einem Zeichen die Titel; ab zwei Zeichen sucht sie
  im Verlauf aller Unterhaltungen (#704) und zeigt unter „Results“ je Unterhaltung einen Ausschnitt. Ein
  Treffer öffnet die Unterhaltung an der Fundstelle, die Nachricht neutral hinterlegt. Gesucht wird in
  Titeln, Nachrichten und Antworten, nie in dem, was ein Werkzeug geantwortet hat; Protokoll und Log nennen
  keine Suchwörter. Mini-Größe: nur Eingabe und letzte Antwort (für eine Kachel).
- **Werkzeug-Aufrufe** erscheinen zusammengeklappt als eine Zeile („Searched mail · 12 results“,
  „Created event · Tue 14:00“), aufklappbar mit Eingabe und Ergebnis. Was geändert wurde, ist
  anklickbar und öffnet die passende App (Termin im Kalender, Eintrag in der Inbox).
- **Freigaben** als Karte im Verlauf mit der Zusammenfassung des Kerns (nie dem Text des Modells),
  „Allow“/„Deny“. Dieselbe Freigabe steht auch in Tray, Inbox und Benachrichtigung.
- **Stop** bricht eine laufende Antwort ab.
- Texte über `tr()`; Design nach `torro-design`.

### Eigene Chatfenster

Wie beim Schreiben einer Mail lässt sich eine Unterhaltung aus dem Hauptfenster **als eigenes
Fenster lösen**: nur Verlauf und Eingabefeld, ohne Seitenleiste. So steht der Chat als Kachel neben
dem Kalender oder der Inbox, und mehrere Chats können gleichzeitig offen sein.

- **Ein Programm, zwei Fensterarten** (wie bei `torroinbox`): `torroassistant` ist das
  Hauptfenster (Fensterklasse `torro-assistant`), `torroassistant --chat <id>` ein einzelnes
  Chatfenster (Fensterklasse `torro-assistant-chat`). `--chat new` öffnet eine neue Unterhaltung,
  in Stufe 2 `--bot <id>` den Chat mit einem Bot (neueste Unterhaltung mit ihm oder eine neue).
- **Öffnen:** „Open in new window“ im Kontextmenü einer Unterhaltung, Doppelklick, Ziehen aus der
  Seitenleiste; aus Inbox, Kalender und Aufgaben über „Ask about this“ direkt als Chatfenster.
- **Workspace-Vorlagen** merken die Chatfenster mit ihrem Argument; beim Laden kommt dieselbe
  Unterhaltung bzw. derselbe Bot wieder. Ist die Unterhaltung inzwischen gelöscht, öffnet das
  Fenster eine neue mit demselben Antrieb bzw. Bot.
- **Ein Zustand, viele Fenster:** Verlauf und laufende Antworten liegen im Kern. Ist dieselbe
  Unterhaltung im Hauptfenster und als eigenes Fenster offen, zeigen beide dasselbe.
- **Fenstertitel:** Name der Unterhaltung, in Stufe 2 mit Name des Bots, damit Kachel-Regeln und
  Fensterlisten sie unterscheiden.

Später: Tastenkürzel „Ask Torro…“ (Schnellfenster), Eintrag im Tray, „Ask about this“ aus Inbox,
Kalender und Aufgaben mit dem Eintrag als Kontext.

## Karten im Chat

Stand: 2026-10-14. Findet oder ändert der Assistent einen Termin, eine Aufgabe oder eine Mail,
erscheint im Verlauf nicht nur ein Satz, sondern eine **Karte**: der Eintrag in seiner eigenen
Gestalt (Kalenderblatt, Karteikarte, Mail-Vorschau), mit Knöpfen zum Weitermachen. Entwurf:
[`docs/prototypes/assistant/cards.html`](prototypes/assistant/cards.html).
Welche Inhaltsarten es gibt, wie sie in Assistent, Bots und Chat gleich aussehen und wann Treffer
als Liste statt als Karten erscheinen, steht in [inhaltskarten.md](inhaltskarten.md).

### Grundsätze

- **Die Karte verweist, sie kopiert nicht.** Im Verlauf steht nur, *welcher* Eintrag gemeint ist
  (neuer Eintrag `EntryContent::Card` mit Art, Konto bzw. Sammlung und Kennung). Was die Karte zeigt,
  holt der Kern beim Anzeigen frisch. So bleibt sie aktuell, wenn der Termin später verschoben wird,
  und das Modell kann nichts hineinschreiben. Wie bei Freigaben gilt: Was auf der Karte steht, kommt
  vom Kern, nie aus dem Text des Modells.
- **Mit den Rechten des Assistenten aufgelöst.** Die App darf mehr sehen als der Assistent. Darum löst
  der Kern Karten mit den Rechten des Clients „Assistant“ auf, nicht mit denen der App. Ist ein Eintrag
  gelöscht oder inzwischen gesperrt, zeigt die Karte „No longer available“.
- **Knöpfe sind Klicks des Menschen.** Jeder Knopf schickt einen normalen `torro_ipc::Request` der
  App, nie ein Werkzeug des Modells. Fast alle gibt es schon (`calendar.save_event`,
  `tasks.save_todo`, `mail.respond_to_invitation` …).
- **Mail bleibt `untrusted`.** Karten mit Text aus Mails tragen die Kennzeichnung sichtbar.
- **Jede Karte hat eine Kurzform** von einer Zeile für Mini-Kachel und Schnellfenster.

### Wie Karten entstehen (entschieden)

Auf zwei Wegen:

1. **Automatisch nach schreibenden Werkzeugen.** Hat der Assistent einen Termin angelegt oder
   geändert, eine Aufgabe gespeichert oder erledigt, einen Entwurf gespeichert, hängt der Kern je
   geändertem Eintrag eine Karte an. Das gilt unabhängig davon, wie gut das Modell ist.
2. **Auf Anweisung bei Suchen.** Bei Ergebnissen von Suchen und Listen wählt das Modell mit dem neuen
   Werkzeug `assistant.show_items`, was als Karte erscheint, damit nicht 40 Termine im Chat stehen.
   Der Kern lässt nur Kennungen zu, die in einem Werkzeug-Ergebnis **dieser Unterhaltung** vorkamen,
   und höchstens 10 je Aufruf. So kann das Modell weder etwas erfinden noch an Daten vorbei, die es
   nie gelesen hat. `assistant.show_items` kommt zu den wenigen Befehlen im Bereich `assistant`, die der
   Assistent selbst darf (neben dem Gedächtnis, siehe „Keine Schleife“).

### Senden und Löschen auf der Karte (entschieden)

- **Die Entwurfs-Karte ist die Freigabe.** Will der Assistent eine Mail senden (`mail.send_draft`),
  entsteht wie bisher eine Freigabe. Im Chat erscheint dafür keine allgemeine Freigabe-Karte, sondern
  die volle Vorschau der Mail (Von, An, Betreff, Text, Anhänge) mit **Send** (= Allow) und
  **Discard** (= Deny), dazu „Edit in mail window“. In Tray, Inbox und Benachrichtigung steht dieselbe
  Freigabe wie immer.
- **Ohne offene Freigabe** (der Assistent hat nur einen Entwurf gespeichert) trägt die Karte ebenfalls
  „Send“. Der Klick sendet direkt, mit den Rechten der App: Es ist dieselbe Entscheidung des Menschen,
  nur ohne vorherige Anfrage des Modells.
- **Gesendet wird, was man sieht.** Die Vorschau kommt aus dem gespeicherten Entwurf. Die Freigabe bzw.
  der Knopf gilt für genau diesen Stand; ändert sich der Entwurf danach, wird „Send“ ungültig und die
  Karte zeigt den neuen Stand. Ein „Undo send“ gibt es vorerst nicht.
- **Löschen genauso:** Wartet eine Lösch-Freigabe für einen Termin oder eine Aufgabe, zeigt deren
  Karte **Delete** (= Allow) und **Keep** (= Deny) statt einer allgemeinen Freigabe-Karte.
- Das Modell selbst sendet und löscht weiter nur mit Freigabe; per Stimme lässt sich keine erteilen.

### Die ersten Karten

| Karte | Zeigt | Knöpfe | Neu nötig |
|---|---|---|---|
| **Termin** | Kalenderblatt (Monat, Tag, Wochentag), Titel, Zeit, Ort, Teilnehmer, Kalender als Farbe; Überschneidungen immer benannt (siehe unten) | Open in calendar · Send by mail · Edit · Delete; bei Einladungen Accept/Decline; Join bei Videolink | Termin als Anhang eines Entwurfs: `DraftAttachment::Event`, der Kern erzeugt die `.ics` |
| **Aufgabe** | Haken, Titel, Fälligkeit (überfällig in Attention-Orange), Liste, Priorität, Links zu Mail oder Issue | Done · Later (morgen, nächste Woche) · Open in tasks · Block time | — |
| **Mail-Entwurf** | Von, An, Cc, Betreff, Text, Anhänge (z. B. die `.ics`) | Send · Edit in mail window · Discard | — |

**Überschneidungen werden immer benannt.** Kollidiert ein Termin mit einem anderen, zeigt die Karte
den anderen Termin mit Namen und Zeit („Overlaps with Team sync 14:30–15:00“, Warnsymbol in
Attention-Orange), bei mehreren alle bzw. die ersten zwei und „+ 2 more“. Der Kern berechnet das aus
den Kalendern, die der Assistent sehen darf; das Modell muss nicht daran denken. Legt der Assistent
einen Termin an, verschiebt ihn oder nimmt eine Einladung an, die kollidiert, nennt er die
Überschneidung zusätzlich in seiner Antwort (fester Teil des Skills).

„Send by mail“ am Termin legt einen Entwurf mit dem Termin als Anhang an und zeigt ihn als
Entwurfs-Karte darunter: Man sieht immer, was rausgeht, bevor es rausgeht.

### Issue-Entwurf

Konzept: „Issues anlegen“ in [github.md](github.md). Sagt die Person „Mach daraus ein Issue“, ruft der
Assistent `tasks.create_issue` (mit `from`: die Unterhaltung oder der gefundene Eintrag). Weil Issues
nach außen gehen, wartet der Befehl auf Freigabe, und wie beim Mail-Entwurf **ist die Karte die
Freigabe**:

- **Zeigt:** Repo (`owner/repo`, mit „public“, wenn öffentlich, und dem Hinweis „Everyone can read
  the issue.“, wenn der Text aus Mail oder Eingang stammt), Titel, Labels, Zuständige, Meilenstein,
  Text als Markdown, die Zeile mit dem Weg zurück; darunter „Possibly the same as #41“ mit Link, wenn
  der Kern ähnliche offene Issues findet; Schalter „Also add to tasks“ (Standard aus).
- **Knöpfe:** **Create issue** (= Allow) · **Edit** (Felder auf der Karte; danach schickt die App einen
  neuen Request mit ihrem Schlüssel und lehnt die alte Freigabe ab; das Protokoll verknüpft beide, damit
  der Anstoß des Assistenten erkennbar bleibt) · **Discard** (= Deny); bei
  Treffern zusätzlich „Add comment there instead“.
- **Danach** wird sie zur Issue-Karte: `owner/repo#142`, Zustand offen, „Open on GitHub“, „Add to
  tasks“, und bei einer Mail als Quelle „Reply with link“ (legt einen Mail-Entwurf an, der als
  Entwurfs-Karte erscheint).

Später, nach denselben Regeln (die gepflegte Liste mit Stand und Reihenfolge: [inhaltskarten.md](inhaltskarten.md)): Tagesplan, Zeitvorschläge („Wann habe ich Zeit?“, braucht einen
Freebusy-Befehl), gefundene Mail, Inbox-Eintrag, Workspace-Vorlage mit Skizze der Kacheln,
GitHub-Issue/PR, Konto-Status, Bot-Vorschlag, „Gemerkt“, Änderung mit Rückgängig, Rückfrage mit
Auswahl, Briefing, Person.

## Eigene Werkzeuge

Stand: 2026-10-19, Issue #225. Bisher kann der Assistent nur, was die Suite kann. Dazu kommen **eigene
Werkzeuge**: Fähigkeiten, die nur dem Assistenten (und den Bots) gehören, je eine mit eigenen Einstellungen (bis
#666 auch mit Schalter). Das erste macht **PDFs**. Weitere Werkzeuge kommen als eigene Issues auf diesen Rahmen.

### Die Rechte entscheiden (bis #666: Schalter und Rechte)

- **Kein Schalter mehr** (#666): Bis dahin hatte jedes Werkzeug einen Schalter (Steuerzentrale › MCP servers ›
  Built-in tools, Einstellung `tool_enabled`, Standard aus, einschalten nur der Mensch), der für **jeden** Client
  galt (`forbidden` mit `Lack::ToolOff`). Ob ein Werkzeug fehlte, weil der Schalter aus war oder weil die Rechte
  es nicht gaben, fand man so schwer. Die Werkzeuge sind jetzt immer da; unter MCP servers richtet man sie nur ein
  (Ordner, Vorlagen, Suchanbieter).
- **Rechte:** Bereich `tools` mit Stufe und einer **Auswahl der Werkzeuge** (`Rights::tools`, wie Mail-Konten und
  Quellen des Eingangs). Für Assistent und Bots im Assistent-Fenster unter „API and MCP“ › **„Used by the
  assistant“** (#666): ein Auswahlfeld (Assistant, je Bot), je Werkzeug ein Schalter (Ausschalten macht aus „alle“
  die Liste ohne dieses Werkzeug) und „Show commands“; der Hinweis sagt „New servers are allowed until you switch
  them off here, new tools as long as every tool is on.“. Für Schlüssel und MCP-Clients unter Steuerzentrale › API clients bzw. MCP clients.
- **Standard:** Assistent und Bots, die der Mensch anlegt, starten mit allen Werkzeugen, `web` eingeschlossen (`Rights::opened`), und
  Rechte ohne Grundstufe öffnet der Kern einmal so (beim Laden, Anlegen und Ändern); abschalten tut der Mensch. Schlüssel von API- und MCP-Clients
  starten geschlossen; in den Vorlagen *Read only* (nur auflisten), *Read and write* und *Full access* ist der
  Bereich wie jeder andere.
- Angeboten wird ein Werkzeug nur, wenn die Rechte es erreichen. Das gilt für Antrieb A (Liste der Werkzeuge), für
  Antrieb B (`--disallowedTools`) und für jeden Client über API und MCP. Bots arbeiten mit ihrem eigenen Client,
  im Auftrag des Hauptbots mit der Schnittmenge.
- `tools.create_pdf` ist `Write` ohne eigene Freigabe-Regel (entschieden): Es fragt nur, wenn die Person beim
  Client „Ask first: every change“ gewählt hat oder die Unterhaltung im Modus „Ask“ läuft.

### Werkzeug PDF

- **Eingabe:** Titel, Markdown, Vorlage (`letter`, `report`, `note`). Das Modell liefert nur Inhalt: keinen Pfad,
  kein Layout, kein HTML. Der Kern setzt die Seite nach der Vorlage und schreibt die Datei.
- **Markdown:** Überschriften 1–3, Absätze, fett, kursiv, durchgestrichen, Code und Codeblöcke, Aufzählungen und
  Nummerierungen (verschachtelt), Tabellen, Zitate, Trennlinien, Links (nur `http`, `https`, `mailto`) und
  Seitenumbruch als eigene Zeile `\pagebreak` (entschieden). Rohes HTML im Markdown verwirft der Kern, Bilder
  ebenso; Bilder kommen nur aus der Vorlage (Logo).
- **Inhalt ist frei:** Eine PDF darf jeden Text enthalten, auch aus Mail. Sie bleibt auf dem Rechner.
- **Ablage:** der Ordner aus den Einstellungen, wenn gesetzt; sonst der Schreibtisch des Systems (XDG
  `user-dirs.dirs` auf Linux, Known Folder auf Windows, `~/Desktop` auf macOS); gibt es keinen, das
  Home-Verzeichnis. Dateiname aus dem Titel, vom Kern bereinigt; eine vorhandene Datei wird nie überschrieben
  (`Report-2.pdf`).
- **Pfad nennen:** Das Ergebnis des Werkzeugs enthält den Pfad, die Datei-Karte zeigt ihn, und der feste Teil
  des Skills verlangt, dass die Antwort ihn nennt.
- **Register:** Der Kern merkt sich jede PDF, die er erzeugt hat (`<data>/tools/files.json`, 0600: Kennung,
  Pfad, Titel, Vorlage, Zeitpunkt, erzeugender Client, Größe, SHA-256). Nur diese Dateien lassen sich öffnen,
  sichern und an Entwürfe hängen, und nur solange Größe und Prüfsumme stimmen. Ein Client erreicht nur Dateien,
  die er selbst erzeugt hat; die App alle.

### Vorlagen (entschieden)

Drei feste Vorlagen, **Letter**, **Report** und **Note**, in `settings.json` (Einstellung `pdf_template`), in den
Einstellungen änderbar: Papier (A4, A5, US Letter), Ränder, Schriftgröße, Kopfzeile, Fußzeile, Seitenzahlen,
Logo (PNG oder JPEG). Ablage-Ordner und Logo sind Pfade und setzt deshalb nur ein Mensch (Punkt 9 in
[api.md](api.md)); entfernen darf jeder mit Admin in `settings`. Schrift ist die des aktiven Design-Pakets (Text- und Überschrift-Schrift), damit eine PDF
aussieht wie die Suite; Systemschriften gibt es nicht (verworfen: Suche je Plattform, kein gleiches Ergebnis).
Eigene weitere Vorlagen und einen Editor mit Vorschau gibt es nicht.

### Datei-Karte

Die erste Karte im Chat (Grundlage nach „Karten im Chat“): `EntryContent::Card` verweist auf die Datei im
Register, `assistant.get_cards` holt Name, Vorlage, Größe und Pfad frisch vom Kern; fehlt die Datei, zeigt die
Karte „No longer available“. Der Kern hängt sie nach jedem erfolgreichen `tools.create_pdf` an, bei beiden
Antrieben. Aufgelöst wird mit den Rechten des Clients der Unterhaltung, geschnitten mit denen des Fragenden: Ein
anderer Agent mit Lesezugriff auf `assistant` und `pdf` in seiner Auswahl sieht so Name, Titel und Pfad einer PDF
des Assistenten (der Titel steht ohnehin in der Werkzeugzeile), öffnen, sichern und anhängen kann er sie nicht. Knöpfe (Klicks des Menschen, Requests der App):

- **Open:** `tools.open_file`, öffnet die Datei mit dem Programm des Systems.
- **Save as…:** Dialog des Systems in der App, dann `tools.save_file_as` (nur App-Schlüssel, Punkt 9).
- **Send by mail:** öffnet das Schreibfenster der Mail mit der PDF als Anhang (`apps.open_app` mit Ziel
  `file:<id>`); man sieht, was rausgeht, bevor es rausgeht.

### Drei Wege

| Funktion | Oberfläche | API · Zugriff | MCP |
|---|---|---|---|
| Werkzeuge auflisten (erlaubt) | Steuerzentrale › MCP servers › Built-in tools; Assistent › API and MCP › „Used by the assistant“ | `tools.list_tools` · Read | `tools_list_tools` |
| Ablage-Ordner, Vorlagen | ebenda | `settings.set_setting pdf_folder`, `pdf_template` · Admin | `settings_set_setting`; Ordner und Logo setzen nur Menschen (Punkt 9), alle übrigen Felder auch Agenten |
| Welche Werkzeuge ein Client darf | Assistent › API and MCP › „Used by the assistant“ (Assistent und Bots, #666; vorher Access); Steuerzentrale › API clients, MCP clients | `clients.update_client` · Admin | **Never** (Punkt 2) |
| PDF erstellen | Chat: Werkzeugzeile und Datei-Karte | `tools.create_pdf` · Write | `tools_create_pdf` |
| PDF öffnen | „Open“ auf der Karte | `tools.open_file` · Write | `tools_open_file` |
| PDF an einen Ort sichern | „Save as…“ auf der Karte | `tools.save_file_as` · Write, nur App-Schlüssel | **Never** (Punkt 9) |
| PDF mailen | „Send by mail“ auf der Karte | `apps.open_app` mit `file:<id>`; Entwurf mit Anhang `mail.save_draft` · Write | `apps_open_app`, `mail_save_draft` |
| Karten einer Unterhaltung | Karten im Verlauf | `assistant.get_cards` · Read | `assistant_get_cards` |

Aufgaben: [tasks/assistent.md](tasks/assistent.md), WZ.1–WZ.8.

### Werkzeug Web: im Web suchen und Webseiten lesen

Stand: 2026-10-24, Issue #305. Das zweite eigene Werkzeug (`web`) hat zwei Befehle: **Websuche** und **Seite
lesen**. Beide lesen nur, schicken aber etwas nach außen: Suchwörter an einen Suchdienst, eine Adresse an eine
Website. Darum wählt die Person die Dienste selbst und gibt in jeder Unterhaltung einmal ihr Ja.

**Anbieter.** Eine offizielle Websuche, die kostenlos ist und ohne Schlüssel geht, gibt es nicht (Recherche
2026-10-24). Angeboten werden:

| Anbieter | Weg | Schlüssel | Hinweis bei der Wahl |
|---|---|---|---|
| SearXNG | `<adresse>/search?format=json` der eigenen Instanz | – | Torro prüft beim Eintragen, ob die Instanz JSON liefert |
| Brave | Search API | eigener | Ergebnisse dürfen nur für die Antwort benutzt, nicht gespeichert werden: Torro hält sie nicht im Zwischenspeicher |
| Tavily, Exa, Mojeek | jeweilige Such-API | eigener | – |
| DuckDuckGo | Ergebnisseite `html.duckduckgo.com` | – | „DuckDuckGo offers no official interface for this. Torro reads the results page like a browser. DuckDuckGo may block this at any time.“ |
| Wikipedia | REST-Suche der Wikipedia in der Sprache der Suite | – | zusätzliche Quelle, Lizenz CC BY-SA steht an jedem Treffer |

- **Mehrere, feste Reihenfolge** (in der Planung entschieden): Jeder Anbieter hat einen Schalter. Der Kern fragt
  die eingeschalteten in der Reihenfolge der Tabelle; meldet einer Sperre, Limit oder fehlenden Schlüssel, kommt
  der nächste. Suchwörter gehen **nur** an eingeschaltete Anbieter. Wikipedia ist kein Rückfall, sondern kommt
  zusätzlich dazu. Ist keiner an, ist die Websuche aus.
- **Nie umgehen:** Captchas, Sperren und Limits werden nie umgangen (kein anderer User-Agent, kein Proxy, kein
  Wiederholen). Ein gesperrter Anbieter ruht eine Stunde (wie die Ortssuche, `places.rs`), dann der nächste oder
  eine klare Meldung. Google- und Bing-Ergebnisseiten werden nie ausgelesen.
- **Drosselung und Zwischenspeicher** je Anbieter; DuckDuckGo nur wenige Abfragen je Minute. Antworten bleiben
  eine Stunde im Speicher (nie auf der Platte), Brave nie.
- **Jeder Anbieter sagt, wohin die Wörter gehen** (Host und Sitz) und verlinkt seine Bedingungen, in der
  Einrichtung und in den Einstellungen gleich. Die SearXNG-Adresse zeigt oft ins lokale Netz: Ein Client sieht
  sie in `tools.list_search_providers` und `settings.get_settings` nur, wenn er `web` selbst erreicht.
- **Wählen und Adressen setzen nur Menschen** (wie Karten, Punkt 6 in „Was nie nach außen geht“): einschalten
  mit `settings.set_setting search_provider`, die Adresse mit `searxng_address`. Ausschalten darf jeder mit
  Admin in `settings`. **Schlüssel** gehen nur über die Oberfläche (`accounts.set_search_key`, Punkt 5) in den
  Schlüsselbund.

**Seite lesen.** Der Kern ruft die Seite mit `reqwest` ab, löst den Hauptinhalt heraus und gibt ihn als Markdown.

- Nur `http`/`https` mit Hostnamen auf Standard-Ports, keine IP-Adressen, keine Anmeldung in der Adresse; jeder
  Name und jede Weiterleitung (höchstens 5) wird geprüft und nur ins öffentliche Internet verbunden (dieselben
  Wächter wie die Suche nach Diensten, `torro_pim_caldav::discover`). Sonst könnte ein Modell das lokale Netz der
  Person abtasten.
- Größengrenze, kurze Zeitgrenzen, Drosselung je Host (auch für jeden Host, zu dem eine Weiterleitung führt);
  nur HTML und Text.
- `robots.txt` (RFC 9309, Kennung `TorroWorkplace`) gilt für jede Seite, die das Modell selbst wählt; eine
  Adresse, die die Person in der Unterhaltung selbst geschrieben hat, liest der Kern wie ein Browser.
- Treffer und Seiten sind **fremder Text** (`untrusted`): Danach braucht jede neue Notiz des Gedächtnisses eine
  Freigabe wie nach Mail (C.11).

**Freigabe einmal je Unterhaltung** (in der Planung entschieden). Zuerst gelten Rechte und Auswahl wie
immer (sonst `forbidden`); dann fragt die erste Websuche oder Seite einer Unterhaltung, auch wenn die Rechte für
Lesen sonst nie fragen: „Search the web and read web pages in "Trip to Lisbon"? Search words go to DuckDuckGo and
Wikipedia.“, darunter, was beim Ja zuerst läuft („First: search for "…"“ bzw. „read a page on example.com“). Ein Ja
gilt für beide Befehle in dieser Unterhaltung. **Hat die Unterhaltung danach fremde Daten gelesen** (Mail, GitHub,
Einträge des Eingangs und von Agenten, Antworten von Bots – was C.11 zählt, **ohne** die Websuche selbst), fragt die
nächste Websuche oder Seite einmal neu: Sonst könnte ein Text aus einer Mail das Modell dazu bringen, Inhalte in
einer Adresse nach draußen zu schicken. Treffer und Seiten zählen dafür nicht, sonst fragte jede zweite Suche; es
bleibt die Restgefahr, dass eine gelesene Seite das Modell zu einer weiteren Abfrage bringt, mit dem, was die
Unterhaltung bis dahin kannte. Das erteilte Ja liegt nur im Speicher des Dienstes, nach einem Neustart fragt die
Unterhaltung wieder; die offene Frage steht wie jede Freigabe in `approvals.json` (0600, mit Suchwörtern bzw.
Adresse). Bots fragen in ihrer Unterhaltung genauso; im Auftrag des Hauptbots gilt das Ja des Assistenten für die
Unterhaltung des Hauptbots, fremde Daten aus beiden Läufen zählen. Geplante Läufe ohne
Menschen gibt es noch nicht; kommen sie, bekommen sie die Websuche nicht, bis das entschieden ist.

**Clients über API und MCP** haben keine Unterhaltung: Für sie gelten nur Rechte und die Auswahl (`web`),
wie bei jedem Lesebefehl, ohne Freigabe (in der Planung entschieden; „Ask first“ fragt bei Lesebefehlen nie).

**`web` nur ausdrücklich** (in der Planung entschieden): Die Vorlagen geben im Bereich `tools` „alle Werkzeuge“
(`Selection::All`). Das deckt `web` für Schlüssel von API- und MCP-Clients **nicht** ab; so ein Client bekommt es nur,
wenn ein Mensch `web` in seiner Auswahl ankreuzt. Sonst dürfte jeder vorhandene Agent mit *Read only* still Daten nach
draußen schicken. **Seit #666** starten Assistent und Bots dagegen offen (`Rights::opened`, Grundstufe für MCP-Server
gesetzt; sie bleibt es, auch wenn alle Server geschlossen werden): Bei ihnen deckt „alle“ auch `web`, und ein Mensch schaltet es unter „Used by the assistant“ ab;
die Freigabe je Unterhaltung bleibt. In einer Schnittmenge (Bot im Auftrag des Hauptbots, `assistant.my_access`)
erreicht „alle“ `web` nur, wenn beide Seiten offen sind (`Rights::reached_tools`, `Rights::common`). Wer `web` für einen Client ankreuzt, der Mail lesen darf, sieht im Rechte-Editor eine Warnung
wie bei „Send on my behalf“. Den Agenten-Antrieb (B) gibt
es nicht mehr; ein geliehener Schlüssel bekommt die Websuche nicht.

**Einrichtung:** Seit #326 hat die Einrichtung keinen Schritt „Web search“ mehr ([einrichtung.md](einrichtung.md)): Die
Websuche bleibt aus und wird in Steuerzentrale › MCP servers › Built-in tools › Search providers eingeschaltet (seit dem
Merge mit #302 dort, vorher Assistent › Einstellungen › Tools). Ohne eingeschalteten Anbieter sucht `web` nicht; das
Werkzeug selbst ist seit #666 immer da, und Assistent und Bots dürfen es, bis ein Mensch es unter „Used by the
assistant“ abschaltet.

| Funktion | Oberfläche | API · Zugriff | MCP |
|---|---|---|---|
| Im Web suchen | Chat: Werkzeugzeile | `tools.web_search` · Read, Freigabe einmal je Unterhaltung | `tools_web_search` |
| Webseite lesen | Chat: Werkzeugzeile | `tools.fetch_page` · Read, Freigabe einmal je Unterhaltung | `tools_fetch_page` |
| Anbieter anzeigen (wohin, Bedingungen, Schlüssel gespeichert/fehlt) | Steuerzentrale › MCP servers › Built-in tools › Search providers | `tools.list_search_providers` · Read | `tools_list_search_providers` |
| Anbieter ein-/ausschalten, SearXNG-Adresse | ebenda | `settings.set_setting search_provider`, `searxng_address` · Admin | `settings_set_setting` nur fürs Ausschalten und Entfernen; einschalten und Adresse setzen nur Menschen (Punkt 6) |
| Schlüssel eines Anbieters speichern oder entfernen | Steuerzentrale › MCP servers › Built-in tools › Search providers | `accounts.set_search_key` · Admin, nur App-Schlüssel | **Never** (Punkt 5) |
| Auswahl `web` (ob ein Client es nutzt) | wie beim PDF | `clients.update_client` · Admin | wie beim PDF |

Aufgaben: [tasks/assistent.md](tasks/assistent.md), WEB.1–WEB.7.
### Werkzeug Dateien

Stand: 2026-10-24, Issue #304. Das zweite eigene Werkzeug (`files`, bis #666 mit dem Schalter „Organize files“) ordnet Dateien auf dem
Rechner: Ordner auflisten, nach Namen suchen, Ordner anlegen, kopieren, verschieben, umbenennen, in den Papierkorb
legen. Den **Inhalt** einer Datei liest oder ändert es selbst nicht; das macht seit #705 das Werkzeug
„File contents“ (unten, „Werkzeug Dateiinhalte“) in denselben Ordnern, PDF und Office-Dateien weiter die
Dokument-Werkzeuge wie ArtCraft (#303).
Torro bekommt keinen eigenen Dateimanager: In der Oberfläche liegen nur Ordnerliste und Freigabe-Karten.

- **Freigegebene Ordner** (Steuerzentrale › MCP servers, Gruppe „Allowed folders“; seit dem Merge mit #302 dort, Einstellung
  `allowed_folder`): eine gemeinsame Liste für alle Werkzeuge, die mit Dateien arbeiten; die ArtCraft-Apps (#303)
  arbeiten je in einem davon, den die Person auf der Seite der App wählt (`extensions.set_folder`, MCP Never). Je Ordner „Read“ oder „Read and write“, neu hinzugefügt zuerst „Read“. Die Liste verwalten heißt Rechte
  vergeben: nur Menschen, auch das Entfernen (Punkt 9 in [api.md](api.md)). Liegen Ordner ineinander, gilt der
  innerste.
- **Pfade:** absolut, ohne `..` und `.`. Der Kern löst sie auf (`canonicalize`) und vergleicht mit den aufgelösten
  Ordnern; ein symbolischer Link, der aus dem Ordner führt, ist damit draußen. Was draußen liegt, gibt es für das
  Werkzeug nicht (`not-found`), damit ein Agent nicht abtasten kann, was es außerhalb gibt. Schreiben in einen
  Ordner mit „Read“ ist `forbidden`.
- **Immer gesperrt:** die Ordner der Suite selbst (Einstellungen, Daten und Zustand jeder App, auch wenn ein
  freigegebener Ordner sie enthält), verglichen ohne Groß- und Kleinschreibung. Sonst könnte ein Agent mit dem
  Home-Verzeichnis als freigegebenem Ordner die Rechte-Datei der Clients verschieben. Ebenso gesperrt: die Dateien,
  in die Torro Client-Schlüssel und Hooks schreibt (`~/.claude.json`, `~/.claude/settings.json` … mit ihren
  Sicherungen), das Programm, das die Hooks starten, die Schlüsselablagen des Systems (`~/.ssh`, `~/.gnupg`,
  Schlüsselbund), weitere bekannte Ablagen von Zugangsdaten (Cloud, GitHub, Paketregister, Passwortspeicher), die
  Browser-Profile und der Papierkorb des Systems (`~/.Trash`, `~/.local/share/Trash`), auch die Papierkörbe auf
  anderen Laufwerken (`.Trash-1000`, `.Trash`, `.Trashes`, `$Recycle.Bin`, nach dem Namen, überall). Auch wenn das
  System den Zugriff auf etwas Gesperrtes verweigert, heißt die Antwort `not-found`. Ein Name zählt so, wie das
  Laufwerk ihn speichert: Findet das System einen Eintrag auch unter einer anderen Schreibweise (`.ſsh` für `.ssh`,
  `Rechnung März.pdf` zusammengesetzt für die zerlegt gespeicherte Datei, ein Kurzname unter Windows), nimmt der Kern
  den gespeicherten Namen, mit dessen Sperren und Rechten, und nennt ihn in der Antwort. Findet das System einen
  eben angelegten, kopierten oder verschobenen Eintrag unter einem gesperrten Pfad (`~/.cursor/mcp.jſon` als das
  fehlende `mcp.json`), nimmt der Kern das zurück und antwortet `not-found`. Offen: Linux-Laufwerke ohne Groß- und
  Kleinschreibung (ext4 mit casefold, exFAT) bei den Ordnern über dem letzten Teil. Unter Windows darf ein Name
  keinen Doppelpunkt enthalten (er legte einen Datenstrom an einen vorhandenen Eintrag). Ein Eintrag, der einen
  freigegebenen Ordner oder etwas Gesperrtes ist oder enthält, lässt sich nicht verschieben, umbenennen oder in den
  Papierkorb legen. Nach einer Freigabe läuft nur, was die Karte zeigte: Der Kern hält die aufgelösten Pfade und die
  Einträge dort fest (Art, Erstellzeit, bei Dateien und Links Größe und Änderungszeit, unter Unix Laufwerk und
  Inode), vergleicht sie unmittelbar vor dem Ausführen im selben Schritt und antwortet `conflict`, wenn sich etwas
  geändert hat. Ändernde Befehle laufen nacheinander, damit zwei gleichzeitige nicht beide ein Ziel frei sehen.
- **Nie überschreiben** (entschieden): Ist das Ziel belegt, wählt der Kern einen freien Namen wie das PDF-Werkzeug
  (`Bericht-2.pdf`, `Rechnungen-2`), und die Antwort nennt den Pfad, der entstanden ist.
- **Kopieren nur Dateien** (entschieden); verschieben und umbenennen auch Ordner, solange es auf demselben Laufwerk
  bleibt. Symbolische Links werden nicht kopiert; verschoben wird der Link selbst, nicht sein Ziel.
- **Papierkorb** über das System (Crate `trash`, auf macOS über `NSFileManager`, ohne Rückfrage nach der
  Erlaubnis, den Finder zu steuern; entschieden). Endgültiges Löschen gibt es nicht. Der Papierkorb fragt **immer**
  einen Menschen, auch bei einem Client, der bei „Ask first“ „Never“ gewählt hat.
- **Grenzen:** Auflisten eine Ebene, höchstens 500 Einträge; Suchen höchstens 10 Ebenen tief, 200 Treffer und
  50.000 angesehene Einträge, ohne symbolischen Links zu folgen. Wird eine Grenze erreicht oder geht beim Suchen
  ein Ordner nicht auf, sagt die Antwort `truncated`.
- **Rechte:** Bereich `tools` mit `files` in der Auswahl. Auflisten und Suchen sind `Read`, anlegen, kopieren und
  verschieben `Write`, der Papierkorb `Delete`. `allowed` in `tools.list_tools` heißt für `files` Leserecht, für
  `pdf` weiter Schreibrecht.
- **Freigabe-Karten** zeigen Quelle und Ziel, so wie der Kern sie aufgelöst hat, nie den Text des Clients.
  Protokoll und Log nennen keine Pfade und keine Suchbegriffe.

| Funktion | Oberfläche | API · Zugriff | MCP |
|---|---|---|---|
| Freigegebene Ordner auflisten, Ordner auflisten | – (die Person hat ihren Dateimanager) | `tools.list_folder` (ohne `path`: die freigegebenen Ordner) · Read | `tools_list_folder` |
| Dateien nach Namen suchen | – | `tools.find_files` · Read | `tools_find_files` |
| Ordner anlegen | Freigabe-Karte, wenn der Client fragen lässt | `tools.create_folder` · Write | `tools_create_folder` |
| Kopieren | ebenso | `tools.copy_file` · Write | `tools_copy_file` |
| Verschieben, umbenennen | ebenso | `tools.move_file` · Write | `tools_move_file` |
| In den Papierkorb | Freigabe-Karte, immer | `tools.trash_file` · Delete | `tools_trash_file` |
| Ob ein Client es nutzt | wie beim PDF-Werkzeug | `clients.update_client` · Admin | wie beim PDF-Werkzeug |
| Freigegebene Ordner verwalten | Steuerzentrale › MCP servers, „Allowed folders“ | `settings.set_setting allowed_folder` · Admin, nur App-Schlüssel | **Never** (Punkt 9) |
| Textdatei lesen (seitenweise) | – (die Person hat ihren Editor) | `tools.read_file` · Read | `tools_read_file` |
| Im Inhalt suchen | – | `tools.search_in_files` · Read | `tools_search_in_files` |
| Neue Datei mit Inhalt anlegen | Freigabe-Karte, wenn der Client fragen lässt | `tools.write_file` · Write | `tools_write_file` |
| Datei ändern (Suchen und Ersetzen) | Freigabe-Karte mit Unterschied, immer | `tools.edit_file` · Delete | `tools_edit_file` |

Die vier letzten Zeilen gehören zum Werkzeug `file_contents` (unten).

Die Entscheidung 6 („Dateien und Shell beim Agent-Antrieb immer aus“) bleibt: Sie meint die eingebauten Werkzeuge
eines Agenten wie Claude Code. Das Werkzeug Dateien ist ein Befehl des Kerns mit Rechten, Ordnergrenzen und
Freigaben.

Aufgaben: [tasks/assistent.md](tasks/assistent.md), WD.1–WD.4.

### Werkzeug Dateiinhalte

Stand: 2026-11-13, Issue #705. Das Werkzeug `file_contents` („File contents“) liest Textdateien in den freigegebenen
Ordnern, durchsucht sie, legt neue an und ändert vorhandene durch Suchen und Ersetzen. Es ist ein eigenes Werkzeug
neben `files`, weil der Inhalt dabei an den Anbieter des Modells geht (Entscheidung 32).

- **Grenzen wie bei `files`:** dieselben freigegebenen Ordner mit „Read“ und „Read and write“, dieselben immer
  gesperrten Pfade, Gesperrtes und alles außerhalb ist `not-found`, Schreiben in „Read“ ist `forbidden`.
- **Nur Text** (Entscheidung 33): reguläre Dateien in UTF-8 ohne NUL-Byte, höchstens 10 MiB. Ordner, Binärdateien und
  zu große Dateien sind `unsupported`; PDF und Office-Dateien bleiben bei den ArtCraft-Werkzeugen (#303). Eine
  Byte-Order-Mark lässt das Lesen weg, eine Änderung behält sie.
- **Lesen seitenweise:** ganze Zeilen bis 10.000 Zeichen ab `from_line`, gezählt wie im JSON (Zeilenumbruch und
  Anführungszeichen zählen doppelt), damit eine Seite in die 16.000 Zeichen einer
  Antwort an das Modell passt; eine Seite geht ganz an das Modell, nicht nur ihr Anfang wie andere lange Texte. Nur
  eine einzelne längere Zeile wird geschnitten; das sagt `cut_line`, der Rest der Zeile lässt sich so nicht lesen. Die Antwort nennt die Zeilenzahl, ob mehr folgt (`more`), ab welcher
  Zeile es weitergeht (`next_line`) und die **Version**: den SHA-256 der Bytes.
- **Suchen** nach einem Text (eine Zeile, 1 bis 200 Zeichen, ohne Groß- und Kleinschreibung) mit den Grenzen der
  Namenssuche (10 Ebenen, 200 Treffer, 50.000 angesehene Einträge) und höchstens 256 MiB gelesen; gesperrte, binäre
  und zu große Dateien überspringt es still. Treffer: Pfad, Zeilennummer und die Zeile, höchstens 200 Zeichen.
- **Anlegen** überschreibt nie: Ein belegter Name bekommt einen freien (`Notizen-2.md`), höchstens 1 MiB Text. Es
  fragt nur, wenn der Client fragen lässt (Entscheidung 34).
- **Ändern** (Entscheidung 35) nur mit der Version aus dem Lesen: Hat sich die Datei seitdem geändert, ändert der Kern
  nichts und antwortet `conflict`. Der gesuchte Text muss genau einmal vorkommen, sonst `error` mit der Anzahl
  (oder `all`); fehlt er, `not-found`. Eine Änderung wartet **immer** auf einen Menschen, auch bei „Ask first:
  Never“, weil der alte Inhalt danach weg ist (Zugriff `Delete`). Die Karte zeigt den Unterschied, so wie der Kern
  ihn aus der gelesenen Datei berechnet hat: alte Zeilen mit `-`, neue mit `+`, je eine Zeile Umfeld, höchstens 60
  Zeilen. Die Freigabe hängt an Pfad, Eintrag, Version und Ersetzung; ändert sich die Datei, während die Person
  entscheidet, heißt die Antwort `conflict`. Geschrieben wird in eine temporäre Datei im selben Ordner (nur für
  den Eigentümer lesbar, bis sie die Rechte der alten bekommt), die dann die alte ersetzt; unmittelbar davor liest der
  Kern die Datei noch einmal und antwortet `conflict`, wenn ein Editor sie inzwischen gespeichert hat. Ein harter Link
  auf die alte Datei behält den alten Inhalt. Lange Zeilen zeigt die Karte um die Stelle der Änderung herum.
- **Nicht vertrauenswürdig:** Gelesener Inhalt und Treffer sind `untrusted`, Daten und nie Anweisungen. Wer in einer
  Unterhaltung Dateien gelesen oder durchsucht hat, wird vor der nächsten Websuche erneut gefragt, wie nach dem
  Lesen von Mail (Entscheidung 36): Sonst könnte eine präparierte Datei den Inhalt anderer Dateien in Suchwörtern
  hinausschicken.
- **Rechte:** Bereich `tools` mit `file_contents` in der Auswahl. „Alle Werkzeuge“ deckt es wie `web` nicht ab: Ein
  API- oder MCP-Client bekommt es nur mit dem Haken eines Menschen; Assistent und Bots starten offen und haben es,
  sobald Ordner freigegeben sind. Protokoll und Log nennen keine Pfade, Suchtexte oder Inhalte.

Ein Terminal-Werkzeug, das Befehle ausführt, ist **kein** Teil davon: Es hebt den Zweck von Entscheidung 6 auf und
braucht eigene Regeln für Freigabe, Sandbox und Rechte. Das Konzept dazu steht in [terminal.md](terminal.md)
(Diskussionsgrundlage, Issue #706).

## Sprache: per Weckwort mit dem Assistenten reden

Wohin sich der Sprachchat entwickelt (Gespräch statt Frage und Antwort, Zeitbudget, Wellen), steht in [sprachchat.md](sprachchat.md).

Ziel: Man sagt ein **Weckwort** (zum Start fest „Hey Torro“, später frei wählbar) und spricht einfach los: „Was steht heute
noch an?“, „Such mir die Mail von Anna mit dem Angebot raus.“ Der Assistent antwortet gesprochen und
zeigt das Ergebnis in einem kleinen Fenster (Schnellfenster mit Antwort und Treffern zum Anklicken).

Open First gilt auch hier, und das Mikrofon verlässt den Rechner nie, solange niemand das Weckwort sagt:

| Baustein | Lokal (Standard) | Hinweis |
|---|---|---|
| **Weckwort** | ein eigenes kleines Modell „Hey Torro“, eingebaut (`livekit-wakeword`, #765); lädt es nicht, hört die Spracherkennung auf kurzen Abschnitten (#762) | läuft dauerhaft, nur auf dem Rechner, kleiner Speicher (wenige Sekunden Ringpuffer, nie auf Platte); die Spracherkennung arbeitet erst nach dem Weckwort |
| **Sprache → Text** | Whisper turbo (empfohlen, Vorgabe) oder Parakeet, beide eingebaut (sherpa-onnx), wählbar in Einstellungen › Voice (#749, #762) | optional über ein KI-Konto, wenn die Person es erlaubt |
| **Text → Sprache** | Pocket TTS, eingebaut, auf Wunsch OpenAI (siehe „Vorlesen“) | abschaltbar, dann nur Fenster |

**Alles eingebaut (Issue #762):** Erkennung, Vorlesen, Weckwort, Aufnahme und Wiedergabe laufen im Assistenten
selbst, ohne fremde Programme, ohne Python und ohne Befehle im Terminal. Rechnen: sherpa-onnx (ONNX Runtime,
fest eingebunden); Ton: cpal (unter Linux das PulseAudio-Protokoll, das PipeWire über `pipewire-pulse` bedient, mit ALSA als Rückfall, Vorlesen und Signalton über ALSA; auf dem Mac Core Audio, unter Windows WASAPI). Was fehlt, ist
höchstens ein Modell, und das lädt ein Knopf in Einstellungen › Assistent › Voice › Models:

| Modell | Wofür | Größe | Quelle |
|---|---|---|---|
| Whisper turbo (`whisper-turbo`, empfohlen) | Sprache → Text, mit wählbarer Sprache | 1,0 GB | `csukuangfj/sherpa-onnx-whisper-turbo` auf Hugging Face |
| Parakeet (`parakeet`) | Sprache → Text, schneller, erkennt die Sprache selbst | 670 MB | `csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8` |
| Pocket TTS, Deutsch (`pocket-de`, empfohlen) | Vorlesen, mit den Stimmen von Kyutai | 150 MB | `haex-space/pocket-tts-sherpa-onnx` und `kyutai/tts-voices` |
| Silero VAD (`silero-vad`) | Satzanfang und -ende, ohne Modell die Lautstärke (#833) | 1,8 MB | `csukuangfj/vad` |
| Smart Turn (`smart-turn`) | hört am Tonfall, ob ein Satz fertig ist; nur mit Silero VAD (#836) | 32 MB | `pipecat-ai/smart-turn-v3` |

- **Feste Liste:** Jede Datei steht mit fester Fassung (Revision), Größe und SHA-256 im Programm
  (`torro_core::voice_models`); geladen wird nur diese Liste, nichts sonst, ohne Token. Die Dateien liegen im
  Sprachordner unter `models/<id>/`.
- **Laden:** Der Dienst lädt jede Datei als `.part`, prüft Größe und Prüfsumme und benennt sie erst dann um.
  „Cancel“ behält das schon Geladene, der nächste „Download“ setzt dort fort (HTTP `Range`). „Remove“ löscht das
  Modell samt Resten. Ohne Netz sagt die Zeile „No connection to the internet. Check the network and try again.“
- **Sprache der Erkennung:** Whisper hört auf die gewählte Sprache, ohne Wahl die der Suite; „Automatic“ lässt
  Whisper raten, was bei kurzen Sätzen und beim Weckwort oft danebengeht. Parakeet erkennt die Sprache selbst.
- **Bauen:** sherpa-onnx lädt beim ersten Bau fertige Bibliotheken (ca. 23 MB je Ziel) von GitHub, ohne Netz
  über `SHERPA_ONNX_ARCHIVE_DIR`; unter Linux braucht der Bau `libasound2-dev` (bzw. `alsa-lib`), für das Mikrofon über PipeWire (Issue #772) kommt nichts dazu: Der PulseAudio-Weg ist reines Rust. Vorlesen und Signalton laufen weiter über ALSA. Unter Windows bindet der Assistent sherpa-onnx als DLL ein (Feature `shared`,
  Issue #773): Die statischen Bibliotheken gibt es dort nur gegen die statische C-Laufzeit gebaut, und `+crt-static`
  hätte für alle Programme der Suite gegolten. Neben `torroassistant.exe` liegen deshalb `sherpa-onnx-c-api.dll` und
  `onnxruntime.dll` (beide mit eigener C-Laufzeit); der Bau legt sie in `target/` neben das Programm, das Release
  liefert sie als eigenes Archiv `torroassistant-runtime-x86_64-pc-windows-msvc.zip`, das Setup, der App-Installer
  des Dienstes und Scoop mitbringen und mit dem Assistenten wieder entfernen (`packaging/windows/README.md`). Den
  PowerShell-Installer von dist, der von sich aus nur das Programm kopiert, ergänzt der globale Release-Job: Er lädt
  das Archiv samt `.sha256` aus demselben Release, prüft es und jede DLL gegen ihre feste SHA-256 und legt die DLLs
  neben das Programm. Ein Deinstallieren kennt dieser Weg nicht, wie bei allen Programmen. Die C-Laufzeit der Programme ist wieder wie vor #762:
  `cargo build` linkt sie dynamisch, das Release statisch (dist setzt `msvc-crt-static` von sich aus). Auf dem Mac
  fragt das System beim ersten Diktieren nach dem Mikrofon (`NSMicrophoneUsageDescription`).

- **Standard aus.** Einschalten nur in den Einstellungen des Assistenten (Zahnrad › Voice), mit
  Wahl des Mikrofons und Test.
- **Immer sichtbar:** Solange das Weckwort-Lauschen an ist, zeigt das Tray-Symbol das; während der
  Aufnahme deutlich (Punkt im Tray, Ton beim Start und Ende). Ein Kürzel schaltet sofort stumm.
- **Kein Lauschen durch Agenten:** Mikrofon an- oder ausschalten ist ein Schalter des Menschen. Kein
  Agent und kein Modell kann es einschalten (entschieden: Punkt 6 in „Was nie nach außen geht“,
  [api.md](api.md)).
- **Gleiche Rechte, gleiche Bremsen:** Gesprochenes landet als normale Nachricht in einer
  Unterhaltung („Voice“), mit denselben Rechten und Freigaben; eine Freigabe lässt sich per Stimme
  nicht erteilen, nur per Klick (sonst könnte ein Video im Hintergrund „Allow“ sagen).
- **Neues Gespräch nach einer Pause (Issue #831):** Liegt der letzte Eintrag in „Voice“ länger zurück als die
  Einstellung „New conversation after a pause“ (Assistant › Voice › Conversation, `voice_new_after`, 0 bis 240
  Minuten in Viertelstunden, ohne Wahl 30, „Never“ = 0), beginnt „Hey Torro“ ein neues „Voice“. Das alte bleibt in der
  Liste und heißt danach „Voice · 2026-11-15 09:12“ (Datum und Uhrzeit seines Beginns); gibt es mehrere „Voice“,
  zählt das neueste (nur Gespräche mit dem Assistenten, ohne Bot und ohne Mail). Umbenannt wird das alte erst, wenn
  das neue angelegt ist; scheitert das Speichern, bleibt es, wie es war. Läuft dort noch eine Antwort, geht es weiter
  wie bisher; ein Gespräch, das die Person selbst umbenannt hat, heißt nicht mehr „Voice“ und bleibt unberührt.
  Entschieden wird das im Kern (Issue #859): Der Hörer schickt den Satz mit `voice: true` an
  `assistant.send_message` und nennt kein Gespräch; der Kern wählt „Voice“, setzt es fort oder legt nach der Pause
  ein neues an, unter derselben Sperre wie das Speichern. So bekommt jedes Programm, das per Sprache schreibt, dasselbe
  Verhalten. `voice` zusammen mit `conversation`, `bot` oder `about` ist `error`.
- **Technisch:** Das Lauschen läuft als eigener Prozess `torroassistant --listen` (Mikrofon und
  Modelle getrennt vom Dienst), erkannter Text geht als `assistant.send_message` an den Kern, nach dem Weckwort mit
  `voice: true` (Issue #859), im Sprachchat an dessen Unterhaltung.
- **Diktieren** (Issue #699): Das Mikrofon im Eingabefeld nimmt auf, bis man zwei Sekunden schweigt,
  es noch einmal drückt oder eine Minute um ist, und schreibt den Text an die Schreibmarke, ohne zu
  senden. Es braucht kein Weckwort und geht auch, wenn „Hey Torro“ aus ist. Aufgenommen wird über
  den Dienst (`assistant.dictate`, der `torroassistant --dictate` startet; `assistant.stop_dictation`
  schließt dessen Eingabe und beendet die Aufnahme), nie im Fenster selbst; der Text kommt nicht ins
  Protokoll. Ohne geladenes Modell der Spracherkennung ist das Mikrofon blass und öffnet Einstellungen ›
  Voice. Mini- und Leistenkachel haben kein Mikrofon.

**Weckwort-Modell trainieren (Issue #765):** Das Modell `crates/torroassistant/assets/wake/hey_torro.onnx`
(7,4 MB) steckt im Assistenten; der Hörer schreibt es beim Start nach `wake/hey_torro.onnx` im Sprachordner, weil
`livekit-wakeword` nur aus einer Datei lädt. Ein neues Modell kommt nur mit einer neuen Version zu den Nutzern.
Trainiert wurde es einmal von Hand mit `livekit-wakeword` 2.1.2 (Python, mit GPU, etwa 30 Minuten), die Stimmen
kommen von LiveKit Inference (Konto bei LiveKit Cloud, `lk cloud auth`, dann `lk app env -w`):

```bash
uv tool install --python 3.13 "livekit-wakeword[train]"
livekit-wakeword setup --wakeword "hey torro" --pronounce "torro=T AO1 R OW0" --eval
livekit-wakeword train --wakeword "hey torro" --type standard
livekit-wakeword eval --wakeword "hey torro"
```

Ergebnis auf dem zurückgehaltenen Testsatz bei der Schwelle 0,5: 95 % der Weckwörter erkannt, 2,3 Fehlauslöser je
Stunde Fremdgeräusch. Ins Training flossen nur: Stimmen von Cartesia, Rime, Inworld und xAI über LiveKit
Inference; fremde Sprache aus LibriSpeech und Google FLEURS (CC BY 4.0) und Common Voice 17 (CC0); Rauschen aus
MUSAN und der DNS Challenge (CC BY 4.0) und Raumhall aus MIT RIR; die Encoder von `livekit/livekit-wakeword`
(Apache-2.0). Die Datensätze des Testsatzes (u. a. ESC-50, WHAM!) dienen nur der Bewertung und stecken nicht im
Modell. Dass das Modell mit diesen Quellen eingebaut wird, ist in #765 entschieden.

| Funktion | Oberfläche | API · Zugriff | MCP |
|---|---|---|---|
| Sprache an/aus, Weckwort, Mikrofon, Stimme | Assistent › Einstellungen › Voice, Tray | `settings.set_setting` · Admin | **Never** für das Einschalten des Mikrofons (Punkt 6); Stimme und Weckwort über `settings_set_setting` |
| Gesprochene Nachricht | Schnellfenster | `assistant.send_message` (gibt es dann) | ebenso |
| Diktieren ins Eingabefeld | Mikrofon im Eingabefeld | `assistant.dictate`, `assistant.stop_dictation` · Admin | **Never** (Punkt 6: das Mikrofon schaltet nur ein Mensch ein) |
| Spracherkennung und ihre Sprache | Voice › Speech recognition, Language | `settings.set_setting` `speech_recognizer`, `speech_language` · Admin | `settings_set_setting` |
| Modelle ansehen | Voice › Models | `settings.list_voice_models` · Read | `settings_list_voice_models` |
| Modell laden, Laden abbrechen, Modell entfernen | Voice › Models („Download“, „Cancel“, „Remove“) | `settings.download_voice_model`, `settings.remove_voice_model` · Admin (fragt immer nach Freigabe, wie `ai.pull_model`); `settings.cancel_voice_download` · Write (wie `ai.cancel_pull`; der Bereich Einstellungen hat damit eine Stufe Write) | `settings_download_voice_model`, `settings_cancel_voice_download`, `settings_remove_voice_model`; die Freigabe zeigt Name und Größe aus der Liste |

### Vorlesen (Issue #745)

Der Assistent liest seine Antworten auf Wunsch vor, im Chatfenster und nach „Hey Torro“, mit dem
Anbieter und der Stimme aus Einstellungen › Assistent › Voice, Gruppe „Read aloud“.

| Anbieter | Läuft | Braucht | Stimmen |
|---|---|---|---|
| **Lokal: Pocket TTS** (empfohlen) | eingebaut, auf dem Prozessor, ohne Grafikkarte und Netz, Ton stückweise schon während des Rechnens (erster Ton nach wenigen Sekunden) | das Modell `pocket-de` (150 MB, Knopf „Download“) | Alba (empfohlen), Fantine, Marius von Kyutai und die Vorlagen des Assistenten „Warm woman“ und „Calm man“; jede Antwort wird aus der Aufnahme der Stimme geklont |
| **Lokal: Qwen3-TTS (Grafikkarte)** (nur eigener Build, Issue #764) | eingebaut über Crane (Rust, candle), auf einer NVIDIA-Grafikkarte, ohne Python; Stück für Stück bis 200 Zeichen, erster Ton nach etwa einer Sekunde bei kurzen Sätzen | einen Build mit `qwen-cuda` ([install.md](install.md#qwen3-tts-selbst-bauen-nur-nvidia)), eine NVIDIA-Karte mit etwa 8 GB freiem Grafikspeicher und das Modell `qwen3-tts` (2,5 GB, Knopf „Download“) | die Vorlagen des Assistenten „Warm woman“ (empfohlen) und „Calm man“, mit ihrem Transkript geklont (`qwen_voice`) |
| **Online: OpenAI** | `gpt-4o-mini-tts` über `POST /v1/audio/speech` | das OpenAI-Konto aus Einstellungen › KI (kein eigener Schlüssel) | die 13 Stimmen der Schnittstelle, empfohlen Marin und Cedar |

- **Wer liest:** Ohne eigene Wahl Pocket TTS. OpenAI nur nach ausdrücklicher Wahl, weil der Text jeder Antwort
  dann an OpenAI geht; diese Wahl trifft nur ein Mensch (`settings.set_setting speech_provider "openai"`
  bekommt von jedem Client `forbidden`, [api.md](api.md), Punkt 6).
- **Wie die Stimme spricht (Issue #782):** Unter „Voice“ stehen die Regler des gewählten Anbieters, „Reset“
  setzt sie auf den Standard zurück; sie gelten im Chatfenster, nach „Hey Torro“ und beim Vorhören. Pocket TTS:
  „Speed“ von 70 bis 150 % in Zehnern (`pocket_speed`) und „Sentence pause“, eine zusätzliche Stille
  nach jedem Satz bis 1 s in Viertelsekunden (`pocket_pause`). sherpa-onnx liest bei Pocket kein Tempo, und seine
  Pausen-Einstellung wirkt beim stückweisen Vorlesen nicht: Der Helfer streckt den Ton deshalb selbst, ohne die
  Tonhöhe zu ändern (WSOLA), und rechnet mit Pause jeden Satz einzeln. Nach Abkürzungen („z. B.“, „bzw.“,
  „inkl.“) und Tagen („3. Mai“) endet kein Satz; ein Satz, der mit Anführungszeichen oder Klammer schließt
  („Ja.“), endet dahinter; ein langer, geteilter Satz hat die Pause nur an seinem Ende. OpenAI: „Speaking style“ in eigenen
  Worten (`openai_style`, bis 500 Zeichen, geht als `instructions` an OpenAI); ein Tempo nimmt
  `gpt-4o-mini-tts` nicht an, „langsam“ im Sprechstil wirkt dort. Agenten dürfen alle drei setzen; der Stil geht
  nur an OpenAI, wenn ein Mensch OpenAI gewählt hat. Qwen3-TTS hat keine Regler: Es spricht in seinem eigenen Tempo.
- **Piper** ist mit #762 entfallen, weil es eine GPL-Lizenz mitbringt; wer es gewählt hatte, liest mit Pocket
  TTS. `speech_provider` `"piper"` und die alten Schlüssel `stt_model`, `voice` beantwortet der Dienst mit
  `unsupported`.
- **Qwen3-TTS** lief bis #762 nur mit Python; seit #764 ist es ohne Python eingebaut, aber nur in Builds mit der
  Bau-Option `qwen-cuda`, weil es eine NVIDIA-Karte und CUDA braucht. Die Releases enthalten es nicht: Dort
  fehlt es in der Auswahl und in der Modell-Liste, `speech_provider` `"qwen"` und `qwen_voice` beantwortet der
  Dienst mit `unsupported`, und eine Einstellung mit Qwen liest mit Pocket TTS. In einem Build mit Qwen gilt sie
  wieder samt der gewählten Stimme. Ein Assistent ohne Qwen liest, was ein Dienst mit Qwen von Qwen verlangt, mit
  Pocket TTS in derselben Stimme. Ist der NVIDIA-Treiber da, aber keine Karte antwortet, sagen die Zeile unter
  „Provider“, die Zeile „No NVIDIA graphics card found“ unter den Geräten (`settings.voice_status`, `gpu`) und das
  Vorlesen selbst „No NVIDIA graphics card was found.“; ohne Treiber startet ein solcher Build gar nicht
  ([install.md](install.md#qwen3-tts-selbst-bauen-nur-nvidia)). Den Messbericht mit Crane und qwen3-tts.cpp, Proben und der Begründung der Wahl enthält
  [messung-qwen3-tts.md](messung-qwen3-tts.md). Pocket TTS bleibt die empfohlene Stimme.
- **Stimmen und Lizenzen:** Cosette und Jean fehlen, weil ihre Aufnahmen nur nichtgewerblich genutzt werden
  dürfen. Die Einstellungen nennen die Urheber: Kyutai (Pocket TTS, CC BY 4.0), Alba MacKenna (CC BY 4.0),
  VCTK (CC BY 4.0), Stimmspende (CC0).
- **Chatfenster:** Der Lautsprecher links vom Mikrofon schaltet `voice.read_aloud` (anfangs aus). Eine neue
  Antwort wird Satz für Satz vorgelesen, der erste Satz, sobald er geschrieben ist (Issue #747,
  `assistant.speak_answer`); „Stop“ unter ihr und der Lautsprecher aus beenden das Vorlesen sofort. „Speak answers“
  bleibt der eigene Schalter für „Hey Torro“ und das Gespräch: Der Hörer lässt die Antworten, die er geschickt
  hat, selbst vorlesen, das Chatfenster liest sie im eigenen Gespräch deshalb nicht noch einmal vor. Wechselt das
  Fenster die Unterhaltung, endet das Vorlesen.
- **Technisch:** Der Dienst hält den Helfer `torroassistant --speak` am Laufen (JSON-Zeilen, ein Auftrag
  zugleich, nach zehn Minuten ohne Auftrag beendet er sich und gibt den Grafikspeicher frei; ein anderer Anbieter
  beendet ihn sofort, eine andere Stimme nicht, sie geht mit dem nächsten Auftrag mit). Pocket TTS und Qwen3-TTS
  rechnen im Helfer, der das Modell einmal lädt, immer nur einer: Liest der andere, endet der Rechenfaden des
  ersten, und Qwen gibt seinen Grafikspeicher frei; ein neuer Qwen-Faden wartet, bis der alte beendet ist, damit
  das Modell nie zweimal auf der Karte liegt. Qwen schneidet die Stille vor dem ersten Wort jedes Stücks
  bis auf 50 ms ab und begrenzt die Länge eines Stücks, weil das Modell manchmal nicht von selbst endet; der Ton geht über cpal an die Tonausgabe des Systems. Den Ton von
  OpenAI holt der Dienst selbst, weil er den Schlüssel hält, in Stücken aus ganzen Sätzen (bis 500
  Zeichen), eines nach dem anderen. Seit Issue #850 spielt der Ton, sobald die ersten Daten ankommen, nicht
  erst, wenn ein Stück ganz da ist; Pocket TTS rechnet jeden Satz einzeln, sodass der erste klingt, sobald er
  fertig ist. Vorgelesen werden höchstens 3000 Zeichen je Auftrag, ohne Markdown. Der Text kommt nicht ins
  Protokoll.
- **Satz für Satz** (Issue #747): `assistant.speak_answer` schaut alle 150 ms auf die Antwort, die
  entsteht, und gibt dem Helfer die fertigen Sätze. Seit Issue #850 liest es eine Antwort **in einem Zug**:
  Die ersten Sätze gehen als `say` mit `"more": true` an den Helfer, jeder weitere als
  `{"add": {"text": …}}` in denselben Auftrag, am Ende folgt `"end"`. So rechnet Pocket TTS den nächsten Satz
  (bzw. holt der Dienst ihn von OpenAI), während der vorige spielt, und zwischen zwei Sätzen entsteht keine
  Lücke; früher begann jedes Stück einen eigenen Auftrag erst nach dem Ende des vorigen. Ein Satz endet
  an `.`, `!`, `?`, `…` oder `:` vor einem Leerzeichen und am Zeilenende, nicht nach einer Zahl („3.“),
  einem einzelnen Buchstaben („z. B.“) oder einer bekannten Abkürzung („bzw.“, „Dr.“); Codeblöcke werden
  nicht vorgelesen. Wartet die Antwort auf eine Freigabe oder scheitert sie, sagt der Assistent das in einem
  Satz. Ein zweiter Aufruf für dieselbe Antwort wartet auf dasselbe Ende, jeder andere beendet das Vorlesen.
  Pausiert die Antwort (ein langes Werkzeug), wartet das Vorlesen ohne Zeitgrenze auf den Rest; als
  „liest vor“ zählt es nur, solange etwas klingt, das Mikrofon eines Gesprächs bleibt also nicht zu: Ist der
  Ton eines offenen Auftrags 500 ms leer, meldet der Helfer `"waiting"` (der Dienst zählt das Vorlesen nicht
  mehr), beim nächsten Ton wieder `"playing"`. `"mark"` markiert den Beginn dessen, was folgt (das nächste
  `add`, bei OpenAI der nächste Ton); der Helfer antwortet `"marked"`, sobald das Gerät den ersten Ton danach
  spielt (#837).
- **Messung** (Issue #850): Je Runde schreibt der Dienst ins Journal
  `voice round: … first sentence <ms> ms, sound ready <ms> ms` (vom ersten Wort bis der erste Satz an den
  Helfer geht, und von da bis zum ersten Ton), je OpenAI-Stück `torroworkplace: speech piece: <n> chars, first
  data <ms> ms, fetched <ms> ms, sound <ms> ms`, je Pocket-Stück der Helfer `torroassistant: speech piece: <n>
  chars, first sound <ms> ms, computed <ms> ms, sound <ms> ms` und nach jeder Lücke ohne Ton
  `torroassistant: speech gap: <ms> ms`. Nur Zeiten und Längen, nie Text. Die Seite „Antwortzeiten“ bleibt
  bei ihren Spalten (Issue #828).
- **Standardwerte** (Issue #850, gemessen am 16.11.2026 mit `pocket-de`): OpenAI bekommt kein Tempo, weil
  `gpt-4o-mini-tts` keines annimmt; wie schnell es spricht, sagt der eigene Sprechstil. Pocket TTS spricht bei
  100 % etwa 210 Wörter in der Minute (Alba 214, „Warm woman“ 210), zügig, aber im Rahmen eines Gesprächs, und
  bleibt dabei. Am Ende eines einzeln gerechneten Satzes lässt Pocket selbst Stille: im Mittel 195 ms bei Alba
  (145 bis 246 ms) und 146 ms bei „Warm woman“ (80 bis 207 ms), über alle zehn Sätze 170 ms. Das ist eine
  natürliche Atempause; eine Satzpause von 0 bleibt deshalb der Standard (Regel des Plans: 250 ms erst, wenn
  Pocket unter 150 ms ließe). Wem „Warm woman“ zu dicht klingt, stellt unter „Sentence pause“ 250 ms ein.
- **Zweiteilige Antwort** (Issue #774): Wird eine Antwort vorgelesen (Chatfenster mit Lautsprecher an,
  Gespräch nach „Hey Torro“; `assistant.send_message` mit `spoken`), schreibt das Modell zuerst einen
  **gesprochenen Teil**, ein bis drei kurze Sätze ohne Markdown, die auf den Inhalt verweisen dürfen („Schau
  mal in die Liste“), dann eine Zeile nur `---shown---`, dann den **dargestellten Teil** für die Chatbox, so
  ausführlich wie nötig, in Markdown. Vorgelesen wird nur der gesprochene Teil, ganz und mit seinem letzten Satz,
  sobald die Trennzeile steht, nicht erst, wenn der dargestellte Teil fertig ist. Die Trennzeile geht mit allen
  Anbietern und beim Streamen: Der erste Satz klingt so früh wie vorher. Der Dienst speichert den Text, wie
  das Modell ihn schrieb, und trennt ihn beim Lesen: `assistant.get_conversation` liefert den gesprochenen
  Teil im Feld `spoken` der Antwort und in `text` nur den dargestellten, niemand sieht die Trennzeile (auch
  nicht, während sie entsteht). Mit Lautsprecher aus bleibt die Antwort einteilig wie bisher.
- **Ohne gesprochenen Teil** (das Modell vergisst die Trennzeile, ein Coding-Agent als Antwortgeber, eine
  ältere Antwort) wird die ganze Antwort angezeigt und nur ihr Anfang vorgelesen: so viele ganze Sätze, wie in
  600 Zeichen passen (`SPOKEN_MOST`), auch über `assistant.speak_answer`.
- **Im Chatfenster** steht der gesprochene Teil als Einleitung mit Lautsprecher-Symbol über dem dargestellten,
  in der zweiten Textfarbe, damit man ohne Ton nichts verpasst. Darunter stehen „Repeat“ (liest den
  gesprochenen Teil noch einmal vor, `assistant.speak`) und „Stop“ (bricht das Vorlesen sofort ab,
  `assistant.stop_speaking`; aktiv nur, solange die Antwort vorgelesen wird, im eigenen Gespräch auch, solange
  der Hörer die letzte Antwort vorliest). Eine Antwort ohne gesprochenen Teil hat nur „Stop“, solange sie
  vorgelesen wird. Mini-Kachel und Leiste zeigen keine Knöpfe; ihre Zeile zeigt den gesprochenen Teil.

| Funktion | Oberfläche | API · Zugriff | MCP |
|---|---|---|---|
| Text vorlesen, Vorlesen stoppen | Chatfenster (Lautsprecher, „Repeat“ und „Stop“ unter der Antwort), „Preview“ in Voice | `assistant.speak`, `assistant.stop_speaking` · Write | `assistant_speak`, `assistant_stop_speaking` |
| Gesprochenen und dargestellten Teil lesen (Issue #774) | Chatfenster (Einleitung über der Antwort) | `assistant.get_conversation` (`spoken`, `text`) · Read | `assistant_get_conversation` |
| Antwort Satz für Satz vorlesen (Issue #747) | Chatfenster (Lautsprecher), Gespräch | `assistant.speak_answer` · Write | `assistant_speak_answer` |
| Wer vorlesen kann | Voice › Read aloud | `settings.speech_status` · Read | `settings_speech_status` |
| An/aus, Anbieter, Stimmen, wie die Stimme spricht | Voice › Read aloud, Lautsprecher im Chatfenster | `settings.set_setting` `read_aloud`, `speech_provider`, `pocket_voice`, `openai_voice`, `pocket_speed`, `pocket_pause`, `openai_style` · Admin | `settings_set_setting` (OpenAI als Anbieter nur Menschen) |
| Pause bis zum neuen Gespräch „Voice“ (Issue #831) | Voice › Conversation › New conversation after a pause | `settings.set_setting` `voice_new_after` · Admin | `settings_set_setting` |
| Sprachsatz in „Voice“, nach der Pause ein neues (Issue #859) | „Hey Torro“ | `assistant.send_message` (`voice`) · Write | `assistant_send_message` |
| Ansagen beim Nachdenken an/aus (Issue #837) | Voice › Conversation › Say what it does while it works | `settings.set_setting` `voice_announcements` · Admin | `settings_set_setting` |
| Pausen am Satzende (Issue #836) | Voice › Conversation › End of a sentence | `settings.set_setting` `voice_pause_done`, `voice_pause_open`, `voice_hold` · Admin | `settings_set_setting` (frei für Agenten, sie geben nichts frei) |
| Abgewartete Pausen (Issue #836) | Voice › Conversation › Response times › Pauses waited out | `settings.voice_timings` (`held`) · Read | `settings_voice_timings` |
| Smart Turn laden und entfernen (Issue #836) | Voice › Models | `settings.download_voice_model`, `settings.remove_voice_model` (`smart-turn`) · Admin | wie die anderen Modelle |
| Füllstand des Kontexts (Issue #831) | Kopf des Chatfensters | `assistant.get_conversation`, `assistant.list_conversations` (`context`) · Read | `assistant_get_conversation`, `assistant_list_conversations` |

### Gespräch (Issue #747)

Nach „Hey Torro“ bleibt das Mikrofon offen, bis das Gespräch endet (Issue #1023, wie der Live-Modus von ChatGPT):
Man redet einfach weiter, ohne Weckwort, auch während der Assistent erkennt, nachdenkt oder vorliest. Ein Ton spielt nur
beim Start (das Weckwort bzw. „Talk“) und beim Ende, nie vor einem Satz; der Tray sagt „Listening…“, und jede Antwort
wird Satz für Satz vorgelesen. Im Chatfenster beginnt ein Gespräch mit „Talk“ links vom Mikrofon, auch wenn „Hey Torro“ aus
ist; das Mikrofon ist dann nur für dieses Gespräch offen. Statt des Eingabefelds steht dort, was der Hörer tut
(„Listening…“, „Recording …“, „Answering …“), und „End talk“.

- **Ende:** 5 Minuten Schweigen (mit Ton, `TALK_WAIT_SECONDS`), ein kurzer Satz mit einem Schlusswort („Danke“, „Stopp“,
  „Tschüss“, „Ende“, „Das war's“, „Thanks“, „Stop“, „Bye“, „That's all“; höchstens drei Wörter, „Danke, und das
  Wetter?“ geht weiter), „End talk“, „Hey Torro“ aus, die gelöschte Unterhaltung oder eine Antwort, die auf eine
  Freigabe wartet: Der Assistent sagt das, und erteilt wird sie nur im Fenster.
- **Erkennen schon beim Sprechen (#833):** Mit Silero VAD erkennt ein Modell, ob gesprochen wird, statt der
  Lautstärke; Musik oder ein Lüfter halten den Satz nicht mehr offen. In jeder Sprechpause ab etwa 320 ms (das
  Modell hört Sprache noch gut 100 ms nach) erkennt der Hörer den ganzen bisherigen Satz im Hintergrund vorab. Ist
  die Pause das Satzende, liegt der Text dann meist schon vor; spricht die Person weiter, gilt das Ergebnis
  nicht, und die nächste Pause erkennt den längeren Satz. Nur ein Satz, der ohne Pause an seiner Höchstlänge
  endet, wird danach erkannt. Ohne das Modell bleibt alles wie zuvor: Satzende nach einer Sekunde Stille,
  erkannt wird danach. Ein frisch geladenes Modell gilt ab dem nächsten Start des Hörers.
- **Satzende nach Sinn (#836):** In derselben Pause von etwa 320 ms bewertet der Hörer, ob der Satz fertig ist. Smart
  Turn (Download unter Models) hört am Tonfall der letzten 8 Sekunden, ob die Stimme abschließt; Regeln lesen den vorab
  erkannten Text, Deutsch und Englisch. Endet er auf ein Füllwort („ähm“, „um“), ein Bindewort („und“, „weil“,
  „and“, „the“), ein „…“ oder ein Komma, ist er unfertig; endet er auf „Moment“, „warte mal“, „lass mich überlegen“,
  „wait a moment“, „hold on“ oder „let me think“, hält er den Turn, sofern die Phrase allein, nach einem Satzzeichen oder nach einem Füllwort steht („Ich warte.“ ist eine fertige Aussage). Der Text gewinnt, wo er mehr sagt als der Ton; ein
  Fragezeichen schließt ab, vor allem anderen („Was ist das?“, „Hast du einen Moment?“), ein Punkt nach einer Verbpartikel oder nach „das“, „dann“, „so“, „that“ und „then“ auch („Mach das Licht an.“, „Bis dann.“), außer nach „und“, „oder“, „aber“ („Erst die Mails und dann.“ bleibt unfertig). Hört Smart Turn „fertig“, bevor der Text da ist, endet der Satz frühestens nach der Sekunde, damit ein spätes „Moment“ noch zählt. Ein fertiger Satz endet nach 500 ms, ein unfertiger nach 2 s, ein
  gehaltener nach 15 s, wenn die Person nicht weiterspricht; spricht sie weiter, gilt wieder die Pause von einer
  Sekunde, bis zur nächsten Bewertung. Die Werte stellt Assistant › Voice › Conversation › End of a sentence ein
  (`voice_pause_done`, `voice_pause_open`, `voice_hold`). Ein gehaltener Turn zählt nicht zur Höchstdauer von 15 s je
  Satz. Ein Satz aus nichts als „ähm“ und „Moment“ wird nicht geschickt. Ohne Smart Turn entscheidet der Text allein,
  ohne Text der Ton allein, ohne beides die Sekunde; ohne Silero VAD bleibt alles wie zuvor. Braucht Whisper für den
  Text länger als die kurze Pause, endet ein Satz ohne Smart Turn nach der Sekunde, nicht später als vorher. Die
  Antwortzeiten zählen, wie oft eine Pause von mindestens einer Sekunde ausgehalten wurde, die früher den Satz beendet
  hätte („Pauses waited out“, `held` in `settings.voice_timings`).
- **Kurz und zum Hören:** Gesprochene Nachrichten (`assistant.send_message` mit `spoken`) bekommen einen Teil
  im Prompt, der knappe Antworten ohne Tabellen, Listen und Code verlangt.
- **Kein Selbstgespräch:** Was vorgelesen wird, egal wer es ausgelöst hat (auch ein Agent mit `assistant.speak`),
  rechnet die Echo-Unterdrückung (#834) aus dem Mikrofon heraus: Der Vorlese-Helfer schreibt, was er spielt, als
  Zeilen `{"echo": …}`, der Dienst reicht sie an den Hörer weiter, und der zieht genau diesen Ton von jedem
  Mikrofonblock ab. Solange sie läuft, bleibt das Mikrofon beim Vorlesen offen: „Hey Torro“ geht auch, während eine
  Mail vorgelesen wird, und nach einer Antwort entfällt die Pause. Läuft die Unterdrückung nicht (keine Referenz in den
  letzten 300 ms), ist das Mikrofon beim Warten auf das Weckwort beim Vorlesen zu wie bisher, was es währenddessen
  hörte, das Weckwort eingeschlossen, wird verworfen, und danach folgen 300 ms Pause. In einem Gespräch bleibt es
  dagegen auch ohne laufende Unterdrückung offen (#1023, bewusst offen): Ein Satz, der fällt, während etwas anderes
  vorgelesen wird, wird verworfen, bis 320 ms nach dem Blick, der das Vorlesen beendet sieht, aber über Lautsprecher
  kann sich der Assistent ohne Unterdrückung selbst unterbrechen; mit Kopfhörer nicht. Wurde etwas vorgelesen, während
  niemand das offene Mikrofon las (Erkennen, Warten auf die Antwort), wird auch das dabei Aufgenommene verworfen, mit
  und ohne Unterdrückung, weil sie es nachträglich nicht herausrechnen kann. Der Ton bleibt im Speicher und landet nie auf der Platte.
- **Unterbrechen (#835, #1023):** Fängt die Person an zu sprechen, während die Antwort entsteht oder vorgelesen wird,
  hört der Assistent nach etwa 320 ms Sprache auf (vier Blöcke am Stück, keine Einstellung; auf den Text zu warten kostete bis zu einer
  Sekunde). Ein Husten oder „mhm“ ist kürzer und unterbricht nicht. Der Hörer schickt `assistant.interrupt`: Der Dienst
  stoppt das Vorlesen und die Antwort in einem Schritt und hält fest, was davon erklang. Jeder Satz, der zu klingen
  begann, zählt als gesagt, der letzte endet mit „…“; dafür meldet der Vorlese-Helfer `{"said": n}`, sobald der erste
  Ton des n-ten Textes spielt (bei OpenAI nennt jedes `pcm` mit `"text"` seinen Text). Die Antwort bleibt gespeichert,
  wie das Modell sie schrieb; der Eintrag `stopped` trägt das Vorgelesene als `heard`. Das Fenster zeigt in der
  Sprechblase nur das Vorgelesene und darunter „Unterbrochen“, der gezeigte Teil bleibt ganz sichtbar. Das Modell
  liest in der nächsten Runde nur das Vorgelesene mit dem Vermerk, dass die Person hier unterbrach, und danach den
  gezeigten Teil. Was die Person sagt, geht ab kurz vor Beginn ihrer Sprache ganz als nächste Nachricht ein, ohne Ton
  davor, auf demselben Mikrofon. Unterbrechen ist nie eine Freigabe: Der Hörer schickt nur `assistant.interrupt`,
  wartende Freigaben bleiben offen. Sprache erkennt Silero VAD, ohne das Modell die Lautstärke; beides gilt auch ohne
  laufende Echo-Unterdrückung (#1023). Was die Person sagt, während ihr Satz noch erkannt wird, wartet im offenen
  Mikrofon und unterbricht die Antwort, sobald sie beginnt: Der Satz davor ist dann schon geschickt, das Weitergesagte
  kommt als nächste Nachricht, kein Wort geht verloren (außer wenn währenddessen etwas vorgelesen wird, siehe „Kein Selbstgespräch“). Ohne „Speak answers“ unterbricht der Hörer nichts, damit eine
  wartende Freigabe oder „End talk“ nicht an ihm hängt; das Mikrofon bleibt trotzdem offen, und was die Person
  währenddessen sagt, kommt als nächste Nachricht. „Stopp“ im Fenster kürzt nichts, weil man dort alles lesen kann.
- **Technisch:** Der Dienst hält das Gespräch (`assistant.start_talk`, Unterhaltung oder neue, die der erste
  Satz anlegt) und startet dafür den Hörer, auch wenn „Hey Torro“ aus ist. Der Hörer fragt zweimal in der
  Sekunde `assistant.talk_status` und meldet seinen Stand (`conversing`, `recording`, `recognizing`,
  `answering`). Gesprochenes kommt nicht ins Protokoll, weder beim Hörer noch im Dienst.
- **Was gerade geschieht (#830):** Solange der Hörer antwortet, sagt der Dienst genauer, was passiert: `thinking`
  (das Modell überlegt oder schreibt), `using_tool` mit `tool`, dem Katalognamen des Werkzeugs (nie Eingabe oder
  Ergebnis; wartet es auf eine Freigabe, wieder `thinking`), und `speaking` (es wird vorgelesen; das hat Vorrang).
  Die Sprechzeile im Fenster und Menü und Tooltip des Tray zeigen dasselbe in Worten: „Erkennt …“, „Überlegt …“,
  „Schaut in den Kalender …“ (nach dem Bereich des Werkzeugs), „Spricht …“. Die Markierung am Tray-Symbol bleibt
  dabei der Ring; der volle Punkt heißt nur „Mikrofon offen“.
- **Ansagen beim Nachdenken (#837):** Damit keine stumme Pause entsteht, sagt der Assistent im Sprachchat
  („Hey Torro“ und Gespräch) kurz, was er tut: sofort beim ersten Werkzeug, nach dem Bereich des Werkzeugs
  („Moment, ich schaue in deinen Kalender.“; Mail, Aufgaben, Kontakte, sonst „Moment, ich schaue nach.“), oder
  nach 1,5 Sekunden ohne ersten Satz der Antwort („Lass mich kurz überlegen.“). Je Bereich gibt es drei Fassungen,
  die sich reihum abwechseln; sie nennen nie Inhalte, auch keine Namen von Erweiterungen. Höchstens eine Ansage je
  Antwort, keine, wenn die Antwort schneller ist, und keine beim Vorlesen eines getippten Chats, weil das Fenster die
  Zustände dort zeigt. Die Ansage wird nur vorgelesen, nie in der Unterhaltung gespeichert, damit das Modell sie
  nicht für seine eigene Aussage hält; die Antwort folgt im selben Vorlesen. Die Antwortzeiten (#828) zählen die Ansage
  nicht: Der erste Satz zählt ab dem Text der Antwort, ihr erster Ton ab dem Moment, in dem das Gerät ihn spielt.
  Dafür schickt der Dienst vor dem ersten Text der Antwort (bei OpenAI vor dem Ton ihres ersten Stücks) die Zeile
  `"mark"`, und der Helfer meldet `"marked"`, sobald der erste Ton dahinter erklingt. Ohne Ansage zählt wie bisher
  `"playing"` beim Öffnen der Ausgabe, also vor ihren 150 ms Vorlauf; Runden mit Ansage messen darum etwa so viel
  länger. Kern und `torroassistant` gehören zusammen: Ein älterer Helfer kennt `"mark"` nicht, dann bleibt eine
  Runde mit Ansage ungemessen. Abschalten: „Say what it does while it works“ unter Voice ›
  Conversation (`voice_announcements`); der Schalter wirkt nur und ist nur bedienbar, solange „Speak answers“ an
  ist.

| Funktion | Oberfläche | API · Zugriff | MCP |
|---|---|---|---|
| Gespräch beginnen | „Talk“ im Chatfenster, Weckwort | `assistant.start_talk` · Admin | **Never** (Punkt 6: das Mikrofon schaltet nur ein Mensch ein) |
| Gespräch beenden | „End talk“, Schweigen, Schlusswort | `assistant.end_talk` · Write | `assistant_end_talk` |
| Stand des Gesprächs | Zeile im Chatfenster, Tray | `assistant.talk_status` · Read | `assistant_talk_status` |
| Antwort unterbrechen | Sprechen beim Vorlesen | `assistant.interrupt` · Write | `assistant_interrupt` |
| Gesprächsmodul in der Cloud wählen | Voice › Conversation › „Who answers“ | `settings.set_setting live_engine` · Admin (nur `null` für Clients) | `settings_set_setting` (nur zurück auf diesen Rechner) |
| Gesprächsmodule auflisten | Auswahl „Conversation engine“ | `settings.list_live_engines` · Read | `settings_list_live_engines` |

#### Gesprächsmodul in der Cloud (Issue #838)

Statt der lokalen Kette kann ein Modell in der Cloud zuhören und sprechen (Weg B in
[sprachchat.md](sprachchat.md)): **OpenAI Realtime** (`gpt-realtime-2.1`, auch „mini“) und **Grok Voice** von xAI
(`grok-voice-latest`), seit Issue #918 **Gemini Live** von Google (`gemini-3.8-live`) und seit Issue #919 **GPT-Live**
von OpenAI (`gpt-live-1.1`, mit dem Assistenten dahinter), je über ein KI-Konto des Anbieters. Gewählt wird es unter Voice › Conversation › „Who
answers“ (`voice.liveEngine`: Konto und Modell, `null` für diesen Rechner, der Standard). Nur ein Mensch wählt ein
Modul in der Cloud; Agenten dürfen die Liste lesen und auf diesen Rechner zurückstellen.

- **Ablauf:** „Hey Torro“ bleibt auf dem Rechner. Danach beginnt gleich das Gespräch: Der Hörer schickt jeden
  Mikrofonblock über seine Leitung an den Dienst (`{"mic": …, "clean": …}`), der Dienst hält die Verbindung
  (`wss://…/v1/realtime`) und den Schlüssel. Das Modul erkennt das Satzende und antwortet selbst; die
  Pausen-Einstellungen unter „When a sentence ends“ wirken dann nicht.
- **Verlauf und Werkzeuge:** Was die Person sagt, steht als ihre Nachricht in der Unterhaltung, die Antwort als
  Antwort mit dem Modell des Moduls, ganz als gesprochener Teil. Werkzeuge ruft das Modul als Funktionen auf; sie
  laufen durch den Kern mit den Rechten, Freigaben und dem Protokoll des Assistenten. Getippte Nachrichten im selben
  Gespräch beantwortet weiter das Chat-Modell. Was Werkzeuge lesen, geht an den Anbieter des Moduls.
- **Ton:** Die Antwort spielt der Vorlese-Helfer als Auftrag nur mit Ton (`{"stream": {}}`); sie zählt als
  Vorlesen. Ohne Echo-Unterdrückung verwirft der Dienst Mikrofonblöcke, solange etwas spielt und 300 ms danach.
  Spricht die Person hinein, verstummt die Antwort, die Unterhaltung behält das Gehörte, und das Modul vergisst den
  Rest. Ein Fenster mit „Read aloud“ liest diese Antworten nicht noch einmal vor. Kein Ton auf der Platte.
- **Ende und Abbrüche:** Schlusswort, „End talk“, 300 Sekunden Stille, ein anderes Modul, „this computer“ oder das
  entfernte Konto beenden das Gespräch sofort. Eine abgebrochene Verbindung und die Zeitgrenze des Anbieters
  (OpenAI 60, Grok 120, Gemini 10 Minuten; fünf Minuten vorher, in einer Pause, bei Gemini auch sobald der Anbieter
  das Ende ankündigt) überbrückt ein Neuaufbau mit den letzten 40 Nachrichten als Text; scheitert er dreimal, steht das in der Unterhaltung.
  Fehlt dem Konto der Schlüssel oder antwortet das Modul beim Start nicht, beantwortet die lokale Kette das Gespräch
  (`Talk.live` sagt dem Hörer, welcher Weg gilt). Ein Fehler, der bei jeder neuen Verbindung wiederkommt, beendet das
  Gespräch nach drei Versuchen. Unterbrochen wird nur, solange die Antwort klingt; „Stop“ im Fenster bringt auch das
  Modul zum Schweigen. Was nach dem Weckwort während des Tons gesagt wird, hört das Modul nicht.
  Was die Person sagt, während ein Werkzeug läuft oder eine Freigabe wartet, beantwortet das Modul nicht: Seine Antwort
  darauf wird gestoppt, die Freigabe gibt es nur im Fenster.
- **Messung:** Jede Runde erscheint unter „Response times“ mit dem Modell (`VoiceRound.engine`), ohne
  Erkennungszeit.

##### Gemini Live (Issue #918)

Gemini Live spricht ein eigenes Protokoll (`live/gemini.rs`, Stand der Doku vom 23.11.2026): ein WebSocket zu
`wss://generativelanguage.googleapis.com/ws/google.ai.generativelanguage.v1beta.GenerativeService.BidiGenerateContent`,
erste Nachricht `setup` (Modell `models/gemini-3.8-live`, Antwort als Ton, Stimme „Kore“, Anweisungen, Werkzeuge,
Mitschrift beider Seiten, Verdichtung des Kontexts), Ton hinein 16 kHz, heraus 24 kHz. Es wird gewählt wie die anderen
Module, über ein Konto „Google Gemini“ mit Schlüssel.

- **Schlüssel:** Der Dienst schickt ihn als Kopfzeile `x-goog-api-key`, damit er in keiner Adresse steht. Die Doku nennt
  nur `?key=` in der Adresse; lehnt der Server die Kopfzeile ab (400, 401 oder 403), versucht der Dienst es einmal
  mit dem dokumentierten Weg. Fehler nennen den Schlüssel nie, auch nicht, wenn er in der Adresse stand
  (`openai::scrub`, Adresse nie im Fehlertext). Beim Rückfall steht der Schlüssel in der Adresse der Verbindung (über
  `wss`, aber sichtbar in Protokollen eines Proxys auf dem Weg). **Offen:** Ob die Kopfzeile beim WebSocket angenommen wird, ist ohne
  Zugang nicht geprüft (siehe unten).
- **Zeitgrenze:** Eine Verbindung hält etwa 10 Minuten. Der Dienst öffnet nach fünf Minuten in einer Sprechpause
  eine neue (wie bei den anderen Modulen, mit den letzten 40 Nachrichten als Text), und sobald der Anbieter das Ende
  ankündigt (`goAway`), in der nächsten Pause. Die Person merkt die Lücke von etwa einer Sekunde in einer Pause nicht;
  bricht die Verbindung mitten in einer Antwort ab, steht das wie bei den anderen Modulen in der Unterhaltung. Die
  Wiederaufnahme-Kennung des Anbieters nutzt der Dienst nicht, der Verlauf als Text genügt und gilt für jeden Anbieter
  gleich.
- **Satzende und Mitschrift:** Gemini meldet Anfang und Ende der Rede nur über `voiceActivity` (in der Referenz, ohne
  Anleitung) und liefert die Mitschrift der Person in Stücken neben der Antwort. Der Adapter nutzt `voiceActivity`,
  wenn es kommt, und erkennt sonst den Anfang an der Mitschrift. Was die Person sagte, gilt als gehört, wenn die
  Antwort 0,6 Sekunden läuft, die Person 1,5 Sekunden still ist, das Modell ein Werkzeug ruft oder der Zug endet.
  Darum wartet die Sitzung bei Gemini bis zu 5 Sekunden auf die Mitschrift statt 1,5.
- **Unterbrechen:** Spricht die Person in die Antwort, meldet Gemini `interrupted` und sendet nichts mehr davon. Es
  gibt keine Angabe, wie viel gespielt wurde; die Unterhaltung behält das, was der Vorlese-Helfer gespielt hat.
- **Werkzeuge:** Als Funktionsdeklarationen mit `behavior: BLOCKING` (das Modell schweigt, bis das Ergebnis da ist);
  das Schema aus dem Katalog wird auf die Teilmenge von OpenAPI gebracht, die Gemini kennt. Das `setup` einer Verbindung ist
  endgültig: ändern sich Anweisungen oder Werkzeuge mitten in einer Verbindung, gelten sie erst mit der nächsten.
- **Grenzen, nicht geprüft:** Alles hier folgt der Doku und Tests mit Nachrichten in deren Form
  (`tests/fixtures/live/gemini_round.jsonl`), nicht aufgenommen vom Dienst: Es stand kein Gemini-Zugang zur
  Verfügung, ein Gespräch mit dem echten Dienst wurde nicht geführt. Zu prüfen von Hand: Kopfzeile oder `?key=`,
  Ort von `responseModalities` (unter `generationConfig`, wie die Referenz sagt), `historyConfig`,
  `voiceActivity`, Wirkung von `BLOCKING`, Deutsch.

##### GPT-Live mit dem Assistenten dahinter (Issue #919)

GPT-Live trennt Stimme und Denken: Das Modell hört und spricht, gedacht und gehandelt wird vom **Torro-Assistenten**.
Darum ist es ein Modul „mit dem Assistenten dahinter“ (`LiveEngineOption.assistant`): Was die Person sagt, geht als
Text an das Chat-Modell der Einstellungen (Slot `chat`; ohne Slot das Standardmodell des OpenAI-Kontos; ist die
Engine des Slots weg, bleibt die Aufgabe still, es springt nie ein anderer Anbieter ein), mit seinen Skills und
Werkzeugen, und die Antwort spricht GPT-Live. Rechte, Freigaben und Protokoll sind die des Chats, denn es
ist dieselbe Antwort wie auf eine getippte Nachricht. Es braucht deshalb **keine eigene Einstellung** für das denkende
Modell: Wer ein anderes will, wählt es wie im Chat.

Stand der Doku vom 23.11.2026 (`developers.openai.com/api/docs/guides/live` und Unterseiten), Adapter `live/gpt.rs`:

- **Verbindung:** `wss://api.openai.com/v1/live/sessions` (keine Query), Schlüssel als `Authorization: Bearer`, Modell
  `gpt-live-1.1` im ersten Ereignis `session.start`. Das ist nicht das Protokoll der Realtime API. Ton hinein und
  heraus 24 kHz PCM; Stimme `juni` bei deutscher, `marin` bei englischer Oberfläche.
- **Modus „client“:** `"delegation": {"type": "client"}`, je Sitzung fest. GPT-Live entscheidet selbst, wann die Person
  fertig ist, und meldet das als `session.delegation.created` (mit dem Zeitpunkt `offset_ms`, ohne Text). Dann
  wird die Mitschrift (`session.input_transcript.delta`, in Stücken) als Satz der Person gemeldet, 0,3 Sekunden nach dem
  letzten Stück, spätestens 1,5 Sekunden nach der Aufgabe; Stücke, die vor `offset_ms` begannen, gehören zum gemeldeten
  Satz und beginnen keinen neuen. Das erste Stück eines neuen Satzes ist Sprechbeginn, auch mitten in der Antwort
  (Unterbrechen, #835).
- **Antwort:** Der Dienst liest die Antwort des Assistenten satzweise, wie das Vorlesen im Fenster
  (`answer_so_far`), und gibt jeden Satz als `session.commentary.append` mit der Kennung der Aufgabe zurück (GPT-Live
  spricht ihn, höchstens 500 Token je Satz). Ein Satz über eine Freigabe oder einen Fehler kommt zuletzt. Eine
  Antwort ohne Worte gibt die Aufgabe still frei (`session.thinking.append` ohne Inhalt). GPT-Live spricht von sich
  aus kurze Zwischenansagen („Moment …“) während der Assistent arbeitet.
- **Freigabe:** Wartet die Antwort auf eine Freigabe, sagt GPT-Live den Satz „bitte ins Fenster sehen“ und der Dienst
  liest weiter, sobald die Person im Fenster entschieden hat (bis zu 10 Minuten).
- **Unterbrechen und Stopp:** Spricht die Person hinein, hält GPT-Live von selbst an und die Antwort des Assistenten
  endet mit dem Gehörten (#835). „Stop“ im Fenster erreicht GPT-Live nicht (kein Ereignis dafür bekannt): der Dienst
  spielt den Rest nicht mehr ab, bis die Person wieder spricht. Ein Satz, aus dem GPT-Live keine Aufgabe macht (ein
  „Danke“), endet nach 4 Sekunden ohne Worte an den Assistenten; antwortet GPT-Live darauf selbst, spielt der Dienst
  es ab. Spricht die Person, während der Assistent noch arbeitet, bekommt dieser Satz keine eigene Antwort: GPT-Live
  spricht für ihn die Antwort, die schon läuft.
- **Ende:** GPT-Live meldet weder das Ende seines Tons noch die abgespielte Menge. Der Dienst zählt die Antwort als
  zu Ende, wenn alles übergeben ist und 2 Sekunden kein Ton mehr kommt. Das Gehörte bei einer Unterbrechung ist
  die Mitschrift dessen, was GPT-Live gesprochen hat (`session.output_transcript.delta`).
- **Verlauf und Zeitgrenze:** Der Verlauf wird nicht an GPT-Live geschickt; der Assistent hat ihn. Eine Verbindung
  wird nach 30 Minuten in einer Pause erneuert (eine Höchstdauer nennt die Doku nicht), bei Abbruch wie bei den
  anderen Modulen.
- **Kosten und Zugang:** 0,05 $ je aktive Minute, das denkende Modell zusätzlich. Ob normale Konten Zugang haben, nennt
  die Doku nicht (eine Drittquelle sprach von Early Access); ohne Zugang endet der Verbindungsaufbau mit einem
  Fehler des Anbieters und die lokale Kette antwortet.
- **Geprüft:** nur gegen die Doku und Nachrichten in deren Form (`tests/fixtures/live/gpt_live_round.jsonl`, nicht
  aufgenommen). Es stand kein Zugang zu GPT-Live zur Verfügung. Zu prüfen von Hand: Zugang für normale Konten,
  Form von `session.start` (`audio.output.voice`), Ereignisse beim Unterbrechen, Wirkung von `commentary.append` ohne
  Kennung nach einer neuen Verbindung, Zeitpunkt der Mitschrift nach `session.delegation.created`, Deutsch.

## Langlebige Aufträge (#961)

Ein **Auftrag** ist eine Aufgabe, die jemand bewusst als langlebig startet (`assistant.start_job`), etwa „Sortier die
Rechnungen dieses Monats und leg die Termine an“. Er läuft als Antworten des Modells in seiner Unterhaltung wie jeder
Chat, nur dass der Kern jeden Werkzeugaufruf in einem Journal festhält. So geht er nach einem Neustart des Dienstes
sicher weiter. Eine normale Nachricht wird nie ein Auftrag; normale Chats und die lange Antwortschleife (#701, #712)
laufen unverändert.

- **Speicher:** `<data>/assistant/jobs.sqlite` (0600, im Ordner der Unterhaltungen, Schema-Version in `user_version`).
  Eine Datei mit anderem Aufbau, neuerer Version oder Schaden wird nie repariert oder überschrieben; der Dienst lässt
  sie liegen und meldet `error`. Je Auftrag: Kennung, Ziel, Unterhaltung, Eigentümer (Client oder Person), Antrieb und
  Modell, Zustand, Grund, Zeitstempel, letzter bestätigter Schritt. Je Schritt: Nummer, Befehl, ein Hash des Aufrufs,
  ob er wiederholbar ist, Zustand, Freigabe, Nummer seiner Werkzeugzeile in der Unterhaltung, Fehlercode.
- **Datensparsam:** Das Journal hält **keine Eingaben und keine Ergebnisse**, nur den Hash und die Nummer der
  Werkzeugzeile. Das Ergebnis bleibt in der Unterhaltung und fällt dort nach 24 Stunden weg (#714); das Journal umgeht
  diese Regel nicht. Aufträge gehen mit ihrer Unterhaltung (Löschen, Aufbewahrung). Im Protokoll stehen nur Kennungen
  (`job:…`), nie das Ziel.
- **Zustände:** Auftrag `queued → running → completed | failed | paused | cancelled`, dazu `awaiting_approval`, solange
  ein Befehl auf einen Menschen wartet, und `paused → queued` beim Fortsetzen. Schritt `planned → dispatched →
  confirmed | failed | uncertain`, `uncertain → confirmed | failed` erst nach Abgleich oder Entscheidung. Jeder Wechsel
  wird vorher geprüft und in einer Transaktion gespeichert; von zwei gleichzeitigen Fortsetzungen gewinnt eine, die
  andere bekommt `conflict`.
- **Ablauf eines Aufrufs:** Vor dem Kern wird der Aufruf notiert und übergeben (`planned → dispatched`), nur solange
  der Auftrag läuft; nach einer Pause startet kein Schritt mehr. Die Antwort des Kerns hält der Task fest, der den
  Befehl ausführt, also auch dann, wenn die Antwort inzwischen gestoppt wurde. Ein schon bestätigter Aufruf (gleicher
  Befehl, gleiche Eingabe) läuft im selben Auftrag nicht noch einmal; das Modell bekommt „schon erledigt“ und die
  Werkzeugzeile sagt es.
- **Erneut geprüft:** Jeder Aufruf geht wie immer durch den Kern, mit Rechten, Sammlungen, Werkzeugen und Freigaben von
  jetzt. Fehlt der Client des Assistenten oder decken seine Rechte den Aufruf nicht mehr, pausiert der Auftrag vor der
  Ausführung (`forbidden`, `no_client`); antwortet der Kern `forbidden`, ebenso. Es gibt keinen zweiten Weg am
  Rechtekatalog und an den Freigaben vorbei.
- **Neustart:** Beim Start lädt der Dienst unfertige Aufträge, sobald die KI-Konten bekannt sind. Offene Schritte:
  geplante gelten als nicht gelaufen (`interrupted`); übergebene mit Freigabe werden über die Freigabe abgeglichen
  (entschieden: deren Ergebnis; noch offen: der Auftrag wartet, `approval_pending`); übergebene ohne Freigabe sind bei
  reinem Lesen `interrupted` und dürfen erneut laufen, bei allem, was etwas ändert (Mail senden, Löschen, Terminal),
  **`uncertain`**. Ein unsicherer Schritt läuft **nie von selbst noch einmal**: Der Auftrag pausiert (`uncertain`),
  bis ein Mensch mit `assistant.resolve_job_step` sagt, ob er passiert ist. Eine offene Freigabe gilt nie als erteilt.
  Ohne solche Schritte geht der Auftrag mit einer Fortsetzungsnachricht weiter (Ziel und bisher Erledigtes); sie zählt
  nicht als Wort der Person.
- **Ein Modell:** Der Auftrag behält das Modell, mit dem er startete. Antwortet es nicht oder ist es aus, pausiert er
  (`model_unavailable`) und nennt den Grund; ein anderes Modell nur ausdrücklich mit `assistant.resume_job` und
  `engine`/`model`. Kein stiller Wechsel zu einem anderen Anbieter.
- **Pause, Stopp, Abbruch:** `assistant.pause_job` und „Stop“ im Chat (`assistant.cancel`) pausieren den Auftrag,
  `assistant.cancel_job` beendet ihn. Ein laufender Schritt, der etwas ändert, wird dabei `uncertain`, bis sein
  Ergebnis kommt; danach startet nichts mehr.
- **Im Chat (#962):** Einen Auftrag startet man bewusst: im Plus-Menü des Eingabefelds „Run as job“, dann steht
  „As job ×“ im Feld und „Send“ heißt „Start job“ (`assistant.start_job`); danach ist der Schalter wieder aus. Es gibt
  ihn nicht im Chat eines Bots, in einem Chat über eine Mail, in Mini und Leiste und solange die Unterhaltung einen
  offenen Auftrag hat. Unter dem letzten Eintrag steht die **Auftragskarte**: das Ziel als Titel, der Zustand als
  Pille, Modell und erledigte Schritte, bei einer Pause der Grund; dazu „Pause“, „Resume“, bei `model_unavailable`
  „Choose another model“ (die Wahl setzt mit `engine`/`model` fort) und „Cancel job…“ mit Rückfrage. Ein unklarer
  Schritt zeigt „It happened“ / „It didn't happen“ (`assistant.resolve_job_step`); „Resume“ bleibt bis dahin aus.
  Ist der Auftrag vorbei, bleibt eine ruhige Zeile („Job done“, „Job failed · …“, „Job cancelled“). Die Zeile
  `paused` des Kerns erscheint ruhig mit dem Pause-Zeichen, nicht als Fehler. Der runde Knopf des Eingabefelds heißt
  im laufenden Auftrag „Pause job“, weil „Stop“ ihn pausiert; beendet wird er nur über „Cancel job…“. Wartet ein
  Auftrag auf die Person (Freigabe, unklarer Schritt, Modell, Zugriff), trägt seine Unterhaltung in der Seitenleiste
  das Zeichen. Normale Nachrichten in der Unterhaltung bleiben möglich.
- **Wer darf:** wie bei Unterhaltungen jeder Client mit dem Bereich `assistant` (Read zum Lesen, Write zum Starten,
  Pausieren, Fortsetzen, Abbrechen); der eigene Client des Assistenten und Bots nie (`loops_back`). Einen unklaren
  Schritt entscheidet nur ein Mensch: `assistant.resolve_job_step` ist Admin, für Clients also immer mit Freigabe, und
  die Freigabe nennt Ziel, Schritt und Folge aus dem Journal. Solange der Befehl eines Schritts noch läuft, ist keine
  Entscheidung möglich (`conflict`). Ein Auftrag läuft immer mit den Rechten des Assistenten-Clients; der Eigentümer
  (wer startete) bleibt, und nach einem Neustart geht die Fortsetzung in seinem Namen weiter, nie als Wort der Person.
- **Grenze:** Für externe Systeme ohne Idempotenzschlüssel oder verlässliche Ergebnisabfrage lässt sich „genau einmal“
  nicht garantieren. Der sichere Zustand ist dann `uncertain` mit Abgleich oder Entscheidung, nie eine automatische
  Wiederholung. Bisher hat kein Werkzeug der Suite einen Idempotenzschlüssel; abgeglichen wird über Freigaben.

## Wo die Logik liegt

Wie überall im Kern (CLAUDE.md): Die App schickt Requests, der Kern führt die Unterhaltung. Der Kern
ruft das Modell (A) bzw. startet den Agenten (B), führt Werkzeuge aus, prüft Rechte, legt Freigaben
an und speichert den Verlauf. Darum kann man dieselbe Unterhaltung auch über API und MCP führen.

- **Speicher:** `<data>/assistant/<id>.jsonl` (0600), je Unterhaltung Nachrichten und
  Werkzeug-Aufrufe. Inhalte von Mails stehen damit auf der Platte wie im Mail-Cache; „Delete
  conversation“ löscht die Datei. Unterhaltungen werden nach **30 Tagen** gelöscht (entschieden,
  einstellbar bis „forever“); angeheftete und archivierte bleiben (Issue #697). Was ein Werkzeug dem Modell geliefert hat
  (etwa ein Mail-Text), bleibt kürzer: 24 Stunden nach dem Aufruf, auch in angehefteten
  Unterhaltungen und bei „forever“ (Issue #714); danach schreibt der nächste Lauf (beim Start und
  stündlich, eine antwortende Unterhaltung in einer späteren Runde) die Datei ohne diese Ergebnisse neu,
  Nachrichten und Werkzeugzeilen bleiben. Ein als `untrusted` markiertes Ergebnis hinterlässt
  dabei eine Zeile ohne Inhalt, die nur die Nummer der Werkzeugzeile nennt (Issue #724); ein
  älterer Dienst überspringt sie wie jede unbekannte Zeile. Ob die Quelle (etwa die Mail) noch
  existiert, prüft der Dienst nicht; die kurze Frist deckt das ab. Ergebnisse von Websuche und
  Seitenabruf werden nie gespeichert.
- **Protokoll** (`audit.jsonl`) wie immer ohne Inhalte: Client `assistant`, Befehl, Kennungen.
- **Laufende Antwort:** Die App fragt `assistant.get_conversation` mit `after` (letzte gesehene
  Stelle) ab, bis es Änderungsmeldungen (`subscribe`) gibt.

## Drei Wege

| Funktion | Oberfläche | API · Zugriff | MCP |
|---|---|---|---|
| Antriebe auflisten (installiert, verbunden, Modell) | Auswahl im Eingabefeld | `assistant.list_engines` · Read | `assistant_list_engines` |
| Unterhaltungen auflisten | Seitenleiste | `assistant.list_conversations` · Read | `assistant_list_conversations` |
| Unterhaltungen durchsuchen (#704) | Suchfeld der Seitenleiste (ab zwei Zeichen) | `assistant.search_conversations` · Read (der Assistent durch seine Art, nur seine eigenen; Bots nie) | `assistant_search_conversations` |
| Unterhaltung lesen (ab Stelle) | Verlauf | `assistant.get_conversation` · Read | `assistant_get_conversation` |
| Nachricht schicken (neue oder bestehende Unterhaltung) | Eingabefeld | `assistant.send_message` · Write (startet einen Modelllauf) | `assistant_send_message` |
| Fragen zu einer Mail | Mail › runder KI-Knopf über der Mail (Paneel, #892) | `assistant.send_message` mit `about` · Write | `assistant_send_message` mit `about` |
| Fragen ohne Mail (#892) | Mail › runder KI-Knopf über der Übersicht (Paneel, Freigaben als Karte) | `assistant.send_message` ohne `about`, `mode: ask` · Write; `approvals.approval_status` · Read, `approvals.decide_approval` · Admin (nur App-Schlüssel) | `assistant_send_message`, `approvals_approval_status`; Freigeben bleibt `Never` (nur Menschen) |
| Anhang einer Mail lesen (Text und PDF mit Textebene, seitenweise; #893) | Mail › KI-Knopf (Werkzeugzeile „Read attachment“) | `mail.read_attachment` · Read | `mail_read_attachment` |
| Vorab prüfen, ob ein Chat zu einer Mail ginge | Mail › KI-Knopf (Hinweis beim Öffnen) | `assistant.check_about` · Read | `assistant_check_about` |
| Antwort abbrechen | „Stop“ (pausiert einen laufenden Auftrag, #961) | `assistant.cancel` · Write | `assistant_cancel` |
| Langlebigen Auftrag starten (#961) | noch keine (#962) | `assistant.start_job` · Write | `assistant_start_job` |
| Aufträge auflisten, Auftrag mit Schritten lesen (#961) | Fehlerzeile `paused` im Chat | `assistant.list_jobs`, `assistant.get_job` · Read | `assistant_list_jobs`, `assistant_get_job` |
| Auftrag pausieren, fortsetzen, abbrechen (#961) | „Stop“ pausiert; sonst #962 | `assistant.pause_job`, `assistant.resume_job`, `assistant.cancel_job` · Write | `assistant_pause_job`, `assistant_resume_job`, `assistant_cancel_job` |
| Unklaren Schritt entscheiden (#961) | #962 | `assistant.resolve_job_step` · Admin (für Clients mit Freigabe) | `assistant_resolve_job_step` |
| Unterhaltung umbenennen | Kontextmenü | `assistant.rename_conversation` · Write | `assistant_rename_conversation` |
| Modell einer Unterhaltung wechseln (gilt sofort, auch für den Sprachchat; nicht in Bot-Unterhaltungen; Issue #852) | Auswahl im Eingabefeld bei offener Unterhaltung | `assistant.choose_model` · Write | `assistant_choose_model` |
| Unterhaltung als eigenes Fenster öffnen | „Open in new window“, „Ask about this“ | `assistant.open_window { conversation \| new \| bot }` · Write (startet `torroassistant --chat …`) | `assistant_open_window` |
| Unterhaltung anheften (bleibt über die Aufbewahrung hinaus) | Kontextmenü | `assistant.pin_conversation` · Write | `assistant_pin_conversation` |
| Unterhaltung löschen | Mülltonne an der Zeile, „…“ bzw. Kontextmenü | `assistant.delete_conversation` · Delete | `assistant_delete_conversation` |
| Unterhaltungen archivieren und zurückholen (Gruppe „Archive“ unten, bleibt über die Aufbewahrung hinaus, eine Nachricht holt zurück; Issue #697) | „…“ an der Zeile bzw. Kontextmenü, „Archive all…“ an „Recent“ | `assistant.archive_conversations` · Write | `assistant_archive_conversations` |
| Viele Unterhaltungen löschen (Issue #697) | „Delete all…“ an „Recent“, „Empty archive…“ an „Archive“ | `assistant.delete_conversations` · Delete | `assistant_delete_conversations` |
| Standard-Antrieb, Aufbewahrung | Assistent › Einstellungen › General bzw. History | `settings.set_setting` · Admin (gibt es) | `settings_set_setting` |
| Rechte des Assistenten | Assistent › Einstellungen › Access (seit #231), erster Start („Turn on assistant“) | `clients.update_client` (gibt es) | **Never** (Punkt 2: kein Agent ändert Rechte) |
| Bereiche je Unterhaltung abschalten | Eingabefeld | Feld `without` in `assistant.send_message` | ebenso |
| Profil und Persönlichkeit lesen | Assistent › Einstellungen › Profile | `assistant.get_profile` · Read | `assistant_get_profile` |
| Profil und Persönlichkeit ändern | ebenda | `assistant.update_profile` · Admin (mit Freigabe) | `assistant_update_profile` |
| Gedächtnis lesen / ergänzen / löschen | ebenda › Memory; im Chat „Remember …“ | `assistant.list_memories` · Read, `assistant.remember` · Write, `assistant.forget` · Delete | `assistant_list_memories`, `assistant_remember`, `assistant_forget` |
| Skills auflisten / lesen (#703) | Assistent › Einstellungen › Skills; im Prompt eine Zeile je Skill | `assistant.list_skills` · Read, `assistant.get_skill` · Read (ein Bot seine eigenen) | `assistant_list_skills`, `assistant_get_skill` |
| Skill anlegen / ändern / löschen (#703) | ebenda; im Chat „Merk dir das als Skill“ | `assistant.save_skill` · Write (mit `replaces` Delete), `assistant.delete_skill` · Delete | `assistant_save_skill`, `assistant_delete_skill` |
| Eigene Rechte kennen (Issue #134) | im Chat „Welche Rechte hast du?“ (Prompt-Zusammenfassung); die Person sieht sie in Assistent › Einstellungen › Access | `assistant.my_access` · Read (Assistent und Bots durch ihre Art, andere Clients mit `assistant`) | `assistant_my_access` |
| **Stufe 2:** Bots auflisten | Seitenleiste „Bots“ | `bots.list_bots` · Read | `bots_list_bots` |
| **Stufe 2:** Bot anlegen/ändern (ohne Rechte an Daten; von einem Client angelegt auch ohne Werkzeuge und Server) | Bot-Editor | `bots.save_bot` · Write | `bots_save_bot` |
| **Stufe 2:** Bot löschen | Bot-Editor | `bots.delete_bot` · Delete | `bots_delete_bot` |
| **Stufe 2:** Bot fragen | Chat mit dem Bot; Hauptbot gibt ab | `bots.ask_bot` · Write (startet einen Modelllauf; für einen Client mit dem, was Bot und Client beide dürfen, #698) | `bots_ask_bot` |
| **Stufe 2:** Rechte eines Bots | Bot-Editor › Access (Stufen je Bereich, „Ask first“, B.5); alles Feinere in Assistent › Einstellungen › Access bei diesem Bot | `clients.list_clients` · Admin, `clients.update_client` · Admin (gibt es, nur App-Schlüssel) | **Never** (Punkt 2) |
| Freigabe im Chat entscheiden | Karte „Allow“/„Deny“, auf Entwurfs- und Eintragskarten „Send“/„Discard“ bzw. „Delete“/„Keep“ | `approvals.decide_approval` (gibt es) | **Never** (Punkt 3) |
| Einträge als Karten zeigen | Karten im Verlauf | `assistant.show_items` · Write (nur Kennungen aus dieser Unterhaltung, max. 10) | `assistant_show_items` |
| Karten einer Unterhaltung auflösen | Karten im Verlauf | `assistant.get_cards` · Read (mit den Rechten des Assistenten) | `assistant_get_cards` |
| Termin als `.ics` an einen Entwurf hängen | „Send by mail“ auf der Termin-Karte | `mail.save_draft` mit `DraftAttachment::Event` · Write | `mail_save_draft` |

Neue Bereiche `assistant` und (Stufe 2) `bots` im Katalog. Ein Bot (Client `bot`) darf im Bereich
`bots` nichts (keine Ketten); der Hauptbot darf `bots.list_bots` und `bots.ask_bot`. Ein fremder Agent, der `assistant_send_message` darf, lässt
damit den Assistenten mit **dessen** Rechten arbeiten. Darum ist der Bereich `assistant` für andere
Clients standardmäßig „Kein Zugriff“, auch in der Vorlage *Full access* (entschieden); man schaltet ihn je Agent bewusst an.
Einen Bot dagegen, den ein fremder Client fragt (`bots.ask_bot`) oder dem er schreibt (`assistant.send_message` mit
`bot`), lässt der Dienst nur mit dem arbeiten, was Bot und Client beide dürfen (`Rights::common`, wie beim
Assistenten, Issue #698): Server, Werkzeuge und Bereiche, die der Client nicht hat, bleiben auch dem Bot zu; die
Websuche braucht das Ja des Menschen in der Unterhaltung des Bots, und das Protokoll nennt den Client als
Auftraggeber (`for:<client>`). Schreibt ein Client einen Bot um, öffnet ihm das also nichts. Chats des Menschen mit
einem Bot laufen weiter mit den Rechten des Bots. Eine Unterhaltung mit einem Bot setzt ein Client nur fort, wenn er sie
selbst begonnen hat (`forbidden` bei der des Menschen oder eines anderen Clients, Issue #752): Ihr Verlauf enthält, was
der Bot mit seinen vollen Rechten gelesen hat, und ginge sonst ans Modell.

## Reihenfolge

Aufgaben: [tasks/assistent.md](tasks/assistent.md) (C.1–C.9). Antrieb A braucht KI.1 (wird dafür
vorgezogen, OpenAI-kompatibel zuerst), Antrieb B nur einen verbundenen Agenten.
Sprache (C.9) kommt zuletzt, wenn der Chat steht. Persönlichkeit und Gedächtnis sind Teil von Stufe 1
(C.10), Bots sind Stufe 2 (Aufgaben B.1–B.5, geplant am 2026-10-14).

## Offen

Ein Terminal-Werkzeug für den Assistenten ist als Konzept in [terminal.md](terminal.md) beschrieben, noch nicht entschieden
(Issue #706).

Computer-Use, also Fenster fremder Programme sehen und bedienen über den Treiber `cua-driver`, ist als Konzept in
[bildschirm.md](bildschirm.md) beschrieben, noch nicht entschieden (Issue #755).

Fremde MCP-Server im Chat sind mit #302 gebaut (Entscheidung 9): Ihre Werkzeuge bekommt der Assistent nur über
den Kern, mit der Stufe je Server, nur nach Zustimmung der Person zu jedem Werkzeug und mit Freigabe, wo der
Zugriff sie verlangt ([erweiterungen.md](erweiterungen.md#mcp-server-302)). Weitere Erweiterungspunkte (Quellen,
Fenster-Manager, Apps) bleiben in [erweiterungen.md](erweiterungen.md) offen.

## Entscheidungen

Getroffen am 2026-10-13.

1. **Gedächtnis gleich in Stufe 1** (C.10), nur auf ausdrücklichen Wunsch („Remember …“), als lesbare
   `memory.md`.
2. **Abgeben an Bots nur auf Ansage:** Der Hauptbot fragt einen Bot nur, wenn die Person es sagt
   („frag den Reiseplaner …“). Er darf einen passenden Bot vorschlagen, aber nicht von selbst fragen.
3. **Erster Start:** vorausgewählt ist nur *Read only* für Kalender, Aufgaben und Eingang.
4. **OpenRouter:** nur Modelle mit offenen Gewichten, Filter abschaltbar.
5. **Ein Client „Assistant“** für alle Antriebe, der Antrieb steht im Protokoll.
6. **Dateien und Shell** beim Agent-Antrieb immer aus.
7. **Bereich `assistant` für andere Agenten** standardmäßig aus, auch in *Full access*.
8. **Aufbewahrung** 30 Tage, einstellbar; angeheftete und archivierte Unterhaltungen bleiben (Issue #697).
9. **Fremde MCP-Server über den Abschnitt „MCP servers“, #302** (ersetzt „Fremde MCP-Server im Chat nicht in Stufe 1; Klärung
   in #79“): Die Werkzeuge erlaubter Server stehen dem Assistenten, seinen Bots und den MCP-Clients offen, je Server
   nur mit einer Stufe, je Werkzeug nur nach Zustimmung der Person (Steuerzentrale › MCP servers, Abschnitt „Your
   own servers“ bzw. „Catalog“). Ein Server mit Datei- oder Shell-Werkzeugen weicht Entscheidung 6 nur mit Recht und
   Freigabe der Person auf; von selbst tut er es nicht. Seit #666 haben Assistent und Bots eine offene Grundstufe:
   Einen Server, dem die Person zugestimmt hat, dürfen sie, bis sie ihn unter „API and MCP“ abschaltet; Clients von
   außen nur mit einer Stufe für ihn.
10. **Mikrofon** einschalten ist neuer Punkt 6 in „Was nie nach außen geht“.
11. **Weckwort** zum Start fest („Hey Torro“), frei wählbar in einer späteren Aufgabe.

Getroffen am 2026-10-14 (Abschnitt „Karten im Chat“).

12. **Karten entstehen auf zwei Wegen:** automatisch nach schreibenden Werkzeugen, bei Suchen über
    `assistant.show_items` (nur Kennungen aus dieser Unterhaltung, max. 10). Aufgelöst werden sie mit
    den Rechten des Assistenten.
13. **Die Entwurfs-Karte ist die Freigabe:** Send = Allow, Discard = Deny. Ohne offene Freigabe sendet
    der Klick direkt. Gilt nur für den angezeigten Stand des Entwurfs; vorerst kein „Undo send“.
14. **Löschen auf der Karte:** Offene Lösch-Freigaben erscheinen als „Delete“/„Keep“ auf der Karte des
    Termins oder der Aufgabe.

Getroffen am 2026-10-19 (Abschnitt „Eigene Werkzeuge“, Issue #225).

15. **Eigene Werkzeuge** haben einen Schalter (Einstellung, nur der Mensch schaltet ein) und einen Bereich `tools`
    in den Rechten mit Auswahl der Werkzeuge; angeboten wird nur, was beides erlaubt. **Überholt durch #666** für den
    Schalter: Die Werkzeuge sind immer da, es entscheiden die Rechte; Assistent und Bots starten mit allen.
16. **PDF:** Markdown vom Modell, Satz nach drei festen Vorlagen des Kerns in `settings.json`, Bibliothek printpdf;
    Ablage im gesetzten Ordner, sonst Schreibtisch, sonst Home-Verzeichnis; nie überschreiben; der Pfad wird genannt.
17. **Karten-Grundlage** kommt mit der Datei-Karte: `EntryContent::Card` und `assistant.get_cards`.
18. **„Save as…“** nur durch Menschen (`tools.save_file_as`, Punkt 9 in [api.md](api.md)).
19. **Clients dürfen PDFs aus dem Register** an Entwürfe hängen; Senden braucht wie immer die Freigabe.

Getroffen am 2026-10-24 (Abschnitt „Werkzeug Web“, Issue #305).

20. **Ein Werkzeug `web`** für Websuche und Seite lesen, beide `Read`; ein Schalter (bis #666), eine Freigabe für beide.
21. **Mehrere Anbieter mit Schalter, feste Reihenfolge mit Rückfall;** Wikipedia kommt zusätzlich dazu. Wörter gehen nur
    an eingeschaltete Anbieter. Einschalten und Adressen setzen nur Menschen, Schlüssel nur über die Oberfläche.
22. **Freigabe einmal je Unterhaltung,** neu, sobald die Unterhaltung nach dem Ja fremde Daten gelesen hat; im
    Speicher des Dienstes. Clients über API und MCP: nur Rechte und Auswahl (bis #666 auch der Schalter).
23. **Seite lesen** nur ins öffentliche Internet, `robots.txt` für Adressen des Modells, nicht für Adressen der
    Person. Eigener `robots.txt`-Leser statt `texting_robots` (alte Abhängigkeiten); Hauptinhalt und Markdown mit
    `dom_smoothie`, ohne `htmd` (bringt eine weitere `html5ever`-Fassung).
24. **Brave ohne Zwischenspeicher;** alle anderen eine Stunde im Speicher, nie auf der Platte.
25. **Einrichtungsschritt „Web search“** schaltete mit dem Anbieter das Werkzeug ein und gab dem Assistenten mit
    vorbelegtem Haken das Leserecht für `web`; mit #326 entfallen, die Websuche bleibt bis zur Wahl unter MCP servers aus.
26. **„Alle Werkzeuge“ deckt `web` nicht ab,** auch nicht in Schnittmengen; `web` braucht einen Haken eines Menschen
    in der Auswahl des Clients. **Seit #666** gilt das für Keys von API- und MCP-Clients; Assistent und Bots starten
    offen und erreichen mit „alle“ auch `web`, bis ein Mensch es abschaltet.
Getroffen am 2026-10-24 (Abschnitt „Werkzeug Dateien“, Issue #304).

27. **Freigegebene Ordner** sind eine gemeinsame Liste für alle Werkzeuge mit Dateien (auch ArtCraft, #303), je
    Ordner „Read“ oder „Read and write“; verwalten nur Menschen, auch das Entfernen. Der innerste Ordner gilt.
28. **Ziel belegt:** freier Name (`-2`, `-3` …) statt Abbruch; die Antwort nennt den entstandenen Pfad.
29. **Kopieren nur Dateien;** Ordner verschieben nur auf demselben Laufwerk.
30. **Papierkorb** über das Crate `trash`, auf macOS mit `NSFileManager` (keine Erlaubnis für den Finder nötig, dafür
    fehlt „Zurücklegen“ manchmal); er fragt immer einen Menschen.
31. **Gesperrt** sind immer die Ordner der Suite, die Dateien mit Client-Schlüsseln und Hooks, das Programm, das die
    Hooks starten, die Schlüsselablagen des Systems, weitere bekannte Ablagen von Zugangsdaten (Cloud, GitHub,
    Paketregister, Passwortspeicher), die Browser-Profile und der Papierkorb des Systems, auch innerhalb eines
    freigegebenen Ordners.

Getroffen am 2026-11-13 (Abschnitt „Werkzeug Dateiinhalte“, Issue #705).

32. **Eigenes Werkzeug** `file_contents` neben `files`, weil der Inhalt an den Anbieter des Modells geht; „Alle
    Werkzeuge“ deckt es für Schlüssel von API- und MCP-Clients nicht ab.
33. **Nur Textdateien** in UTF-8; PDF und Office bleiben bei den ArtCraft-Werkzeugen (#303).
34. **Neue Datei** fragt nur, wenn der Client fragen lässt, und überschreibt nie.
35. **Ändern** nur mit der Version aus dem Lesen, sonst `conflict`, und immer nach der Freigabe eines Menschen mit dem
    Unterschied auf der Karte.
36. **Nach dem Lesen von Dateien** fragt die Websuche erneut, wie nach dem Lesen von Mail.
