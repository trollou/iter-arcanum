# Sites debout du plateau (spec 075)

Les 19 sites imprimés sur les tuiles, dessinés **debout** comme des maquettes posées sur la case : des SVG écrits par le
code, dans le style des figurines (`../figure/README.md` : trait, dégradés,
lumière en haut à gauche, rien de repris du matériel du jeu). `scripts/figurines/batiments.js` régénère le village, le
monastère (intact et incendié), le Sombre Terrier et les ruines (spec #531) ; `scripts/figurines/sites.py`, les autres.

## Fichiers

Un fichier par site, nommé par `site_stem` (`crates/arcanum-ui/src/board/images.rs`) : `village`, `monastery`, `keep`,
`mage_tower`, `city_<couleur>` et `mine_<couleur>` (`blue`, `green`, `red`, `white`), `magical_glade`, `dungeon`, `tomb`,
`monster_den`, `spawning_grounds`, `ruins`, `portal`. La couleur d'une cité est celle de ses toits et fanions, celle d'une
mine celle de ses cristaux.

Deux images d'état : `monastery_burned`, le monastère incendié, dès que le Bouclier est posé (`MONASTERY_BURNED_IMAGE`, spec #531), et
`portal_closed`, le portail fermé (`PORTAL_CLOSED_IMAGE`, spec #439), retouché à la main et non régénéré : y reporter ce qui change dans
`portal`.

## Cadre

- `viewBox="0 0 200 200"`, avec `width="200" height="200"`.
- **Échelle** : dessiné comme les figurines, 200 unités pour un rayon de case, mais affiché **agrandi** sur 1,3 × 1,3
  rayon (`SITE_SIZE`, fil B de la spec 075, accepté par Mathieu) pour dominer les figurines ; le pied posé sur la case
  (`SITE_FOOT`).
- **Pied** : (100, 190), au milieu du bas ; le bâti repose sur y ≈ 186. Ombre : premier élément,
  `<ellipse id="ombre" cx="100" cy="184" rx="60 à 92" ry="8">` en dégradé radial noir, **sous** la base : plus bas ou plus
  épaisse, elle fait léviter le bâti. Un bâtiment à base droite peut s'en passer (monastère) ; le village repose sur une
  cour de terre battue (retours de Mathieu, 2026-11-11).
- **Largeur** : au plus 180 unités (0,9 rayon), pour rester dans la case ; la hauteur peut aller jusqu'au haut du cadre
  (tour de mage, cité).
- Le site est centré : le héros se tient devant lui à droite, un défenseur à gauche (spec 075, C14) ; rien d'important ne
  se cache donc dans le coin bas droit.

## Les moitiés d'une Mégapole (spec #502)

`megapolis_left_<couleur>` et `megapolis_right_<couleur>` : huit images pour deux cases voisines, qui se rejoignent sur leur bord commun, au
milieu d'une grande porte. Toute moitié gauche va avec toute moitié droite. La lumière vient de la gauche dans les deux : la droite n'est
pas le reflet de la gauche.

- `viewBox="0 0 240 240"`, à la même échelle que les autres sites : 200 unités pour 1,3 rayon, soit 1,56 rayon affiché.
- Centre de la case en x = 100 à gauche, 140 à droite ; bord commun à 133,2 unités du centre (√3 / 2 rayon) ; le bâti repose sur y = 226, 14
  unités au-dessus du bas comme ailleurs.
- Un `clipPath` coupe l'image au bord commun ; la gauche le dépasse de 1,5 unité pour qu'aucun filet ne reste entre les deux.

## Parties

Un groupe `<g id="…">` par partie, de l'arrière vers l'avant, trait posé sur le groupe : le gabarit des figurines
(contour `#17120c`, 2,2 ; détails 1,2 à 1,6). Les noms dépendent du site (`arriere`, `devant`, `remparts`, `tours`,
`lueur`…) : ils ne servent pour l'instant qu'à lire le fichier.

Les dessins de `batiments.js` n'ont pas ces noms de groupes : ce qui bougera (cloche, yeux, corbeau, fumée, braises) y est à part, dans
`PIECES`, et l'image du site le montre au repos.

## Sites animés (spec #531)

Ces images entières servent quand les animations sont coupées et hors du plateau. Animés, les sites prennent leur fond et leurs pièces dans
`../site-anime/`, tirés de ces images par `scripts/figurines/pieces.js` : le relancer après tout changement d'un site, et y reporter un
changement de drapeau, de torche ou de lumière.

## Ce que le SVG peut contenir

Comme les figurines : `path`, `ellipse`, `circle`, `rect`, `g`, `linearGradient`, `radialGradient`, sans `filter`, `mask`,
`text`, `image`, `style` ni `use`. Moins de 9 Ko.

## Vérifier

```sh
python3 scripts/figurines/sites.py [nom…]                 # régénère ses sites, ou seulement ceux-là
node scripts/figurines/batiments.js [nom…]                # de même
node scripts/figurines/pieces.js                          # fonds et pièces des sites animés, à lancer après les deux autres
node scripts/figurines/planche.js sortie.png village keep  # en grand et aux tailles du plateau
node scripts/figurines/planche-plateau.js sortie.png       # sur un petit plateau incliné, avec décor et héros
```
