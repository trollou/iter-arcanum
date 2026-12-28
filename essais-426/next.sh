#!/bin/bash
cd /tmp/j
until [ $(ls q | grep -c ^0b) = 0 ]; do sleep 5; done
until [ $(cat res/P-solo.jsonl | wc -l) -ge 158 ] && [ $(pgrep -fc 'results res/P-') = 0 ]; do sleep 5; done
mk(){ sed "s#^    margin: 1.0,#    margin: 1.0,\n    judge: Some(\"/tmp/j/$2\"),#" $1 > $3; }
F=36,37,38,39,40,41,42
{ echo "solo tout"; python3 fit.py s2.json score G-solo P-solo:10
echo "solo faits"; DROP=$F python3 fit.py s2f.json score G-solo P-solo:10
echo "coop faits"; DROP=$F python3 fit.py c2f.json score G-coop P-coop:10
echo "coop tout"; python3 fit.py c2.json score G-coop P-coop:10
echo "duel faits"; DROP=$F python3 fit.py d2f.json marge G-duel P-duel:10
echo "duel tout"; python3 fit.py d2.json marge G-duel P-duel:10; } > fits.txt 2>&1
for m in s2 s2f c2f d2f; do mk h.ron $m.json h$m.ron; done
./add.sh 1 T2 solo-conquest hard=/tmp/j/hs2.ron 96000 96 2
./add.sh 1 T2f solo-conquest hard=/tmp/j/hs2f.ron 96000 96 2
./add.sh 2 C0 blitz-cooperation hard=/tmp/j/h.ron,hard=/tmp/j/h.ron 98000 48 1
./add.sh 2 C2 blitz-cooperation hard=/tmp/j/hc2f.ron,hard=/tmp/j/hc2f.ron 98000 48 1
./add.sh 2 Da blitz-conquest hard=/tmp/j/hd2f.ron,hard=/tmp/j/h.ron 98000 48 1
./add.sh 2 Db blitz-conquest hard=/tmp/j/h.ron,hard=/tmp/j/hd2f.ron 98000 48 1
