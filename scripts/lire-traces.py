#!/usr/bin/env python3
"""Lit les traces de l'arène et dit comment un siège joue, manche par manche (issue #333).

Usage : scripts/lire-traces.py <dossier de traces> [--siege N]

Complète le rapport de `arena` (combats, sites, cités, décisions lentes) par ce qui demande la suite
des décisions : Gloire gagnée et état du héros par manche, et à quoi servent ses tours. Les traces
viennent de `arena … --traces <dossier>` ; le siège se compte de 1, comme dans `arena`.
"""

import argparse
import collections
import json
import pathlib
import statistics

# Premier genre qui correspond, dans cet ordre.
GENRES = [
    ("combat sans Gloire", {"Challenge", "EnterAdventureSite", "StartCombat", "AttackPlayer"}),
    ("déplacement ou exploration", {"MoveHero", "FollowRoute", "Explore"}),
    (
        "interaction",
        {
            "Interact", "RecruitUnit", "BuyHealing", "BuyAdvancedAction",
            "BuyAdvancedActionFromDeck", "BuySpell", "BuyArtifact",
            "PlunderVillage", "BurnMonastery", "LearnAdvancedAction", "PayAltarTribute",
        },
    ),
]


def nom(action):
    return action if isinstance(action, str) else next(iter(action))


def lire(fichier, siege):
    """Les tours du siège, {(manche, tour): …}, et sa Gloire finale."""
    tours = {}
    finale = 0
    with open(fichier, encoding="utf-8") as lignes:
        for ligne in lignes:
            ligne = json.loads(ligne)
            if ligne["type"] == "result":
                finale = ligne["seats"][siege]["fame"]
                continue
            vue = ligne["view"]
            # Ses décisions pendant le tour d'un autre ne sont pas de son tour.
            if ligne["player"] != siege or vue["current_player"] != siege:
                continue
            tour = tours.setdefault(
                (vue["round"], vue["turn"]), {"debut": vue, "actions": set()}
            )
            tour["actions"].add(nom(ligne["legal_actions"][ligne["chosen"]]))
            tour["fin"] = vue
    return tours, finale


def genre(tour, gain):
    if gain > 0:
        return "Gloire gagnée"
    for titre, actions in GENRES:
        if tour["actions"] & actions:
            return titre
    return "autre, sur place"


def etat(vue):
    """Ce que montre le tableau par manche, lu dans la dernière vue de la manche."""
    cartes = vue["hand"] + vue["deck_cards"] + vue["discard"]
    cartes += [posee["card"] for posee in vue["play_area"]]
    blessures = sum(carte["card"] == "Wound" for carte in cartes)
    tuiles = vue["tile_deck"]
    return {
        "niveau": vue["level"],
        "unités": len(vue["units"]),
        "cartes": len(cartes) - blessures,
        "Blessures": blessures,
        "tuiles": tuiles["countryside"] + tuiles["core"],
    }


def main():
    arguments = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    arguments.add_argument("dossier", type=pathlib.Path)
    arguments.add_argument("--siege", type=int, default=1, help="siège lu, compté de 1")
    options = arguments.parse_args()
    fichiers = sorted(options.dossier.glob("*.jsonl"))
    if not fichiers:
        arguments.error(f"aucune trace dans {options.dossier}")

    manches = collections.defaultdict(lambda: collections.defaultdict(list))
    genres = collections.Counter()
    for fichier in fichiers:
        tours, finale = lire(fichier, options.siege - 1)
        cles = sorted(tours)
        par_manche = collections.defaultdict(list)
        for cle, suivante in zip(cles, cles[1:] + [None]):
            # La Gloire du tour se lit au début du suivant : le combat la donne avant la fin du tour.
            apres = tours[suivante]["debut"]["fame"] if suivante else finale
            gain = apres - tours[cle]["debut"]["fame"]
            genres[genre(tours[cle], gain)] += 1
            par_manche[cle[0]].append((gain, tours[cle]["fin"]))
        for manche, joues in par_manche.items():
            mesures = {"Gloire": sum(gain for gain, _ in joues), "tours": len(joues)}
            for titre, valeur in (mesures | etat(joues[-1][1])).items():
                manches[manche][titre].append(valeur)

    print(f"{len(fichiers)} parties, siège {options.siege} ; moyennes par manche")
    titres = list(next(iter(manches.values()), {}))
    print("manche  " + "  ".join(f"{titre:>9}" for titre in titres))
    for manche in sorted(manches):
        valeurs = (statistics.mean(manches[manche][titre]) for titre in titres)
        print(f"{manche:>6}  " + "  ".join(f"{valeur:>9.1f}" for valeur in valeurs))
    total = sum(genres.values())
    print(f"\n{total} tours, {total / len(fichiers):.1f} par partie")
    for titre, nombre in genres.most_common():
        print(f"  {titre} : {nombre} ({100 * nombre / total:.0f} %)")


if __name__ == "__main__":
    main()
