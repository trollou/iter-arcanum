#!/bin/bash
# add.sh priorité nom scenario sieges graine total lot [feat]
cd /tmp/j; for k in $(seq 0 $7 $(($6-1))); do printf "%s %s %s %s %s %s\n" $2 $3 $4 $(($5+k)) $7 "$8" > tmp-q; mv tmp-q q/$1-$(printf %05d $k)-$2; done
