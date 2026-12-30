# #473 — Jetons de mana ronds

- Statut : à valider
- Issue : #473 (milestone v0.7.0)
- Dépend de : spec 071 (icônes, C1, C6, C7), spec 073 (boutons d'effet), spec #98 (mana posé, Q3), issue #417 (fiche d'unité)
- Livret : aucune règle nouvelle ; MKUE p. 5, « Using Mana » et « Gain » (ce qui distingue un jeton d'un cristal)
- Crates touchées : arcanum-ui ; `assets/images/ui/`
- Maquette : branche `maquette/473-jetons-ronds` (dessins, code complet et tests adaptés ; `scripts/verifier.sh` vert)
- Sans objet : Actions et événements, Information cachée, Raccourcis clavier, Critères mesurés, Libellés (aucune clé nouvelle ni modifiée)

## Objectif

Un jeton de mana et un cristal se reconnaissent à leur forme, partout dans le jeu : le cristal garde son dessin, le jeton
devient un rond. Un débutant voit ainsi ce qu'il garde (cristal) et ce qu'il perd à la fin du tour (jeton).

![Maquette](images/issue-473-jetons-ronds/maquette.png)

## Règles

Aucune règle ne change. Il n'existe de cristal que des quatre couleurs de base ; un jeton peut aussi être or ou noir (spec 025).

## Modèle

Aucune donnée nouvelle dans la partie. Côté écran :

- **Image d'un jeton** : `token_image(ManaColor)`, six fichiers `token_<couleur>.svg` : une pièce ronde à bord biseauté et
  centre plus clair, aux couleurs exactes des cristaux. `TOKEN_EMPTY_IMAGE` (`token_empty.svg`), un rond en pointillés, pour
  un jeton de couleur libre.
- **Image d'un cristal** : `crystal_image(BasicColor)`. `crystal_gold.svg` et `crystal_black.svg`, qui ne servaient qu'aux
  jetons, sont supprimés.
- **Visage d'un effet** (`EffectFace`) : `Token { color, label }` à côté de `Crystal { color, label }`, aujourd'hui confondus.

## Comportements attendus

- **C1** — Chaque jeton (six couleurs et couleur libre) et chaque cristal (quatre couleurs et emplacement vide) a son image dans
  `ui/`, soit 49 images au lieu de 44 ; aucune image n'est commune à un jeton et à un cristal (`every_icon_image_exists`,
  modifié ; `tokens_and_crystals_have_distinct_images`).
- **C2** — Étant donné Concentration en main, ses trois boutons de base ont pour visage un jeton bleu, blanc et rouge
  (`EffectFace::Token`), au texte de repli inchangé, « Jeton bleu » (`concentration_faces_are_tokens`).
- **C3** — Étant donné Cristallisation en main, ses boutons gardent un visage de cristal (`EffectFace::Crystal`) ; de même le
  cristal pris par Source gelée (tests actuels de `panneaux.rs`).
- **C4** — La fiche des Illusionnistes montre un cristal blanc ; celle des Herboristes, dont la troisième capacité donne un jeton
  vert, un jeton vert (`unit_face_tells_tokens_from_crystals`).

### Tests existants modifiés

- `crates/arcanum-ui/tests/icones.rs`, `every_icon_image_exists` : le compte passe de 44 à 49 (C1).
- `crates/arcanum-ui/tests/cartes_de_mana.rs` et `panneaux.rs` : les visages de Concentration sont des jetons, plus des cristaux (C2).

## Cas limites et refus

- **L1** — Sans fichier d'image : un rond plein de la couleur pour un jeton, un losange pour un cristal, comme aujourd'hui.

## Interactions avec l'existant

| Point | Question | Cas |
|---|---|---|
| Nombre de joueurs | L'encart d'un autre joueur et le tour d'un ordinateur utilisent les mêmes dessins | vérification à l'œil |

Non concernés : ordinateur, retour en arrière, sauvegarde, tutoriel (aucun texte ni étape ne décrit la forme), temps de calcul.

## Interface

Tout est purement visuel (vérification à l'œil, ADR 0006), sauf les visages des effets (C2 à C4). Le jeton est rond :

- **Zone de jeu**, ligne « Jetons : », disponibles puis dépensés en grisé (`TokenLine`). Remplace le C7 de la spec 071.
- **Boutons d'effet** des cartes et des unités qui donnent un jeton (`EffectFace::Token`).
- **Fiche d'une unité** : jeton de couleur, et deux ronds en pointillés pour « deux jetons au choix » (Mages d'Altem).
- **Choix des couleurs** des Mages d'Altem et de Rituel de sang renforcé : les images des jetons, au lieu de pastilles unies.
- **Mana posé** sur une carte jouée (`PaidMana`) : l'image du jeton, et celle du cristal au lieu du losange (D1), sur un fond sombre
  qui les détache de l'illustration ; le carré reste au dé. Remplace la Q3 de la spec #98.
- **Cristal gagné par un ordinateur**, qui vole vers son inventaire : l'image du cristal au lieu du losange (D1).

La **pastille unie** (couleur d'une carte, mana à payer) reste un petit disque plat, sans bord biseauté, plus petit qu'un jeton : elle
ne désigne ni un jeton ni un cristal, puisqu'on la paie avec l'un, l'autre ou un dé.

**Parties préparées** (existantes) : `combat-deux-ennemis` (Concentration), `ruines-autel` (Endurance payée par le jeton, puis par le
cristal), `sorts-cibles` (jetons noirs), `donjon` (jeton or), `actions-avancees-mana` (fenêtre de Rituel de sang).

## Docs à mettre à jour à l'implémentation

Spec 071 (C7), spec 073 (tableau des boutons), spec #98 (Q3), `docs/glossaire.md` (Mana posé), `docs/architecture.md` (`icons.rs`).

## Hors périmètre

- Les effets écrits en toutes lettres (« Jeton et cristal rouge », boutons du choix du mana à payer) : les mots les distinguent déjà.
- Les pastilles du jeton de ruines, sur le plateau : elles donnent la couleur de l'autel, pas un jeton gagné.

## Questions ouvertes

- **Q1** — La pastille unie (couleur de carte, mana à payer) reste-t-elle un disque plat ? Proposition : oui, le bord biseauté du jeton
  suffit à les distinguer sur la maquette.

## Décisions

- **D1** (Mathieu, 2026-12-30) — Sur une carte de la zone de jeu, le mana d'un cristal a la forme des cristaux, plus un losange.
  Étendu par le fil au cristal gagné par un ordinateur, seul autre losange du jeu.
