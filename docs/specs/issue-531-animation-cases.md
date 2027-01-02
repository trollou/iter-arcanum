# #531 — Animer les cases du plateau et refaire les dessins rudimentaires

- Statut : validée (par Mathieu le 2027-01-02, décisions D1 à D12)
- Issue : #531 (milestone v0.8.0)
- Plan : [`plans/issue-531-animation-cases.md`](plans/issue-531-animation-cases.md)
- Dépend de : spec 075 (éléments debout, décor de relief, brouillard C18, L6, L7), spec #5 (préférence « Animations »), spec #523
  (pièces d'une figurine, chargement d'avance), spec 043 et 044 (sites conquis, drapeau), spec #28 (défenseurs d'une cité), spec #502
  (Mégapole) ; toutes implémentées
- Livret : aucune règle de jeu
- Crates touchées : arcanum-ui (plateau, application), `assets/images/`, `scripts/figurines/`. Rien dans arcanum-core ni
  arcanum-persistance
- Maquette : branche `maquette/531-animation-cases`, dossier `scripts/figurines/maquette-cases/`. Ce n'est pas du Rust mais une page web :
  `node scripts/figurines/maquette-cases/build.js <sortie.html>`. Elle apporte les dessins refaits (`art.js`, `sites2.js`, au cadre des SVG du
  jeu), les jonctions (`jonctions.js`) et les gestes, écrits comme des fonctions du temps (`site`, `bete` et `brume` de `page.html`), à traduire en Rust
- Sans objet : Actions et événements, Information cachée (le brouillard ne dépend que de la couleur de la pile, déjà visible), Libellés,
  Raccourcis clavier

## Objectif

Le plateau prend vie : les sites s'animent, de petites créatures sortent sur les cases vides, le brouillard des monstres cachés ondule.
Les dessins les plus rudimentaires sont refaits, et deux terrains voisins se rejoignent sans rupture nette. Rien ne change dans la partie.

## Règles

Aucune règle du livret. Ce que la spec fixe :

### Sites

| Site | Animation | Rythme |
|---|---|---|
| Portail | La spirale tourne, son cœur blanc respire. | un tour en 6 s, sans arrêt |
| Village | Des bouffées de fumée montent de deux cheminées, grossissent et s'effacent. | sans arrêt, 5 s par bouffée |
| Forteresse, cité, Mégapole | Les drapeaux ondulent. | sans arrêt |
| Antre, Sombre Terrier | Des yeux clignent, parfois deux fois ; de temps en temps, ils disparaissent une seconde. | toutes les 3 à 6 s |
| Tour de mage | La lumière du sommet enfle et retombe, des éclats scintillent. | 3 s |
| Donjon | Les torches vacillent ; les yeux clignent comme ceux de l'antre. | sans arrêt |
| Tombeau | De petites flammes vertes montent entre les tombes, la gemme du fronton luit. | 6 s par flamme |
| Monastère | La cloche se balance 4 s. | toutes les 20 s |
| Monastère incendié | Les braises rougeoient ; des étincelles et une fumée sombre montent des ruines. | sans arrêt |
| Clairière | Les lucioles dérivent et scintillent, une onde s'élargit sur la source. | sans arrêt |
| Mine | Un éclat passe d'un cristal à l'autre. | toutes les 9 s |
| Ruines | Un corbeau perché sur le fronton se retourne et bat des ailes. | toutes les 11 s |

- **Drapeau du héros** sur un site conquis : il ondule comme ceux de la forteresse.
- **Site conquis** : un antre ou un Sombre Terrier conquis n'a plus d'yeux, animations coupées ou non, puisqu'on n'y entre plus (spec 044,
  C19). Le donjon garde les siens : on y entre encore.
- **Monastère incendié** : il ne sert plus à rien (spec 041, Compendium, *Combat* S17) et prend son propre dessin, en ruine, dès que le
  Bouclier est posé. Le drapeau du héros y reste.
- **Décalage** : deux sites semblables ne bougent pas ensemble ; leur décalage vient de leur case.

### Créatures des cases vides

| Terrain | Créature | Durée |
|---|---|---|
| Forêt | Un oiseau sort d'un arbre, vole jusqu'à un autre et disparaît dans le feuillage. | 4,4 s |
| Désert | Un scorpion sort du sable, claque des pinces, balance le dard et replonge. | 4,2 s |
| Marais | Un œil sur tige sort d'une mare, regarde autour de lui, cligne et s'enfonce dans les bulles. | 4,8 s |
| Plaine | Un papillon orange, blanc ou bleu traverse la case en zigzag. | 5 s |
| Collines | Un lapin traverse un bout de la case en quatre bonds. | 4,2 s |
| Montagne | Un aigle tourne autour des sommets, son ombre sous lui. | 5 s |
| Lac | Un poisson saute, des ronds s'élargissent où il sort et où il retombe. | 2,8 s |
| Terres désolées | Une boule d'herbes sèches roule et rebondit. | 5 s |

- **Case vide** : une case de ces huit terrains sans site, ennemi, figurine, drapeau ni jeton de ruines. C'est la condition qui donne déjà au
  relief son décor plein (`push_relief`, `occupied`).
- **Une créature à la fois pour deux tuiles** (D2) : les tuiles posées vont par paires, dans l'ordre de la carte ; la dernière reste seule si
  leur nombre est impair. Chaque paire fait sortir une créature toutes les 5 s, sur une de ses cases vides tirée au hasard, jamais deux fois
  de suite la même s'il y en a une autre. Les paires sont décalées entre elles.
- **Hasard** : case, endroit, sens et couleur se calculent à partir de l'heure et de la case. Le générateur de la partie n'est pas touché.

### Brouillard

Les volutes dérivent, la silhouette s'efface à moitié et revient, les yeux regardent à gauche et à droite et clignent. Même brouillard pour
tous les ennemis d'une même pile, teinté comme aujourd'hui (spec 075, C18).

### Dessins refaits

Plaine, désert, marais, terres désolées, lac, mer (les vagues du lac, en eaux profondes), collines (sol et buttes), tour de mage (socle rond), portail (gemme sertie), ruines (un
temple effondré, deux colonnes sous un reste de fronton, le mur du fond percé d'une porte : D7), village (cinq maisons autour d'une place
pavée, le puits au centre : D6), monastère (clocher, rosace, contreforts, cour ; sans croix, deux vitraux à droite, deux potées de
fleurs : D4) et Sombre Terrier (un arbre mort, des galeries entre ses racines : D5). Un dessin nouveau : le monastère incendié (toit
effondré, clocher sans flèche, cloche tombée). Mêmes cadres et mêmes couleurs de fond qu'aujourd'hui.

### Jonctions entre terrains

Entre deux cases voisines de terrains différents, la limite droite disparaît (D8) :

- **Deux sols** : un fondu à cheval sur le bord (D10). Les deux couleurs se mélangent moitié-moitié sur le bord, et chacune reste seule à
  26 unités environ de part et d'autre (une case en fait 173 de large). Le milieu du fondu ondule d'au plus 8 unités autour du bord.
- **Un sol et de l'eau** (lac ou mer) : une rive en pente douce, à peine sinueuse, toujours du côté de l'eau. L'eau s'éclaircit vers le
  bord, avec un filet d'écume ; des pierres, des touffes ou des roseaux selon le sol. Pas de roseaux pour le marais, qui en a déjà (D9), ni
  au bord de la mer.
- **Le lac et la mer** : le même fondu qu'entre deux sols.
- **La mer interdite** par la forme du plateau compte comme de la mer, rivage compris. Elle reste plus sombre, et se fond dans la mer des
  tuiles. Le sol qui la touche a une rive au lieu de sa tranche.
- **Deux cases du même terrain** : rien.
- **Aucune combinaison** : le fondu se calcule. En chaque point, la part d'un sol ne dépend que de la distance aux cases de ce sol ; deux ou
  trois terrains se mélangent donc par la même formule. Une rive ne dépend que de son sol et de son côté (six), et recule toujours de
  8 unités aux sommets, pour se raccorder à la suivante.
- **Rien vers le vide** : ni vers un emplacement où une tuile peut encore venir, ni au bord de l'écran ; la tranche du plateau y reste.

Les traits qui entourent les cases et les tuiles sont allégés pour ne pas recouper les jonctions (D12) : noir à 7 % au lieu de 27 % autour d'une
case, opacité de 35 % au lieu de 100 % autour d'une tuile. L'épaisseur ne change pas.

## Modèle

Termes nouveaux du glossaire (section du code), ajoutés par cette PR :

| Terme | Code | Sens |
|---|---|---|
| Scène (d'une case) | `HexScene` (UI) | Ce qui bouge sur une case : animation de son site, brouillard ou créature. Pas un terme du livret. |
| Créature (d'ambiance) | `Critter` (UI) | Petite bête d'une case vide, sans effet sur la partie ; jamais un ennemi. Pas un terme du livret. |
| Jonction (de terrains) | `TerrainSeam` (UI) | Fondu ou rive entre deux cases voisines de terrains différents. Pas un terme du livret. |

Données nouvelles, toutes dans arcanum-ui :

- **Images** : l'image entière d'un site reste `site/<site>.svg` (animations coupées, fiche d'une unité). Un site animé a en plus
  `site-anime/<site>/fond.svg`, sans ses parties mobiles, et une image par pièce. Le fond sert aussi à l'antre et au Sombre Terrier conquis.
  Le monastère incendié est une image de site de plus, `site/monastery_burned.svg`.
  Créatures : `critter/<créature>/…`. Brouillard : les volutes et la silhouette de `figure/fog.svg`, une image par pièce.
- **Jonctions** : le fondu n'a pas d'image. Chaque case reçoit par-dessus son sol un maillage aux couleurs de ses voisins, plus ou moins
  opaque (`fondu` de la maquette) ; il se calcule une fois par carte, dans le repère du plateau. Les rives ont 66 images,
  `shore/<terrain>/…` : six par sol, six de plus sans roseaux pour la plaine et la forêt au bord de la mer, et l'eau peu profonde du lac et
  de la mer de chaque côté, composées par un script.
- **Pièces** : image, place, rotation, échelle, opacité et part visible. La part visible cache ce qui est sous le sable ou sous l'eau. Ce
  sont des fonctions pures du temps et de la case, comme `hero_parts` (spec #523). Un drapeau est une bande découpée en huit, que le code
  déforme.
- **Application** : rien à retenir d'une image à l'autre ; tout se déduit de l'heure.

## Comportements attendus

### Sites

- **C1** — Chaque site du tableau a une scène ; à 3 s d'écart, au moins une de ses pièces a changé de place, de taille ou d'opacité, sauf les
  yeux, la cloche, l'éclat et le corbeau, souvent au repos, vérifiés pendant leur mouvement (`every_site_moves`).
- **C2** — La spirale du portail fait un tour en 6 s, autour de son centre (`portal_spiral_turns_once_in_six_seconds`).
- **C3** — Les yeux de l'antre sont ouverts la plupart du temps, fermés 0,16 s à chaque clignement ; l'intervalle entre deux clignements
  reste entre 3 et 6 s (`den_eyes_blink_now_and_then`).
- **C4** — Antre et Sombre Terrier conquis : image sans yeux, aucune pièce, animations permises ou non (`conquered_den_has_no_eyes`).
  Donjon conquis : ses yeux restent (`conquered_dungeon_keeps_its_eyes`).
- **C5** — La cloche du monastère se balance 4 s sur 20 (`monastery_bell_swings_now_and_then`). Monastère incendié : image en ruine,
  animations permises ou non, et ses braises au lieu de la cloche (`burned_monastery_lies_in_ruins`).
- **C6** — Deux villages n'ont pas leurs bouffées au même endroit au même instant (`similar_sites_are_out_of_step`).
- **C7** — Le drapeau d'un héros sur un site conquis ondule : sa hampe ne bouge pas, son bord libre si (`hero_flag_waves_from_its_pole`).
- **C8** — Un site d'aventure dont les ennemis sont restés montre ces ennemis à la place du site (spec 044, C41) : aucune scène
  (`no_scene_under_site_enemies`).

### Créatures

- **C9** — À tout instant, au plus une créature par paire de tuiles : une pour deux tuiles, deux pour trois ou quatre
  (`one_critter_for_two_tiles`).
- **C10** — Une créature ne sort que sur une case vide de son terrain, jamais sur la mer (`critters_keep_to_empty_spaces`).
- **C11** — En une minute, chaque paire fait sortir douze créatures, jamais deux de suite sur la même case s'il y en a une autre
  (`critters_move_from_space_to_space`).
- **C12** — Toutes les pièces d'une créature restent dans sa case et le haut de son décor ; au premier et au dernier instant, elle est
  cachée ou transparente (`critters_come_and_go_without_a_jump`).
- **C13** — Pendant qu'elle sort du sable ou de l'eau, rien n'est dessiné sous sa ligne de sol (`emerging_critters_are_cut_at_the_ground`).

### Brouillard

- **C14** — Les pièces du brouillard sont les mêmes pour deux ennemis différents d'une même pile, sur la même case et au même instant
  (`fog_says_nothing_of_the_enemy`).
- **C15** — Chaque brouillard d'une cité bouge à son rythme (`city_fogs_are_out_of_step`).

### Jonctions

- **C19** — Entre deux sols, chacun compte pour moitié le long du bord, à l'ondulation près, et la part de l'un baisse sans remonter quand on
  va vers l'autre (`two_grounds_blend_evenly_across_their_edge`).
- **C20** — Un sol et un lac ou une mer voisins : l'eau peu profonde et la rive du sol, pas de fondu (`water_gets_a_shore`) ; pas de roseaux
  au bord de la mer (`no_reeds_by_the_sea`).
- **C21** — Aucune jonction entre deux cases du même terrain, ni vers un emplacement où une tuile peut encore venir
  (`no_seam_without_a_different_revealed_neighbour`).
- **C22** — De part et d'autre d'un bord, le mélange est le même, aussi près d'un sommet à trois terrains (`blend_is_continuous_across_edges`).
- **C23** — Sols et fondus d'abord, puis l'eau peu profonde, puis les rives (`shores_are_drawn_over_the_blended_grounds`).
- **C24** — Les jonctions sont les mêmes, animations permises ou non (`seams_stay_without_animations`).
- **C25** — Un sol au bord de la mer interdite : une rive, pas de tranche ; au bord du vide : la tranche, pas de rive
  (`shore_replaces_the_slab_by_the_forbidden_sea`).

### Animations coupées, images

- **C16** — Case « Animations » décochée : aucune scène, images entières (le fond pour C4), aucune image redemandée
  (`no_board_animation_when_disabled`, étendu).
- **C17** — Chaque image du plateau, pièces comprises, a son fichier SVG (`every_board_image_exists`, étendu).
- **C18** — Toute pièce dessinée, à n'importe quel instant, fait partie des images chargées d'avance (`every_scene_part_is_preloaded`).
  Origine : spec #523, C5.

### Tests existants modifiés

| Test | Pourquoi |
|---|---|
| `affichage_plateau.rs` : `every_board_image_exists` | compte : 149 images (portail fermé et monastère incendié compris), plus les fonds, les pièces et les 66 images de rives |
| `plateau_isometrique.rs` : `slab_sides_on_open_edges` | la tranche disparaît au bord de la mer interdite (C25) ; autre carte, qui a un bord sud-est sur un emplacement libre |
| `disparition.rs` : `no_board_animation_when_disabled` | vérifie aussi l'absence de scène |

Les tests qui lisent l'image d'un site (`affichage_plateau.rs`, `plateau_isometrique.rs`, `megapole.rs`) gardent leur sens : l'élément debout
porte toujours l'image entière, la scène s'y ajoute. Seuls un antre ou un Sombre Terrier conquis (C4) et un
monastère incendié (C5) changent d'image.

## Cas limites et refus

- **L1** — Un héros entre sur la case d'une créature : elle disparaît aussitôt (`critter_leaves_when_a_hero_arrives`).
- **L2** — Une tuile explorée change les paires : une créature en cours peut disparaître, le nombre de C9 tient toujours
  (`exploring_keeps_one_critter_for_two_tiles`).
- **L3** — Une paire sans case vide : aucune créature, pas d'erreur (`pair_without_empty_space_has_no_critter`).
- **L4** — Fenêtre sans focus : aucune image redemandée (`animation_repaints_only_with_focus`, inchangé).
- **L5** — Une pièce absente ou pas encore chargée : l'image entière du site ou du brouillard ; une créature n'est pas dessinée (vérification
  à l'œil).
- **L6** — La nuit, les pièces prennent la teinte du voile comme le reste du plateau (vérification à l'œil).
- **L7** — Explorer une tuile fait apparaître les jonctions avec ses voisines en même temps qu'elle (`exploring_adds_seams_with_neighbours`).
- **L8** — Une image de rive absente ou pas encore chargée : le bord droit d'aujourd'hui (vérification à l'œil).
- **L9** — Zoom trop petit pour les éléments debout (`OVERLAY_MIN_ZOOM`) : pas de jonctions non plus (`no_seam_when_zoomed_out`).

## Interactions avec l'existant

| Point | Question | Cas |
|---|---|---|
| Boutons et pastilles | Ils restent au-dessus des scènes ; une créature ne se survole pas et ne se clique pas | vérification à l'œil |
| Décor de relief | Une créature passe devant le décor de sa case, derrière ce qui se tient sur les cases plus au sud | vérification à l'œil |
| Trait, surbrillance et marques d'une case | Le trait, la case survolée et les cases à portée gardent leur hexagone droit, par-dessus les jonctions | vérification à l'œil |
| Fiche d'une unité | Ses petites icônes de site prennent les dessins refaits | vérification à l'œil |
| Temps de calcul | Le plateau est déjà redessiné 30 fois par seconde au plus (spec 075, L7) ; les pièces s'y ajoutent | A1 |

Non concernés : nombre de joueurs, ordinateur, retour en arrière, sauvegarde, tutoriel.

### Critères mesurés

- **A1** — Plateau de Conquête entièrement révélé, en `--release` : préparer et peindre une image prend au plus 2 ms de plus qu'avec les
  animations coupées, moyenne sur 300 images.
- **A2** — Même plateau, animations coupées : les jonctions ajoutent au plus 1 ms par image.

## Interface

- **Scènes des sites** (C1 à C8 ; carte et Boucliers de `PlayerView`), **créatures** (C9 à C13 ; carte, figurines et jetons de
  `PlayerView`), **brouillard** (C14, C15 ; `BoardInput::face_down_defenders`).
- **Jonctions** (C19 à C25 ; carte de `PlayerView`) : peintes avec le sol, sous le voile de nuit et sous les éléments debout.
- **Dessins refaits et jonctions** : vérification à l'œil, d'après la maquette, aux zooms 22, 40, 60 et 90.

**Ergonomie** (`docs/ergonomie.md`) : G8 (le brouillard ne trahit rien), G9 (les animations se coupent et n'empêchent rien), M2 (rien n'est
dit par la seule animation : un site conquis porte aussi son drapeau). Le trait léger garde les cases faciles à compter, même entre deux
prairies. **Exception à M1** (« moins d'une seconde ») : ces mouvements ne
montrent aucun changement ; ils restent discrets, et D2 limite le nombre de créatures.

**Parties préparées** : aucune nouvelle. `vitrine-plateau` (grand plateau, cité), `forteresse` (brouillard), `monastere` (cloche, puis
incendie), `donjon`,
`sombre-terrier`, `clairiere`, `cite-cinq-defenseurs` (cinq brouillards), `megapole` (drapeaux des deux moitiés).

## Découpage

Trois fils d'implémentation (`docs/methode.md`), les jonctions s'étant ajoutées aux deux prévus :

1. Les dessins refaits et le générateur : les scripts de la maquette deviennent ceux de ces images dans `scripts/figurines/`, avec les README
   des dossiers d'images à jour.
2. Les jonctions, les rives et le trait léger (C19 à C25, L7 à L9, A2).
3. Les scènes, les créatures et le brouillard (le reste).

## Hors périmètre

- La mer : elle borde tout le plateau, et la faire bouger attirerait l'œil hors du jeu. Seuls son dessin et son rivage changent.
- Les monstres (issue #4), l'écran de combat, la page web.
- Le son.

## Questions ouvertes

Aucune.

## Décisions

- **D1** (Mathieu, 2027-01-01) — Variantes A de l'aperçu partout, et dessins refaits acceptés. Cas C1 à C15.
- **D2** (Mathieu, 2027-01-01) — Une créature à la fois pour deux tuiles : plus de vie qu'une seule pour tout le plateau, sans trop distraire.
  Cas C9, C11.
- **D3** (Mathieu, 2027-01-01) — Le brouillard des monstres cachés s'anime aussi. Cas C14, C15.
- **D4** (Mathieu, 2027-01-01) — Nouveau monastère, sans croix, avec deux vitraux sur la façade de droite et deux potées de fleurs.
- **D5** (Mathieu, 2027-01-01) — Sombre Terrier : l'arbre mort (`racines` dans la maquette), parmi trois propositions (gouffre bordé de côtes géantes, ruche de cire).
- **D6** (Mathieu, 2027-01-01) — Village redessiné autour d'une place, le puits au centre ; dessin propre au monastère incendié. Cas C5.
- **D7** (Mathieu, 2027-01-01) — Ruines : le temple effondré (`temple` dans la maquette), plutôt que la tête de colosse ; les
  premières ruines refaites juraient avec les autres bâtiments.
- **D8** (Mathieu, 2027-01-01) — Jonctions entre terrains plutôt qu'une rupture nette, peu sinueuses et en pente douce au bord du lac,
  étendues aux huit terrains. Elles ne dépendent que de leurs deux terrains, pour éviter la combinatoire. Cas C19 à C24.
- **D9** (Mathieu, 2027-01-02) — Entre deux sols, une transition à sens unique : quand chacun débordait sur l'autre, on voyait dans l'ordre le
  terrain de droite, celui de gauche, puis de nouveau celui de droite. Pas de roseaux entre le marais et le lac. Cas C19.
- **D10** (Mathieu, 2027-01-02) — Le fondu est centré sur le bord et plus large : un sol qui déborde seul semblait empiéter sur la case
  voisine. Cas C19, C22.
- **D11** (Mathieu, 2027-01-02) — Un rivage aussi au bord de la mer. Cas C20, C25.
- **D12** (Mathieu, 2027-01-02) — Trait léger autour des cases et des tuiles, parmi trois propositions (trait d'aujourd'hui, aucun trait) : il
  ne coupe pas les fondus et laisse compter les cases.
