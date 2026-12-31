# #206 — Compétences et sorts contre les autres joueurs

- Statut : implémentée (validée par Mathieu le 2026-12-23)
- Issue : #206 (sans Epic, milestone v0.6.0)
- Dépend de : spec 057 (sorts), spec 058 (compétences au centre), spec #191 (moteur à plusieurs), spec #192 (écran partagé), spec #193
  (Conquêtes), spec #194 (combat entre joueurs), spec #201 (joueur heuristique), spec #267 (retour des compétences du centre), spec #274
  (assaut coopératif en compétitif)
- Livret : MKUE p. 3, 5, 6, 9, 11, 12, 13, 16, 18, 19
- Crates touchées : arcanum-core, arcanum-persistance, arcanum-i18n (libellés), arcanum-players, arcanum-ui
- Maquette : aucune
- Implémentation en **trois fils** sur la même branche, plan à écrire au début du premier : moteur et persistance (C1 à C48), ordinateurs
  (C49 à C56, critères mesurés), puis libellés, écran, parties préparées, vérification à l'œil et docs (C57 à C66)
- Sans objet : Raccourcis clavier (les choix nouveaux sont des boutons de fenêtres existantes ; aucun n'est assez fréquent pour une touche)

## Objectif

En partie compétitive à plusieurs, chaque héros retrouve sa dixième compétence, dirigée contre les autres joueurs, et les quatre sorts
compétitifs font tout ce que dit leur carte : blesser, faire perdre un cristal, faire défausser, épuiser une unité. Une option de la nouvelle
partie permet de jouer sans, comme aujourd'hui en Conquête. Les ordinateurs Facile et Normal les utilisent et les subissent.

## Règles

- **Contenu des piles** (MKUE p. 3, *Pile of Skill tokens*) : 10 compétences par héros en compétitif, la compétitive comprise, la coopérative
  retirée. Le solo et les coopérations ne changent pas, y compris la pile du joueur fantôme.
- **Scénarios** (MKUE p. 18, p. 19) : Première reconnaissance à plusieurs, Conquête éclair et Conquête totale. Les 20 sorts y sont. Le solo et
  les coopérations gardent leurs sorts et leurs effets actuels (specs 057 et 064).
- **Partie amicale** (MKUE p. 16, *No Interactive Skills* et *No Interactive Spells*) : les deux variantes sont réunies en **une option**, dont
  la valeur par défaut est « avec » (D1). « Sans » : 9 compétences, 16 sorts.
- **Correction de la spec #191** : elle dit que la Première reconnaissance exclut déjà les sorts compétitifs. Dans le code, elle a les 20 sorts
  (`SpellSet::All`), avec leurs seuls effets de solo. L'option règle cet écart dans les deux sens.
- **Utiliser une compétence** (MKUE p. 5, *Using Skills*, 4 ; p. 6, 2.c) : celles posées au centre reviennent retournées au début du tour suivant
  de leur propriétaire, que ce tour soit joué ou passé (Compendium, *Skill Tokens* S1, S4), même un tour supplémentaire (*Time Bending* S14),
  et au plus tard à la fin de la manche. Une compétence prise dans l'offre commune vaut pour celui qui la possède, quel que soit son héros.
- **Après l'annonce de la fin de la manche**, ou quand la fin de la partie est déclenchée, plus aucun effet nouveau ne touche un autre
  joueur ; les effets déjà en place continuent (Compendium, *Skill Tokens* S5, *End of Round* S2). La condition est celle de l'attaque d'un
  joueur (spec #194). Le détail par effet est dans les cas L1 à L8.
- **Rituel de souffrance** (Arythea, *Healing Ritual*) : hors combat. Une ou deux Blessures jetées (S2) ; avec une seule, le joueur choisit la
  pile ou le héros (A3) ; avec deux, une à chacun. Distance en cases, à vol d'oiseau (Q1). Retournée aussitôt, jamais au centre.
- **Source gelée** (Goldyx, *Source Freeze*) : seul le dé gratuit du tour est interdit aux autres ; un dé donné par une carte, une tactique ou une
  compétence reste permis (S1). Le cristal se prend à n'importe quel moment du tour suivant, une fois la Source manipulée au besoin (S3) ; l'or
  et le noir ne comptent pas. La fin de la manche fait perdre le cristal (S2).
- **Danse de la pluie** (Norowas, *Prayer of Weather*) : ne change ni le Vol ni le coût d'exploration, mais change
  l'entrée dans une cité (S1). Le +1 des autres s'applique après tous leurs autres changements de coût, jamais au-delà de 5 (S2).
  Temps calme, la compétence coopérative, ne change pas : elle ne baisse pas le coût d'une cité dans le code actuel.
- **Mana imposé** (Tovak, *Mana Exploit*) : une Blessure au plus par couleur et par joueur, sur toute la durée de l'effet. L'or, et un mana changé
  par Polarisation, comptent pour la couleur finale qu'ils paient (*Polarization* S3). Le noir est une couleur comme une autre.
- **Utiliser un mana** : payer un effet renforcé, un sort, une option de carte, une capacité d'unité, une compétence ou une offrande. Relancer,
  garder ou prendre un dé sans le dépenser n'en est pas (*Mana Curse* S1), ni perdre ou rendre un cristal.
- **Pendant son tour** (Compendium, *Skill Tokens* S6) : le tour du joueur, une défense complète et la part d'un assaut coopératif, qui comptent
  pour son tour ; pas une défense partielle.
- **Fuite de mana, Brûlure de mana** (*Mana Meltdown* S1, S2) : le cristal perdu est tiré au hasard parmi tous les cristaux du joueur, donc plus
  souvent de la couleur qu'il a en nombre. Le lanceur choisit lequel des cristaux perdus il prend, ou aucun.
- **Malédiction de mana** (*Mana Curse*) : une Blessure au plus par tour et par joueur, jusqu'à la fin de la manche.
- **Lecture d'esprit, Vol d'esprit** (*Mind Read* S1, S3) : une carte action est une action de base ou avancée ; une carte de deux couleurs est de
  chacune. La victime choisit la carte défaussée (D2). Le vol n'est pas obligatoire, et jamais un sort.
- **Flux d'énergie, Vol d'énergie** (*Energy Flow* S1, S2, O3) : seulement si une unité a été rendue disponible. Le choix se fait séparément chez
  chaque adversaire ; une unité blessée peut être épuisée ; sa capacité n'est pas utilisée.
- **Blessures reçues ainsi** : elles vont en main sans jet ni parade. Reçues **pendant un combat** du joueur, elles comptent pour l'assommer
  (MKUE p. 9, 5.c ; p. 12), comme celle du Rituel de sang ; hors combat, non.
- **Assaut coopératif en compétitif** (spec #274) : la spec dit qu'il n'y a pas d'effet entre joueurs ; ce n'est vrai qu'avec l'option « sans ».

Un joueur « au tour suivant passé » (défense complète, assaut) dont la Source gelée revient n'a pas eu de tour pour prendre le cristal : il le perd.
C'est une lecture de la carte (« à votre prochain tour »), acceptée (D4).

## Modèle

Termes ajoutés au glossaire : Rituel de souffrance, Source gelée, Danse de la pluie, Mana imposé, partie avec interactions, effet subi.

- **Scénario** : un booléen « interactions », faux par défaut à la lecture d'une ancienne sauvegarde ; faux et sans effet en solo et en
  coopération. Les ensembles de sorts et de compétences en découlent à la mise en place.
- **Compétences** : quatre de plus, marquées compétitives ; la définition dit coopérative, compétitive ou ordinaire. Une compétence compétitive au
  centre garde son état actuel « au centre », et la couleur choisie pour Mana imposé.
- **Effets en place** : ceux du centre se lisent dans les compétences au centre ; la Malédiction de mana, dans le modificateur de la manche de
  son lanceur. Par joueur : couleurs déjà punies par chaque Mana imposé, Malédiction déjà subie ce tour.
- **Décision en attente** : un seul enregistrement, avec son lanceur et sa suite. Il attend tour à tour les défausses des victimes, le vol, le
  cristal à prendre, ou les unités à épuiser.
- **Effets subis** : par joueur, la liste de ce que les autres lui ont fait depuis la fin de son dernier tour, avec l'auteur et l'effet ; vidée
  à la fin de son tour. Les Blessures de ses propres paiements vont dans les faits de son tour.

## Actions et événements

| Action | Validation (refusée si…) | Événements produits |
|---|---|---|
| Rituel de souffrance (1 Blessure à la pile, 1 à un héros, ou une à chacun) | en combat ; Blessures de la main insuffisantes ; héros qui n'est pas des plus proches ; don après l'annonce | `SkillUsed`, `WoundThrownAway`, `WoundGiven` |
| Source gelée | après l'annonce ; déjà utilisée | `SkillUsed` (au centre) |
| Prendre le cristal de la Source gelée (couleur) | pas le tour suivant du propriétaire ; aucun dé de cette couleur dans la Source | `CrystalGained` (ou jeton, règle existante), `CenterSkillReturned` |
| Danse de la pluie | déjà utilisée | `SkillUsed`, modificateur de coût |
| Mana imposé (couleur) | or ; déjà utilisée | `SkillUsed`, `ManaTokenGained` |
| Fuite de mana, base | personne ne peut être touché | `CrystalLost` ou `WoundGiven` par adversaire, puis décision du cristal |
| Prendre un des cristaux perdus, ou aucun | couleur qui n'a pas été perdue | `CrystalGained` ou `InteractionDeclined` |
| Défausser une carte (victime) | carte d'une autre couleur, artefact, Blessure | `CardDiscardedByOther` |
| Voler une carte défaussée, ou aucune | sort ; carte non défaussée ainsi | `CardStolen` ou `InteractionDeclined` |
| Épuiser une unité (adversaire, unité), ou aucune chez lui | niveau trop haut ; unité déjà épuisée | `UnitSpentByOther` ou `InteractionDeclined` |

| Événement | Effet de `apply` | Révèle une information ? | Point de non-retour ? |
|---|---|---|---|
| `WoundGiven { from, to, source }` | une Blessure en main de `to` ; effet subi | non, public | non |
| `CrystalLost { player, color }` | retire le cristal ; effet subi | non, l'Inventaire est public | oui : hasard |
| `HandRevealed { player, cards }` | main montrée jusqu'à la fin du tour du lanceur | oui, la main entière, à tous | oui : cartes |
| `CardDiscardedByOther { player, card }` | main vers défausse ; effet subi | oui, la carte, à tous | oui : autre joueur |
| `CardStolen { from, to, card }` | défausse de `from` vers main de `to` ; effet subi | non, la carte était visible | non |
| `UnitSpentByOther { by, owner, unit }` | unité épuisée ; effet subi | non | non |
| `InteractionDeclined` | décision suivante | non | non |

Les noms sont indicatifs. `WoundGiven` sert aussi à la Blessure d'un paiement (`from` : le propriétaire de l'effet).

## Comportements attendus

A, B, C, D : joueurs dans l'ordre du tour. Sauf mention contraire : Conquête éclair avec interactions, tour de A, manche non annoncée.

### Mise en place

- **C1** — À 2, 3 et 4, chaque pile a 10 compétences : les 9 d'aujourd'hui et la compétitive du héros
  (`competitive_piles_hold_the_competitive_skill`) — MKUE p. 3.
- **C2** — Option « sans » : 9 compétences et 16 sorts (`without_interactions_nine_skills_and_sixteen_spells`) — MKUE p. 16.
- **C3** — Avec l'option, les trois scénarios compétitifs mélangent les 20 sorts (`competitive_scenarios_shuffle_all_spells`) — MKUE p. 18, 19.
- **C4** — Solo (Première reconnaissance, Conquête en solitaire) et coopérations : piles, sorts et pile du fantôme inchangés, aucune compétence
  compétitive (`solo_and_cooperation_have_no_competitive_skill`) — MKUE p. 15, 20.

### Rituel de souffrance

- **C5** — A a 2 Blessures, B est à 2 cases, C à 4 : les deux Blessures quittent la main de A, B en reçoit une, la compétence est retournée
  (`healing_ritual_gives_a_wound_to_the_closest_hero`) — Compendium, *Healing Ritual*.
- **C6** — B et C à la même distance : une action par héros (`healing_ritual_tie_lets_the_owner_choose`).
- **C7** — Une seule Blessure : à la pile ou à B, au choix (`healing_ritual_single_wound_goes_to_pile_or_hero`) — A3.
- **C8** — En combat, ou sans Blessure en main : pas proposée (`healing_ritual_needs_a_wound_outside_combat`).

### Source gelée

- **C9** — Après la pose, B ne peut plus prendre son dé gratuit ; ses jetons, ses cristaux et le dé de plus de Source de mana
  (« un dé de plus de la Source », `card.mana_draw`) restent utilisables
  (`source_freeze_blocks_only_the_usual_die`) — S1.
- **C10** — A garde son dé gratuit pendant ce tour et le suivant (`source_freeze_does_not_block_its_owner`).
- **C11** — Au tour suivant de A, Source bleu, or et noir : seul le cristal bleu est proposé ; pris, le dé n'est pas relancé, la compétence
  revient retournée et B retrouve son dé (`source_freeze_gives_a_crystal_shown_in_the_source`).
- **C12** — A relance d'abord un dé avec une carte : les couleurs proposées suivent la Source du moment
  (`source_freeze_crystal_follows_the_current_source`) — S3.
- **C13** — Tant qu'un cristal peut être pris, A ne peut pas finir son tour ; sans couleur de base dans la Source, il le peut et la compétence
  revient sans cristal (`turn_cannot_end_before_taking_the_frozen_crystal`).
- **C14** — A a déjà 3 cristaux bleus et prend le bleu : il gagne un jeton, règle existante des cristaux en trop
  (`source_freeze_full_inventory_gives_a_token`).

### Danse de la pluie

- **C15** — Ce tour, de jour, une colline coûte 1 à A, un marais 3 (`prayer_of_weather_reduces_terrain_for_its_owner`).
- **C16** — Au tour de B, une plaine coûte 3, un marais 5, une cité 3 (`prayer_of_weather_raises_terrain_for_others`) — S1.
- **C17** — B a un effet qui baisse le coût de 2, au moins 1 : une plaine lui coûte 2 (1 puis +1)
  (`prayer_of_weather_applies_after_other_changes`) — S2.
- **C18** — Vol et exploration coûtent comme sans l'effet, à A comme à B (`prayer_of_weather_ignores_flight_and_exploration`) — S1.
- **C19** — Au début du tour suivant de A, les coûts redeviennent normaux pour tous, A compris (`prayer_of_weather_ends_at_owner_next_turn`).

### Mana imposé

- **C20** — A choisit rouge : il gagne un jeton rouge ; or n'est pas proposé, noir l'est (`mana_exploit_gives_a_token_of_any_color_but_gold`).
- **C21** — B paie un effet renforcé en bleu : une Blessure en main, reçue avant l'effet ; en rouge : aucune
  (`mana_exploit_wounds_for_another_color`).
- **C22** — B paie bleu, bleu puis vert dans le même tour : deux Blessures, une par couleur (`mana_exploit_wounds_once_per_color`).
- **C23** — B paie du rouge avec un mana or : aucune Blessure ; du bleu avec de l'or : une. Un mana changé par
  Polarisation (Arythea) compte pour sa couleur finale (`mana_exploit_reads_the_final_color`) — *Polarization* S3.
- **C24** — Un sort renforcé payé noir et bleu contre Mana imposé rouge : deux Blessures (`mana_exploit_counts_black`).
- **C25** — A n'est jamais puni par son propre effet (`mana_exploit_spares_its_owner`).
- **C26** — B active une unité, achète un sort ou fait une offrande avec du mana bleu : une Blessure dans chaque cas
  (`mana_exploit_covers_every_payment`).
- **C27** — B, en combat avec une limite de main de 5 et 4 Blessures reçues, paie un mana d'une autre couleur : il est assommé
  (`mana_exploit_wound_counts_for_knock_out`) — MKUE p. 9, 5.c.

### Fuite de mana, Brûlure de mana

- **C28** — B a un cristal rouge et un vert, C aucun : B en perd un, tiré par le générateur de la partie, C prend une Blessure
  (`mana_meltdown_takes_a_crystal_or_wounds`).
- **C29** — Inventaire de 3 rouges et 1 vert : sur un grand nombre de graines, le rouge sort environ 3 fois sur 4
  (`mana_meltdown_draw_is_weighted`) — S2.
- **C30** — B perd un rouge, C un vert : A prend le rouge, le vert ou rien. Si personne n'a perdu de cristal, pas de décision
  (`mana_meltdown_caster_picks_one_lost_crystal`) — S1.
- **C31** — Brûlure de mana, rouge : chaque joueur prend une Blessure par cristal rouge, A compris, puis A gagne deux cristaux rouges
  (`mana_radiance_wounds_everyone`).

### Malédiction de mana

- **C32** — A garde un dé bleu : à son tour, B utilise deux manas bleus et prend une seule Blessure ; au tour d'après, il en reprend une
  (`mana_curse_wounds_once_per_turn`).
- **C33** — L'effet de base ne blesse personne (`mana_claim_wounds_nobody`).
- **C34** — Malédiction bleue et Mana imposé rouge ensemble : un mana bleu donne deux Blessures (`mana_curse_and_exploit_add_up`).
- **C35** — L'effet s'arrête à la fin de la manche, avec le retour du dé (`mana_curse_ends_with_the_round`).

### Lecture d'esprit, Vol d'esprit

- **C36** — A choisit bleu ; B a une seule carte bleue : elle est défaussée sans rien demander (`mind_read_discards_a_single_match`).
- **C37** — B a deux cartes bleues différentes : c'est à B de choisir, puis la main revient à A ; deux exemplaires de la même carte ne font pas
  de choix (`mind_read_victim_chooses_the_discard`).
- **C38** — B n'a pas de carte bleue : sa main est montrée à tous jusqu'à la fin du tour de A, et il ne défausse rien
  (`mind_read_reveals_a_hand_without_match`).
- **C39** — À 3 et 4 joueurs, les victimes répondent dans l'ordre du tour, à partir du joueur qui suit A
  (`mind_read_victims_answer_in_turn_order`).
- **C40** — Un artefact ne compte pas ; une carte de deux couleurs compte pour chacune (`mind_read_reads_spells_and_actions_only`) — S3.
- **C41** — Vol d'esprit : B a défaussé une action, C un sort : A prend l'action en main, ou rien ; elle lui appartient jusqu'à la fin de la partie
  (`mind_steal_takes_a_discarded_action`).

### Flux d'énergie, Vol d'énergie

- **C42** — A rend une unité disponible, puis épuise chez B une unité de niveau II au plus, puis chez C, ou passe à chaque fois
  (`energy_flow_spends_one_unit_per_opponent`).
- **C43** — Niveau III : seulement avec l'effet renforcé ; niveau IV : jamais (`energy_steal_reaches_level_three`).
- **C44** — Un adversaire sans unité disponible du niveau voulu est passé sans question ; une unité blessée et disponible est proposée
  (`energy_flow_skips_opponents_without_target`) — S2.

### Durée, tours et combats

- **C45** — Une compétence compétitive au centre revient, retournée, au début du tour suivant de son propriétaire, à son tour passé, à un tour
  supplémentaire et à la fin de la manche ; Source gelée attend le cristal si le tour est joué
  (`competitive_center_skills_return_on_time`) — Compendium, *Skill Tokens* S4.
- **C46** — B se défend partiellement contre A et paie un mana puni : pas de Blessure ; en défense complète : une Blessure, comptée pour l'assommer
  (`partial_defense_escapes_turn_effects`) — S6.
- **C47** — Même chose pour la part d'un invité dans un assaut coopératif : elle est touchée (`cooperative_share_suffers_turn_effects`).
- **C48** — Effets subis : B, blessé par A et dont C épuise une unité, lit les deux au début de son tour, avec leur auteur ; la liste est vide
  après la fin de ce tour (`suffered_effects_list_until_end_of_turn`).

### Ordinateurs

- **C49** — Victime de Lecture d'esprit, un ordinateur défausse sa carte de plus faible valeur (`card_values`)
  (`ai_discards_its_least_valuable_match`).
- **C50** — Vol d'esprit : il prend l'action de plus grande valeur ; il refuse une action de base (`ai_steals_only_a_better_card`).
- **C51** — Flux d'énergie : il épuise chez chaque adversaire l'unité disponible du plus haut niveau permis (`ai_spends_the_best_unit`).
- **C52** — Fuite de mana : il prend un cristal perdu si son Inventaire a de la place (`ai_takes_a_lost_crystal`).
- **C53** — Nouveau terme de note, `setbacks` : Blessures données, cristaux perdus et unités épuisées chez les adversaires ce tour. À situation
  égale, il donne la Blessure du Rituel de souffrance au héros plutôt qu'à la pile (`ai_values_opponent_setbacks`).
  Précision du fil 2 : la note compte aussi le cristal à venir de sa Source gelée au centre, sans quoi il ne la posait jamais
  (`ai_puts_the_freeze_for_a_crystal_to_come`) ; à la frontière de Lecture d'esprit et de Fuite de mana, elle compte ce qui est sûr et public (un
  cristal, une perte par adversaire), moins le cristal payé.
- **C54** — Sous Mana imposé rouge, à effets égaux, il paie en rouge plutôt qu'en bleu : le coup simulé contient déjà la Blessure
  (`ai_avoids_a_punished_mana`).
- **C55** — Son tour suivant sous Source gelée se finit : il prend le cristal (`ai_takes_the_frozen_crystal`).
- **C56** — Information cachée : deux états identiques sauf les mains adverses donnent la même valeur à Lecture d'esprit, et deux états identiques
  sauf le générateur la même valeur à Fuite de mana (`ai_mind_read_ignores_hidden_hands`, `ai_meltdown_ignores_the_generator`).
- **C67** — Puits de mana : la note compte les jetons promis aux tours à venir de la manche (`future_mana` par jeton). Tours à venir : la pioche
  divisée par la limite de main, arrondie au-dessus ; 0 une fois la fin de la manche annoncée. Sans besoin de mana ce tour, l'ordinateur garde
  le dé pour les tours suivants (`ai_claims_mana_for_the_coming_turns`) — D6.
- **C68** — Flux d'énergie : une unité disponible et non blessée vaut `ready_units` par niveau tant qu'il reste un tour à venir ; redressée, elle
  vaut donc même sans servir ce tour (`ai_values_a_ready_unit_for_the_coming_turns`) — D6.
- **C69** — Lecture d'esprit : la note compte la défausse probable de chaque adversaire, d'après la seule taille de sa main (public) : `setbacks`
  fois 1 − (3/4)^cartes (`ai_counts_the_probable_discard`). Le contenu des mains reste ignoré (C56) — D6.

### Écran

- **C57** — L'étape Options montre la case des interactions dans les trois scénarios compétitifs, cochée ; pas ailleurs. « Rejouer » reprend le
  choix (`competitive_options_offer_interactions`).
- **C58** — Les compétences adverses au centre sont listées avec leur propriétaire et leur effet sur le joueur de l'écran, ainsi que la
  Malédiction de mana (`screen_lists_effects_against_the_player`).
- **C59** — Un paiement qui coûterait une Blessure le dit sur son bouton (`payment_button_warns_of_a_wound`).
- **C60** — Rituel de souffrance : un bouton par choix, avec le nom du héros (`healing_ritual_buttons_name_the_hero`).
- **C61** — La victime humaine d'une Lecture d'esprit a une fenêtre avec ses cartes de la couleur ; à plusieurs humains, le bandeau de passage
  d'écran la précède et la suit (`mind_read_passes_the_screen_to_the_victim`).
- **C62** — Le lanceur voit les mains montrées, les cartes défaussées, et choisit le vol ; de même le cristal et les unités
  (`caster_window_shows_the_follow_up`).
- **C63** — Au passage d'écran, une ligne par effet subi ; un humain seul contre des ordinateurs, sans passage d'écran, les lit au début de son tour
  (`suffered_effects_are_told_at_turn_start`).
- **C64** — Source gelée : le bouton « Finir le tour » est inactif et dit de prendre le cristal ; un bouton par couleur
  (`end_turn_explains_the_frozen_crystal`).
- **C65** — « rien en solo » n'est plus montré pour Fuite de mana dans une partie avec interactions (`meltdown_text_is_not_solo_in_competition`).
  Dans cette partie seulement, les boutons disent aussi ce que les sorts font aux autres joueurs (issue #480) : Blessure de
  Malédiction de mana, unité épuisée par Flux et Vol d'énergie, Blessures de tous par Brûlure de mana
  (`spell_buttons_tell_what_they_do_to_the_others`) ; les cristaux de Lecture d'esprit ont une étoile
  (`mind_read_crystals_are_starred_in_competition`). La ligne d'un sort lancé, dans la zone de jeu, reprend le texte du bouton.
- **C66** — Chaque effet subi, action et fait du tour a un libellé dans les deux langues (`interaction_texts_exist_in_both_languages`).

### Critères mesurés

Arène, 4 cœurs, mesures comparées à celles de `main` sur la même machine et les mêmes graines.

- **A1** — Conquête éclair, Normal contre Facile à 2 : Normal gagne au moins 60 % de 100 parties (erreur : 5 points ; `main` : 66,5 %), graines de
  confirmation neuves.
- **A2** — Conquête éclair, deux Normal, 100 parties : Gloire moyenne au plus 3 points sous `main` (erreur d'un écart : 1,4 ; les effets subis en
  coûtent un peu), et cités prises et révélées par partie sans baisse au-delà de deux fois l'erreur.
- **A3** — `arena --scenario all --games 5`, Facile et Normal : aucune anomalie, aucune partie sans fin.
- **A4** — Temps de réflexion de Normal, Conquête éclair à 2 et à 4 : p99 au plus 10 % au-dessus de `main`.
- **A5** — Mêmes 100 parties que A2 : chaque compétence et chaque sort compétitif gagné est utilisé au moins une fois sur deux ; les cas en
  dessous sont expliqués dans la spec.

Résultats du fil 2 (2026-12-23, 4 cœurs, `main` à 314ca7c ; ± : erreur d'un écart ; méthode dans le plan) :

| Critère | Mesure | Résultat |
|---|---|---|
| A1 | Normal gagne 65 % de 100 parties (33 sur 50 en premier siège, 32 sur 50 en second), graines 8001 à 8100 | atteint |
| A2 | Gloire 23,2 ± 0,6 contre 23,0 ± 0,6 sur `main` ; par partie, cités prises 0,03 contre 0,04 (± 0,02), révélées 1,34 contre 1,38 (± 0,07) | atteint |
| A3 | 16 configurations, 5 parties, Facile et Normal : 160 parties, aucune anomalie | atteint |
| A4 | p99 à 2 : 725 ms contre 717 (+1 %, 100 parties) ; à 4 : 880 contre 810 (+9 %, 48 parties, intervalle à 95 % : −8 à +28 %) | atteint, à 4 de justesse et sans certitude |
| A5 | voir ci-dessous | cinq sur huit ; trois sorts sous la moitié, expliqués |

A5, possesseurs qui l'ont utilisé au moins une fois, à 2 (100 parties) : Danse de la pluie 11 sur 11, Mana imposé 12 sur 13, Rituel de
souffrance 7 sur 8, Source gelée 7 sur 8, Fuite de mana 9 sur 13 ; sous la moitié :

- **Lecture d'esprit**, 4 sur 10 : quatre des six autres n'ont jamais pu la lancer (carte en main et mana au même moment) ; 4 sur 6 quand
  elle est jouable.
- **Flux d'énergie**, 4 sur 12 : deux ne l'ont jamais eu jouable. Pour les autres, la note ne donne pas de valeur à une unité redevenue
  disponible, seulement à ce qu'elle fait dans le même tour, et l'adversaire n'a souvent aucune unité disponible à épuiser.
- **Puits de mana**, 2 sur 8 : la note ne voit que le mana du tour, pas les jetons des tours suivants. Limite de la spec #201, pas de celle-ci.

À 4 (48 parties), les huit sont à la moitié ou plus (Puits de mana 3 sur 6, les autres au moins 5 sur 6).

**Après la correction C67 à C69** (2026-12-24, D6 ; même `main`, mêmes graines, plus 6101 à 6200 en confirmation) :

| Critère | Mesure | Résultat |
|---|---|---|
| A1 | Normal gagne 69 % de 100 parties (29 sur 50 en premier siège, 40 sur 50 en second) | atteint |
| A2 | Graines neuves : Gloire 23,8 ± 0,7 contre 23,6 ± 0,7 sur `main` ; cités prises 0,07 contre 0,04, révélées 1,40 contre 1,40 | atteint |
| A3 | 160 parties, aucune anomalie | atteint |
| A4 | p99 à 2 : 286 ms contre 292 (−2 %, 100 parties) ; à 4 : 502 contre 463 (+8 %, 48 parties) | atteint, à 4 toujours de justesse |
| A5 | Tableau suivant | sept sur huit à 2, huit sur huit à 4 |

A5, possesseurs qui l'ont utilisé au moins une fois ; entre parenthèses, ceux qui ont pu le jouer :

| Effet | Avant, à 2 (100 parties) | Après, à 2 (200 parties) | Après, à 4 (48 parties) |
|---|---|---|---|
| Lecture d'esprit | 4 sur 10 (6) | 15 sur 22 (18) | 9 sur 10 (9) |
| Flux d'énergie | 4 sur 12 (10) | 8 sur 21 (11) | 7 sur 9 (7) |
| Puits de mana | 2 sur 8 (8) | 12 sur 18 (16) | 6 sur 7 (6) |
| Fuite de mana | 9 sur 13 (12) | 15 sur 22 (18) | 7 sur 8 (8) |
| Rituel de souffrance | 7 sur 8 (7) | 16 sur 23 (16) | 8 sur 10 (8) |

Source gelée, Danse de la pluie et Mana imposé : au moins 16 sur 17 à 2, toujours à 4. **Flux d'énergie** reste sous la moitié à 2 : dix des
vingt et un possesseurs n'ont jamais eu ensemble la carte, le mana vert et une unité épuisée ; il est lancé 8 fois sur 11 quand il peut l'être.
Poids posés du premier coup (`future_mana` 0,4, `ready_units` 0,2), non réglés.

La note sert aussi hors compétition : en Conquête en solitaire, Gloire 40,2 ± 1,6 contre 41,3 ± 1,5 sur `main` (60 parties, graines 9101 à 9160) ;
en Coopération éclair à 2, 26,3 contre 26,5 (30 parties, graines 9201 à 9230). Pas d'écart mesurable.

Repère pris à la rédaction sur `main` (17d34a8), Conquête éclair, deux Normal, 12 parties, graines 1 à 12 : Gloire 25,4 et 27,9, p99 292 et
311 ms, 0,0 et 0,1 cité prise. Trop court pour servir de référence : A1 à A5 se mesurent de nouveau des deux côtés.

### Tests existants modifiés

- `skills_content_has_ten_skills_per_hero`, et la validation du contenu (`validate_skills`) : 11 par héros, dont une coopérative et une
  compétitive.
- `each_player_has_nine_skills_without_interactive` (`core/tests/multijoueur.rs`) : devient le cas « sans » de C2.
- Les listes faites sur `Skill::ALL` : `core/tests/competences.rs`, `ui/tests/competences.rs`, `ui/tests/texte_des_cartes.rs`,
  `persistance/tests/parties_preparees.rs` : 44 compétences ; les parties préparées en solo excluent les compétitives.
- `conquetes.rs` (`SpellSet::WithoutCompetitive` de la Conquête totale) : vrai seulement sans interactions.
- `parcours_j6.rs` (sorts exclus en solo) et `mana_meltdown_basic_sideways_only` (`sorts_deplacement.rs`) : restent vrais, inchangés.
- `competitive_options_offer_cooperative_assault` (`ui/tests/ecran_partage.rs`) : l'étape Options a une case de plus.
- Instantanés de `persistance/tests/format` : champs nouveaux ; témoins des versions gardées inchangés.

## Cas limites et refus

Après l'annonce de la fin de la manche, ou la fin de la partie déclenchée :

- **L1** — Fuite de mana de base : non jouable, la carte se joue de côté ; Brûlure de mana ne touche que le lanceur.
- **L2** — Puits de mana et Malédiction de mana ont le même effet : aucune Blessure pour les autres.
- **L3** — Lecture d'esprit et Vol d'esprit : seulement le cristal. Flux et Vol d'énergie : seulement l'unité rendue disponible (et soignée).
- **L4** — Rituel de souffrance : les Blessures vont à la pile (O5).
- **L5** — Source gelée : pas proposée.
- **L6** — Danse de la pluie : −2 pour le propriétaire, rien pour les autres.
- **L7** — Mana imposé : le jeton, et rien pour les autres ; retournée aussitôt.
- **L8** — Un effet déjà en place au moment de l'annonce continue jusqu'à son terme.

Autres :

- **L9** — Victime à la main vide : rien à montrer ni à défausser pour Lecture d'esprit.
- **L10** — Aucune unité à rendre disponible : Flux d'énergie reste refusé, comme aujourd'hui (spec 057).
- **L11** — Compétence compétitive en jeu et propriétaire dont c'est le dernier tour de la manche : retour à la fin de la manche.
- **L12** — Assaut coopératif ou combat entre joueurs en cours : une décision en attente de cette spec passe avant la suite du combat.
- **L13** — Répétition d'un sort par un autre effet (sort lancé depuis l'offre, copie) : mêmes effets sur les autres joueurs.

## Interactions avec l'existant

| Point | Question | Cas |
|---|---|---|
| Nombre de joueurs | 2 à 4 ; solo et coopérations inchangés | C1, C4, C39 |
| Ordinateur | Répond à chaque nouvelle décision. Pas de répétition sans fin : chaque action nouvelle retourne une compétence, dépense une carte ou vide une décision | C49 à C56, A3 |
| Retour en arrière | Bloqué par un tirage, une main montrée ou le choix d'une victime ; permis après une Blessure donnée ou une unité épuisée | tableau des événements |
| Sauvegarde | Champs ajoutés avec valeur par défaut. Une ancienne partie se charge sans interactions et garde ses effets de solo ; une décision en attente se sauvegarde | C2 (`old_save_loads_without_interactions`, `pending_mind_read_survives_a_save`) |
| Tutoriel et explications | Le tutoriel est en solo : aucune étape touchée. L'explication « sort » reste juste | C4 |
| Temps de calcul | Une question par adversaire plutôt que toutes les combinaisons d'unités | A4 |

## Information cachée

Champs ajoutés à `PlayerView`, tous publics dans le jeu de table :

- effets en place contre le joueur : compétences au centre avec propriétaire et couleur, Malédictions de mana avec couleur et propriétaire ;
- Blessures que coûterait l'usage d'un mana d'une couleur donnée, calculées par le moteur ;
- effets subis ;
- mains montrées, jusqu'à la fin du tour du lanceur ;
- décision en attente : pour la victime, ses cartes de la couleur ; pour le lanceur, cristaux perdus, cartes défaussées ou unités ; pour les autres,
  seulement qui l'on attend.

Une victime qui choisit entre plusieurs cartes ne révèle que la carte défaussée, pas qu'elle avait le choix d'un nombre donné de cartes. Mains adverses et
générateur : C56. Un ordinateur ne garde pas en mémoire une main montrée.

## Libellés (i18n)

Les textes des quatre sorts décrivent déjà l'effet à plusieurs (`card.mana_meltdown`, `card.mana_claim`, `card.mind_read`, `card.energy_flow`) et ne
changent pas. Clés réutilisées : `skill.center_of` (« {skill} de {player} »), `skill.choose_color`, `skill.throw_wounds`, `skill.flipped`,
`hand_over.title`, `hand_over.reveal`, `hand_over.hint`.

| Clé | fr | en | Paramètres |
|---|---|---|---|
| `new_game.options.interactions` | Compétences et sorts contre les autres joueurs | Skills and spells against other players | — |
| `new_game.options.interactions_help` | Chaque héros a une compétence de plus, dirigée contre les autres, et quatre sorts peuvent leur nuire. Décochez pour une partie plus amicale. | Each hero has one more skill, aimed at the others, and four spells can harm them. Uncheck for a friendlier game. | — |
| `skill.healing_ritual.name` | Rituel de souffrance | Healing Ritual | — |
| `skill.healing_ritual.text` | Une fois par manche, hors combat, en la retournant : détruisez jusqu'à deux Blessures de votre main. L'une d'elles va dans la main du héros le plus proche. | Once per Round, outside combat, by flipping it: destroy up to two Wounds from your hand. One of them goes to the hand of the closest hero. | — |
| `skill.source_freeze.name` | Source gelée | Source Freeze | — |
| `skill.source_freeze.text` | Une fois par manche : posez la compétence sur la Source. Les autres joueurs ne peuvent plus utiliser leur dé habituel. À votre tour suivant, gagnez un cristal d'une couleur de base visible dans la Source, puis reprenez la compétence, retournée. | Once per Round: put the skill on the Source. Other players can no longer use their usual die. On your next turn, gain a crystal of a basic color shown in the Source, then take the skill back, flipped. | — |
| `skill.prayer_of_weather.name` | Danse de la pluie | Prayer of Weather | — |
| `skill.prayer_of_weather.text` | Une fois par manche : jusqu'au début de votre prochain tour, chaque terrain vous coûte 2 points de moins, sans descendre sous 1, et coûte 1 point de plus aux autres joueurs, sans dépasser 5. | Once per Round: until the start of your next turn, every terrain costs you 2 points less, but not below 1, and costs other players 1 point more, but not above 5. | — |
| `skill.mana_exploit.name` | Mana imposé | Mana Exploit | — |
| `skill.mana_exploit.text` | Une fois par manche : choisissez une couleur sauf <gold>or</gold> et gagnez un jeton de cette couleur. Jusqu'au début de votre prochain tour, un autre joueur qui utilise à son tour un mana d'une autre couleur prend une Blessure, une seule par couleur. | Once per Round: choose a color other than <gold>gold</gold> and gain a mana token of it. Until the start of your next turn, another player who uses mana of a different color on their turn takes a Wound, only one per color. | — |
| `effect.give_wound` | Une Blessure à {player} | One Wound to {player} | player |
| `effect.wound_to_pile` | Une Blessure à la pile | One Wound to the pile | — |
| `effect.wounds_to_pile_and_hero` | Deux Blessures : une à la pile, une à {player} | Two Wounds: one to the pile, one to {player} | player |
| `effect.source_freeze` | Dé habituel interdit aux autres | Usual die forbidden to others | — |
| `effect.others_lose_crystal` | Chaque autre joueur perd un cristal, ou prend une Blessure ; vous pouvez prendre un des cristaux perdus | Each other player loses a crystal or takes a Wound; you may take one of the lost crystals | issue #480 |
| `effect.all_wounds_per_crystal` | chaque joueur prend une Blessure par cristal {color}, puis vous gagnez deux cristaux {color} | each player takes a Wound per {color} crystal, then you gain two {color} crystals | issue #480 |
| `effect.with_others` | {effect} ; {others} | {effect}; {others} | issue #480 |
| `effect.others_wound_by_color` | une Blessure par tour à tout autre joueur qui utilise cette couleur | one Wound per turn to any other player who uses that color | issue #480 |
| `effect.others_spend_unit` | vous pouvez épuiser une unité de niveau {level} au plus chez chaque autre joueur | you may spend a Unit of level {level} or lower of each other player | issue #480 |
| `competition.against_title` | Effets contre vous | Effects against you | — |
| `competition.in_place` | Agit jusqu'à votre prochain tour | Active until your next turn | — |
| `competition.freeze` | Dé habituel de la Source interdit | Usual Source die forbidden | — |
| `competition.weather` | Terrains +1 (5 au plus) | Terrain costs +1 (max 5) | — |
| `competition.exploit` | Une Blessure par autre couleur que {color} | One Wound per color other than {color} | color |
| `competition.curse` | Une Blessure par tour pour du mana {color} | One Wound per turn for {color} mana | color |
| `competition.payment_wound` | {count} Blessure(s) | {count} Wound(s) | count |
| `competition.take_crystal` | Prendre un cristal {color} | Take a {color} crystal | color |
| `competition.freeze_first` | Prenez d'abord le cristal de {skill}. | First take the crystal from {skill}. | skill |
| `competition.discard_title` | {skill} de {player} : défaussez une carte | {player}'s {skill}: discard a card | skill, player |
| `competition.hand_shown` | {player} n'a pas cette couleur et montre sa main. | {player} has no such color and shows their hand. | player |
| `competition.steal_title` | Voler une carte défaussée | Steal a discarded card | — |
| `competition.crystal_title` | Prendre un des cristaux perdus | Take one of the lost crystals | — |
| `competition.unit_title` | Épuiser une unité de {player} | Spend one of {player}'s units | player |
| `competition.unit_spend` | Épuiser | Spend | — |
| `competition.decline` | Aucun | None | — |
| `competition.waiting` | {player} choisit une carte à défausser | {player} is choosing a card to discard | player |
| `suffered.title` | Depuis votre dernier tour | Since your last turn | — |
| `suffered.wound` | {player}, {source} : {count} Blessure(s) reçue(s) | {player}, {source}: {count} Wound(s) taken | player, source, count |
| `suffered.crystal` | {player}, {source} : cristal {color} perdu | {player}, {source}: {color} crystal lost | player, source, color |
| `suffered.discard` | {player}, {source} : {card} défaussée | {player}, {source}: {card} discarded | player, source, card |
| `suffered.stolen` | {player}, {source} : {card} volée | {player}, {source}: {card} stolen | player, source, card |
| `suffered.unit` | {player}, {source} : {unit} épuisée | {player}, {source}: {unit} spent | player, source, unit |
| `turn_fact.wound_given` | Blessure donnée à {player} | Wound given to {player} | player |
| `turn_fact.crystal_lost` | {player} : cristal {color} perdu | {player}: {color} crystal lost | player, color |
| `turn_fact.card_discarded` | {player} : {card} défaussée | {player}: {card} discarded | player, card |
| `turn_fact.card_stolen` | {card} volée à {player} | {card} stolen from {player} | card, player |
| `turn_fact.unit_spent` | {player} : {unit} épuisée | {player}: {unit} spent | player, unit |

## Interface

- **Option** : case de l'étape Options, sous l'Assaut coopératif (C57 ; `new_game.options.interactions`).
- **Effets contre vous** : lignes en tête du panneau des compétences (dessous, il faudrait défiler pour les lire), à la place des avantages offerts par les alliés en coopération (C58 ; effets en
  place ; `skill.center_of`, `competition.freeze`, `competition.weather`, `competition.exploit`, `competition.curse`). L'infobulle donne le texte de la
  compétence ou du sort.
- **Source gelée** : les dés grisés comme quand le dé du tour est pris (C9, C58) ; teinte vérifiée à l'œil. Sur la ligne de la compétence de
  son propriétaire, « Dé habituel interdit aux autres », puis « Agit jusqu'à votre prochain tour » une fois posée.
- **Paiement puni** : le bouton ajoute « 1 Blessure(s) » accordé au nombre (C59 ; Blessures par couleur ; `competition.payment_wound`).
- **Rituel de souffrance** : un bouton par choix sur la ligne de la compétence, sans fenêtre (C60 ; actions légales ; `effect.give_wound`, `effect.wound_to_pile`,
  `effect.wounds_to_pile_and_hero`).
- **Fenêtre de la victime** : les cartes de la couleur en grand ; pas de fermeture sans choix (C61 ; décision en attente ;
  `competition.discard_title`).
- **Fenêtre du lanceur** : choix de la carte, du cristal ou de l'unité, avec « Aucun », puis les mains montrées dessous (C62 ; décision en attente, mains
  montrées ; `competition.hand_shown`, `competition.steal_title`, `competition.crystal_title`, `competition.unit_title`, `competition.decline`).
- **Effets subis** : dans les lignes « depuis votre dernier tour » du bandeau de passage ; sans bandeau, un encart au début du tour, fermé par la
  première action (C63 ; effets subis ; `suffered.*`).
- **Fin du tour** : bouton inactif et raison (C64 ; compétence au centre ; `competition.freeze_first`).
- **Encart d'un adversaire** : ce qu'il a fait aux autres, dans les faits de son tour (C66 ; `turn_facts` ; `turn_fact.wound_given`,
  `turn_fact.crystal_lost`, `turn_fact.card_discarded`, `turn_fact.card_stolen`, `turn_fact.unit_spent`).

**Parties préparées** :

| Nom | Départ | À vérifier |
|---|---|---|
| `competition-competences` | Conquête éclair, Arythea (Rituel de souffrance, Mana imposé par l'offre commune, 2 Blessures) et Goldyx (Source gelée), deux humains, tour d'Arythea | choix du Rituel, passage d'écran avec la Blessure subie, paiement puni, dé interdit, cristal exigé avant la fin du tour |
| `competition-meteo` | Conquête éclair, Norowas (Danse de la pluie) et Tovak à côté d'une cité | coûts affichés aux deux joueurs, entrée dans la cité |
| `competition-sorts` | Conquête éclair, trois humains ; Tovak a Lecture d'esprit, Fuite de mana et le mana ; de nuit | défausse choisie par la victime, main montrée, vol, cristal perdu et pris |
| `competition-energie` | Conquête éclair, un humain contre deux Normal ; l'humain a Flux d'énergie et une unité épuisée | une question par adversaire ; réponse des ordinateurs ; encart des effets subis sans passage d'écran |

## Hors périmètre

- Tuer ou bloquer un joueur par ces effets au-delà des règles ci-dessus ; combat interactif (MKUE p. 17).
- Ordinateurs : retenir une main montrée, prévoir ce que l'adversaire défaussera, jouer un effet au moment qui gêne le plus. Le niveau Difficile
  (issues #302 et #303, v0.7.0) s'en chargera.
- Changer cette option en cours de partie.

## Questions ouvertes

Aucune.

## Décisions

- **D1** (Mathieu, 2026-12-23) — Une seule option pour les compétences et les sorts, cochée par défaut. Cas : C2, C3, C57.
- **D2** (Mathieu, 2026-12-23) — Lecture d'esprit : la victime choisit la carte qu'elle défausse, et l'écran lui passe quand elle a un vrai
  choix. Cas : C36, C37, C61.
- **D3** (Mathieu, 2026-12-23) — *Prayer of Weather* s'appelle « Danse de la pluie », le nom de la tuile française.
- **D4** (Mathieu, 2026-12-23) — Source gelée : si le tour suivant du propriétaire est passé, il perd le cristal. Cas : C45.
- **Spec validée** par Mathieu le 2026-12-23.
- **D5** (Mathieu, 2026-12-24) — L'ajout du fil 2 est gardé : les ordinateurs comptent le cristal à venir de Source gelée. Cas : C53.
- **D6** (Mathieu, 2026-12-24) — Les trois sorts sous la moitié d'A5 sont corrigés avant la fusion : la note regarde les tours à venir de la
  manche, puis A1 à A5 sont mesurés de nouveau. Cas : C67 à C69.
