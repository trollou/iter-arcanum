# #N — Titre de la spec

À copier en `issue-<N>-<sujet>.md`, où N est le numéro de l'issue `Feature` (ou `Epic`) de la spec (`docs/issues.md`, Specs et issues).
Le texte sous chaque titre est une consigne : le remplacer. Une section sans objet se retire et se cite dans la ligne « Sans objet »,
pour montrer qu'elle a été examinée. L'origine des consignes est dans les issues citées et l'historique de ce fichier.

- Statut : brouillon | à valider | validée | implémentée
- Issue : #N (Epic #…, milestone v…)
- Dépend de : spec #…, spec 0NN
- Livret : MKUE p. ?
- Crates touchées : arcanum-core, …
- Maquette : branche `maquette/<N>-<sujet>`, ou aucune
- Sans objet : Actions et événements, Raccourcis clavier, …

## Objectif

Deux ou trois phrases : ce que le joueur peut faire une fois cette spec implémentée.

## Règles

**Renvoyer au livret, ne pas le recopier ni le paraphraser.** Une puce par règle : la notion, le renvoi précis (`MKUE p. 7, 5.b` ; pages par
`docs/reference/index-par-notion.md`), puis seulement ce que la spec en fait : interprétation, simplification, report, question ouverte.
Un chiffre court peut rester ; le texte anglais n'est cité que si l'interprétation est délicate. Ce qui n'est pas dans le livret
(plateau Jour/Nuit, carte) est résumé, avec sa source, sans long extrait. Livret muet : FAQ (`FAQ p2, Cartes`) puis compendium
(`Compendium, Combat S34`) ; une contradiction avec le livret devient une question ouverte.

Exemple : `- **Coût** (MKUE p. 7, 5.b) : 2 points de mouvement, de jour comme de nuit. La figurine ne bouge pas.`

## Modèle

Termes du glossaire utilisés ; les nouveaux y sont ajoutés **avant** validation. Données nouvelles dans l'état (en mots, pas en code).

**Spec de parcours** : points d'étape, préconditions, ordre qui compte et départ (mise en place arrangée ou état posé) selon l'ADR 0006.
Le découpage en tours est indicatif : écrire « après C3 », pas « au tour 2 ».

**Essai de faisabilité** (parcours, ordinateur, coût incertain) : le mesurer avant la validation, sur une vingtaine de graines, et noter ici
combien remplissent chaque précondition et l'ordre réel des événements cités. Le code d'essai va sur la branche de maquette (`docs/methode.md`,
Maquette réutilisée), avec en tête la commande qui le lance ; dire ici ce qu'elle apporte au code.

## Actions et événements

| Action | Validation (refusée si…) | Événements produits |
|---|---|---|

« Révèle » : ce qu'un autre joueur en voit. « Non-retour » : révèle une information, lance un dé ou ferme le tour (`Event::blocks_undo`).

| Événement | Effet de `apply` | Révèle une information ? | Point de non-retour ? |
|---|---|---|---|

## Comportements attendus

Chaque cas devient au moins un test (nom indicatif entre parenthèses).

- **C1** — Étant donné …, quand …, alors … (`nom_du_test`) — MKUE p. ?

Consignes d'écriture :

- **Situation de départ** (« Étant donné … ») : elle peut arriver en jeu. Le cas cite la règle, la spec ou le test qui le montre ; s'il
  n'y en a pas, le fil de rédaction le vérifie dans le code avant la validation. Exemple à ne pas refaire : un assaut de nuit contre une
  cité aux défenseurs encore face cachée, alors qu'ils sont retournés dès qu'un héros est à côté (spec 062, C7 ; issue #397).
- **« Comme aujourd'hui », « inchangé »** : vérifié dans le code, avec le test ou la spec qui le prouve.
- **Exemple chiffré** : repris du contenu avec son identifiant (`crates/arcanum-core/content/*.ron`, `docs/reference/bac-a-sable.md`), jamais inventé.
- **Carte, unité ou effet cité** : jouable dans la situation décrite (phase, combat ou non, Jour ou Nuit, mana) et possible pour ce héros
  (`docs/reference/decks-de-depart.md`).
- **Texte cité** : formé à partir de sa clé, de ses paramètres réels et de l'ordre réel des événements ; à défaut, citer la clé.

### Critères mesurés

Pour ce qu'un test ne peut pas vérifier (force d'un ordinateur, temps de réflexion), mesuré par l'arène ou un outil (issue #334).

- **A1** — Joueur, scénario, mesure et seuil ; n parties, graines … (réglage) et … (confirmation).

- **Ordinateur** : au moins un critère porte sur le but du scénario (cités prises en Conquête), pas seulement sur la Gloire ou les victoires.
- **Taille de série** : l'écart à départager vaut au moins deux fois l'erreur de la série. Moyenne : écart type / √n (Gloire, écart type
  de 10 : 2,2 sur 20 parties, 1 sur 100). Pourcentage p : √(p(1 − p)/n) (6 à 7 points sur 50 parties, 5 au plus sur 100). Entre deux
  séries indépendantes de même taille, compter environ 1,4 fois plus.
- **Graines de confirmation** : mises de côté, jamais vues pendant le réglage.

### Tests existants modifiés

Chaque test dont le sens change, et pourquoi. Les chercher **là où l'élément est utilisé**, dans `crates/*/tests` et `crates/*/src` : lecteurs
d'un champ (`grep -rn '\.<champ>\b'`), appels d'une fonction (`grep -rn '\b<nom>('`), tests qui comptent ou énumèrent une liste (Menu,
`KEY_BINDINGS`, actions légales).

## Cas limites et refus

- **L1** — …

## Interactions avec l'existant

Une ligne par point concerné, avec le cas qui le couvre ; les autres sur une seule ligne « non concernés : … ».

| Point | Question | Cas |
|---|---|---|
| Nombre de joueurs | Règle et textes justes en solo, à plusieurs, en coopération ? | |
| Ordinateur | Sait-il répondre à une nouvelle décision ? Peut-il répéter sans fin une nouvelle action ? | |
| Retour en arrière | Que défait-il, jusqu'où ? | |
| Sauvegarde | Format changé ? Migration depuis les versions gardées (`docs/release.md`) ? Chargement au milieu de l'action ? | |
| Tutoriel et explications | Une étape ou une bulle dépend-elle de ce qui change ? | |
| Temps de calcul | Plus d'actions légales, décision plus lente, série courte de l'arène plus longue ? | |

## Information cachée

Ce que la vue du joueur contient ou non. **Tout ce que l'écran affiche se lit dans `PlayerView`**, jamais dans l'état ni les événements :
lister ici les champs ajoutés.

**Pour chaque information cachée qu'un ordinateur approche** (tuile non révélée, jeton face cachée, ordre d'une pioche, main d'un autre
joueur), un cas vérifie que son choix et la valeur d'un coup n'en dépendent pas : deux états identiques sauf l'information cachée
(modèle : spec #201 C65, `exploration_ignores_the_hidden_tile`). Aucun cas n'entérine une fuite.

## Libellés (i18n)

| Clé | fr | en | Paramètres |
|---|---|---|---|

- **Clé nouvelle** : pas de clé fille sous un libellé (`reward.die_spell`, pas `reward.die.spell` si `reward.die` est un texte).
- **Clé réutilisée** : citée avec sa valeur, relue dans `assets/i18n/fr.json` de `main` ; avec un paramètre, écrire le texte obtenu en
  fr et en en (accords).
- **Variantes** : une ligne par variante de chaque événement ou enregistrement affiché, même si deux partagent une clé.
- **Symbole ou emoji** : vu s'afficher à la rédaction, par un test sur le modèle de `default_fonts_draw_sort_arrows`
  (`crates/arcanum-ui/tests/tableau_des_scores.rs`) ; sinon des mots.

## Interface

Ce que l'UI affiche et permet (minimal, visuels provisoires). **Chaque point cite son cas de test, le champ de la vue qui le nourrit et
ses clés** ; un point purement visuel dit « vérification à l'œil » (ADR 0006).

**Ergonomie** (`docs/ergonomie.md`) : citer les règles qui ont guidé un choix (`G4`, `B1`) et toute exception, avec sa raison.

Exemple : `- **Dé de récompense** du donjon jusqu'à la fin du tour (C45, PlayerView::reward_die, reward.die).`

**Parties préparées** (`docs/verification-manuelle.md`) : nom, situation de départ, ce qu'on y vérifie. Chaque situation s'atteint depuis le
départ par des actions légales, en avançant ; prévoir une partie par moment séparé par une fin de tour ou un point de non-retour.

### Raccourcis clavier

Touche, effet, quand elle agit ; reportés dans `docs/raccourcis.md`. Se demander si chaque action à la souris en mérite une.

## Hors périmètre

Ce qui est volontairement laissé pour plus tard, et dans quelle spec.

## Questions ouvertes

À trancher par Mathieu pendant la relecture ; vide pour passer en « validée ». Une question reportée devient une issue
`question ouverte` (`docs/issues.md`), et la spec n'en garde que le renvoi.

## Décisions

- **D1** (Mathieu, date) — … Cas modifiés : C1, C6.

La spec ne garde que le comportement, les décisions et les mesures finales. Les notes de fils et les mesures intermédiaires vont dans le
plan (`plans/_gabarit.md`), créé au besoin. Un avenant corrige le texte en place, au lieu de s'ajouter à la fin.

## Avant de demander la validation

Contrôles du fil de rédaction ; retirer cette section une fois faits.

- [ ] Après la dernière décision, tous les cas, limites et invariants relus ; ceux qu'elle contredit sont corrigés et cités (issue #319).
- [ ] Chaque cas part d'une situation qui peut arriver en jeu, montrée par une règle, une spec, un test ou le code.
- [ ] Chaque point d'Interface a son cas, son champ de vue et ses clés.
- [ ] Chaque libellé, exemple et « comme aujourd'hui » vérifié dans les fichiers de `main`.
- [ ] Tests existants modifiés et interactions recherchés dans le code, pas de mémoire.
