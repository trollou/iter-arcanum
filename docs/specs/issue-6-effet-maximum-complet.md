# #6 — Effet maximum complet

- Statut : validée par Mathieu le 2026-12-03 (Q1 à Q3 tranchées : propositions acceptées)
- Issue : #6 (milestone v0.3.0) ; reprise de l'issue privée 231, ligne « 092 Effet maximum complet » de `PLAN.md` (archivé)
- Dépend de : spec 056 (Effet maximum, Q1 et Q2), spec 025 (Concentration), spec 052 (moteur d'effets, effet utilisable),
  spec 053, spec 054 (Don pour la magie), spec 024 (retour en arrière) ; toutes implémentées
- Livret : MKUE p. 5, *"Composite" Effects* 1.a et 1.b. FAQ p1 et p2 (Effet maximum). Compendium, *Advanced Action Cards*,
  *Maximal Effect* S1 à S34 ; *Basic Action Cards* O5 ; *Miscellaneous* S1
- Crates touchées : arcanum-core, arcanum-ui, assets/i18n
- Effort High : implémentation en deux fils, moteur puis écran (CLAUDE.md)

## Objectif

Effet maximum (*Maximal Effect*) se joue avec **n'importe quelle** autre carte action de la main, et chaque répétition peut
prendre une **option différente** : Instinct renforcé ×2 donne Mouvement 4 et Influence 4, Cristallisation renforcée ×2 deux
cristaux de couleurs différentes, Improvisation ×3 défausse trois cartes, Entraînement ×3 prend trois actions avancées une
par une. La spec 056 limitait la cible aux options répétables, une seule option répétée.

## Règles

### Principe

- **Le texte de la cible copié n fois** (FAQ p1 ; Compendium, *Maximal Effect* S1) : 3 fois (base) ou 2 fois (renforcé,
  la cible ne se paie pas), comme dans la spec 056. Inchangé : la cible est **détruite**, Effet maximum va dans la zone de jeu,
  la couleur qui compte pour les résistances est celle de la cible (FAQ p2 ; Compendium Q3), une carte de soin ne se joue pas
  en combat, pas de carte jouée de côté (Compendium S2).
- **Répétitions une par une** (Compendium S12, S32) : chaque répétition se résout avant de choisir la suivante. Ce qu'elle
  révèle (cartes piochées, offre renouvelée, dé relancé) se voit avant la suivante.
- **Option au choix à chaque répétition** (FAQ p1, Cristallisation ; Compendium S8, S26, S31), parmi celles qui servent à ce
  moment (effet utilisable, spec 052 ; Compendium, *Miscellaneous* S1) : en phase de parade, Improvisation ne donne pas
  d'Attaque (Compendium S7).
- **Un seul effet par sorte de points** (Compendium Q4, S5, S24) : les points de même sorte (Attaque, Parade, Mouvement,
  Influence, Soin) des répétitions s'additionnent en un seul effet, une seule attaque ou une seule parade ; des sortes
  différentes restent des effets distincts (Compendium S8 : Parade 5 utilisée aussitôt, Mouvement 5 gardé). Une Attaque de
  feu et une Attaque physique (Polyvalence renforcée ×2) font une seule attaque combinée (Compendium S24).
- **Répétitions obligatoires** (Compendium, *Basic Action Cards* O5, position retenue par le compendium) : toutes les
  répétitions se jouent ; il n'y a pas de « Passer ».
- **Coût par répétition** (Compendium S9, S19, S24, S32) : la carte à défausser (Improvisation), à détruire (Décomposition,
  Entraînement), le mana d'une option (Cristallisation de base, Magie pure, Mélodie du vent avec le mana bleu, Don pour la magie
  renforcé, sort lancé par Don pour la magie de base) se paie à **chaque** répétition. Le mana de l'effet renforcé de la cible,
  lui, ne se paie jamais.
- **Jouable seulement si toutes les répétitions le sont** (Compendium S1 : « If you cannot convert three mana, you cannot play
  this combination » ; S9, S32) : au moment de jouer Effet maximum, il existe un enchaînement de n répétitions possibles avec
  ce qui est connu (main, mana disponible, unités, offres), **sans compter les cartes à piocher** ni les cartes qui viendront
  dans les offres. Q1.
- **Répétition devenue impossible** : si une pioche ou une offre renouvelée rend une répétition impossible (Compendium S9 :
  Tranquillité qui pioche des Blessures), elle est **perdue** et Effet maximum se termine. Q1.

### Effets à modificateur : bonus additionnés, règle identique une fois

- **Un bonus chiffré s'additionne** (Compendium S15, S27) : Embuscade renforcée ×2 donne Mouvement 8 et +4 Attaque ou +8 Parade
  à la prochaine carte ; Au cœur du combat ×3 (base) ou ×2 (renforcé) donne +6 Attaque et +6 Parade aux unités. Même lecture,
  sans règle du compendium (Q2) : Intimidation ×3, réputation −3 à la fin du tour ; Récit héroïque ×2, gloire et réputation
  doublées par unité recrutée ; Bouclier de glace renforcé ×2, armure de l'ennemi paré −6 (jamais sous 1) ; Chemins de
  traverse de base ×3, terrains −3 (jamais sous 2) ; Mélodie du vent de base ×3, −3 (jamais sous 0), renforcé ×2, −4.
- **Une règle identique ne change rien la seconde fois** : coût fixé (Pont de glace, Chemins de traverse renforcés), terrain
  franchissable, conversion (Agilité, Diplomatie de base), aucun dégât aux unités (Au cœur du combat), retour des cristaux
  (Maîtrise du cristal renforcée : pas de cristal en double, Compendium S20), retour sous le deck (Temporisation : la carte
  est détruite, Compendium S29).
- **Une option différente garde chacune sa règle** : Diplomatie renforcée ×2, glace puis feu, permet des Parades de glace et
  des Parades de feu, jamais une Parade de froid-feu (Compendium S31).
- **Apprentissage ×n : n achats** dans le tour, au lieu d'un (Q3 ; par analogie avec Coercition impitoyable, Compendium S25).

### Cartes à choix ou à coût, par répétition

- **Concentration, Pouvoir de concentration renforcés** (Compendium S9 à S14) : chaque répétition joue une **autre** carte de
  la main renforcée sans la payer, +2 (+3) sur ses points, avec ses propres compléments (carte défaussée, dés mis), comme la
  spec 025. Ces cartes vont dans la zone de jeu ; seule la Concentration est détruite (Compendium S13). Une carte jouée
  ainsi peut être une carte piochée par la répétition précédente (Compendium S12).
- **Improvisation** (Compendium S8, S9) : une carte défaussée par répétition, option au choix.
- **Décomposition** : une autre carte action détruite par répétition, ses cristaux à chaque fois.
- **Entraînement** (Compendium S32) : une autre carte action détruite par répétition, une action avancée de sa couleur prise
  dans l'offre, qui est **renouvelée avant la répétition suivante**.
- **Don pour la magie** (Compendium S19) : de base, une carte de couleur défaussée par répétition, puis un sort de sa couleur
  de l'offre lancé en payant son mana, au choix (le même sort peut se lancer plusieurs fois, il reste dans l'offre) ;
  renforcé, un mana payé par répétition, un sort de sa couleur pris, l'offre renouvelée avant la suivante.
- **Cristallisation, Euphorie cristalline** : de base, un mana payé par répétition, de la couleur choisie (FAQ p1 ; Compendium S1) ;
  renforcé, un cristal de la couleur choisie par répétition (FAQ p1 ; Compendium S31). Euphorie cristalline détruite ne se
  reprend pas (spec 056, inchangé).
- **Maîtrise du cristal** de base : un cristal par répétition, d'une couleur déjà possédée à ce moment.
- **Tempête de mana** de base : un dé de couleur de base par répétition, son cristal, puis le dé relancé (le même dé peut
  être repris après sa relance) ; renforcé ×2 : la Source relancée deux fois, +3 dés deux fois (sans effet au-delà des dés
  de la Source).
- **Source de mana, Attraction de mana** : de base, un dé de plus par répétition ; renforcé, un dé (deux pour Attraction
  du mana) mis à chaque répétition, jamais un dé déjà mis ou pris.
- **Rituel de sang** : de base, une Blessure, un cristal rouge et un jeton de la couleur choisie par répétition ; renforcé, une
  Blessure, trois jetons un par un, puis le cristal payé ou refusé, par répétition (Compendium, *Combat* S21 : les Blessures
  prises une par une).
- **Rajeunissement, Régénération** (Compendium S26) : l'unité rendue disponible est une unité épuisée à ce moment ; deux
  répétitions ne rendent pas disponible une même unité de niveau III ou IV.
- **Magie pure** (Compendium S19, par analogie) : un mana payé par répétition, option selon sa couleur.

### Exemple

Main de Tovak : Effet maximum, Instinct, Concentration, Tranquillité, Marche, Rage ; un cristal rouge et un jeton vert.

| Jeu | Répétitions | Résultat |
|---|---|---|
| Hors combat, Effet maximum renforcé (cristal rouge) avec Instinct | Mouvement 4, puis Influence 4 | Mouvement 4 et Influence 4, Instinct détruite |
| Hors combat, Effet maximum renforcé avec Concentration | Tranquillité renforcée (piocher 2), puis une des cartes piochées, ou Marche renforcée | Concentration détruite, Tranquillité et Marche dans la zone de jeu |
| Hors combat, Effet maximum de base avec Rage | aucune (Rage ne sert pas hors combat) | refusé |

## Modèle

Termes du glossaire : **Effet maximum**, **cible** (spec 056), **répétition** (nouveau : une des 2 ou 3 copies de l'effet de la
cible ; ajouté au glossaire dans cette PR).

Données nouvelles dans l'état du joueur : l'**Effet maximum en cours** (la cible, base ou renforcé, le nombre de répétitions
jouées et restantes, les effets obtenus pour la ligne de la zone de jeu), présent du jeu d'Effet maximum à sa dernière
répétition. Tant qu'il existe, seules les répétitions sont des actions légales, plus les choix en attente qu'une répétition
ouvre (jetons de Rituel de sang renforcé) et le retour en arrière.

Les points d'une même sorte s'additionnent déjà dans l'attaque, la parade ou la réserve de points en cours (spec 056 C17,
C19) : jouer les répétitions une à une, sans autre action entre elles, garde « un seul effet ».

**Sauvegardes** : une partie de v0.2.0 qui contient une Effet maximum se recharge à l'identique (témoins de
`arcanum-persistance`) ; si le format change, la spec écrit sa migration (règle des 3 dernières versions publiées).

## Actions et événements

| Action | Validation (refusée si…) | Événements produits |
|---|---|---|
| `PlayCard` (existante), Effet maximum avec sa cible | cible absente de la main, pas une carte action, carte de soin en combat ; aucun enchaînement complet de répétitions possible (Q1) ; renforcé sans mana rouge | `CardPlayed` ; puis `MaximalEffectStarted` (nouveau) |
| `PlayRepetition` (nouvelle) : l'option de la cible et ses compléments, comme pour jouer la carte (carte défaussée ou détruite, mana payé, dés mis, carte prise dans l'offre, dé de la Source, unité, carte renforcée par Concentration) | pas d'Effet maximum en cours ; option qui ne sert pas maintenant ; complément absent ou déjà utilisé | les événements de l'effet, comme la carte jouée seule (`CrystalGained`, `CardDiscarded`, `CardDestroyed`, `OfferCardGained`, `CardDrawn`…) ; `RepetitionPlayed` (nouveau) ; à la dernière, `CardDestroyed` de la cible |

La première répétition se choisit après le jeu d'Effet maximum, comme les suivantes : le jeu d'Effet maximum ne porte plus
l'option de la cible (forme de l'action à fixer par le fil moteur, en gardant la relecture des sauvegardes).

| Événement | Effet de `apply` | Révèle une information ? | Point de non-retour ? |
|---|---|---|---|
| `MaximalEffectStarted { target, strong }` | ouvre l'Effet maximum en cours (2 ou 3 répétitions) | non | non |
| `RepetitionPlayed { effect }` | une répétition jouée de plus, son effet noté pour la zone de jeu ; à la dernière, l'Effet maximum en cours se ferme | non | non |
| `RepetitionsLost { count }` | les répétitions restantes perdues (Q1), l'Effet maximum en cours se ferme, la cible est détruite | non | non |

Les pioches, relances de dé et renouvellements d'offre restent les points de non-retour qu'ils sont déjà (spec 024).

## Comportements attendus

Nouveau fichier `crates/arcanum-core/tests/effet_maximum.rs`. Exemples repris du contenu (`basic_actions.ron`,
`advanced_actions.ron`, `enemies.ron`). Les cartes propres à un héros se prennent chez lui (`heroes.ron` : Instinct et Endurance
givrée chez Tovak, Polyvalence chez Arythea, Rajeunissement chez Norowas).

### Options différentes

- **C1** — Hors combat, Effet maximum renforcé avec Instinct : répétition 1 Mouvement 4, répétition 2 Influence 4 ; le joueur
  a 4 points de Mouvement et 4 d'Influence, Instinct détruite (`maximal_effect_different_options`) — FAQ p1 ; Compendium S8.
- **C2** — Renforcé avec Cristallisation : un cristal rouge puis un cristal blanc (`maximal_effect_two_crystal_colors`) —
  FAQ p1 ; Compendium S1, S31.
- **C3** — Phase de parade contre des Prowlers (attaque physique 4), base avec Improvisation : seule l'option Parade est
  proposée à chaque répétition, comme pour Improvisation jouée seule dans cette phase (jamais Attaque, Compendium S7 ; ni
  Mouvement ni Influence en combat, MKUE p. 6, 6.e, alors que le Compendium S8 les permet) ; une Parade 9 contre l'attaque,
  trois cartes défaussées, une par répétition (`maximal_effect_improvisation_block_phase`) — Compendium S7, S9.
- **C4** — Phase d'attaque, renforcé avec Polyvalence : Attaque de feu 3 puis Attaque 4 : une seule attaque de 7
  dont 3 de feu (`maximal_effect_mixed_attack_is_one_attack`) — Compendium Q4, S24.
- **C5** — Hors combat, une Blessure en main, base avec Tranquillité : Soin 1, puis Piocher 1, puis Piocher 1 : une Blessure jetée, deux cartes
  piochées (`maximal_effect_tranquility_mixed`) — carte ; Compendium S12.

### Coûts par répétition

- **C6** — Base avec Improvisation et seulement deux autres cartes en main : Effet maximum n'est pas proposé avec
  Improvisation ; avec trois, il l'est (`maximal_effect_needs_all_discards`) — Compendium S9.
- **C7** — Base avec Cristallisation de base et deux mana disponibles : refusé ; avec trois (un dé de la Source et deux jetons),
  trois cristaux (`maximal_effect_crystallize_three_mana`) — Compendium S1.
- **C8** — Base avec Décomposition (de base) : trois autres cartes action détruites, deux cristaux de la couleur de chacune
  (`maximal_effect_decompose_three`) — Compendium S9.
- **C9** — Base avec Entraînement : trois cartes détruites une par une ; après chaque prise, l'offre d'actions avancées a
  été renouvelée et la répétition suivante choisit dans la nouvelle offre ; trois actions avancées dans la défausse
  (`maximal_effect_training_one_at_a_time`) — Compendium S32.
- **C10** — Hors combat, base avec Magie pure : vert, puis blanc, puis vert, un mana payé à chaque répétition : Mouvement 8
  et Influence 4 (`maximal_effect_pure_magic_pays_each`) — Compendium S19, par analogie.
- **C11** — Phase d'attaque à distance, base avec Don pour la magie, Éclair de feu (`spells.ron`, Fireball : Attaque de feu à
  distance 5) dans l'offre, trois cartes rouges en main et trois mana rouges : Éclair de feu lancé trois fois, une carte rouge
  défaussée et un mana rouge payé à chaque fois ; une Attaque de feu à distance 15, Éclair de feu toujours dans l'offre
  (`maximal_effect_magic_talent_same_spell`) — Compendium S19.

### Concentration en chaîne

- **C12** — Hors combat, Effet maximum renforcé avec Concentration : répétition 1 Marche renforcée +2 (Mouvement 6),
  répétition 2 Endurance renforcée +2 (Mouvement 6) ; Mouvement 12 ; Concentration détruite, Marche et Endurance dans la
  zone de jeu
  (`maximal_effect_concentration_chain`) — Compendium S13.
- **C13** — Renforcé avec Concentration, répétition 1 Tranquillité renforcée (piocher 2) : la répétition 2 propose les cartes
  piochées (`maximal_effect_concentration_sees_draws`) — Compendium S12.
- **C14** — Renforcé avec Concentration, répétition 1 Tranquillité renforcée qui ne pioche que des Blessures, plus aucune
  carte renforçable en main : la répétition 2 est perdue (`RepetitionsLost`), Concentration détruite
  (`maximal_effect_lost_repetition`) — Compendium S9 ; Q1.

### Modificateurs

- **C15** — Hors combat, renforcé avec Embuscade : Mouvement 8 ; la carte d'Attaque suivante, Rage, donne Attaque 6
  (`maximal_effect_ambush_bonus_doubled`) — Compendium S15.
- **C16** — Embuscade de base jouée hors combat, puis Effet maximum de base avec Rage en phase d'attaque : Attaque 7, le bonus
  d'Embuscade compté une fois (`ambush_then_maximal_effect_bonus_once`) — Compendium S16.
- **C17** — Au début du combat, base avec Au cœur du combat : unités +6 Attaque et +6 Parade
  (`maximal_effect_into_the_heat_plus_six`) — Compendium S27.
- **C18** — Base avec Intimidation, option Influence : Influence 12, réputation −3 à la fin du tour
  (`maximal_effect_intimidate_reputation_three`) — Q2.
- **C19** — Phase de parade contre des Guardsmen (`enemies.ron` : armure 7, attaque physique 3), renforcé avec Bouclier de
  glace : Parade de glace 6, armure des Guardsmen ramenée à 1 (4 avec une seule réduction) (`maximal_effect_ice_shield_reduction_doubled`) — Q2.
- **C20** — Base avec Pont de glace : Mouvement 6, marais à 1 (pas à 0) (`maximal_effect_same_rule_once`) — principe.
- **C21** — Phase de parade, renforcé avec Diplomatie, glace puis feu : Influence 8, convertible en Parade de glace et en Parade de feu
  (`maximal_effect_diplomacy_both_elements`) — Compendium S31.
- **C22** — Renforcé avec Apprentissage : Influence 8 ; deux achats d'une action avancée de l'offre permis dans le tour,
  9 d'Influence chacun, l'Influence complétée par d'autres cartes
  (`maximal_effect_learning_twice`) — Q3.
- **C23** — Renforcé avec Maîtrise du cristal : les cristaux dépensés reviennent une seule fois
  (`maximal_effect_crystal_mastery_not_doubled`) — Compendium S20.

### Mana, unités

- **C24** — Base avec Rituel de sang : trois Blessures en main, trois cristaux rouges, trois jetons (bleu, or, noir)
  (`maximal_effect_blood_ritual_three`) — carte.
- **C25** — Hors combat, base avec Rajeunissement (Norowas), deux unités de niveau I épuisées : jeton vert, puis chaque unité rendue
  disponible ; l'unité déjà disponible n'est pas proposée (`maximal_effect_rejuvenate_two_units`) — Compendium S26.
- **C26** — Base avec Tempête de mana : trois dés pris l'un après l'autre, trois cristaux, chaque dé relancé avant le choix
  suivant (`maximal_effect_mana_storm_one_by_one`) — carte.

### Déroulé, vue

- **C27** — Pendant l'Effet maximum en cours, les seules actions légales sont les répétitions et le retour en arrière ;
  la vue montre la cible, la répétition en cours et le total (`PlayerView::maximal_effect`) (`maximal_effect_in_progress`).
- **C28** — Retour en arrière après la répétition 1 (sans pioche ni dé) : la main d'avant Effet maximum revient
  (`maximal_effect_undo`) — spec 024.
- **C29** — La ligne de la zone de jeu d'Effet maximum nomme la cible, le nombre de répétitions jouées et leurs effets
  (`maximal_effect_play_area_line`) — issue privée 235.

### Comme aujourd'hui (spec 056)

- **C30** — Les cas C17 à C22 de la spec 056 restent vrais, joués répétition par répétition (même option à chaque fois) :
  Rage ×3 Attaque 6, Marche renforcée ×2 Mouvement 8, Détermination ×2 Parade 10, Concentration ×3 trois jetons bleus,
  Coup de sang ×3 Attaque 15 et trois Blessures, Tranquillité ×3 trois cartes piochées.
- **C31** — Effet maximum n'est toujours pas une cible de Concentration renforcée (spec 056 Q3) ; Rage hors combat n'est pas
  une cible (`maximal_effect_targets`, modifié).

### Tests existants modifiés

Dans `crates/arcanum-core/tests/actions_avancees_mana.rs`, les tests d'Effet maximum (`maximal_effect_triples_basic_effect`,
`strong_maximal_effect_doubles_strong_effect`, `maximal_effect_block_is_one_effect`, `maximal_effect_repeats_gains`,
`maximal_effect_with_blood_rage_three_wounds`, `maximal_effect_draws_three`) changent de **forme** (l'option se choisit à
chaque répétition, plus dans `with`), pas de résultat. `maximal_effect_targets` change de **résultat** : Improvisation,
Agilité et Concentration renforcée deviennent des cibles (C31). À relire au fil moteur : `grep -rn 'with: Some' crates/*/tests
crates/*/src`, et les écrans qui lisent `CardPlay::*::with` pour Effet maximum (`arcanum-ui`, zone de jeu).

## Cas limites et refus

- **L1** — Effet maximum renforcé sans mana rouge : refusé (inchangé, spec 056 L3).
- **L2** — Une carte de soin (Tranquillité, Rajeunissement, Régénération) en combat : pas une cible (inchangé).
- **L3** — Base avec Entraînement, trois autres cartes action dont deux vertes, une seule action avancée verte dans l'offre :
  refusé, faute d'enchaînement complet connu (Compendium S32) ; Q1.
- **L4** — Une répétition ne peut pas réutiliser un complément déjà pris : même carte défaussée, même dé mis.

## Information cachée

Rien de nouveau : les cartes piochées, l'offre renouvelée et les dés relancés se voient comme quand la carte se joue seule.
Champ ajouté à la vue : `PlayerView::maximal_effect` (cible, base ou renforcé, répétition en cours, total), lu par l'écran.

## Libellés (i18n)

Clé nouvelle (fr / en) :

| Clé | fr | en |
|---|---|---|
| `maximal.title` | `{card} : répétition {current} sur {total}` | `{card}: repetition {current} of {total}` |
| `maximal.lost` | `{count} répétition(s) perdue(s)` | `{count} repetition(s) lost` |
| `maximal.pick` | `Répéter {times} fois` | `Repeat {times} times` |

Clés réutilisées, relues dans `assets/i18n/fr.json` de `main` :

- `concentration.maximal_prompt` : « {card} : choisissez une autre carte action, son effet {times} fois. » ; avec
  `{card}` = « Effet maximum », `{times}` = 2 : « Effet maximum : choisissez une autre carte action, son effet 2 fois. »
- `play_area.repeated` : « {target} {times} fois ({effect}), détruite » / « {target} {times} times ({effect}), thrown away » ;
  `{effect}` devient la liste des effets des répétitions, séparés par des virgules : « Instinct 2 fois (Mouvement 4,
  Influence 4), détruite ». Avec des répétitions perdues, `{times}` est le nombre joué et `maximal.lost` suit la ligne.
- Les boutons de répétition reprennent les libellés d'effet de la carte (ceux de ses boutons en main) et, pour Concentration,
  `concentration.button` (« Renforcer avec {card} : {effect} »).

## Interface

- **Fenêtre de répétition** tant que la vue a un Effet maximum en cours (`PlayerView::maximal_effect`) : titre
  `maximal.title`, un bouton par répétition légale, comme la fenêtre de Rituel de sang renforcé (C27). Le retour en arrière
  reste dans la barre (C28).
- **Choix de la cible** : comme aujourd'hui (`concentration.maximal_prompt`), sans le choix de l'option, qui passe à la
  fenêtre (C27) ; un seul bouton par cible, `maximal.pick` (ajouté par le fil écran : le bouton
  ne peut plus nommer l'effet d'une option).
- **Zone de jeu** : la ligne d'Effet maximum avec la liste des effets (C29, `play_area.repeated`), `maximal.lost` s'il y a lieu
  (C14).
- **Placement** de la fenêtre : celui de la fenêtre de Rituel de sang (vérification à l'œil).

Partie préparée `effet-maximum` : Tovak, de Jour, hors combat, main Effet maximum, Instinct, Concentration, Tranquillité,
Marche, Endurance ; un cristal rouge. On y vérifie, en avançant : Effet maximum renforcé avec Concentration, Tranquillité
renforcée en répétition 1, les cartes piochées proposées en répétition 2 (C13), la ligne de la zone de jeu (C29). Instinct
(C1) se vérifie dans une seconde partie, `effet-maximum-instinct`, même départ, puisqu'une seule Effet maximum se joue par
partie.

### Raccourcis clavier

Aucun : les boutons de la fenêtre sont ceux d'un choix en attente, comme Rituel de sang renforcé, qui n'en a pas.

## Hors périmètre

- Cartes d'extensions citées par le compendium, absentes du jeu de base (`advanced_actions.ron`, 28 cartes) : Contre-attaque
  (S6), Infatigable (S11, S17, S18), Forge de sorts (S21), Récolte sauvage (S22, S23), Attaque rituelle (S24), Coercition
  impitoyable (S25), Force de la nature (S28), Portail temporel (S30), Résolution (S34).
- Concentration renforcée **puis** Effet maximum (Compendium S13, premier paragraphe) : reste refusé (spec 056 Q3).
- L'interdiction d'Effet maximum quand des Blessures non piochées pourraient empêcher la suite (fin de Compendium S9) : les
  cartes à piocher ne comptent pas (Q1).

## Décisions

Mathieu, 2026-12-03 (« Ok avec les propositions ») :

- **Q1** : Effet maximum se joue seulement s'il existe, au moment de le jouer, un enchaînement complet de répétitions sur
  l'état connu (main, mana, unités, offres), sans compter les pioches à venir ; une répétition rendue impossible ensuite est
  perdue (`RepetitionsLost`). Compendium S1, S9, S32.
- **Q2** : les bonus chiffrés sans règle du compendium (Intimidation, Récit héroïque, Bouclier de glace, Chemins de traverse
  et Mélodie du vent de base) s'additionnent, comme Embuscade (S15) et Au cœur du combat (S27).
- **Q3** : Apprentissage ×n permet n achats dans le tour (analogie avec Coercition impitoyable, S25).

## Questions ouvertes

Aucune.
