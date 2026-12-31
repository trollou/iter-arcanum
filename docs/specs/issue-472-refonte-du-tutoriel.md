# #472 — Refonte du tutoriel

- Statut : validée (Mathieu, 2026-12-30)
- Issue : #472 (milestone v0.7.0)
- Dépend de : spec #156 (tutoriel guidé), spec #157 (explications à la première occurrence), spec 061 et #21 (joueur fantôme),
  spec #277 (combat contre les ennemis)
- Livret : MKUE p. 15 (*Dummy Player*), p. 18 (*First Reconnaissance*) ; le reste comme les specs #156 et #157
- Crates touchées : arcanum-ui, arcanum-persistance (un champ de la sauvegarde), assets/i18n. **Pas arcanum-core.**
- Maquette : branche `maquette/472-refonte-du-tutoriel` (voir Modèle)
- Sans objet : Actions et événements, Critères mesurés, Raccourcis clavier

## Objectif

Après le retour d'un joueur débutant : quelqu'un qui ne connaît pas Mage Knight apprend, en jouant les trois premiers tours, tous
les rudiments du jeu et de l'écran. Chaque bulle dit une seule chose, montre avec les icônes du jeu ce dont elle parle, pointe
l'endroit exact où regarder ou cliquer, et finit par l'action à faire, en gras.

La partie jouée reste celle de la spec #156 : mêmes graine, héros, cartes et trajet. Ce qui change : le découpage, les textes, ce
que pointe la bulle, et le joueur fantôme, désormais présent.

## Règles

La spec ne change aucune règle du jeu ; elle en explique de nouvelles :

- **Joueur fantôme** (MKUE p. 15, *Dummy Player*) : cartes retournées à chaque tour, cartes en plus selon ses cristaux, annonce
  de la fin de la manche deck vide. Bulles `d1` à `d4`, explication `dummy_round_end`. Première reconnaissance se joue avec lui dès
  aujourd'hui hors tutoriel (spec 061).
- **Soin** (MKUE p. 11, *Wounds and Healing*) : bulle `heal`, sur Tranquillité, première carte de soin que voit le joueur.
- **Cristaux et jetons de mana** (MKUE p. 5, *Using Mana*) : bulle `mana`.
- **Défier ou provoquer un ennemi errant** : `s1_4` suit le glossaire et le bouton « Défier » : on défie depuis une case voisine,
  on provoque en passant d'une case voisine à une autre.

## Modèle

Termes du glossaire utilisés : Tutoriel, Étape du tutoriel, Explication, Joueur fantôme, Source, Cristal, Jeton de mana, Soin.
Rien de nouveau dans l'état du jeu. Côté client :

- **Partie du tutoriel** : Première reconnaissance avec joueur fantôme, héros du fantôme imposé : **Norowas**. Essai de
  faisabilité (`essai_472.rs`) : avec Arythea, Goldyx ou Norowas, le parcours guidé est identique (mains, Source, gloire, état
  final). Norowas est retenu parce que son premier tour montre la règle entière : troisième carte blanche, deux cristaux blancs, donc
  deux cartes de plus. Sa tactique est Départ flamboyant (n° 5) ; son deck passe de 16 à 11, 8, puis 3 cartes au tour 4.
- **Étape et bulle** : une étape peut avoir plusieurs bulles quand une fenêtre de choix s'ouvre (la tactique encadrée, la fin du
  tour, le niveau 2) : la bulle change avec la fenêtre, l'étape reste la même. 62 étapes, 67 bulles.
- **Cible pointée et cibles surlignées** : la première cible d'une bulle est **pointée** par la flèche, les suivantes seulement
  **surlignées**. Aujourd'hui la flèche vise le centre de tout ce qui est surligné, donc souvent à côté.
- **Étape sauvée par son identifiant** : `SaveGame::tutorial` est la place de l'étape dans le script, qui change ici. Le nouveau
  champ `tutorial_step` porte l'identifiant (`s1_5`) ; l'ancien n'est plus écrit, seulement lu.

**Ce que la maquette apporte au code.** Tout le parcours y est joué, en français et en anglais, avec 3 808 tests au vert : script et
cibles (`tutorial.rs`), bulle (`app/tutorial.rs`, `app/icons.rs`), marques des éléments d'écran, explications, sauvegarde, textes des
deux langues, tests adaptés, parties préparées. À reprendre après les tests rouges, **sauf** la variable `ARCANUM_MAQUETTE_472` et
`essai_472.rs`, propres à la maquette. Pas encore dans la maquette : la case du fantôme de C2, les tests de C5, C7 à C9, C12, C13 et C17,
les espaces insécables et la mise à jour des docs.

### Le script

« Pointe » : la cible de la flèche, puis après « ; » ce qui est seulement surligné. `[[move]]` et `<blue>` sont les repères d'icône et
de couleur existants ; `**…**` est en gras. Les textes anglais sont dans la maquette (`assets/i18n/en.json`, clés `tutorial.step.*`).
« Avant » : le numéro de l'ancienne bulle.

| N° | Étape | Avant | Genre | Pointe | Texte français |
|---|---|---|---|---|---|
| 1 | `b1` | 1 | suivant | — | Vous êtes un Mage Knight envoyé en reconnaissance. Explorez la région jusqu'à trouver une cité, et gagnez de la gloire [[fame]] en chemin. Vous n'aurez pas à conquérir la cité cette fois-ci : cela viendra dans d'autres scénarios.<br>La partie se joue en plusieurs manches, où le Jour et la Nuit alternent. Une manche est faite de plusieurs tours. |
| 2 | `t1` | 2 | action | tactique Lève-tôt | Au début de chaque manche, vous prenez une tactique : son numéro indique l'ordre de jeu des différents héros. Plus vous jouez tard, plus l'avantage accordé est important. Commençons par la plus simple.<br>**Cliquez sur la tactique Lève-tôt.** |
| 3 | `t1_ok` | 2 | fenêtre | « Valider » | Lève-tôt est encadrée : c'est votre choix. Vous pourriez encore en changer.<br>**Cliquez sur « Valider » pour prendre la tactique choisie.** |
| 4 | `d1` | — | suivant | encart du joueur fantôme | Voici le joueur fantôme, ici Norowas. Ce n'est pas un adversaire : il ne se déplace pas, ne combat pas et ne marque pas de gloire [[fame]]. Il donne le tempo de la manche en vidant son deck, tour après tour. |
| 5 | `d2` | — | suivant | ligne de sa tactique | Il a pris au hasard une des tactiques restantes : Départ flamboyant, numéro 5. Vous avez le numéro 1 : vous jouez donc avant lui à chaque tour de cette manche. L'effet de sa tactique ne lui sert pas. |
| 6 | `s1_1` | 3 | suivant | main | Voici votre main : vous débutez avec cinq cartes de votre deck. Chaque carte a un effet de base, en haut, et un effet renforcé, en bas, que vous obtenez en payant un mana de la couleur de la carte. |
| 7 | `ui_hero` | — | suivant | encart du héros | Voici votre héros, Tovak. En haut, son niveau et sa gloire [[fame]] ; dessous, son armure [[armor]], puis les points que vous gagnez pendant le tour : mouvement [[move]] et influence [[influence]]. En bas, vos cristaux, votre deck et votre défausse. |
| 8 | `ui_menu` | — | suivant | « Menu » | Le Menu permet de sauvegarder, de charger une partie ou de régler le jeu. Retenez surtout Ctrl+Z : il annule votre dernière action, tant qu'elle n'a rien révélé de nouveau. Pendant le tutoriel, il est désactivé : vous ne pouvez pas vous tromper. |
| 9 | `ui_scenario` | — | suivant | nom du scénario | Le scénario joué. Dans la Première reconnaissance, la partie se termine peu après la découverte de la cité. |
| 10 | `ui_round` | — | suivant | manche et tour | La manche et le tour en cours. Le soleil dit qu'il fait Jour ; la manche suivante se jouera de Nuit. Cette partie dure au plus quatre manches. |
| 11 | `s1_2` | 4 | suivant | fil du tour | Un tour se joue dans cet ordre : d'abord le déplacement, puis une seule action (interagir ou combattre), enfin la fin du tour. Ce fil vous indique où en est votre héros. |
| 12 | `ui_tiles` | — | suivant | tuiles restantes | Les tuiles qui restent à explorer : en vert, celles de campagne ; en gris, celles du royaume, plus dangereuses, où se cachent les cités. |
| 13 | `ui_source` | 5 | suivant | Source | La Source : des dés de mana, partagés par tous. À chaque tour, vous pouvez en prendre un pour obtenir un mana de sa couleur.<br>Quatre couleurs paient les cartes : <red>rouge</red>, <blue>bleu</blue>, <green>vert</green> et <white>blanc</white>. Le Jour, l'<gold>or</gold> remplace n'importe laquelle ; la Nuit, le <black>noir</black> renforce les sorts.<br>À la fin du tour, le dé pris est relancé et retourne dans la Source. Au début de chaque manche, tous les dés sont relancés. |
| 14 | `s1_3` | 5 | action | effet renforcé ; carte | À vous de jouer ! L'effet renforcé d'Endurance donne 4 [[move]] au lieu de 2, contre un mana <blue>bleu</blue>. La Source a justement un dé <blue>bleu</blue> : il paiera l'effet.<br>**Cliquez sur l'effet renforcé d'Endurance.** |
| 15 | `s1_4` | 6 | suivant | Chevaucheurs de loups ; Rôdeurs | Ces créatures au halo vert sont des ennemis errants. On peut les combattre de deux manières :<br>- en les défiant depuis une case voisine ;<br>- en les provoquant : vous passez d'une case voisine d'eux à une autre, et votre déplacement s'interrompt. |
| 16 | `s1_5` | 7 | action | effet de base ; carte, mouvement du héros | Vous avez 4 [[move]]. Le village est à trois cases de plaine, à 2 [[move]] chacune : il vous en faut 6.<br>**Jouez l'effet de base de l'autre Endurance : 2 [[move]].** |
| 17 | `s1_5b` | 7 | action | case du village | 6 [[move]] : assez pour rejoindre le village. Le chemin proposé évite les Chevaucheurs de loups.<br>**Cliquez sur le village.** |
| 18 | `s1_6` | 8 | action | bouton rond « Interagir » | Au village, votre action vous permet d'interagir avec les habitants. Commencer l'action termine le déplacement : les points de mouvement [[move]] restants sont perdus.<br>**Cliquez sur « Interagir ».** |
| 19 | `inf` | 9 | suivant | icône d'influence du héros | Voici vos points d'influence [[influence]]. Ils paient ce que propose le site : des unités, du soin, des cartes. Ceux que vous ne dépensez pas sont perdus à la fin du tour. |
| 20 | `rep` | 9 | suivant | réputation | Votre réputation ajoute ou retire de l'influence [[influence]] à chaque interaction. Débarrassez la région de ses ennemis errants et elle monte ; attaquez une forteresse, une tour de mage ou une cité et elle baisse. |
| 21 | `s1_7` | 9 | action | effet de base ; carte, influence | Recruter les Paysans coûte 4 [[influence]]. Menace en donne 2.<br>**Jouez l'effet de base de Menace : 2 [[influence]].** |
| 22 | `heal` | — | suivant | carte Tranquillité | Tranquillité sert d'habitude à soigner : chaque point de Soin retire une Blessure de votre main. Les Blessures viennent des combats ; elles ne se jouent pas et prennent la place de vos cartes. Vous n'en avez pas : cette carte peut servir autrement. |
| 23 | `s1_8` | 10 | action | icône de côté ; carte, influence | Toute carte peut se jouer de côté [[sideways]], sans son effet, pour 1 [[move]], 1 [[influence]], 1 [[attack]] ou 1 [[block]].<br>**Jouez Tranquillité de côté : 1 [[influence]].** |
| 24 | `s1_8b` | 10 | action | icône de côté ; carte, influence | Plus qu'un point.<br>**Jouez Source de mana de côté : 1 [[influence]].** |
| 25 | `s1_9` | 11 | action | « Recruter » ; influence | Vous avez 4 [[influence]]. Une unité se bat et agit à vos côtés, mais elle s'épuise plus vite que vous : ses capacités ne servent qu'une fois par manche.<br>**Recrutez les Paysans pour 4 [[influence]].** |
| 26 | `s1_10` | 12 | action | « Finir le tour » | Votre action est faite, le tour peut finir. Les cartes jouées iront à la défausse et vous repiocherez jusqu'à 5 cartes. Si vous avez utilisé un dé de la Source, il y retourne après avoir été relancé.<br>**Cliquez sur « Finir le tour ».** |
| 27 | `d3` | — | suivant | deck et défausse du fantôme | Le joueur fantôme vient de jouer. Il retourne toujours 3 cartes de son deck, cerclées de blanc. La troisième était blanche et il a 2 cristaux <white>blancs</white> : il en a retourné 2 de plus, cerclées de rouge. |
| 28 | `d4` | — | suivant | deck et défausse du fantôme | Quand son deck est vide au début de son tour, il annonce la fin de la manche : il vous reste alors un seul tour. Plus il a de cartes de la couleur de ses cristaux, plus vite cela arrive : gardez un œil sur son deck. |
| 29 | `s2_1` | 13 | suivant | Paysans | Vos Paysans sont prêts : leur carte indique « Disponible ». Après avoir utilisé une de leurs capacités, elle indiquera « Épuisée » jusqu'à la manche suivante. |
| 30 | `s2_2` | 14 | action | bouton rond « Défier » | Depuis une case voisine, vous pouvez défier un ennemi errant : c'est votre action du tour.<br>**Cliquez sur les épées pour défier les Chevaucheurs de loups.** |
| 31 | `s2_3e` | 15 | suivant | encadré de l'ennemi | Votre adversaire : armure [[armor]] 4, attaque [[attack]] 3 et 3 de gloire [[fame]] si vous le battez. Certains ennemis ont en plus des capacités ou des résistances. Celui-ci est vif [[swift]] : survolez une icône pour lire sa règle. |
| 32 | `s2_3` | 15 | suivant | barre des phases | Un combat suit toujours les mêmes phases, dans cet ordre. |
| 33 | `s2_3a` | 15 | suivant | phase 1 | 1. Distance et siège : seules les attaques à distance [[ranged_attack]] et de siège [[siege_attack]] comptent. Si l'ennemi est éliminé à ce moment, le combat s'achève sans qu'il ait pu frapper. |
| 34 | `s2_3b` | 15 | suivant | phase 2 | 2. Parade : l'ennemi attaque. Avec assez de parade [[block]], vous arrêtez toute son attaque ; sinon, elle passe en entier. |
| 35 | `s2_3c` | 15 | suivant | phase 3 | 3. Dégâts : une attaque non parée se répartit entre vous et vos unités. Votre armure [[armor]] détermine le nombre de Blessures que vous recevez. |
| 36 | `s2_3d` | 15 | suivant | phase 4 | 4. Attaque : réunissez autant d'attaque [[attack]] que l'armure [[armor]] de l'ennemi pour le vaincre. Le combat se termine ensuite. |
| 37 | `s2_4` | 16 | action | « Passer à la parade » ; carte Célérité | Célérité, renforcée, donnerait 3 [[ranged_attack]] : moins que l'armure [[armor]] 4 des Chevaucheurs. Inutile d'essayer.<br>**Cliquez sur « Passer à la parade ».** |
| 38 | `s2_6` | 17 | action | parade de glace ; carte | Les Chevaucheurs attaquent à 3. Ils sont vifs [[swift]] : il faut deux fois plus de parade, soit 6 [[block]]. Endurance givrée, une carte propre à Tovak, donne une parade de glace, excellente contre le feu et bonne contre le reste.<br>**Jouez Endurance givrée : 3 [[ice_block]].** |
| 39 | `s2_7` | 18 | action | parade ; carte | 3 sur 6 : il en manque.<br>**Jouez une Rage en parade : 2 [[block]].** |
| 40 | `s2_8` | 19 | action | parade ; Paysans | 5 sur 6. Vos Paysans peuvent parer avec vous.<br>**Utilisez la capacité des Paysans : 2 [[block]].** |
| 41 | `s2_9` | 20 | action | « Valider la parade » | 7 [[block]] pour 6 : c'est assez.<br>**Cliquez sur « Valider la parade ».** |
| 42 | `s2_10` | 21 | action | « Passer à l'attaque » | L'attaque est parée : vous ne prenez aucun dégât.<br>**Cliquez sur « Passer à l'attaque ».** |
| 43 | `s2_12` | 22 | action | effet renforcé ; carte | Il faut 4 [[attack]] pour percer l'armure [[armor]] 4 des Chevaucheurs. Renforcée par le dé <red>rouge</red> de la Source, Rage les donne.<br>**Cliquez sur l'effet renforcé de Rage : 4 [[attack]].** |
| 44 | `s2_13` | 23 | action | « Valider l'attaque » | 4 [[attack]] contre 4 [[armor]] : c'est gagné. Un ennemi vaincu donne de la gloire [[fame]] ; un ennemi errant, aussi de la réputation.<br>**Cliquez sur « Valider l'attaque ».** |
| 45 | `s2_14` | 24 | action | « Fin du combat » | Les Chevaucheurs de loups sont vaincus.<br>**Cliquez sur « Fin du combat ».** |
| 46 | `lvl` | 25 | suivant | barre de gloire | Félicitations ! Avec 3 [[fame]], vous passez au niveau 2 à la fin de ce tour. Chaque niveau rend votre héros plus fort. |
| 47 | `s2_15` | 25 | action | « Finir le tour… » | **Cliquez sur « Finir le tour… ».** |
| 48 | `s2_15_ok` | 25 | fenêtre | « Finir le tour » | Il vous reste deux cartes, Célérité et Instinct. Vous pourriez les défausser pour en piocher d'autres ; nous les conservons dans notre main, elles serviront au prochain tour.<br>**Cliquez sur « Finir le tour » sans rien défausser.** |
| 49 | `s2_16` | 26 | action | compétences | Au niveau 2, vous gagnez une compétence, un pouvoir propre à Tovak que vous garderez toute la partie.<br>**Cliquez sur la compétence de votre choix.** |
| 50 | `s2_16_card` | 26 | fenêtre | actions avancées | Vous gagnez aussi une action avancée, plus forte que vos cartes de départ. Elle va sur le dessus de votre deck : vous la piocherez tout de suite. Régénération, par exemple, soigne vos Blessures.<br>**Cliquez sur la carte de votre choix.** |
| 51 | `s2_16_ok` | 26 | fenêtre | « Valider » | Vous pouvez encore changer d'avis.<br>**Cliquez sur « Valider ».** |
| 52 | `map` | 27 | suivant | emplacement de la tuile | Le plateau s'agrandit en explorant : une nouvelle tuile se posera ici. Pour déplacer la vue, gardez le clic enfoncé et glissez ; pour zoomer, tournez la molette. Essayez, puis continuez. |
| 53 | `s3_1` | 27 | action | effet de base ; carte | Depuis une case au bord du plateau, explorer coûte 2 [[move]].<br>**Jouez Marche : 2 [[move]].** |
| 54 | `s3_2` | 28 | action | emplacement de la tuile | Dans ce scénario, révéler une tuile rapporte 1 point de gloire [[fame]].<br>**Cliquez sur l'emplacement pour révéler la tuile.** |
| 55 | `s3_3` | 29 | suivant | forteresse | Une forteresse, gardée par un ennemi caché. On vous l'expliquera quand vous vous en approcherez. |
| 56 | `s3_3b` | 29 | suivant | mine | Et une mine de cristal <white>blanc</white> : allons-y. On peut continuer à se déplacer après avoir exploré. |
| 57 | `s3_4` | 30 | action | effet de base ; carte | Il faut 5 [[move]] pour atteindre la mine : 2 pour la plaine du village, 3 pour la colline.<br>**Jouez l'effet de base de Marche : 2 [[move]].** |
| 58 | `s3_4s` | 30 | action | effet de base ; carte | 2 sur 5.<br>**Jouez l'effet de base de Célérité : 2 [[move]].** |
| 59 | `s3_4i` | 30 | action | icône de mouvement ; carte | 4 sur 5. Instinct donne au choix du mouvement, de l'influence, de l'attaque ou de la parade.<br>**Jouez Instinct pour son mouvement : 2 [[move]].** |
| 60 | `s3_4b` | 30 | action | mine | 6 [[move]] : assez pour y aller.<br>**Cliquez sur la mine.** |
| 61 | `mine` | 31 | suivant | mine | Finir le tour sur une mine donne un cristal de sa couleur : ici, <white>blanc</white>. |
| 62 | `mana` | 31 | suivant | cristaux du héros | Vos cristaux se rangent ici. Un cristal est un mana que vous gardez et dépensez quand vous voulez ; pas plus de 3 par couleur, et jamais d'<gold>or</gold> ni de <black>noir</black>. Les jetons de mana, eux, disparaissent à la fin du tour s'ils sont inutilisés. |
| 63 | `s3_5` | 31 | action | « Finir le tour… » | **Cliquez sur « Finir le tour… » pour récolter le cristal.** |
| 64 | `s3_5_ok` | 31 | fenêtre | « Finir le tour » | **Cliquez sur « Finir le tour ».** |
| 65 | `cry` | 31 | suivant | cristaux du héros | Voici votre premier cristal, <white>blanc</white>. Il paiera l'effet renforcé d'une carte blanche. |
| 66 | `off` | — | suivant | « Offres… » | Dernière chose : « Offres… » montre les unités, les actions avancées et les sorts disponibles dans la partie, à tout moment. |
| 67 | `e1` | 32 | fin | — | Vous connaissez l'essentiel. La suite est libre ; chaque situation nouvelle vous sera expliquée la première fois. Bonne reconnaissance ! |

### Les explications changées

Les autres explications de la spec #157 gardent leur texte et leur cible ; elles gagnent seulement les icônes et carrés de couleur là
où elles nomment l'influence, l'armure, la gloire ou un mana (textes dans la maquette).

| Explication | Pointe | Texte français |
|---|---|---|
| `round_end` | deck du héros ; « Finir la manche… » | Votre deck est vide. Au début d'un tel tour, vous pouvez annoncer la fin de la manche au lieu de jouer : vos cartes en main sont remélangées sans être jouées. Vous pouvez aussi jouer ce tour avec les cartes qui vous restent, et annoncer au tour suivant. |
| `dummy_round_end` | deck du fantôme | Le deck du joueur fantôme est vide : il a annoncé la fin de la manche. Vous jouez encore ce tour, puis une nouvelle manche commence. |
| `new_round` | fenêtre des tactiques (issue #493) | Nouvelle manche : votre deck est remélangé avec votre défausse et vos unités sont de nouveau prêtes. L'offre est renouvelée : unités, actions avancées et sorts, à voir avec le bouton « Offres… ». Choisissez une nouvelle tactique pour cette manche. |
| `night` | manche et tour | C'est la Nuit : la lune remplace le soleil. La forêt coûte 5 [[move]] au lieu de 3, le désert 3 [[move]] au lieu de 5. |
| `night_source` | Source | Au début de chaque manche, les dés de la Source sont relancés. La Nuit, les dés <gold>or</gold> ne servent plus ; les dés <black>noirs</black>, si : un mana <black>noir</black> paie l'effet renforcé des sorts, avec un mana de la couleur du sort. |
| `combat_ranged` | phase 1 | Phase des attaques à distance : seules les attaques à distance [[ranged_attack]] et de siège [[siege_attack]] comptent. Un ennemi vaincu maintenant ne vous attaque pas. Vous rencontrerez parfois des ennemis fortifiés [[fortified]] : seules les attaques de siège [[siege_attack]] seront alors possibles. Si l'ennemi est doublement fortifié, il ne peut pas être ciblé pendant cette phase.<br>Rien à faire ? Passez à la parade. |
| `combat_block` | phase 2 | Phase de parade : choisissez un ennemi, jouez des parades [[block]] au moins égales à son attaque [[attack]], puis validez. Un ennemi non paré vous infligera l'intégralité de ses dégâts : parer partiellement une attaque ne sert donc à rien, c'est tout ou rien. |
| `combat_damage` | phase 3 | Phase des dégâts : répartissez l'attaque non parée entre vos unités et votre héros. Chaque tranche égale à votre armure [[armor]] vous donne une Blessure ; une unité blessée ne sert plus avant d'être soignée. |
| `combat_attack` | phase 4 | Phase d'attaque : atteignez au moins la valeur d'armure [[armor]] d'un ennemi pour le vaincre et gagner sa gloire [[fame]]. Vous pouvez aussi utiliser vos attaques à distance [[ranged_attack]] ou de siège [[siege_attack]] pendant cette phase. |

`dummy_round_end` (nouvelle, après `round_end`) vient quand le joueur fantôme a annoncé la fin de la manche ; `night_source`
(nouvelle, après `night`) dans la même situation que `night`, une fois celle-ci comprise.

## Comportements attendus

**Nouvelle partie**

- **C1** — Case « Tutoriel » cochée : la partie est Première reconnaissance, Tovak, graine 4, **avec** joueur fantôme, héros Norowas,
  quel que soit le formulaire (`tutorial_imposes_hero_seed_and_dummy`, remplace C3 de la spec #156).
- **C2** — L'étape Options montre la case du joueur fantôme cochée et grisée, Norowas choisi et grisé, avec « Imposé par le
  tutoriel. » (`tutorial_locks_other_choices`, modifie C4 de la spec #156).

**Déroulé**

- **C3** — En ne jouant que ce que chaque bulle accepte, on atteint `e1` sur la mine (4, −4) avec un cristal blanc, gloire 4,
  niveau 2, les Paysans, au tour 4, comme aujourd'hui (`tutorial_walkthrough_reaches_the_end`).
- **C4** — Le même parcours se fait à l'écran : à chaque étape, un clic sur une cible de la bulle joue l'action attendue
  (`tutorial_played_through_the_screen_reaches_the_end`).
- **C5** — Première cible = ce qu'il faut cliquer : à chaque étape d'action, la **première** cible est l'élément qui porte la
  commande acceptée (effet de carte, bouton, case), jamais la carte entière (`first_target_is_the_one_to_click`).
- **C6** — Aucune bulle sans cible, sauf `b1` et `e1` (`every_step_but_welcome_and_end_has_a_target`, inchangé).
- **C7** — Tactique : Lève-tôt n'est pas encadrée, bulle `t1` ; encadrée, bulle `t1_ok` qui pointe « Valider »
  (`tactic_bubble_follows_the_frame`).
- **C8** — Fin du tour 2 : `s2_15`, puis la fenêtre ouverte `s2_15_ok` ; la refermer revient à `s2_15`. Au tour 1 la main est vide :
  « Finir le tour » finit le tour en un clic, sans fenêtre (`end_turn_bubble_follows_the_window`).
- **C9** — Niveau 2 : `s2_16`, une compétence encadrée `s2_16_card`, une carte encadrée aussi `s2_16_ok` ; tous les choix restent
  permis (`level_bubble_follows_the_choice`, `level_choice_is_free`).
- **C10** — Une carte par bulle : `s3_4` n'accepte que Marche, `s3_4s` Célérité, `s3_4i` Instinct en mouvement ; puis `s3_4b` seulement
  le trajet vers la mine (`each_card_has_its_own_step`, remplace C13 de la spec #156).
- **C11** — L'avancement compte les bulles : « Tutoriel : 1/67 » sur `b1`, 67/67 sur `e1`, sans trou ni retour quand on suit le
  parcours (`progress_counts_every_bubble`).
- **C12** — Chaque bulle d'action, et elles seules, finit par une ligne en gras, en français et en anglais ; les deux langues ont les
  mêmes icônes et couleurs dans le même ordre (`action_bubbles_end_with_a_bold_line`, `icon_markers_are_known_and_shared`).
- **C13** — Ce que disent les bulles du joueur fantôme est vrai dans la partie : à `d2` il a Départ flamboyant ; à `d3` il a retourné cinq
  cartes, la troisième blanche, avec deux cristaux blancs (`dummy_bubbles_tell_the_truth`) — MKUE p. 15, *Dummy Player*.
- **C14** — Le bouton de `e1` dit « Compris » ; il active les explications, comme aujourd'hui (`last_bubble_finishes_the_tutorial`).

**Explications**

- **C15** — Deck vide après le tutoriel : `round_end` pointe le deck et surligne « Finir la manche… » (`round_end_follows_the_tutorial`).
- **C16** — Première Nuit : `new_round` (sans parler de la Source), puis `night` sur la manche, puis `night_source` sur la Source
  (`simultaneous_situations_follow_the_list`, `each_situation_shows_its_explanation`).
- **C17** — Le joueur fantôme a annoncé la fin de la manche : `dummy_round_end`, une seule fois. La situation arrive en jeu : après
  `e1`, il lui reste 3 cartes, et il annonce au tour suivant celui où il les retourne (`dummy_round_end_is_explained_once`).
- **C18** — En combat libre, chaque explication pointe sa phase dans la barre (`combat_explanations_follow_the_phase`).

**Sauvegarde**

- **C19** — Une sauvegarde pendant le tutoriel écrit `tutorial_step` et reprend à cette étape ; hors tutoriel, aucun des deux champs
  (`tutorial_step_survives_save_and_load`, `save_without_tutorial_has_no_field`).
- **C20** — Une sauvegarde des versions 0.4 à 0.6 faite pendant le tutoriel, ou une étape inconnue, se charge en partie libre avec les
  explications (`old_tutorial_save_resumes_as_an_explained_free_game`, sur le témoin v0.6.0 `tutoriel-tour-3`).

### Tests existants modifiés

- `arcanum-ui/tests/tutoriel.rs` : `tutorial_imposes_hero_seed_and_no_dummy` (C1), `tutorial_locks_other_choices` (C2),
  `script_has_thirty_two_steps` (62 étapes), `welcome_bubble_has_next_and_quit` et `last_bubble_finishes_the_tutorial` (C11, C14),
  `mana_step_target_follows_the_window` et `move_step_target_goes_from_card_to_village` (C5), `continue_step_accepts_any_order` (C10),
  `round_end_follows_the_tutorial` (C15), `tutorial_step_survives_save_and_load` et les trois tests de parties préparées (l'étape du
  début du tour 2 est `d3`, celle du tour 3 `map`).
- `arcanum-ui/tests/parcours_tutoriel_ecran.rs` : nouvelles cibles à reconnaître.
- `arcanum-ui/tests/explications.rs` : 22 explications ; cibles et ordre de C15, C16 et C18.
- `arcanum-persistance/tests/sauvegarde.rs`, `format.rs` et son empreinte, `arcanum-cli/tests/play.rs` : champ `tutorial_step`.

## Cas limites et refus

- **L1** — L'explication `heal` vient sans Blessure en main : elle explique la carte, pas une situation subie. L'explication `wound`
  de la spec #157 reste, à la première Blessure.
- **L2** — La bulle ne compte jamais comme un obstacle : si elle recouvre sa cible au moment où une fenêtre change, la cible reste
  surlignée et la bulle se replace à côté (défaut trouvé sur la maquette à `s2_16_card`). Elle ne masque pas non plus une fenêtre :
  une cible cachée par une fenêtre le reste, même quand la bulle est posée dessus (issue #490).
- **L3** — Pendant `map`, le joueur déplace et zoome la vue librement ; au changement d'étape, la vue ne bouge que si la cible est
  hors de l'écran.

## Interactions avec l'existant

| Point | Question | Cas |
|---|---|---|
| Joueur fantôme | Les cartes, tirages et offres du tutoriel changent-ils ? Non : hasard séparé par usage (essai de faisabilité). | C3 |
| Sauvegarde | Champ ajouté avec valeur par défaut : `EVENT_FORMAT_VERSION` inchangé, empreinte régénérée. | C19, C20 |
| Tutoriel et explications | L'objet de la spec. | tous |

Non concernés : nombre de joueurs (tutoriel en solo), ordinateur, retour en arrière (grisé pendant le tutoriel, spec #156 C16), temps
de calcul.

**Autres issues de la v0.7.0** : #473 (jetons de mana ronds) change l'icône de la Source ; les carrés de couleur des bulles doivent
prendre la même forme que le mana de la Source du moment. #474 à #479 (cartes, infobulles) ne changent aucune cible.

## Information cachée

Aucun champ de vue nouveau. Lus dans `PlayerView` : `dummy` (tactique, deck, défausse, cristaux, `announced`), déjà public.

## Libellés (i18n)

- `tutorial.step.*` et `tutorial.explain.*` : tableaux ci-dessus pour le français, maquette pour l'anglais.
- `new_game.options.dummy_help` : le conseil de jouer sans le fantôme « pour une toute première partie » est retiré, puisque le tutoriel
  l'impose (Mathieu, 2026-12-31).
- `tutorial.finish` : « Compris » / « Got it » (avant : « Terminer le tutoriel » / « End the tutorial »).
- Dans les bulles, une valeur et son icône (« 2 [[move]] »), et les guillemets avec leur texte (« Offres… »), ne se coupent pas en
  fin de ligne : espaces insécables. Un signe double (« : ») ne passe pas non plus seul à la ligne (vérification à l'œil, bulle 15).

## Interface

- **Gras** : egui n'embarque pas de police grasse. Ajout d'`Ubuntu-Bold.ttf` (331 Ko, licence *Ubuntu Font License 1.0*, déjà
  acceptée pour la police d'egui), avec sa licence à côté et une ligne dans `NOTICE`. Utilisée seulement dans les bulles.
- **Icônes dans les bulles** : sur une pastille sombre, pour rester lisibles sur le fond clair ; devant un mot de couleur, le dé de la
  Source, ou un cristal quand la bulle parle d'un cristal (`d3`, `s3_3b`, `mine`, `cry` : repère `<white_crystal>`), chacun ayant la
  même forme partout (spec #473).
- **Flèche** : pointe la première cible, bulle à côté de la cible et jamais dessus ; pour une carte, bulle à côté de la carte et flèche
  longue jusqu'à l'effet ; pour un bouton rond du plateau, bulle à droite ou à gauche pour ne cacher ni le héros ni l'ennemi.
- **Plateau** : au début d'une étape qui vise une case, la vue glisse pour la montrer (`map`, `s3_2`…).
- **Nouvelle partie** : « Le tutoriel se joue avec Tovak. » et « Imposé par le tutoriel. » en orange, plus grands.

**Parties préparées** : `tutoriel-tour-2` (bulle `d3`), `tutoriel-niveau-2` (`s2_16`), `tutoriel-tour-3` (`map`),
`explications-fin-de-manche` et `explications-nuit`, régénérées ; `docs/verification-manuelle.md` mis à jour.

**Docs à tenir** : `docs/raccourcis.md` (« Terminer le tutoriel » devient « Compris »), `docs/architecture.md` (tutoriel, explications), `docs/glossaire.md` (Étape du tutoriel : « cible pointée »),
renvoi à cette spec en tête des specs #156 et #157.

## Hors périmètre

- Rejouer une explication à la demande, ou un tutoriel des autres scénarios.
- Changer le trajet, le combat ou les cartes du tutoriel.

## Questions ouvertes

Aucune.

## Décisions

- **D1** (Mathieu, 2026-12-30) — Les 67 bulles, les écrans de nouvelle partie et les cinq explications montrées (`round_end`, `new_round`,
  `night`, `night_source`, `combat_ranged`) sont validés sur les captures de la maquette. L'avancement « Tutoriel : n/67 » reste (C11).
- **D2** (Mathieu, 2026-12-30) — `s1_4` validée telle quelle : « défier » depuis la case voisine, « provoquer » en se déplaçant,
  comme le glossaire et le bouton.
- **D3** (Mathieu, 2026-12-30) — `s1_5` surligne aussi le mouvement du héros ; `rep` cite la cité parmi les assauts qui baissent la
  réputation (MKUE p. 13) ; `s2_1` dit que la carte passera de « Disponible » à « Épuisée ».
- **D4** (Mathieu, 2026-12-30) — La note « Écran de combat étape 22 » de l'issue est une erreur de copier-coller : rien à faire.
- **D5** (Mathieu, 2026-12-30) — Spec validée, avec la police `Ubuntu-Bold.ttf` et la reprise d'une sauvegarde de l'ancien tutoriel en
  partie libre (C20).
