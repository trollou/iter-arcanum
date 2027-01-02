# Rives (spec #531)

Le bord de l'eau, peint à plat par-dessus les sols : une image par terrain et par côté (`ne`, `e`, `se`, `sw`, `w`, `nw`).
Écrites par le code : `node scripts/figurines/rives.js`, à relancer quand un sol (`../terrain/`) change, puisque la rive en
reprend le dessin. Entre deux sols, pas d'image : le fondu est calculé par le jeu.

| Fichier | Contenu | Cadre |
|---|---|---|
| `<sol>/<côté>.svg` | la rive du sol, qui déborde sur l'eau voisine : pente, pierres, touffes ou roseaux | case (173,205 × 200) et 40 unités de plus de chaque côté |
| `plains/<côté>-sea.svg`, `forest/<côté>-sea.svg` | la même sans roseaux, au bord de la mer | idem |
| `lake/<côté>.svg`, `sea/<côté>.svg` | l'eau peu profonde et l'écume, dans la case d'eau, du côté du sol | case |
