#!/usr/bin/env bash
# lancer.sh <part> <parts> : les graines de series.txt dont le rang tombe dans cette part, une par
# processus, quatre à la fois ; résultats bruts dans brut.txt, rendus en annotations.
python3 mesures/gen.py
export BRUT="$PWD/brut.txt" PARTIES=1 FILS=1
n=0
while read -r nom scenario a b debut fin vars; do
  for g in $(seq "$debut" "$fin"); do
    [ $((n % $2)) -eq "$1" ] && echo "NOM=$nom SCENARIO=$scenario A=$a B=$b GRAINE=$g $vars"
    n=$((n + 1))
  done
done < mesures/series.txt > jobs.txt
xargs -P 4 -I{} sh -c 'env {} ./essai --ignored --nocapture >/dev/null 2>>erreurs.txt' < jobs.txt
split -l 60 brut.txt lot-
for f in lot-*; do echo "::notice title=brut::$(sed ':a;N;$!ba;s/\n/%0A/g' "$f")"; done
[ -s erreurs.txt ] && echo "::warning title=erreurs::$(head -c 1500 erreurs.txt | tr '\n' ' ')"
true
