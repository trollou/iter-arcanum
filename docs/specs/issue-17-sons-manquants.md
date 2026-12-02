# #17 — Sons manquants

- Statut : à valider
- Issue : #17 (milestone v0.2.0)
- Dépend de : spec 081 (Audio), spec #70 (licences des sons)
- Livret : aucune règle de jeu ; les événements sonorisés renvoient à leur spec (041 village et monastère, 042 soin des
  unités, 043 sorts, 063 cités)
- Crates touchées : arcanum-audio (effets, musique, ambiances, directeur), arcanum-ui (situation sonore, clics),
  assets/sounds/

## Objectif

Compléter la mise en son de la spec 081 avec les huit manques relevés par Mathieu (issue #17) : fin de tour, fin de
manche, clic sur les boutons, soin, achat (carte, sort, comme le recrutement), village pillé et monastère incendié, une
ambiance selon le terrain, et une musique propre au combat d'une cité. Tout reste dans le cadre de la spec 081 :
le son n'entend que les événements filtrés du joueur humain (sauf les clics, qui viennent de l'écran), mêmes règles de
lecture (un effet une fois par image, quatre au plus, variantes à tour de rôle), mêmes licences, mêmes volumes.

## Règles

Aucune règle du livret. Chaque son suit un événement déjà produit par le moteur ; aucune action ni aucun événement
nouveau dans arcanum-core.

- **Ce que la spec 081 excluait** (spec 081, Hors périmètre : « Sons d'interface (clics, survol) ») : les clics entrent
  ici, à la demande de Mathieu (issue #17). Le survol reste muet.
- **Licences** (spec #70, Q5 ; `assets/sounds/LICENSES.md`) : CC0, CC BY 3.0 ou 4.0, CC BY-SA 3.0 ou 4.0, OGA-BY 3.0,
  jamais NC, Sampling+ ni Pixabay. Une ligne par fichier, vérifiée par `every_sound_has_a_permitted_license`.
- **Niveau** : effets à environ −16 LUFS (`ffmpeg -af ebur128`), comme les effets en place ; un son faible est remonté
  et la modification notée dans `LICENSES.md`.
- **Choix des sons** : par la planche d'écoute (`scripts/sons/README.md`), au fil d'implémentation, après les tests
  rouges ; Mathieu écoute et coche. La description voulue de chaque son (Q9) est fixée ici, pour ne pas choisir à
  l'aveugle (leçon de la spec 081).

## Modèle

Termes du glossaire : manche, tour, soin, Blessure, offre, recruter, piller (village), incendier (monastère), terrain,
cité, assaut. Aucun terme nouveau.

Rien de nouveau dans l'état de la partie. Dans arcanum-audio :

- `Cue` gagne `TurnEnd`, `Click`, `Heal`, `Burn` (et `Plunder` si Q7 les sépare). Pas de `RoundEnd` : le coq ou le
  hibou marque déjà la fin de la manche (Q2). L'achat **réutilise**
  `Recruit` (« idem recrutement », Q6) : pas de fichier nouveau.
- `Music` gagne `CityCombat` (`music/city_combat.ogg`).
- `Ambience` gagne une ambiance par groupe de terrains (Q1), par exemple `Forest`, `Swamp`, `Arid` ; `Day` reste celle
  des plaines et collines.
- `SoundSituation` porte ce qu'il faut pour choisir les deux : `Exploration` et `Combat` gagnent le terrain de la case
  du héros (groupé), et `Combat` sait si le combat est l'assaut d'une cité. `situation_of` (arcanum-ui) le lit dans la
  vue : terrain de la case du héros sur le plateau, site `City(_)` sur cette case pendant le combat (le héros entre dans
  la cité pour l'assaut, `AssaultStarted { site, from }`, spec 062).

## Effets sonores ajoutés

Même table que la spec 081 (événements filtrés de `PlayerId::SOLO`), à la suite des effets existants. L'ordre de la
table fait la priorité quand une image a plus de quatre effets (spec 081, C15) : les nouveaux passent **après** les
effets existants, sauf `Click`, qui passe en dernier.

| Effet (`Cue`) | Événement | Son voulu (Q9) | Remarque |
|---|---|---|---|
| `TurnEnd` | `TurnEnded` du joueur | page qui se tourne, discret | Q3 : muet quand `RoundEnded` suit dans la même image : la fin de manche n'a que le coq ou le hibou (Q2). |
| `Heal` | `WoundsHealed`, `UnitHealed` | carillon doux, souffle apaisé | Soin du héros (Blessures de la main) ou d'une unité, quelle que soit sa source (carte, achat de soin au village, Q5). `HealingBought` seul ne sonne pas : il achète des points, le soin suit. |
| `Recruit` (existant) | + `AdvancedActionBought`, `SpellBought`, `ArtifactBought` | pièces (son en place) | Q6 (tranchée) : même son que le recrutement, pour tout achat avec de l'influence. Une carte **gagnée** sans achat (`OfferCardGained`, récompense) reste muette. |
| `Burn` | `MonasteryBurned`, `VillagePlundered` | flammes qui prennent | Q7 : un seul son pour les deux, ou deux. Monastère : à la victoire sur son gardien (`MonasteryBurned`), pas au début (`MonasteryBurnStarted`, déjà suivi de `CombatStart`). |
| `Click` | aucun : un bouton cliqué dans l'écran | clic de bois ou de parchemin, très court | Q4. Vient d'arcanum-ui, pas d'un événement (détail plus bas). |

**Les clics (Q4)** : arcanum-ui signale au directeur chaque clic de bouton (`Button::clicked()` d'egui) de l'image ;
le directeur joue `Click` une fois par image au plus, dans la catégorie Effets (son volume). Recommandation : tous les
boutons (plateau, combat, fenêtres, menus, écran de lancement), pas les raccourcis clavier, pas le survol ni les cases
du plateau. Un clic qui produit un autre effet dans la même image (Recruter → `Recruit`) ne donne que l'autre effet,
pour ne pas empiler deux sons sur un même geste.

**Gain de niveau revu** (Mathieu, 2026-12-02) : `effects/level_up.ogg` (« LevelUp Sound Atmospheric ») est trop long
et trop monotone. La planche d'écoute propose des remplaçants pour `LevelUp` (même événement `LevelGained`) : courts
(2 s au plus), montants, avec du relief (arpège ou fanfare brève), distincts de `Conquest`. Seul le fichier change.

## Musique et ambiance

| Ce que montre l'écran | Musique | Ambiance |
|---|---|---|
| Exploration, Jour | `Day` (inchangé) | celle du terrain du héros (Q1) |
| Exploration, Nuit | `Night` (inchangé) | `Night` (Q1 : une seule ambiance de nuit, recommandé) |
| Combat hors cité | `Combat` (inchangé) | celle du moment, comme l'exploration |
| Combat d'une cité (assaut) | `CityCombat` (Q8) | celle du moment |

- **Groupes de terrains** (Q1, recommandé ; `Terrain` de `board/tile.rs`) : plaines et collines → `Day` (oiseaux, en
  place) ; forêt → `Forest` (feuillage, oiseaux de sous-bois) ; marais → `Swamp` (grenouilles, eau) ; désert et
  désolation → `Arid` (vent sec). Lac, montagne et mer ne portent pas le héros (sauf effet de vol : on garde alors
  l'ambiance d'avant, Q1).
- **Fondu entre deux ambiances de terrain** : 2 s en sortie et en entrée, ajouté à la table `fade` de la spec 081 ;
  réglable à l'oreille sans nouvelle validation, comme ses autres durées. La musique ne change pas en changeant de
  terrain.
- Un trajet de plusieurs cases change l'ambiance à la case d'arrivée (la vue n'a que la position finale), pas à chaque
  pas.

## Comportements attendus

Chaque cas devient au moins un test (nom indicatif entre parenthèses). Tests dans `crates/arcanum-audio/tests/`
(`effets.rs`, `directeur.rs`) et `crates/arcanum-ui/tests/audio.rs`, sans carte son (spec 081, L5).

**Effets (arcanum-audio, `cue_of` et directeur)**

- **C1** — `TurnEnded { player: SOLO }` seul dans une image donne `TurnEnd` (`turn_end_sounds`).
- **C2** — `TurnEnded`, `RoundEnded` puis `RoundStarted { Night }` dans la même image ne donnent que `Owl`, sans
  `TurnEnd` (Q2) (`round_end_only_owl`).
- **C3** — `WoundsHealed` donne `Heal` ; `UnitHealed` aussi ; `HealingBought` seul ne donne rien (`healing_sounds`).
- **C4** — `SpellBought`, `AdvancedActionBought` et `ArtifactBought` donnent `Recruit` ; `OfferCardGained` ne donne
  rien (`buying_sounds_like_recruiting`).
- **C5** — `MonasteryBurned` donne `Burn` ; `VillagePlundered` aussi (ou `Plunder`, selon Q7) ;
  `MonasteryBurnStarted` ne donne rien (`burning_and_plundering_sound`).
- **C6** — Comme aujourd'hui (spec 081, C13), un même effet une fois par image : deux `UnitHealed` dans la même image
  donnent un seul `Heal`.
- **C7** — Un événement d'un autre joueur ne sonne pas (spec 081, filtrage par `PlayerId::SOLO`) : `TurnEnded` d'un
  autre `PlayerId` ne donne rien.

**Clics (arcanum-ui et directeur)**

- **C8** — Une image avec un clic de bouton et aucun effet donne `Click` (`click_sounds`).
- **C9** — Une image avec deux clics donne un seul `Click`.
- **C10** — Une image avec un clic et un effet (`Recruit`) ne donne que l'effet (`click_yields_to_game_effect`).
- **C11** — Un raccourci clavier qui envoie la même commande ne donne pas de `Click`.

**Situation, musique et ambiance (arcanum-ui `situation_of`, directeur)**

- **C12** — Héros sur une case de forêt (bac à sable, case tirée de `docs/reference/bac-a-sable.md` au codage), de jour,
  hors combat : ambiance `Forest`, musique `Day` (`forest_ambience_by_day`).
- **C13** — Le même héros de nuit : ambiance `Night` (Q1).
- **C14** — Passer d'une case de plaines à une case de forêt donne un seul ordre `Ambience(Forest)` avec le fondu de
  2 s, et aucun ordre de musique (`terrain_change_switches_ambience_only`).
- **C15** — Combat contre des ennemis d'une case qui n'est pas une cité : musique `Combat` (inchangé, spec 081).
- **C16** — Assaut d'une cité (partie préparée `cite-cinq-defenseurs`, spec #28) : musique `CityCombat`
  (`city_assault_plays_city_music`).
- **C17** — Revenir en arrière avant l'assaut ramène la musique d'exploration (la situation se lit dans la vue, spec
  081 C7).

**Fichiers et licences**

- **C18** — `LevelGained` donne toujours `LevelUp` (spec 081) ; le fichier remplacé garde le nom `level_up.ogg` et sa
  ligne de `LICENSES.md` change.

- **C19** — Comme aujourd'hui (`every_cue_has_a_sound_within_budget`, `every_sound_has_a_permitted_license`) : chaque
  effet, musique et ambiance nouveau a son fichier, sa ligne dans `LICENSES.md`, et le dossier reste sous 20 Mo.

### Tests existants touchés

Relevés par `grep` sur `SoundSituation::`, `Ambience::`, `Music::`, `Cue::ALL` dans `crates/*/tests` et `crates/*/src` :
`crates/arcanum-audio/tests/{banque,directeur,echantillons,effets}.rs`, `crates/arcanum-ui/tests/audio.rs` (19 endroits
construisent `SoundSituation::Combat` ou `Exploration` : ils gagnent le terrain ou l'indicateur de cité, même
comportement), et les tables `ALL` d'arcanum-audio (`Cue`, `Music`, `Ambience`). Le fil d'implémentation refait la
recherche et complète la liste dans la PR.

## Hors périmètre

- Survol des boutons, cartes piochées, mana, tours du fantôme : toujours muets (spec 081).
- Une ambiance par site (cité, monastère) ou par tuile précise : le terrain suffit (Q1).
- Une musique par couleur de cité, ou par type de site (donjon, tombeau) : une seule musique de cité (Q8).
- Une ambiance de nuit par terrain (Q1, sauf réponse contraire).

## Questions ouvertes

- **Q1 — « Ambiance différente par tuile »** : je lis « selon le **terrain** de la case du héros » (une tuile mélange
  plusieurs terrains). Proposé : quatre ambiances de jour (plaines et collines = l'actuelle, forêt, marais, désert et
  désolation), une seule la nuit (l'actuelle). Autres lectures : une ambiance par **type de tuile** (campagne / cœur),
  ou aussi des variantes de nuit (huit fichiers au lieu de quatre).
- **Q2 — Fin de manche** : tranchée (Mathieu, 2026-12-02) : pas de son propre, l'enchaînement avec le coq ou le
  hibou ne serait pas beau ; le coq ou le hibou marque la fin de manche, et la fin de tour se tait ce tour-là.
- **Q3 — Fin de tour** : un son discret à chaque fin de tour ; muet quand la manche se ferme dans la même image.
  D'accord ?
- **Q4 — Clics** : tous les boutons (y compris menus, fenêtres et écran de lancement), à la souris seulement, effacé
  par un effet de jeu dans la même image. Ou seulement les boutons d'action de la partie ?
- **Q5 — Soin** : héros et unités, quelle que soit la source ; pas de son au seul achat de points de soin. D'accord ?
- **Q6 — Achat** : tranchée (Mathieu, 2026-12-02) : le son du recrutement d'une unité (pièces) est joué aussi à
  l'achat avec de l'influence d'une action avancée, d'un sort ou d'un artefact.
- **Q7 — Village pillé et monastère incendié** : un seul son (flammes) pour les deux, ou deux (pillage : cris et
  bris ; incendie : flammes) ?
- **Q8 — Combat de cité** : une musique propre à l'assaut d'une cité, quelle que soit sa couleur. D'accord ?
- **Q9 — Sons voulus** : les descriptions des tables ci-dessus (sablier, page tournée, carillon, pièces, flammes, clic
  de bois ; forêt, marais, vent sec ; musique de siège plus martiale que `combat.ogg`) te conviennent-elles, pour
  préparer la planche d'écoute ?
- **Q10 — Effort** : l'issue est notée Low (fil d'issue), mais elle change le directeur, la situation sonore et
  arcanum-ui, et demande au moins une planche d'écoute : je la passe en **Medium** (spec en un fil d'implémentation).
