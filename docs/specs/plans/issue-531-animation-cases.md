# Plan de développement — spec #531 Cases animées et dessins refaits

- Statut : découpage de la spec validée (Mathieu, 2027-01-02).
- Spec : [`issue-531-animation-cases.md`](../issue-531-animation-cases.md). Branche : `feature/531-animation-cases`.
- Méthode : celle de `CLAUDE.md` (tests rouges, code minimal, refactor ; `scripts/verifier.sh` vert avant chaque push).

## Découpage en PR et en fils

Une seule PR (532), trois fils successifs sur la même branche, un par étape. La PR reste en brouillon jusqu'au dernier, suivi d'une
relecture par un fil neuf.

## Étapes

| # | Étape | Cas | Fichiers | État |
|---|---|---|---|---|
| 1 | Dessins refaits et générateurs | C5 (l'image), C17 (son compte) | `assets/images/`, `scripts/figurines/`, `board/images.rs`, `board/overlays.rs` | faite |
| 2 | Jonctions, rives, trait léger | C19 à C25, L7 à L9, A2 | `board/seams.rs`, `board/screen.rs`, `app/board.rs`, `assets/images/shore/`, `scripts/figurines/rives.js` | faite |
| 3 | Scènes, créatures, brouillard | C1 à C18, L1 à L6, A1 | `board/scene.rs`, `site_scenes.rs`, `fog.rs`, `critters.rs`, `app/board.rs`, `assets/images/site-anime/`, `critter/`, `figure-fog/`, `scripts/figurines/pieces.js` | faite |

## Notes de fils et mesures intermédiaires

### Fil 1 : dessins et générateurs (étape 1)

Fait : les dessins de la section « Dessins refaits » de la spec et `site/monastery_burned.svg`, affiché dès que le Bouclier est posé
(`MONASTERY_BURNED_IMAGE`). Les tracés sont ceux de la maquette, comparés par script, sauf :

- `hills_clear` garde exactement les buttes de `hills` qui restent ; dans la maquette, leur hauteur changeait d'une variante à l'autre ;
- la gemme du portail fermé (`portal_closed`, spec #439, absent de la maquette) est sertie comme celle du portail ouvert ;
- les images entières montrent les pièces au repos : cloche droite, yeux ouverts, corbeau perché, quelques bouffées de fumée, braises.

Générateurs : `sols.js` (sols et buttes des collines), `batiments.js` (village, monastères, Sombre Terrier, ruines), `sites.py` (les autres
sites, dont la tour de mage et le portail), `relief.py` (forêt et montagne).

**Ce que les fils 2 et 3 doivent savoir**

- La maquette est **déjà fusionnée** dans la branche, puis `build.js`, `page.html` et `jonctions.js` y ont été retirés : une nouvelle fusion
  ne les ramènerait pas. Les lire sur sa branche :
  `git show origin/maquette/531-animation-cases:scripts/figurines/maquette-cases/jonctions.js` (fil 2 : `fondu`, rives) et `…/page.html`
  (fil 3 : `site`, `bete`, `brume`). Pour l'ouvrir, un `git worktree` de cette branche : `build.js` lit les anciens SVG.
- Fil 2 : les sols ont encore le trait de 27 % et la tranche au bord de la mer interdite. Le bord de la mer des tuiles reste net, la mer
  interdite étant plus sombre.
- Fil 3 : dans `batiments.js`, chaque dessin est une fonction de ses pièces (`PIECES`). L'appeler avec des pièces vides (`{a: '', b: ''}`)
  donne le `fond.svg` ; les tracés de `PIECES` donnent les images des pièces. Les sites de `sites.py` ne sont pas découpés ainsi : `build.js`
  de la maquette dit quels éléments y retirer. Compléter `burned_monastery_lies_in_ruins` avec les braises.
- Compte de `every_board_image_exists` : 149 (147 au moment de la spec, plus le portail fermé et le monastère incendié).

Rouge vu : 2 failed (`burned_monastery_lies_in_ruins`, `every_board_image_exists`).

### Fil 2 : jonctions, rives, trait léger (étape 2)

Fait : C19 à C25, L7 à L9, A2. Le fondu, calculé, est dans `board/seams.rs` ; les 66 rives viennent de `scripts/figurines/rives.js`,
comparées à la maquette image par image (aucun pixel différent). À relancer après un changement de `sols.js` ou de `relief.py` : une rive
reprend le dessin de son sol.

Choix faits en codant, sans changer le rendu de la maquette :

- **Un trait par bord** : chaque bord n'est tracé qu'une fois (`BoardScreen::edges`, `TileOutline::own`). Deux traits à 7 % l'un sur
  l'autre en feraient 13 %, et deux contours de tuile à 35 %, 58 %. La maquette doublait le contour entre deux tuiles ; le jeu s'en tient aux
  35 % de D12.
- **Aplat sous les sols** (`ground_mesh`) : sans le trait foncé, le fond gris se voyait entre deux images aux bords lissés.
- **Ondulation** ramenée à 8 unités au plus dans toutes les directions, comme le dit la spec ; la formule de la maquette allait jusqu'à 11.
- **Mer interdite** : sa teinte sombre se fond dans la mer des tuiles ; son eau peu profonde garde la couleur de celle des tuiles, pour que le
  rivage ne change pas de ton le long de la côte.
- `terrain_color` de la forêt est maintenant celle de son image (`#2F6A30`), que le fondu reprend.
- La tranche garde son trait de 27 % : elle n'entoure pas une case.

**A2** : vingt tuiles, zone de 1500 x 800, `--release`, 300 images avec et 300 sans jonctions, sans fenêtre ni carte graphique (préparer,
peindre, découper en triangles) : + 0,70 ms au zoom 32, + 0,77 ms au zoom 40, + 0,53 ms au zoom 60, pour 1 ms permise. Mesure faite par un
test provisoire, non gardé.

**Ce que le fil 3 doit savoir**

- `ImageId` accepte un sous-dossier (`ImageId::new("shore/plains", "ne")`) : utile pour `site-anime/<site>/`.
- `board_images` compte 215 images, rives comprises.
- Ordre de peinture du sol dans `paint` : aplat, mer interdite, tranches, sols, jonctions, traits, voile de nuit. Les scènes viennent après,
  avec les éléments debout.
- Pour mesurer A1, alterner par séries de 100 images avec et sans animations : une image sur deux, une mesure est montée à 13 ms. Cause
  non cherchée ; peut-être egui qui recharge les images SVG qu'une image affichée n'a pas demandées.
- La maquette reste à garder pour les gestes (`page.html`).

Rouge vu : 15 failed (les 13 tests de `jonctions.rs`, `slab_sides_on_open_edges`, `every_board_image_exists`), puis deux tests des fondus gardés
écrits avec leur code (`kept_blends_follow_the_map`, `kept_blends_follow_the_shape`), éprouvés en retirant leur condition.

### Fil 3 : scènes, créatures, brouillard (étape 3)

Fait : C1 à C18, L1 à L6, A1. Les fonds et les pièces (79 images) viennent de `scripts/figurines/pieces.js`, à relancer après
`batiments.js` ou `sites.py`. `board_images` compte 294 images. Les gestes sont ceux de la maquette, sauf :

- **Scorpion et œil du marais** : ils sortent de plus profond, pour être entièrement cachés au début et à la fin (C12).
- **Lapin** : ses deux chemins de côté sont rapprochés de quelques unités, pour que son ombre reste dans la case.
- **Boule d'herbes** : sa traînée n'apparaît qu'une fois le bord passé.
- **Papillon et aigle** : un peu plus vifs (1,1 et 1,3 fois), pour tenir dans leurs 5 s, comme sur le petit plateau de la maquette.
- **Yeux du brouillard** : teintés à la couleur de la pile comme aujourd'hui (spec 075, C18) ; la maquette les laissait blancs.

Choix faits en codant :

- **Tirage des créatures** : chaque case tire un rang par sortie. Un héros qui bouge ne change donc que les sorties de la case qu'il prend ou
  libère ; s'il entre sur la case d'une créature, elle disparaît et une autre peut apparaître ailleurs au milieu de son geste.
- **C1** précisée dans la spec : les yeux, souvent ouverts aux deux instants, se vérifient pendant un clignement, comme la cloche.
- **`scenes_animated`** s'ajoute à `board_animated`, qui ne change pas (L4) : le plateau vit aussi sans figurine, par exemple pour un héros
  éliminé (spec #439).
- **Chargement** (C18) : les fichiers sont lus une fois pour toutes ; une pièce qui apparaît est ensuite convertie dans l'image même.

**A1** : carte de vingt tuiles, fenêtre de 1600 x 900, `--release`, sans carte graphique (préparer, peindre, découper en triangles), séries de
100 images en alternance, après la première : 6,93 ms avec animations, 6,57 ms sans, soit + 0,36 ms pour 2 ms permises. La première série
après l'ouverture porte le chargement des images (deux images de 80 à 130 ms, une seule fois). Test provisoire, non gardé.

**Test ancien modifié** : `hero_breathing_is_periodic_and_alone` (spec 075, C34) supposait que seul le héros bouge. Il vérifie toujours que les
autres éléments debout restent à leur place, mais sans comparer les créatures ni les scènes, que cette spec anime.

Rouge vu : 25 failed. Deux tests complétés en éprouvant les conditions : `only_a_hidden_enemy_has_a_moving_fog` (ajouté) et
`pair_without_empty_space_has_no_critter` (trois et quatre cases vides).
