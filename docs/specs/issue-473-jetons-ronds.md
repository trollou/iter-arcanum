# #473 — Jetons, cristaux et dés de mana reconnaissables

- Statut : implémentée (validée par Mathieu, 2026-12-30, D1 à D6)
- Issue : #473 (milestone v0.7.0)
- Dépend de : spec 071 (icônes, C1, C6, C7), spec 073 (boutons d'effet), spec #98 (mana posé, Q3), spec #11 (titre du bloc renforcé,
  en-tête des cartes), spec #10 (Source dans la barre du haut), spec 022 (C29, ligne de la zone de jeu ; dés pris), issue #417 (fiche d'unité)
- Livret : aucune règle nouvelle ; MKUE p. 5, « Using Mana » et « Gain » (ce qui distingue dé, jeton et cristal)
- Crates touchées : arcanum-ui ; `assets/images/ui/` ; `assets/i18n/`
- Maquette : branche `maquette/473-jetons-ronds` (dessins, code complet et tests adaptés ; `scripts/verifier.sh` vert)
- Sans objet : Actions et événements, Information cachée, Raccourcis clavier, Critères mesurés

## Objectif

Un jeton de mana, un cristal et un dé se reconnaissent à leur forme, la même partout dans le jeu : une pièce ronde, un cristal
taillé, un cube. Un débutant voit ainsi ce qu'il garde (cristal) et ce qu'il perd à la fin du tour (jeton).

![Maquette](images/issue-473-jetons-ronds/maquette.png)

## Règles

Aucune règle ne change. Il n'existe de cristal que des quatre couleurs de base ; un jeton ou un dé peut aussi être or ou noir
(spec 025).

## Modèle

Aucune donnée nouvelle dans la partie. Côté écran :

- **Image d'un jeton** : `token_image(ManaColor)`, six fichiers `token_<couleur>.svg` ; `TOKEN_EMPTY_IMAGE` (`token_empty.svg`), un
  rond en pointillés, pour un jeton de couleur libre.
- **Image d'un dé** : `die_image(ManaColor)`, six fichiers `die_<couleur>.svg` : un cube en relief, sans point (D4).
- **Image d'un cristal** : `crystal_image(BasicColor)`, dessin inchangé. `crystal_gold.svg` et `crystal_black.svg`, qui ne servaient
  qu'aux jetons, sont supprimés.
- **Visage d'un effet** (`EffectFace`) : `Token { color, label }` à côté de `Crystal { color, label }`, aujourd'hui confondus.
- **Repère du mana posé** (`MANA_MARK`) : le caractère que l'écran remplace, dans `PlayedLine::text`, par l'icône de chaque mana de
  `PlayedLine::mana`.

## Comportements attendus

- **C1** — Chaque jeton (six couleurs et couleur libre), chaque dé (six couleurs) et chaque cristal (quatre couleurs et emplacement
  vide) a son image dans `ui/`, soit 55 images au lieu de 44 ; aucune n'est commune à deux d'entre eux
  (`every_icon_image_exists`, modifié ; `tokens_dice_and_crystals_have_distinct_images`).
- **C2** — Étant donné Concentration en main, ses trois boutons de base ont pour visage un jeton bleu, blanc et rouge
  (`EffectFace::Token`), au texte de repli inchangé, « Jeton bleu » (`concentration_faces_are_tokens`).
- **C3** — Étant donné Cristallisation en main, ses boutons gardent un visage de cristal (`EffectFace::Crystal`) ; de même le
  cristal pris par Source gelée (`paid_option_in_basic_block` de `panneaux.rs`,
  `end_turn_explains_the_frozen_crystal` de `competition.rs`).
- **C4** — La fiche des Illusionnistes montre un cristal blanc ; celle des Herboristes, dont la troisième capacité donne un jeton
  vert, un jeton vert (`unit_face_tells_tokens_from_crystals`).
- **C5** — Une carte renforcée par un dé, un cristal ou un jeton a une seule forme de ligne : « Marche (renforcée avec ▢) :
  Mouvement 4 », où ▢ est `MANA_MARK`, et `mana` porte la sorte et la couleur payées (`strong_line_leaves_room_for_the_mana_icon`).
  Remplace le C29 de la spec 022.
- **C6** — Une carte renforcée sans mana posé (anneau, Invocation, Polarisation, dé volé) garde sa ligne actuelle, sans repère.

- **C7** — Après avoir renforcé Marche avec le dé vert, la Source range ce dé dans `taken`, avec son infobulle « pris ce tour, relancé à
  la fin du tour », et n'a plus de titre de groupe pour les dés pris (tests actuels d'`effets_renforces.rs` et `cartes_de_mana.rs`).

### Tests existants modifiés

- `effets_renforces.rs` et `cartes_de_mana.rs` : l'assertion sur `taken_title` (« pris : ») disparaît avec le champ (C7).
- `icones.rs`, `every_icon_image_exists` : le compte passe de 44 à 55 (C1).
- `cartes_de_mana.rs` et `panneaux.rs` : les visages de Concentration sont des jetons, plus des cristaux (C2).
- `effets_renforces.rs`, `zone_de_jeu.rs` et `cartes_de_mana.rs` : les lignes « (renforcée, dé vert) », « cristal bleu », « jeton
  bleu » deviennent « (renforcée avec ▢) » (C5) ; la sorte et la couleur se vérifient dans `mana`.

## Cas limites et refus

- **L1** — Sans fichier d'image : un rond cerclé pour un jeton, un losange pour un cristal, un carré arrondi pour un dé.

## Interactions avec l'existant

| Point | Question | Cas |
|---|---|---|
| Nombre de joueurs | L'encart d'un autre joueur, le tour d'un ordinateur et la fenêtre du tour précédent utilisent les mêmes dessins | vérification à l'œil |

Non concernés : ordinateur, retour en arrière, sauvegarde, tutoriel (aucun texte ni étape ne décrit la forme), temps de calcul.

## Libellés (i18n)

| Clé | fr | en | Paramètres |
|---|---|---|---|
| `play_area.line_strong` (nouvelle) | {card} (renforcée avec {mana}) : {effect} | {card} (powered with {mana}): {effect} | `card`, `mana` (`MANA_MARK`), `effect` |

`play_area.line_strong_die`, `line_strong_crystal` et `line_strong_token` sont supprimées, ainsi que `source.taken` (« pris : », C7).

## Interface

Purement visuel (vérification à l'œil, ADR 0006), sauf C2 à C7.

**Jeton rond** :

- ligne « Jetons : » de la zone de jeu, disponibles puis dépensés en grisé (remplace le C7 de la spec 071) ;
- boutons d'effet et fiches d'unité qui donnent un jeton ; deux ronds en pointillés pour « deux jetons au choix » (Mages d'Altem) ;
- choix des couleurs des Mages d'Altem et de Rituel de sang renforcé ;
- **mana à payer**, au lieu de la pastille unie : à côté de « Renforcé » (D3), devant une option payante, une capacité d'unité, le nom
  renforcé d'un sort (sa couleur puis le noir), le bouton « Renforcer ».

**Cristal** : le choix d'un cristal (dé or d'une récompense, cristaux perdus par les autres joueurs) montre des cristaux, plus des
pastilles ; le cristal gagné par un ordinateur, qui vole vers son inventaire, aussi (D1).

**Dé**, un seul dessin (D4) : la Source (épuisés en grisé), les dés pris, le mana posé. Un dé pris ce tour
(ou mis sur une couleur, ou gardé avec Puits de mana, même groupe qu'aujourd'hui) est pâli et coché d'un trait doré, son nom barré, à la
suite des dés libres ; « pris : » et le rond cerclé d'or disparaissent, l'infobulle reste (D6). La coche est tracée, pas écrite.

**Mana posé** (`PaidMana`) sur la miniature d'une carte jouée : l'image du dé, du cristal ou du jeton, sur un fond sombre qui la détache
de l'illustration (D1). Remplace la Q3 de la spec #98. La même icône suit « renforcée avec » dans le texte (C5, D2).

**En-tête des cartes** (main et fenêtres) : plus de pastille ; le nom d'une action ou d'un sort s'écrit dans sa couleur, celle des mots de
couleur (`mana_text_color`), et celui d'un artefact en gris clair, pour ne pas le confondre avec une carte blanche (D5).

**Parties préparées** (existantes) : `combat-deux-ennemis` (Concentration), `ruines-autel` (Endurance payée par le jeton, puis par le
cristal ; Marche par le dé), `sorts-cibles` (jetons noirs, sorts, dé noir), `donjon` (jeton or), `artefacts` (noms en gris),
`sombre-terrier` (choix du cristal), `actions-avancees-mana` (fenêtre de Rituel de sang).

## Docs à mettre à jour à l'implémentation

Spec 022 (C29, dés pris), spec #10 (C1, libellé `source.taken`), spec 071 (C1, C7), spec 073 (tableau des boutons), spec #11 (pastilles), spec #32 (en-tête des cartes), spec #98 (Q3), `docs/glossaire.md` (Mana posé),
`docs/architecture.md` (`icons.rs`).

## Hors périmètre

- Les effets écrits en toutes lettres (« Jeton et cristal rouge », boutons du choix du mana à payer) : les mots les distinguent déjà.
- Les pastilles du jeton de ruines, sur le plateau : elles donnent la couleur de l'autel, pas un jeton gagné.

## Questions ouvertes

Aucune.

## Décisions

- **D1** (Mathieu, 2026-12-30) — Sur une carte de la zone de jeu, le mana d'un cristal a la forme des cristaux, plus un losange.
  Étendu par le fil au cristal gagné par un ordinateur, seul autre losange du jeu.
- **D2** (Mathieu, 2026-12-30) — « (renforcée avec » et l'icône du dé, du cristal ou du jeton, au lieu de « (renforcée, jeton bleu) ».
- **D3** (Mathieu, 2026-12-30) — L'icône du jeton à côté de « Renforcé ». Étendu par le fil à tout mana à payer.
- **D4** (Mathieu, 2026-12-30) — Une seule icône de dé dans tout le jeu, plus réaliste qu'un carré, sans point au centre.
- **D5** (Mathieu, 2026-12-30) — Le nom des cartes en couleur, sans pastille ; les artefacts en gris clair.
- **D6** (Mathieu, 2026-12-30) — Un dé pris est pâli, coché et barré, sans « pris : » (variante C des trois proposées).
