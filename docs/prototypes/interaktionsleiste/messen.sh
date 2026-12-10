#!/bin/bash
# Messskript zu Entwurf v3 (#899): prüft in headless Chrome für jeden Zustand und jede Fenstergröße,
# dass nichts abgeschnitten ist und die Leiste ihre Regeln hält. Die Prüfung selbst steckt in
# mockup.html (?check=1, Funktion runCheck):
#   1. kein Text, Symbol oder Knopf außerhalb des Fensters (außer in einem Scrollbehälter)
#   2. nichts von einem Behälter mit overflow:hidden abgeschnitten
#   3. gekürzter Text (Ellipse) hat einen Tooltip mit dem Volltext (title)
#   4. jeder Scrollbehälter mit verborgenem Inhalt zeigt einen sichtbaren Scroll-Hinweis
#   5. Leistenknöpfe rechteckig, volle Breite, ohne Überlappung; was die Höhe nicht fasst, zählt „Mehr“ (+n)
#   6. KI-Knopf genau unten rechts, Abstand des Symbols nach unten = nach rechts, Kontrast ≥ 4,5 : 1
# Aufruf: ./messen.sh            (alle Fälle)   Ergebnis: messung.json, Exit-Code 1 bei Problemen.
cd "$(dirname "$0")"
CHROME=${CHROME:-google-chrome}
# Fenstergröße des Entwurfs per ?w=&h= (Chrome headless wird nicht schmaler als 500 px); das Chrome-Fenster ist mindestens so groß.
run(){ local ww=$(( $1 < 500 ? 500 : $1 )); $CHROME --headless=new --no-sandbox --disable-gpu --hide-scrollbars --virtual-time-budget=4000 --window-size=$ww,$(( $2 + OFF )) --dump-dom "file://$PWD/mockup.html?chrome=0&check=1&w=$1&h=$2&$3" 2>/dev/null; }
# Headless Chrome zieht von der Fensterhöhe die Fensterleiste ab: einmal messen und ausgleichen.
probe=$(mktemp --suffix=.html); echo '<script>document.write("<i id=v>"+innerHeight+"</i>")</script>' > "$probe"
got=$($CHROME --headless=new --no-sandbox --disable-gpu --window-size=800,600 --dump-dom "file://$probe" 2>/dev/null | grep -o 'id="v">[0-9]*' | grep -o '[0-9]*$'); rm -f "$probe"
OFF=$((600-got))
# The problems of one case, in a file of its own (review of #899: no fixed path in /tmp).
errs=$(mktemp); trap 'rm -f "$errs"' EXIT
CASES=(
 # Breite Höhe Zustand
 "390 844 app=mail"            "768 1024 app=mail"          "1024 768 app=mail"          "1440 900 app=mail"   "1920 1080 app=mail"
 "390 844 app=mail&sel=0"      "1440 900 app=mail&sel=0"    "1440 900 app=mail&rail=open"
 "1440 560 app=mail"           "1440 400 app=mail"          "1440 400 app=mail&menu=more" "1200 240 app=mail"  "1200 120 app=mail"
 "390 480 app=mail"            "340 600 app=mail"           "1024 560 app=mail&rail=open"
 "1440 900 app=mail&ai=1"      "1440 900 app=mail&ai=done"  "1440 900 app=mail&ai=switch" "1920 1080 app=mail&ai=1" "1024 768 app=mail&ai=1" "768 1024 app=mail&ai=1" "390 844 app=mail&ai=1"
 "1440 900 app=mail&menu=mark" "1440 900 app=mail&menu=reply" "1440 900 app=mail&hover=reply&focus=archive"
 "1440 900 app=calendar"       "1440 900 app=calendar&rail=open&ai=1" "390 844 app=calendar" "1440 400 app=calendar"
 "1440 900 app=contacts"       "1440 900 app=contacts&ai=1" "390 844 app=contacts"       "1440 400 app=contacts"
)
fail=0; echo "[" > messung.json; first=1
for c in "${CASES[@]}"; do
  read -r w h q <<<"$c"
  for t in light dark; do
    res=$(run "$w" "$h" "$q&theme=$t" | python3 -c 'import sys,re,html;d=sys.stdin.read();m=re.search(r"<pre id=\"check-result\">(.*?)</pre>",d,re.S);print(html.unescape(m.group(1)) if m else "{\"problems\":[\"keine Messung\"]}")')
    n=$(python3 -c 'import sys,json;d=json.loads(sys.argv[1]);p=d.get("problems",[]);f=d.get("frame",[0,0]);p+= [] if f==[int(sys.argv[3]),int(sys.argv[2])] else ["Rahmen %s statt %sx%s"%(f,sys.argv[3],sys.argv[2])];print(len(p));[print("   - "+x,file=sys.stderr) for x in p]' "$res" "$h" "$w" 2>"$errs")
    info=$(python3 -c 'import sys,json;d=json.loads(sys.argv[1]);i=d.get("info",{});k=i.get("ki",{});print("%-7s KI %s, Symbol unten %s/rechts %s px, Kontrast %s:1, in Mehr: %d" % (d.get("cls"),k.get("flaeche"),k.get("abstandUnten"),k.get("abstandRechts"),k.get("kontrast"),len(i.get("inMehr",[]))))' "$res")
    if [ "$n" = "0" ]; then echo "ok    ${w}×${h} $q ($t) · $info"; else echo "FEHLER ${w}×${h} $q ($t): $n"; cat "$errs"; fail=1; fi
    [ $first = 1 ] || echo "," >> messung.json; first=0
    printf '{"breite":%s,"hoehe":%s,"zustand":"%s","theme":"%s","ergebnis":%s}' "$w" "$h" "$q" "$t" "$res" >> messung.json
  done
done
echo "]" >> messung.json
[ $fail = 0 ] && echo "Alles in Ordnung: nichts abgeschnitten." || echo "Es gibt Problemstellen, siehe oben."
exit $fail
