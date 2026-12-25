# p99.sh BINAIRE NOM RON SCENARIO g1 g2 : attente par tour, 2 fils, 2 parties à la fois
cd /home/user/mesures; mkdir -p det
one(){ DETAIL=1 COEURS=2 A=$3 B=normal SCENARIO=$4 GRAINE=$5 PARTIES=1 FILS=1 ./$1 --ignored --nocapture > det/$2-$4-$5.txt; }
export -f one; seq $5 $6 | xargs -P2 -I{} bash -c "one $1 $2 $3 $4 {}"
