# #355 — Unités recrutables d'un lieu, vues de loin

- Statut : implémentée (PR #362), validée (Mathieu, 2026-12-25)
- Issue : #355 (sans Epic, milestone v0.7.0)
- Dépend de : spec 042 (recruter), 075 (boutons du plateau, menu du site), #20 (carte au survol), 062 (cités), #198 (forteresse d'un allié)
- Livret : MKUE p. 8 (*Interacting with Locals*, 1, 4.a et 4.e)
- Crates touchées : arcanum-core (une fonction de lecture), arcanum-ui
- Maquette : branche `maquette/355-pastille-recrutement`
- Sans objet : Actions et événements, Critères mesurés

## Objectif

Une pastille à côté de chaque lieu de recrutement du plateau dit combien d'unités de l'offre s'y recrutent. Un clic les montre avec leur coût,
sans y être. Le joueur choisit ainsi sa destination et prépare son Influence. C'est de la consultation : rien ne se recrute depuis cette liste.

## Règles

Aucune règle ne change.

- **Lieux** (MKUE p. 8, 1) : ceux où le joueur peut interagir, comme le moteur les connaît déjà (`interaction_site`).

  | Lieu | Pastille si… |
  |---|---|
  | Village | toujours |
  | Monastère | il n'est pas incendié |
  | Forteresse | elle est au joueur, ou à un allié en coopération (Compendium, *Cooperative Scenarios* S9) |
  | Tour de mage, cité | elle est conquise, par n'importe quel joueur |

  La forteresse d'un autre joueur n'en a donc pas en Conquête : y entrer est un assaut (MKUE p. 8, *Combat with Enemies*, 1.a).
- **Unités** (MKUE p. 8, 4.a et 4.e) : celles de l'offre qui portent l'icône du lieu ; toutes dans la cité blanche.
- **Coût** : celui de la carte, sans Réputation, Boucliers de la cité ni Loyauté sans faille (D3).

## Modèle

Termes ajoutés au glossaire : **pastille de recrutement**, **liste de recrutement**. Rien de nouveau dans l'état, la vue ni la sauvegarde.

- **Calcul** : `arcanum_core::recruit_places(&PlayerView)` rend les lieux du tableau ci-dessus et leurs unités, dans l'ordre de l'offre. Il part
  de la vue, à la demande de l'écran. Un champ de plus dans `PlayerView` serait recalculé à chaque coup simulé par l'ordinateur, pour rien.
- **Liste ouverte** : la session retient la case de la seule liste ouverte ; non sauvegardée.

La maquette apporte cette fonction, la pastille, la liste, l'icône `ui/unit.svg` (dessinée par nous) et les libellés. Il lui manque C11, C12, C15,
C17 et tous les tests.

## Comportements attendus

### Lieux et unités (`crates/arcanum-core/tests/unites.rs`)

Offre des cas C1 à C6 : Paysans (village), Illusionnistes (tour de mage, monastère), Gardes d'Utem (forteresse, village), Canonniers d'Amotep
(forteresse, cité).

- **C1** — Figurine loin de tout lieu : le village (2, −3) donne Paysans et Gardes d'Utem, dans l'ordre de l'offre
  (`village_lists_its_units_from_afar`) — MKUE p. 8, 4.a.
- **C2** — Le monastère (5, −6) donne les Illusionnistes ; incendié, il n'est plus un lieu (`burned_monastery_is_not_a_recruit_place`).
- **C3** — Forteresse (7, −5) et tour de mage (2, −6) non conquises : absentes. Conquises par le joueur : Gardes d'Utem et Canonniers pour l'une,
  Illusionnistes pour l'autre (`fortified_sites_count_once_conquered`) — D2.
- **C4** — En Conquête à deux, sites conquis par l'autre joueur : sa forteresse est absente, sa tour de mage et sa cité présentes
  (`other_players_keep_is_not_a_recruit_place`) — MKUE p. 8, 1.
- **C5** — En coopération, la forteresse d'un allié est présente (`allied_keep_is_a_recruit_place`).
- **C6** — Cité bleue conquise : les Canonniers seuls. Cité blanche conquise : les quatre unités. Cité non conquise, ou fermée (Première
  reconnaissance) : absente (`white_city_lists_every_unit`) — MKUE p. 8, 4.e.
- **C7** — Pour chaque genre de lieu, la liste vue de loin est celle de `PlayerView::recruitable_units` une fois l'interaction commencée sur place
  (`places_match_the_interaction`).

### Pastille (`crates/arcanum-ui/tests/unites_recrutables.rs`)

- **C8** — Chaque lieu a une pastille avec son nombre d'unités, deux exemplaires d'une même unité comptant pour deux
  (`each_place_shows_its_count`).
- **C9** — Survolée, elle remplace l'infobulle de la case par « Unités de l'offre recrutables ici : 2 » et « Cliquez pour les voir »
  (`mark_tooltip_replaces_the_hex`). La seconde ligne disparaît quand la liste est ouverte.
- **C10** — Cliquée, elle ouvre la liste et ne déplace pas le héros, même sur une case atteignable ; à côté d'elle, la case garde son clic. Sous un
  bouton d'action qui la recouvre, c'est le bouton qui agit (`mark_click_does_not_move`) — D1.
- **C11** — Sans unité recrutable : pastille pâle « 0 », infobulle « Aucune unité de l'offre ne se recrute ici », clic sans effet, déplacement
  compris (`empty_place_only_says_so`) — D4.
- **C12** — Aucune pastille pendant un combat (« Voir le plateau » compris), ni pendant le choix d'une arrivée sur le plateau (Voyage souterrain, Vol…),
  choix du paiement compris, où elle prendrait le clic d'une case (`no_mark_while_fighting_or_landing`).
- **C13** — Pendant une interaction, pas de pastille sur ce lieu, dont le menu dit déjà tout ; les autres restent (`no_mark_under_the_site_menu`).
- **C14** — Pendant la défausse de fin de tour, les pastilles restent et s'ouvrent : c'est le moment de choisir les cartes à garder
  (`marks_stay_while_ending_the_turn`).

### Liste

- **C15** — Titre « Recrutement : Village », puis une ligne par unité, dans l'ordre de l'offre : illustration, nom, coût imprimé. Réputation −2 et
  Loyauté sans faille n'y changent rien (`list_shows_printed_costs`) — D3.
- **C16** — Aucune ligne ne porte de commande : « Fermer » est le seul bouton (`list_recruits_nothing`).
- **C17** — Elle se ferme par « Fermer », Échap ou un second clic sur sa pastille ; ouvrir celle d'un autre lieu la remplace
  (`list_closes_and_switches`).
- **C18** — Elle reste ouverte pendant que le joueur joue des cartes ou se déplace, et suit l'offre (`list_follows_the_offer`).
- **C19** — Elle se ferme quand sa pastille disparaît ou tombe à 0, quand l'écran change de joueur et au chargement d'une partie ; elle ne se rouvre
  pas seule ensuite (`list_closes_with_its_mark`).
- **C20** — Pastilles et liste marchent aussi pendant le tour de l'ordinateur, sa pause de fin de tour, le bandeau de passage et une explication du
  tutoriel : l'offre est publique. Elles suivent le joueur de l'écran, pas l'ordinateur (`list_opens_when_only_consulting`).

### Tests existants modifiés

Aucun ne change de sens : les 1 332 tests d'arcanum-ui passent sur la maquette. `tests/support/mod.rs` d'arcanum-ui remplit
les nouveaux champs de `BoardInput`.

## Cas limites et refus

- **L1** — Réputation sur X : les pastilles restent, bien que le joueur ne puisse pas interagir. La liste dit ce que le lieu offre.
- **L2** — Action avancée d'un monastère dans l'offre d'unités : ce n'est pas une unité, ni comptée ni listée.
- **L3** — Offre vide : « 0 » partout.
- **L4** — Lieu au bord de la zone du plateau, ou longue liste : elle est décalée pour tenir dans la zone, quitte à recouvrir son lieu.
- **L5** — Au plus petit zoom, la pastille garde 15 points de haut, donc reste lisible et cliquable ; elle déborde alors un peu de sa case.

## Interactions avec l'existant

| Point | Question | Cas |
|---|---|---|
| Nombre de joueurs | Solo, Conquête et coopération : les lieux diffèrent | C3 à C6 |
| Ordinateur | Ni décision, ni action, ni champ de vue nouveaux ; ses choix ne changent pas | C20 |
| Retour en arrière | N'agit pas sur la liste, sauf si le lieu disparaît | C19 |
| Tutoriel et explications | Aucune étape ne change ; la pastille est là dès le début, l'étape `s1_9` (recruter les Paysans) reste juste | C13, C20 |
| Son | « Fermer » fait le clic des boutons ; la pastille n'en fait pas, comme les autres boutons du plateau | — |

Non concernés : sauvegarde (rien de nouveau), temps de calcul (rien dans la vue ni les actions légales).

**En parallèle de la spec #303** (Difficile et Expert) : pas de recoupement sérieux. Cette spec ne touche ni arcanum-players, ni `AiLevel`, ni
`simulate`, ni arcanum-persistance, ni le menu de nouvelle partie. Restent des fichiers communs, à des endroits différents : `session.rs` et
`session/ai.rs`, `fr.json` et `en.json`, le glossaire et l'index par notion. La seconde PR prête fusionne `v0.7` avant sa relecture.

## Information cachée

Aucune : plateau révélé, Boucliers et offre sont publics et déjà dans la vue (`map`, `shields`, `burned_monasteries`, `cities`, `offers`).

## Libellés (i18n)

| Clé | fr | en | Paramètres |
|---|---|---|---|
| `board.recruit.title` | Recrutement : {site} | Recruit: {site} | `site` : nom du lieu |
| `board.recruit.count` | Unités de l'offre recrutables ici : {count} | Units in the offer you can recruit here: {count} | `count` |
| `board.recruit.click` | Cliquez pour les voir | Click to see them | |
| `board.recruit.none` | Aucune unité de l'offre ne se recrute ici | No Unit in the offer can be recruited here | |

Clés réutilisées : `site.*` pour le nom du lieu (« Village », « Cité blanche »), `unit.<id>.name`, `icon.influence`, `offers.close` (« Fermer » /
« Close »).

## Interface

Captures du jeu : `captures/i355-code-liste.png`, `i355-code-cite-blanche.png`, `i355-code-tour-conquise.png`. Captures de la maquette : `captures/i355-plateau.png`, `i355-liste.png`, `i355-carte.png`, `i355-zero.png` (pastilles à 0) des
fichiers du projet.

- **Pastille** : gélule sombre à bord doré, un casque et le nombre, en bas à gauche de la case. Ni le site, ni le drapeau, ni la figurine du joueur, ni
  le coût de déplacement ne sont là. Sa taille suit le zoom, de 15 à 26 points de haut. Pâle à 0, bord blanc quand sa liste est ouverte
  (C8 à C14 ; `recruit_places` ; dessin vérifié à l'œil).
- **Liste** : cadre attaché à la case, comme le menu du site (C15 à C20 ; `recruit_places` ; `board.recruit.title`, `offers.close`).
- **Survol d'une ligne** : la carte entière de l'unité, comme pour un achat (spec #20, C23 ; vérification à l'œil).

**Parties préparées** : les existantes suffisent. `unites` (village), `monastere` (puis l'incendier), `tour-conquise` (tour et forteresse conquises,
villages à 0), `cite-blanche-conquise` (toutes les unités), `conquete-cite-partagee` (cité partagée, bandeau de passage), `vitrine-plateau` (plateau
chargé, zoom arrière).

### Raccourcis clavier

Échap ferme la liste, après les fenêtres et avant d'annuler un choix en cours (C17). Pas de touche pour l'ouvrir : il faudrait d'abord désigner un
lieu.

## Hors périmètre

- Recruter à distance ; alléger le texte de la fenêtre Offres.
- Dire si le joueur aurait assez d'Influence ou un jeton de commandement libre.
- Les autres achats d'un lieu (soins, sorts, artefacts, actions avancées).
- L'ordinateur ne compte pour ses buts de recrutement que les tours de mage et les cités qu'il a lui-même conquises (`recruit_site`,
  `heuristic/goals.rs`), alors que le livret lui ouvre aussi celles des autres. À corriger à part, après la spec #303 qui travaille dans cette crate.

## Questions ouvertes

Aucune.

## Décisions

- **D1** (Mathieu, 2026-12-24) — Accès par une pastille « unité » à côté du lieu, avec le nombre d'unités ; le clic sur la case garde son rôle.
  Écartés : clic droit, liste dans l'infobulle, filtre dans la fenêtre Offres. Cas : C8 à C10.
- **D2** (Mathieu, 2026-12-24) — Lieu non conquis : ni pastille ni liste. Cas : C3, C6.
- **D3** (Mathieu, 2026-12-24) — Coût imprimé seul, sans la Réputation : son bonus ne s'applique qu'une fois par tour, alors qu'on peut faire
  plusieurs achats. Cas : C15.
- **D4** (Mathieu, 2026-12-25) — Un lieu sans unité recrutable garde une pastille pâle « 0 » : on n'a pas à aller vérifier, et il se distingue d'un
  site non conquis. Cas : C11, C19, L3.
