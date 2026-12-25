# Raccourcis clavier

Registre des touches utilisées par le jeu, tenu à jour par chaque spec qui en ajoute (sous-section « Raccourcis clavier » du gabarit).
Avant d'attribuer une touche, vérifier ici qu'elle n'est pas déjà prise dans le même contexte.

Chaque bouton qui a une touche la montre en infobulle, « Raccourci : … » (spec 071) ; un élément du Menu l'écrit en face de son
libellé (spec 074). Ctrl+Z, Ctrl+S, Ctrl+O et Ctrl+N sont aussi dans le Menu.

Sous macOS, Ctrl est Cmd : la touche à presser et son libellé (« Cmd+Z ») ; le reste du tableau écrit « Ctrl » (spec #7).

Les touches n'agissent jamais quand un champ de saisie a le focus, sauf Entrée dans le champ de la graine (spec 065).

| Touche | Effet | Contexte | Spec |
|---|---|---|---|
| Flèches | Faire défiler le plateau de jeu, sans que son centre sorte des tuiles posées | Partie | [011](specs/011-affichage-plateau.md), [075](specs/075-plateau-isometrique.md) |
| `+` / `-` | Zoomer / dézoomer le plateau de jeu (dézoom arrêté à 0,5 × le cadrage de Recentrer, zoom maximal 120) | Partie | [011](specs/011-affichage-plateau.md), [075](specs/075-plateau-isometrique.md) |
| Début | Recentrer le plateau de jeu (aussi dans le Menu) | Partie | [011](specs/011-affichage-plateau.md), [074](specs/074-barre-de-menu.md) |
| Échap | Annuler le choix de la carte à défausser | Partie, en mode choix | [013](specs/013-jouer-des-cartes.md) |
| Échap | Annuler le choix du mana (effet renforcé, ou option payante comme Cristallisation), des dés à mettre sur une couleur, ou de la carte à renforcer avec Concentration | Partie, en mode choix du mana, des dés ou Concentration | [022](specs/022-effets-renforces.md), [025](specs/025-cartes-de-mana.md) |
| Échap | Annuler le choix de l'arrivée d'un déplacement par un effet (Voyage souterrain, Ailes du vent) | Partie, en mode choix de l'arrivée | [057](specs/057-sorts-deplacement-unites-mana.md) |
| Échap | Annuler le choix d'un artefact (cartes de l'Épée de justice, ennemis de la Bannière de terreur, bonus du Cor de colère, couleurs des amulettes) ou de l'unité qui reçoit une bannière | Partie, en mode choix d'un artefact ou d'une unité | [055](specs/055-artefacts.md) |
| Fin | Ouvrir le mode fin du tour (main vide : finir le tour directement, sauf s'il reste des points de soin à dépenser) | Partie, si finir le tour est possible, hors mode choix | [016](specs/016-fin-du-tour.md), [#23](specs/issue-23-ergonomie-du-soin.md) |
| Entrée | Finir le tour avec les cartes cochées | Partie, en mode fin du tour, si « Finir le tour » est actif | [016](specs/016-fin-du-tour.md) |
| Entrée | Le bouton principal du combat contre les monstres (« Passer à la parade », « Ne pas parer », « Passer à l'attaque », « Valider l'attaque », « Valider la parade », « Laisser invoquer », « Fin du combat »), quand il a une commande | Partie, en combat, hors mode choix ; sans effet si l'attaque ou la parade ne suffit pas (bouton « Annuler »), ni pendant 0,5 s après un changement du bouton (la garde vaut aussi dans le combat entre joueurs) ; dans le combat entre joueurs, valide l'attaque ou la parade (même nulle) | [031](specs/031-deroule-combat.md), [070](specs/070-combat-et-offres.md), [#194](specs/issue-194-combat-entre-joueurs.md), [#277](specs/issue-277-ergonomie-combat-monstres.md), [#284](specs/issue-284-barre-action-duel.md) |
| Entrée | « Continuer », bouton principal de la barre d'action à la fin du combat entre joueurs ; pendant le panneau, seuls Ctrl+Z, Ctrl+S et Ctrl+O agissent encore | Partie à plusieurs, combat entre joueurs fini, résultat pas encore vu par le joueur de l'écran | [#252](specs/issue-252-ergonomie-combat-entre-joueurs.md), [#284](specs/issue-284-barre-action-duel.md) |
| Entrée | « Suivant » ou « Terminer le tutoriel » de la bulle | Tutoriel, étape d'explication seule (sans action attendue) | [#156](specs/issue-156-tutoriel-guide.md) |
| Entrée | « Compris » de la bulle | Explication à la première occurrence (aucune action légale sous la bulle) | [#157](specs/issue-157-explications-premiere-fois.md) |
| Échap | Annuler l'attaque ou la parade en cours (retour en arrière jusqu'avant la carte qui l'a ouverte, ou « Parer » et le clic sur la carte de l'ennemi) | Partie, en combat, attaque ou parade insuffisante (bouton « Annuler »), hors mode choix | [070](specs/070-combat-et-offres.md), [#277](specs/issue-277-ergonomie-combat-monstres.md) |
| Échap | Quitter le mode fin du tour sans rien faire | Partie, en mode fin du tour | [016](specs/016-fin-du-tour.md) |
| Échap | Annuler l'annonce de la fin de la manche | Partie, en confirmation de l'annonce | [023](specs/023-fin-de-manche.md) |
| Ctrl+Z | Revenir en arrière | Partie, hors mode choix, si c'est possible | [024](specs/024-sauvegarde-et-retour-en-arriere.md) |
| Ctrl+S | Sauvegarder la partie | Partie, hors mode choix | [024](specs/024-sauvegarde-et-retour-en-arriere.md) |
| Ctrl+O | Ouvrir la fenêtre de chargement | Partie, hors mode choix ; au lancement, comme « Charger… » | [024](specs/024-sauvegarde-et-retour-en-arriere.md), [065](specs/065-nouvelle-partie.md) |
| Échap | Fermer la fenêtre de chargement | Fenêtre de chargement ouverte | [024](specs/024-sauvegarde-et-retour-en-arriere.md) |
| Échap | Fermer la fenêtre de fin (score final) | Partie terminée, fenêtre de fin ouverte | [063](specs/063-premiere-reconnaissance.md) |
| Ctrl+N | Ouvrir l'écran de nouvelle partie, à l'étape Scénario | Partie (terminée comprise), hors mode choix | [065](specs/065-nouvelle-partie.md), [078](specs/078-nouvelle-partie-en-etapes.md) |
| Entrée | Commencer la partie (jamais « Suivant ») | Écran de nouvelle partie ouvert, sur les deux étapes, graine valide, y compris depuis le champ de la graine | [065](specs/065-nouvelle-partie.md), [078](specs/078-nouvelle-partie-en-etapes.md) |
| ↑ / ↓ | Cocher le scénario ou le héros précédent ou suivant de la liste, sans boucler | Écran de nouvelle partie ouvert, hors champ de saisie | [078](specs/078-nouvelle-partie-en-etapes.md) |
| ← / → | Passer à l'étape d'avant ou d'après : Scénario, Joueurs, Héros, Options | Écran de nouvelle partie ouvert, hors champ de saisie | [078](specs/078-nouvelle-partie-en-etapes.md), [061](specs/061-joueur-fantome.md), [#192](specs/issue-192-ecran-partage.md) |
| 1 à 4 | Sélectionner le joueur dont on choisit le héros | Écran de nouvelle partie, étape Héros, à plusieurs, hors champ de saisie | [#192](specs/issue-192-ecran-partage.md) |
| Échap | Fermer la fenêtre de nouvelle partie | Partie en cours, fenêtre de nouvelle partie ouverte (sans effet au lancement) | [065](specs/065-nouvelle-partie.md) |
| O | Ouvrir ou fermer la fenêtre Offres (consultation) | Partie, hors mode choix et hors choix de carte (niveau pair, récompense, effet « gagner ») | [050](specs/050-offres-et-cartes-gagnees.md), [#20](specs/issue-20-obtention-des-cartes.md) |
| Échap | Fermer la fenêtre Offres | Fenêtre Offres ouverte | [050](specs/050-offres-et-cartes-gagnees.md), [#20](specs/issue-20-obtention-des-cartes.md) |
| Échap | Fermer la liste des unités recrutables d'un lieu (après les fenêtres, avant d'annuler un choix en cours) | Liste ouverte par une pastille de recrutement du plateau | [#355](specs/issue-355-unites-recrutables.md) |
| Échap | Annuler le choix de la carte d'un effet « gagner » (Entraînement, Don pour la magie renforcé, Livre de sagesse) | Fenêtre de choix d'un effet « gagner » ouverte | [#20](specs/issue-20-obtention-des-cartes.md) |
| D | Ouvrir ou fermer la fenêtre de la défausse | Partie, hors mode choix, défausse non vide | [073](specs/073-panneaux.md) |
| Échap | Fermer la fenêtre de la défausse (avant la fenêtre Offres) | Fenêtre de la défausse ouverte | [073](specs/073-panneaux.md) |
| 1, 2, 3 | Prendre la carte en 1re, 2e, 3e place | Fenêtre du niveau pair, une compétence encadrée (prend aussi la compétence) ; fenêtre de choix d'une récompense ou d'un effet « gagner » | [050](specs/050-offres-et-cartes-gagnees.md), [#20](specs/issue-20-obtention-des-cartes.md) |
| 1 à 6 | Encadrer la tactique de ce numéro (sans effet sur une place vide) ; les autres touches de jeu n'agissent pas | Fenêtre du choix de la tactique ouverte | [060](specs/060-tactiques.md) |
| Entrée | Prendre la tactique encadrée | Fenêtre du choix de la tactique ouverte, une tactique encadrée | [060](specs/060-tactiques.md) |
| Échap | Annuler le choix des dés d'Appel du mana ou des cartes de Méditation nocturne | Partie, en mode choix des dés ou des cartes d'une tactique | [060](specs/060-tactiques.md) |
| I | Interagir avec les habitants | Partie, quand le bouton est actif, hors mode choix | [040](specs/040-interaction-et-reputation.md) |
| Échap | Quitter le menu du site (recrutement, soins, achats), comme le bouton bulle : l'interaction est reprise si rien n'y a été fait, sinon le menu se replie ; sans effet sur un menu déjà replié | Partie, menu du site ouvert, hors mode choix, après les fenêtres ouvertes par-dessus | [075](specs/075-plateau-isometrique.md), issue #367 |
| 1, 2, 3 | Prendre le 1er, le 2e, le 3e artefact tiré (trois pour deux artefacts gagnés aux ruines, spec 045) | Choix d'artefact en attente (avant celui d'une action avancée) | [041](specs/041-villages-et-monasteres.md), [045](specs/045-ruines.md) |
| Échap | Annuler l'incendie du monastère | Partie, en confirmation de l'incendie | [041](specs/041-villages-et-monasteres.md) |
| 1, 2, 3 | Prendre le 1er, 2e, 3e sort de l'offre | Choix du sort de la récompense (après celui d'un artefact, avant celui d'une action avancée) | [043](specs/043-sites-fortifies.md) |
| Échap | Annuler le choix du mana d'un sort acheté | Partie, en choix du mana de l'achat | [043](specs/043-sites-fortifies.md) |
| E | Entrer dans le site d'aventure (ouvre la confirmation) | Partie, quand le bouton est actif, hors mode choix | [044](specs/044-sites-d-aventure.md) |
| Échap | Annuler l'entrée dans le site d'aventure | Partie, en confirmation de l'entrée | [044](specs/044-sites-d-aventure.md) |
| 1, 2, 3, 4 | Choisir rouge, bleu, blanc, vert pour le cristal | Choix de la couleur du cristal (avant celui d'un artefact) | [044](specs/044-sites-d-aventure.md) |
| E | Faire une offrande à l'autel (ouvre la fenêtre des paiements), comme « Entrer dans » | Partie, sur un autel, bouton actif, hors mode choix | [045](specs/045-ruines.md) |
| 1 à 9 | Choisir le paiement de l'offrande | Fenêtre de l'offrande | [045](specs/045-ruines.md) |
| Échap | Fermer la fenêtre de l'offrande | Fenêtre de l'offrande | [045](specs/045-ruines.md) |
| 1, 2, 3 | Prendre la 1re, 2e, 3e unité de l'offre (sans jeton libre : choisir l'unité à renvoyer) | Choix de l'unité de récompense (après tous les autres choix de la fin du tour) | [045](specs/045-ruines.md) |
| Échap | Revenir du choix de l'unité à renvoyer au choix de l'unité de récompense | Choix de l'unité à renvoyer pour une récompense | [045](specs/045-ruines.md) |
| Entrée, Espace | « Voir ma main » du bandeau de passage ; pendant le bandeau, seules les touches du Menu (Ctrl+S, Ctrl+O, Ctrl+Q, F11, Ctrl+,) et du plateau agissent | Partie à plusieurs, bandeau de passage affiché | [#192](specs/issue-192-ecran-partage.md) |
| Espace | « Accélérer » : le reste du tour de l'ordinateur se joue sans animation ; jamais en même temps que « Voir ma main » | Partie, tour d'un ordinateur, hors bandeau de passage | [#200](specs/issue-200-sieges-ia.md) |
| Entrée | « Suivant » : termine la pause de fin de tour de l'ordinateur ; Espace (« Accélérer ») ne la saute pas ; pendant la pause, seules les touches du Menu et Échap (fenêtres de consultation) agissent | Partie, pause de fin de tour d'un ordinateur, hors bandeau de passage | [#313](specs/issue-313-tour-ia-lisible.md) |
| Échap | Fermer la fenêtre de la défausse ou du tour précédent d'un autre joueur | Fenêtre ouverte depuis l'encart « Ordre du tour » | [#313](specs/issue-313-tour-ia-lisible.md) |
| Ctrl+Q | Quitter le jeu (confirmation si le tour a avancé depuis la sauvegarde automatique) | Toujours, lancement compris | [074](specs/074-barre-de-menu.md) |
| Entrée | Quitter sans sauvegarder | Confirmation de Quitter ouverte | [074](specs/074-barre-de-menu.md) |
| Échap | Annuler, rester dans la partie | Confirmation de Quitter ouverte | [074](specs/074-barre-de-menu.md) |
| F11 | Passer en plein écran ou en sortir | Toujours, lancement compris | [074](specs/074-barre-de-menu.md) |
| Ctrl+, | Ouvrir ou fermer la fenêtre des préférences | Toujours, lancement compris | [080](specs/080-preferences.md) |
| Échap | Fermer la fenêtre des préférences (avant toute autre fenêtre) | Fenêtre des préférences ouverte | [080](specs/080-preferences.md) |
| Échap | Fermer la fenêtre « À propos » (avant toute autre fenêtre ; jamais ouverte en même temps que les préférences) | Fenêtre « À propos » ouverte | [#33](specs/issue-33-release.md) |
