#!/bin/bash
# file d'attente : q/NNN = "nom scenario sieges(avec =fichier) graine parties [feat]" ; un seul lot à la fois par ouvrier
cd /tmp/j
while :; do
  f=$(ls q 2>/dev/null | head -20 | while read x; do mkdir lock-$x 2>/dev/null && { echo $x; break; }; done)
  [ -z "$f" ] && { [ -e stop ] && exit; sleep 2; continue; }
  read n sc seats seed games feat < q/$f; rm q/$f
  lv=$(echo $seats | sed 's/=[^,]*//g'); i=0; P=()
  for s in ${seats//,/ }; do i=$((i+1)); [[ $s == *=* ]] && P+=(--params $i=${s#*=}); done
  [ -n "$feat" ] && { mkdir -p feat/$n; export JUDGE_FEATURES=/tmp/j/feat/$n; } || unset JUDGE_FEATURES
  nice ./arena --scenario $sc --seats $lv "${P[@]}" --games $games --seed $seed --threads 1 --results res/$n.jsonl > log/$f 2>&1 || echo "FAIL $f $(tail -2 log/$f)" >> fails
done
