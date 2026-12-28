# #267 — Compétences coopératives rendues par un allié

- Statut : validée (Mathieu, 2026-12-15)
- Issue : #267 (Epic #196, milestone v0.5.0)
- Dépend de : spec 058 (compétences posées au centre, groupe G), #198 (Coopération totale et éclair), #197 (assaut
  coopératif : tours joués d'avance, jeton d'ordre retourné), #191 (moteur à plusieurs), #192 (écran partagé)
- Livret : MKUE p. 3 (*Pile of Skill tokens*) ; p. 5 (*Using Skills* 2.b, 4.b) ; p. 6, 2.c ; p. 20 (*Cards and
  Skills*)
- Compendium : *Skill Tokens* S4, S5 ; *Ritual of Pain* S1, S2 ; *SOURCE Opening* S1 à S5 ; *Mana Overload* S1 à S6 ;
  *Time Bending* S14 (`26-spell-cards.md`)
- Texte des compétences : `cartes/heros-et-competences.md`, *Compétences coopératives*
- Crates touchées : arcanum-core, arcanum-i18n (libellés), arcanum-ui, arcanum-persistance (partie préparée)
- Implémentation en **deux fils** (CLAUDE.md, moteur et écran à la fois) : moteur et contenu (C1 à C14), puis
  libellés, écran, partie préparée, vérification à l'œil et docs (C15 à C18).

## Objectif

En Coopération totale ou éclair, chaque héros retrouve sa dixième compétence, la coopérative (Rituel de guérison,
Embrasure de la Source, Temps calme, Surcharge de mana). Son propriétaire en tire l'effet immédiat et la pose au
centre ; jusqu'au début de son tour suivant, un **allié** peut la lui **rendre** pour en tirer l'avantage différé.
Le solo garde la règle de la spec 058 (l'avantage revient au propriétaire à son tour suivant).

## Règles

- **Contenu** (MKUE p. 3, *Pile of Skill tokens* ; p. 20, *Cards and Skills* ; Compendium, *Skill Tokens* S5) : en
  coopératif, la pile de chaque joueur a **10** compétences, la coopérative comprise (aujourd'hui 9 : spec #198, D2,
  test `cooperative_dummy_has_no_skills`). À plusieurs en compétitif, rien ne change : 9, sans interactives (spec #191
  D2, test `each_player_has_nine_skills_without_interactive` ; la compétitive est l'issue #206). Le fantôme n'a
  toujours aucune compétence (spec #198, C6).
- **Qui prend l'avantage** (Compendium, *Skill Tokens* S5 : *in cooperative games, it accrues to other players*) :
  en coopératif, **un allié seulement**, jamais le propriétaire ni le fantôme. Le propriétaire est le joueur qui a
  la compétence devant lui, quel que soit le héros du jeton (MKUE p. 5, 2.b : une coopérative d'un autre héros prise
  dans l'offre commune se pose et se rend de même).
- **Quand** (MKUE p. 5, 4.b ; p. 6, 2.c ; Compendium, *Skill Tokens* S4) : dès qu'elle est posée (Q1) et **jusqu'au
  début du tour suivant du propriétaire**, que ce tour soit joué ou passé (jeton d'ordre retourné après un assaut
  coopératif, spec #197) ; la fin de la manche la reprend avant, comme aujourd'hui (spec 058 C38). L'allié la rend
  pendant son tour, ou pendant sa part d'un assaut coopératif, qui est son tour joué d'avance (Compendium, *Skill
  Tokens* S6 ; Q1).
- **Rendre** (texte : *return it to you, face down*) : la compétence revient **tout de suite** au propriétaire,
  **retournée** jusqu'à la manche suivante (MKUE p. 4, 2.g) ; l'allié a l'avantage pour ce tour. Un seul allié la rend :
  la première à la prendre. Si personne ne la rend, elle revient retournée au début du tour suivant du propriétaire,
  **sans avantage** pour lui.
- **Déclenchement** (D2) : en coopératif, **au choix de l'allié** pour le Rituel de guérison, Embrasure de la Source
  et Temps calme, à tout moment de son tour ; d'office pour Surcharge de mana seulement, dont le texte désigne lui-même
  le bénéficiaire (« le premier joueur qui… » ; spec 058, Q2). En solo, rien ne change (spec 058, Q2 : Temps calme
  d'office au début du tour suivant).
- **Rituel de guérison** (*Ritual of Pain*) : l'allié joue **une** Blessure de côté pour +3, en combat aussi
  (Compendium, *Ritual of Pain* S1) ; elle va dans sa défausse à la fin du tour (S2), comme en solo.
- **Embrasure de la Source** (*Source Opening*) : l'allié prend un dé de plus, d'une couleur de base (S4, S5) ; le
  **propriétaire** gagne un cristal de cette couleur, pris à la réserve (S2) ; l'allié décide à la fin de **son** tour
  de relancer ce dé ou non (S1, S3). Inventaire du propriétaire plein dans cette couleur : Q3.
- **Temps calme** (*Calming the Weather*) : −2 pour le propriétaire ce tour, comme en solo ; l'allié qui le rend a −1
  sur tous les terrains pour le reste de son tour, jamais sous 1 (modificateur `TerrainCost` existant).
- **Surcharge de mana** (*Mana Overload*) : la **première** carte d'un allié alimentée par un mana de la couleur
  marquée et qui donne elle-même des points reçoit +4 (lecture « alimenter » de la spec 058, Q5, inchangée) ; une
  carte du propriétaire ne déclenche rien, même au tour où il la pose.
- **Tour supplémentaire du propriétaire** (Distorsion temporelle, spec 057 ; Compendium, *Time Bending* S14 :
  *except Cooperative Skills*) : ce n'est pas son tour suivant ; la compétence reste au centre pendant ce tour et
  jusqu'au début de son tour suivant ordinaire.
- **Fin de la manche annoncée, fin de partie déclenchée** : sans effet sur les coopératives (Compendium, *Skill
  Tokens* S5 ne vise que les compétitives).

### Exemple : Coopération totale à 3

Ordre du tour Léa (Arythea), Max (Goldyx), fantôme, Sam (Tovak). Léa utilise le Rituel de guérison et jette ses deux
Blessures : la compétence est au centre. Max, à son tour, la rend pour jouer sa Blessure de côté en Mouvement 3 : le
Rituel revient à Léa, retourné. Max utilise Embrasure de la Source et relance un dé. Sam, à son tour, la rend en
prenant le dé vert en plus de son dé du tour : il gagne un mana vert, Max un cristal vert. Au début du tour de Léa,
rien n'est plus au centre.

## Modèle

Termes du glossaire : *Poser au centre* (`SkillState::InCenter`), *Avantage différé* (`CenterAdvantage`),
*Compétence coopérative*, *Coopération totale / éclair*, *Assaut coopératif*. Terme ajouté avant validation :

| Livret / texte | Français | Code |
|---|---|---|
| Return (a Skill token to its owner) | Rendre (une compétence) | `CenterAdvantageUsed` par un allié (spec #267) |

- **Pile de compétences** : en coopératif, la coopérative n'est plus filtrée (`engine/mod.rs`, mise en place).
- **Avantage du centre** : il reste rangé chez le propriétaire (`PlayerState::center_advantages`). En coopératif, il
  est **ouvert** dès sa pose (`active`) et le reste jusqu'au début du tour suivant du propriétaire ; il sert au
  joueur dont c'est le tour (ou l'invité d'un assaut coopératif dont c'est la part), s'il n'est pas le propriétaire.
  La recherche « un avantage que ce joueur peut prendre » remplace `PlayerState::center_advantage(skill)` dans les
  actions légales et les décisions (Rituel, Embrasure, Surcharge, Temps calme).
- **Joueur qui rend** : l'état de son tour (dé en plus d'Embrasure, dé à relancer ou garder, modificateur de Temps
  calme) est rangé chez lui, comme en solo.

## Actions et événements

Aucune action ni aucun événement nouveau : une compétence n'existe qu'une fois dans la partie, l'action et
l'événement de l'allié la désignent sans ambiguïté, et `apply` cherche l'avantage chez son propriétaire. Le format
de sauvegarde ne change pas ; aucune version publiée n'a de partie coopérative (v0.4.0), donc pas de migration.

| Action | Validation (refusée si…) | Événements produits |
|---|---|---|
| `UseSkill` coopérative (propriétaire) | comme aujourd'hui (spec 058) | `SkillUsed`, effet immédiat, `SkillPlacedInCenter` |
| Jouer une Blessure de côté avec le Rituel (`CardPlay::SidewaysSkill`, allié) | pas d'avantage ouvert pour lui ; le propriétaire lui-même ; une Blessure déjà jouée ainsi | `CenterAdvantageUsed { player: allié }`, `CenterSkillReturned { player: propriétaire }`, `CardPlayed` |
| `UseSkill { skill: SourceOpening, target: Die }` (allié) | pas d'avantage ouvert pour lui ; dé or, noir ou pris ; Magie inutile à +3 ce tour | `CenterAdvantageUsed { player: allié }`, `CenterSkillReturned { player: propriétaire }`, `DieTaken`, `ManaTokenGained` (allié), `CrystalGained { player: propriétaire }` (Q3) |
| Carte alimentée de la couleur de Surcharge (allié) | — (d'office) | `CenterAdvantageUsed`, `CenterSkillReturned`, `CardPlayed` avec +4 |
| `UseSkill { skill: CalmingTheWeather }` (allié) | pas d'avantage ouvert pour lui ; le propriétaire lui-même | `CenterAdvantageUsed { player: allié }`, `CenterSkillReturned { player: propriétaire }` ; le modificateur −1 du tour chez l'allié |
| Début du tour du propriétaire, joué ou passé | — | `CenterSkillReturned { player: propriétaire }` avec `TurnStarted` ou `RoundOrderTokenFlippedBack` |

| Événement | Effet de `apply` | Révèle une information ? | Point de non-retour ? |
|---|---|---|---|
| `CenterAdvantageUsed { player, skill }` | l'avantage, trouvé chez le propriétaire, est utilisé ; l'état du tour (dé en plus…) va à `player` ; en coop, Temps calme pose le modificateur −1 chez `player` | non | non |
| `CenterSkillReturned { player, skill }` | inchangé : retournée chez `player`, avantage retiré | non | non |

## Comportements attendus

Tests moteur dans `crates/arcanum-core/tests/competences_cooperatives.rs` (nouveau), à **état posé** comme
`cooperation.rs` : Coopération totale, Léa (Arythea), Sam (Tovak), Max (Goldyx) au besoin, la compétence ajoutée
devant son propriétaire par événement (comme `owning` de `competences_second_lot.rs`) ; le hasard ne tire pas une
compétence précise à un niveau pair. Cartes : Marche (`March`, verte, Mouvement 2), Rage (`Rage`, rouge, renforcée
Attaque 4), Blessure (`basic_actions.ron`).

### Contenu

- **C1** — Coopération totale à 3 : chaque pile a 10 compétences de son héros, dont la coopérative ; le fantôme
  aucune (`cooperative_skill_piles_keep_cooperative_skill`, remplace l'assertion à 9 de
  `cooperative_dummy_has_no_skills`) — MKUE p. 3 ; Compendium, *Skill Tokens* S5.
- **C2** — Comme aujourd'hui, compétitif à 4 : 9 sans interactives (`each_player_has_nine_skills_without_interactive`,
  inchangé) ; solo : 10 avec la coopérative (`skills_content_has_ten_skills_per_hero`, inchangé).

### Rendre la compétence

- **C3** — Léa pose le Rituel de guérison (jette 0 Blessure, permis) : au tour de Sam, qui a une Blessure en main, la
  jouer de côté avec l'avantage est légal ; Mouvement 3 ; le Rituel est **retourné** chez Léa aussitôt ; une seconde
  Blessure de côté : refusée (`ally_returns_ritual_of_pain`) — texte ; *Ritual of Pain* S1.
- **C4** — En combat, Sam pare avec la Blessure de côté du Rituel : Parade 3 (`ally_ritual_in_combat`) — *Ritual of
  Pain* S1.
- **C5** — Max pose Embrasure de la Source et relance un dé ; au tour de Sam, prendre un dé vert en plus est légal : Sam
  gagne un mana vert, **Max** un cristal vert ; un dé or n'est pas proposé ; à la fin du tour de Sam, « garder ce dé »
  lui est proposé (`ally_returns_source_opening`) — *SOURCE Opening* S1 à S5.
- **C6** — Sam pose Surcharge de mana, rouge ; au tour de Léa en combat, Rage renforcée payée en rouge : Attaque 8 ;
  Surcharge retournée chez Sam ; une seconde carte rouge renforcée : Attaque 4 (`ally_triggers_mana_overload`) —
  texte ; *Mana Overload* S6.
- **C7** — Surcharge de mana, rouge, posée par Sam : Rage renforcée payée en rouge par Sam au même tour ne reçoit rien
  et la compétence reste au centre (`owner_never_gets_mana_overload`) — *Skill Tokens* S5.
- **C8** — Léa a Temps calme (compétence de Norowas, MKUE p. 5, 2.b) et le pose : une colline lui coûte 1 ce tour ; au tour de Sam,
  rien ne change tant qu'il ne le rend pas (colline 3) ; il le rend : une colline lui coûte 2, une plaine 1, et la
  compétence est retournée chez Léa ; à 3, si Sam ne le rend pas, Max le peut encore à son tour
  (`ally_gets_calming_the_weather`) — texte.
- **C9** — Le propriétaire n'a pas l'avantage : au tour suivant de Léa, le Rituel n'est plus au centre, et ni la
  Blessure de côté ni un dé d'Embrasure ne lui sont proposés (`owner_takes_skill_back_without_advantage`) — MKUE p. 5,
  4.b ; *Skill Tokens* S5.
- **C10** — À 3, Max ne rend pas le Rituel de Léa : Sam le peut encore à son tour ; au début du tour suivant de Léa,
  `CenterSkillReturned` (`second_ally_may_return_skill`) — MKUE p. 5, 4.b.
- **C11** — Léa a son jeton d'ordre retourné (assaut coopératif) : son tour passé reprend sa compétence au centre
  (`CenterSkillReturned` avec `RoundOrderTokenFlippedBack`) (`skipped_turn_takes_skill_back`) — MKUE p. 6, 2.c ;
  *Skill Tokens* S4.
- **C12** — Assaut coopératif (Q1) : Léa pose le Rituel, puis propose l'assaut ; Sam, invité, pare dans sa part avec
  une Blessure de côté à +3 (`guest_returns_skill_in_cooperative_assault`) — *Skill Tokens* S6.
- **C13** — Léa joue un tour supplémentaire (Distorsion temporelle) : le Rituel reste au centre pendant ce tour, sans
  avantage pour elle ; Sam peut le rendre à son tour suivant (`time_bending_keeps_cooperative_skill`) — *Time Bending*
  S14.
- **C14** — Comme aujourd'hui en solo (spec 058, C37 à C43, tests `ritual_of_pain_advantage_next_turn`,
  `center_advantage_lasts_one_turn`, `source_opening_extra_die_and_crystal`, `calming_the_weather_reduces_terrain`,
  `mana_overload_first_powered_card`, `mana_overload_not_on_same_turn`, inchangés), l'avantage revient au propriétaire à
  son tour suivant.

### Vue, écran, persistance

- **C15** — La vue de chaque joueur liste les compétences au centre de tous les joueurs (propriétaire, compétence,
  couleur de Surcharge) et dit si ce joueur peut la rendre maintenant : Sam oui à son tour, Léa jamais
  (`view_lists_center_skills`, `PlayerView::center_skills`).
- **C16** — Écran, tour de Sam : la section « Offert par vos alliés » montre « Rituel de guérison de Léa » et le bouton « Avantage
  de Rituel de guérison », qui ouvre le choix de la Blessure à jouer de côté ; pour Embrasure de la Source de Max, le
  bouton ouvre le choix du dé (`ally_center_skill_buttons`, arcanum-ui).
- **C17** — Écran, tour de Léa après la pose : sa ligne du Rituel montre `skill.in_center_ally` au lieu de
  `skill.in_center` ; en solo, `skill.in_center` comme aujourd'hui (`skill_in_center_and_its_advantage`, à compléter)
  (`owner_sees_skill_waiting_for_ally`, arcanum-ui).
- **C18** — Une partie coopérative sauvegardée avec une compétence au centre se recharge à l'identique, avantage ouvert
  compris (`cooperative_center_skill_round_trip`, arcanum-persistance).

### Tests existants touchés

Trouvés par `grep -rn 'center_advantage'` et `'cooperative'` à la rédaction (liste à refaire au fil de code) :

- `cooperative_dummy_has_no_skills` (`cooperation.rs`) : 9 devient 10 (C1), signalé dans la PR.
- Lecteurs de `center_advantage(` et `center_advantages` : `engine/legal/skills.rs` (Rituel de côté, dés d'Embrasure),
  `engine/decide/progression.rs` (Embrasure), `engine/decide/turn.rs` (retour en fin de tour), `engine/apply/turn.rs`
  (ouverture à la fin du tour, modificateur de Temps calme), `engine/apply/progression.rs`, `engine/events/cards.rs`
  (Surcharge, Rituel), `view.rs`, `arcanum-ui/src/screen/skills.rs` et `play_area.rs` : branche coopérative en plus,
  les tests solo de `competences_second_lot.rs` (core et ui) et `arcanum-persistance/tests/competences.rs` restent verts.

## Cas limites et refus

- **L1** — Le fantôme ne rend jamais une compétence et n'en pose aucune (spec #198, C6).
- **L2** — Posée au dernier tour de la manche : reprise à la fin de la manche, personne ne l'a rendue (spec 058 C38,
  inchangé).
- **L3** — Deux compétences au centre de deux alliés : un joueur peut rendre les deux au même tour, chacune une fois.
- **L4** — Sam a pris dans l'offre commune le Rituel de guérison (coopérative d'Arythea) : il en est le propriétaire,
  Léa peut le rendre (MKUE p. 5, 2.b).
- **L5** — Une partie compétitive à plusieurs ne voit jamais de coopérative (C2) ; la vue n'a pas de compétence au
  centre.
- **L6** — Retour en arrière : rendre n'est pas un point de non-retour ; l'annuler remet la compétence au centre.
  Prendre le dé d'Embrasure n'en est pas un non plus (comme en solo, spec 058 C39 : seule la relance l'est).

## Information cachée

Une compétence posée au centre est publique (MKUE p. 5, 4.b : *announce it loudly*).

- `PlayerView::center_skills` (nouveau) : pour chaque compétence au centre, son propriétaire, la compétence, la
  couleur de Surcharge de mana, et si le joueur de la vue peut la rendre maintenant (C15).
- `PlayerView::center_advantages` (spec 058) : inchangé en solo ; en coopératif, les avantages pris par ce joueur ce
  tour (Temps calme, Surcharge à venir) pour les effets en cours.

## Libellés (i18n)

| Clé | Paramètres | fr | en |
|---|---|---|---|
| `skill.in_center_ally` | — | Offerte à vos alliés jusqu'à votre prochain tour | Offered to your allies until your next turn |
| `skill.offered_title` | — | Offert par vos alliés | Offered by your allies |
| `skill.center_of` | `{skill}`, `{player}` | {skill} de {player} | {player}'s {skill} |

Issue #418 : en coopératif, chaque coopérative a un second texte, `skill.<id>.coop_text`, qui remplace
`skill.<id>.text` : ce que fait le propriétaire, puis ce qu'un allié obtient (cristal compris pour Embrasure), à la
troisième personne pour se lire chez l'un comme chez l'autre. Le texte du solo ne change pas.

Exemples : `skill.center_of` avec « Rituel de guérison » et « Léa » donne « Rituel de guérison de Léa », en « Léa's
Ritual of Pain ». Aucun caractère hors des polices.

Clés réutilisées, relues dans `assets/i18n/fr.json` de `main` :

- `skill.advantage` = « Avantage de {skill} » (en « {skill} advantage ») : bouton de l'allié, « Avantage de Rituel de
  guérison », et ligne des effets en cours de Surcharge de mana avec sa couleur, comme en solo.
- `skill.in_center` = « Au centre : avantage au prochain tour » : solo seulement.
- `skill.choose_card`, `skill.choose_die`, `skill.keep_die` : choix de la Blessure, du dé, et du dé gardé, comme en solo.

| Enregistrement affiché | Variante | Clé |
|---|---|---|
| État de la ligne d'une coopérative chez son propriétaire | au centre, solo | `skill.in_center` |
| | au centre, coopératif | `skill.in_center_ally` |
| Compétence au centre d'un allié (`center_skills`) | rendable maintenant | `skill.center_of` + bouton `skill.advantage` (Rituel, Embrasure, Temps calme) |
| | d'office (Surcharge) ou pas rendable | `skill.center_of` seul |

## Interface

- **Section « Offert par vos alliés »** (`skill.offered_title`, D4) sous les compétences du joueur, seulement si une compétence d'un
  allié est au centre : une ligne `skill.center_of` par compétence (Surcharge de mana avec sa couleur, « Surcharge de mana (rouge) de Léa »), infobulle du texte coopératif de la compétence
  (issue #418), le même sur la ligne du propriétaire, dans la fenêtre du niveau pair et sur le bouton d'avantage ; pour le
  Rituel, Embrasure et Temps calme rendables maintenant, le bouton `skill.advantage`, qui ouvre le choix de la carte ou
  du dé comme en solo, ou applique tout de suite le −1 de Temps calme (C16, `PlayerView::center_skills`). Placement : vérification à l'œil.
- **Ligne du propriétaire** : `skill.in_center_ally` en coopératif (C17).
- **Effets en cours** : le −1 de Temps calme (ligne de modificateur existante) et l'avantage de Surcharge ouvert
  (`skill.advantage` avec la couleur) du joueur du tour, jamais chez le propriétaire, comme en solo (C15, `PlayerView::center_advantages`).
- **Inventaire du propriétaire** : son cristal d'Embrasure se voit dans son encart (existant, vérification à l'œil).

Partie préparée (`docs/verification-manuelle.md`) :

| Nom | Départ | À vérifier |
|---|---|---|
| `cooperation-competences` | **Coopération totale à 3**, ordre de `cooperation-ordre` (Léa Arythea, Max Goldyx, fantôme Norowas, Sam Tovak), manche 1 (Jour) ; Léa a le Rituel de guérison et deux Blessures en main, Max Embrasure de la Source et une Blessure, Sam Marche : **bandeau de Léa** | Léa utilise le Rituel (jeter 2) : sa ligne « Offerte à vos alliés jusqu'à votre prochain tour » ; fin du tour ; Max : section « Offert par vos alliés », « Rituel de guérison de Léa », « Avantage de Rituel de guérison », Blessure de côté en Mouvement 3 ; il utilise Embrasure et relance un dé ; fin du tour, le fantôme joue ; Sam : « Embrasure de la Source de Max », dé vert en plus, le cristal vert dans l'encart de Max ; fin du tour ; Léa : rien au centre, son Rituel « Retournée jusqu'à la prochaine manche » (C16, C17) |

### Raccourcis clavier

Aucun : le bouton suit les boutons de compétence, sans touche (spec 058).

## Hors périmètre

- Compétences et sorts compétitifs à plusieurs : issue #206.
- Aide de jeu ou rappel automatique « Léa a une compétence au centre » à l'annonce de la fin de la manche : rien de
  plus que la section « Offert par vos alliés ».

## Décisions

- **D1 (Mathieu, 2026-12-15, Q1)** : l'avantage est ouvert dès la pose, à un allié qui joue, à son tour ou dans sa
  part d'un assaut coopératif, même lancé par le propriétaire au tour de la pose.
- **D2 (Mathieu, 2026-12-15)** : pas d'exception pour Temps calme ; en coopératif, l'allié le rend au choix, comme le
  Rituel et Embrasure.
- **D3 (Mathieu, 2026-12-15, Q3)** : propriétaire à 3 cristaux de la couleur : il ne reçoit rien ; l'allié a son dé.
- **D4 (Mathieu, 2026-12-15)** : en coopératif, pas de « Au centre » à l'écran (le solo garde `skill.in_center`) : section « Offert par vos alliés », ligne du
  propriétaire « Offerte à vos alliés jusqu'à votre prochain tour ». Le bouton reste `skill.advantage`.

## Questions ouvertes

Aucune.

<details><summary>Questions posées à la relecture</summary>

- **Q1 — Rendre dès la pose, et pendant un assaut coopératif.** En solo, l'avantage attend le tour suivant (spec 058,
  Q1). En coopératif, il va à un allié, jamais au propriétaire : rien n'oblige à attendre la fin du tour de pose.
  Proposition : ouvert **dès la pose**, pour un allié qui joue, c'est-à-dire à son tour ou dans sa part d'un assaut
  coopératif (tour joué d'avance, Compendium, *Skill Tokens* S6), même quand l'assaut est lancé par le propriétaire au
  tour même de la pose (C12). Autre choix : seulement au tour propre de l'allié, ce qui exclut l'assaut.
- **Q3 — Cristal d'Embrasure quand le propriétaire a déjà 3 cristaux de cette couleur.** Le livret donne alors un jeton
  de mana dans la zone de jeu (MKUE p. 5, *"Gain" Effects*, 2), mais ce n'est pas le tour du propriétaire. Proposition :
  **rien** (comme une mine, MKUE p. 11, 4.b) ; l'allié a quand même son dé. Autre choix : le jeton au propriétaire,
  perdu à la fin du tour de l'allié.
- **Q2 — Temps calme d'office** au début du tour du premier allié : refusé, voir D2.
- **Libellé « Au centre »** : image du plateau, peu parlante sur PC ; quatre formulations proposées, voir D4.

</details>
