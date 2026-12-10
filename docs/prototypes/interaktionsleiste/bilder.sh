#!/bin/bash
# Erzeugt alle Bilder von Entwurf v3 (#899) neu, jeweils hell und dunkel, dazu die Übersichten.
cd "$(dirname "$0")"
mkdir -p png
S(){ # name query breite höhe
  for t in light dark; do th=$([ $t = light ] && echo hell || echo dunkel); ./shot.sh "png/$1-$th.png" "$2&theme=$t" $3 $4 & done; wait; }
# Breiten (Mail, Mail gewählt, Leiste nach Startregel)
S breite-390   "app=mail" 390 844
S breite-768   "app=mail" 768 1024
S breite-1024  "app=mail" 1024 768
S breite-1440  "app=mail" 1440 900
S breite-1920  "app=mail" 1920 1080
# Niedrige Fenster: Priorität und „Mehr“ mit Zähler
S hoehe-1440x560      "app=mail" 1440 560
S hoehe-1440x400      "app=mail" 1440 400
S hoehe-1440x400-mehr "app=mail&menu=more" 1440 400
S flach-1200x240      "app=mail" 1200 240
S flach-1200x120      "app=mail" 1200 120
S schmal-390x480      "app=mail" 390 480
S mini-340x600        "app=mail" 340 600
# Zustände der Leiste
S mail-1440-ausgeklappt        "app=mail&rail=open&hover=archive" 1440 900
S mail-1440-hover-fokus        "app=mail&hover=reply&focus=archive" 1440 900
S mail-1440-ki-hover           "app=mail&hover=ai" 1440 900
S mail-1440-markieren          "app=mail&menu=mark" 1440 900
S mail-1440-antworten-menue    "app=mail&menu=reply" 1440 900
S mail-1440-ohne-auswahl       "app=mail&sel=0" 1440 900
S mail-390-ohne-auswahl        "app=mail&sel=0" 390 844
S mail-1024x560-ausgeklappt    "app=mail&rail=open" 1024 560
# KI-Paneel: App-Kontext und App-übergreifende Aktionen
S ki-mail-1440             "app=mail&ai=1" 1440 900
S ki-mail-1440-bestaetigt  "app=mail&ai=done" 1440 900
S ki-mail-1440-gewechselt  "app=mail&ai=switch" 1440 900
S ki-mail-1920             "app=mail&ai=1" 1920 1080
S ki-mail-1024             "app=mail&ai=1" 1024 768
S ki-mail-768              "app=mail&ai=1" 768 1024
S ki-mail-390              "app=mail&ai=1" 390 844
# Weitere Apps nach demselben Muster
S kalender-1440          "app=calendar" 1440 900
S kalender-ki-1440       "app=calendar&ai=1" 1440 900
S kalender-390           "app=calendar" 390 844
S kalender-1440x400      "app=calendar" 1440 400
S kontakte-1440          "app=contacts" 1440 900
S kontakte-1440-ausgeklappt "app=contacts&rail=open" 1440 900
S kontakte-ki-1440       "app=contacts&ai=1" 1440 900
S kontakte-390           "app=contacts" 390 844
# Muster und Maße
S leisten-muster   "view=pattern" 1600 900
S ki-knopf-masse   "view=measure" 1400 640
python3 uebersicht.py
