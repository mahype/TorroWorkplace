#!/bin/bash
# shot.sh <datei.png> <query> <breite> <höhe> – ein Bild des Entwurfs in genau dieser Fenstergröße.
# Chrome headless wird nicht schmaler als 500 px: Der Entwurf bekommt seine Größe per ?w=&h=, das Bild wird zugeschnitten.
cd "$(dirname "$0")"
w=$3; h=$4; ww=$(( w < 500 ? 500 : w ))
google-chrome --headless=new --no-sandbox --disable-gpu --hide-scrollbars --force-device-scale-factor=1 --virtual-time-budget=4000 \
  --window-size=$ww,$h --screenshot="$1" "file://$PWD/mockup.html?chrome=0&w=$w&h=$h&$2" 2>/dev/null
python3 -c "import sys;from PIL import Image;im=Image.open(sys.argv[1]);im.crop((0,0,int(sys.argv[2]),int(sys.argv[3]))).save(sys.argv[1])" "$1" $w $h
