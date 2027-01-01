# Règles d'ergonomie et de gameplay

- Statut : **proposée**, à valider par Mathieu (2027-01-01).

Ce que tout écran du jeu respecte. Une spec, une vérification à l'œil ou une relecture cite la règle par son code (`B4`) ; un
code ne change pas de sens et n'est pas réutilisé. Les lettres C, L, A, D et Q restent aux cas et décisions des specs. La
dernière colonne dit d'où vient la règle :

- **M** : décision de Mathieu, avec la spec ou l'issue quand il y en a une ;
- **J** : ce que le jeu fait déjà, pas encore écrit ;
- **U** : usage courant des logiciels et des jeux, proposé ici.

Un numéro entre crochets est l'issue d'un écart connu : ne pas copier cet écran comme modèle. Une spec peut s'écarter d'une
règle si elle le dit et le justifie ; l'exception est notée ici une fois la spec validée.

## G. Gameplay : ce que le joueur vit

| Code | Règle | Source |
|---|---|---|
| G1 | **Le joueur n'est pas puni pour avoir cliqué dans le mauvais ordre.** S'il veut parler aux villageois, il peut jouer sa carte d'influence puis cliquer « Interaction », ou l'inverse : il a autant d'influence dans les deux cas. Si le livret impose un ordre, on peut s'en écarter quand l'effet sur la partie est négligeable, avec l'accord de Mathieu, et on le note dans `reference/variantes-maison.md`. | M, #95 |
| G2 | **Pas d'étape sans choix.** S'il n'y a qu'une suite possible, le jeu la prend ou la propose en un clic : cible unique visée d'office, main vide qui finit le tour directement, dernière parade qui mène à l'attaque. | M, #277 |
| G3 | **Annuler plutôt que confirmer.** Une action coûteuse se voit avant le clic (marque, infobulle) et s'annule par Ctrl+Z. Une confirmation ne sert que si rien ne peut être repris : quitter, entrer dans un donjon, incendier. | M |
| G4 | **Encadrer, puis valider**, quand une fenêtre fait choisir une carte, une compétence, une tactique ou une unité sans retour possible. Un choix court entre boutons simples (couleur d'un cristal) se fait en un clic. | M, #369 |
| G5 | **La conséquence se lit avant le clic** : points à atteindre, Blessures, ennemi provoqué, gloire gagnée, cartes perdues. Le calcul vient du moteur, jamais de l'écran. | M, #252, #277 |
| G6 | **Ce qui vient d'arriver se voit.** Un effet automatique (dégâts, tour d'un ordinateur, pioche) laisse une trace lisible jusqu'à l'action suivante du joueur, et dans « Ce tour » ou l'historique s'il compte encore. | M, #277, #313 |
| G7 | **Le moment rare s'annonce.** Dernier tour, retraite forcée, fin de partie : un bandeau ou une ligne d'alerte, pas une ligne au bas d'un panneau. | M, #221, #369 |
| G8 | **Rien de caché n'est montré**, ni par l'écran, ni par un bouton grisé, ni par une infobulle. En écran partagé, la main attend « Voir ma main ». | M, #192 |
| G9 | **Le joueur garde la main sur le rythme** : une animation se coupe ou s'accélère, et n'empêche jamais de consulter. | M, #200, #313 |
| G10 | **Consulter est toujours permis**, sauf si cela révèle une information : offres, défausses, plateau, tour précédent, même pendant le tour d'un autre. Exceptions d'aujourd'hui : les offres pendant un combat ou un choix. | M, #386 |

## E. Écran : où sont les choses

| Code | Règle | Source |
|---|---|---|
| E1 | **Une zone, un rôle.** Barre du haut : la partie (scénario, manche, étape du tour, Source) et le Menu. Panneau de droite : les joueurs, puis ce qui a été joué. Panneau du bas : unités, main, compétences. Centre : le plateau ou le combat. | M, `specs/refonte-ihm.md` |
| E2 | **Rien ne bouge sous la souris.** Un panneau, un encart ou un bouton garde sa place d'un tour et d'une phase à l'autre ; ce qui apparaît ne pousse pas le reste. | M, #277, #468 |
| E3 | **L'action suivante est près de la main**, en bas de la zone centrale : barre d'action en combat, bandeau du choix sur le plateau. | M, #277, #284 |
| E4 | **Une information, un seul endroit.** Avant d'ajouter une ligne, chercher où elle est déjà dite, et y ajouter une infobulle au besoin. | M, #421, #464 |
| E5 | **Pas d'aide permanente** pour expliquer une règle : elle va dans le tutoriel ou l'explication de la première fois. Une consigne courte qui dit ce que le jeu attend (« Rôdeurs : jouez des cartes d'Attaque… ») reste permise. | M, #157, #277 |
| E6 | **L'écran tient en 1366 × 768** et se lit bien en 1600 × 900. Ce qui dépasse défile dans sa zone ; les boutons d'action ne défilent jamais. | J, #369 |
| E7 | **Une zone vide le dit** en une ligne (« Aucune carte jouée »), au lieu de disparaître ou de rester blanche. | J |

## B. Boutons et touches

| Code | Règle | Source |
|---|---|---|
| B1 | **Un seul bouton principal par écran**, celui qui fait avancer : texte gras sur fond or (`widgets::primary_button`). Les autres sont gris. S'il n'y a pas de suite évidente (« Finir le tour… » en plein tour), aucun n'est or. | M, #258 [#508] |
| B2 | **« Annuler » à gauche, le bouton principal à droite**, côte à côte. | J [#511] |
| B3 | **Un bouton dit ce qu'il fait** : un verbe, et la suite si elle surprend (« Passer à la parade », « Passer (fin du combat : nul) »). « … » à la fin s'il ouvre une fenêtre ou demande un choix de plus. | M, #252, #277 |
| B4 | **Un bouton grisé dit pourquoi** en infobulle, la raison avant la touche. Une action impossible mais attendue se grise ; une action sans rapport avec le moment ne s'affiche pas. | J [#510] |
| B5 | **Entrée avance, Échap recule**, partout : Entrée vaut le bouton principal, Échap vaut « Annuler » ou « Fermer », la fenêtre du dessus d'abord. Aucune des deux ne perd quelque chose sans retour. | J, U [#512] |
| B6 | **Toute action de la souris fréquente a une touche**, dite en infobulle (« Raccourci : … ») et inscrite dans `raccourcis.md`. Jamais dans le libellé du bouton. Rien ne se fait qu'au clavier. | M, spec 071 |
| B7 | **Un bouton qui change de sens sur place ignore un double-clic** : garde de 0,5 s (`primary_armed`). | M, #277 |
| B8 | **Une cible se clique sans viser** : 24 points de côté au moins, ou assez d'espace autour. Les boutons d'effet des cartes, plus petits, sont l'exception admise. | U |

## F. Fenêtres

| Code | Règle | Source |
|---|---|---|
| F1 | **Une fenêtre est réservée à un choix obligatoire ou à une consultation demandée.** Un choix qui se montre sur le plateau, la main ou le combat se fait là, avec un bandeau. | J |
| F2 | **Même cadre partout** : titre entier, boutons en bas à droite, « Valider » centré sous une grille de cartes. Une croix si la fenêtre se ferme sans conséquence ; ni croix ni Échap si le choix est obligatoire. | J, U [#511] |
| F3 | **La fenêtre laisse voir ce qui sert à choisir** : la main sous le choix de la tactique ou du niveau, les unités sous celui de l'unité à renvoyer. | M, #377 |
| F4 | **Une seule fenêtre de choix à la fois.** Une consultation s'ouvre par-dessus et se ferme la première. | J |

## K. Couleurs et icônes

| Code | Règle | Source |
|---|---|---|
| K1 | **Une couleur, un sens** : or, l'action principale, ce qui est choisi ou en cours ; orange, une annonce ou une conséquence à voir ; rouge, le combat, la Blessure, la perte ; vert, ce qui est fait ou réussi ; gris, secondaire ou indisponible. Les couleurs du mana ne servent qu'au mana et aux cartes. | J, U [#509] |
| K2 | **Une couleur a un nom dans le code.** On reprend une constante existante selon son rôle ; pas de nouvelle valeur hexadécimale pour un rôle qui en a déjà une. | U [#509] |
| K3 | **La couleur ne porte jamais seule une information** : un mot, une forme ou une icône la double. | U [#516] |
| K4 | **Une icône, un sens, dans tout le jeu**, avec son nom en infobulle. Une icône remplace un mot pour une valeur qui revient souvent ; un effet rare s'écrit. | M, spec 071, #27 |
| K5 | **Un visuel propre au jeu PC** plutôt que la copie du matériel (drapeau du joueur, pas jeton Bouclier). Maquette en capture avant de coder un nouveau visuel. | M |

## V. Lisibilité

| Code | Règle | Source |
|---|---|---|
| V1 | **Contraste** : 4,5 pour 1 au moins pour un texte, 3 pour 1 pour une icône ou un contour utile. Un élément grisé en est dispensé, pas une information en gris. | U [#513] |
| V2 | **Taille** : texte courant 13 points, jamais moins de 12. Reprendre une taille déjà utilisée à côté avant d'en créer une. | U [#513] |
| V3 | **L'interface s'agrandit sans casser** : rien de coupé ni d'inatteignable à 130 %. | U [#514] |
| V4 | **Un texte coupé (« … ») se lit en entier** au survol ou par le « i » de la carte. Une valeur chiffrée ou un coût n'est jamais coupé. | J |

## T. Textes

Règles de forme et pluriels : `.claude/rules/i18n.md`. Termes : `glossaire.md`.

| Code | Règle | Source |
|---|---|---|
| T1 | **Un geste, un mot** : « Valider » un choix, « Annuler » pour revenir, « Fermer » une consultation, « Renoncer » à une récompense. | J [#515] |
| T2 | **Une consigne s'adresse au joueur** (« vous », impératif) et tient en une phrase. À plusieurs, elle nomme le joueur qui agit. | M, #130, #252 |
| T3 | **Le texte parle du jeu sur PC**, pas du matériel sur la table. | M [#515] |
| T4 | **Un refus dit quoi faire** : « Finissez d'abord le combat », pas « Action impossible ». | J |
| T5 | **Le texte tient en français et en anglais** ; vérifier la plus longue des deux langues. | U |

## M. Mouvement et son

| Code | Règle | Source |
|---|---|---|
| M1 | **Une animation montre un changement** (carte qui part, ennemi qui frappe) et dure moins d'une seconde ; les mouvements de fond restent discrets. | J, U |
| M2 | **Le jeu se joue animations coupées et sans son** : ce qu'ils disent est aussi écrit ou dessiné. | U |

## Comment s'en servir

### En rédigeant une spec

Dans la section « Interface », citer les codes des règles qui ont guidé un choix, et toute exception avec sa raison. Trois
questions suffisent souvent :

1. Qu'est-ce que le joueur doit voir, décider, puis faire, dans cet ordre ? (G5, E3, B1)
2. L'information ou le geste existe-t-il déjà ailleurs ? (E4, T1, K4)
3. Que se passe-t-il s'il se trompe ? (G3, G4, B5)

### En vérifiant à l'œil

Sur les captures de chaque écran touché, en 1600 × 900 puis en 1366 × 768 :

- [ ] En deux secondes, on voit quoi faire, et un seul bouton est or (B1, E3).
- [ ] Chaque bouton grisé, survolé, dit pourquoi (B4).
- [ ] Entrée et Échap font ce qu'on attend, sans perte (B5).
- [ ] Rien n'a bougé entre avant et après l'action, hors de ce qui change (E2).
- [ ] Rien n'est coupé, caché par une fenêtre ou illisible (E6, F3, V1, V4).
- [ ] L'information nouvelle n'est pas dite deux fois (E4).
- [ ] Même contrôle rapide en anglais si un libellé a changé (T5).

La PR cite les écarts trouvés par leur code.

### En relisant une PR

Le relecteur lit le diff avec les règles que le code montre : bouton principal (B1), `tooltip: None` sur un bouton sans commande
(B4), touche absente de `raccourcis.md` (B6), couleur ou taille nouvelle (K2, V2), libellé qui double un mot existant (T1),
calcul de règle dans l'écran (G5). Un écart non justifié par la spec est un constat, avec son code ; une préférence sans code n'en
est pas un.

### Quand le jeu s'écarte d'une règle

Un écart hors du sujet en cours devient une issue, qui cite le code. Une règle qui gêne se discute avec Mathieu et se corrige ici,
au lieu d'être contournée.

## Sources des usages

- [WCAG 2.2](https://www.w3.org/TR/WCAG22/) : contraste (1.4.3, 1.4.11), couleur (1.4.1), taille des cibles (2.5.8).
- [Game Accessibility Guidelines](https://gameaccessibilityguidelines.com/basic/) et
  [Xbox Accessibility Guidelines](https://learn.microsoft.com/en-us/gaming/accessibility/guidelines) : taille du texte, couleur, son.
