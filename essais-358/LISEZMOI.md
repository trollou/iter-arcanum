Essais de faisabilité de la spec #358 (branche jamais fusionnée). Depuis la racine :

    cargo build --release -p arcanum-players --examples
    E=target/release/examples P=essais-358
    $E/essai_cites solo normal 9500 40                          # état à la fin de chaque manche, tours sans gain, cités
    $E/essai_cites solo hard+$P/n.ron@1,$P/y.ron@3 9500 32       # poids n, puis y dès la manche 3, sous la recherche de Difficile
    KEEP=1 $E/essai_cites solo normal 9500 40                    # combats à venir estimés avec les cartes gardées en main
    $E/essai_siege normal $P/y.ron 5 5 9000 40                   # cité de niveau 5 posée à côté du héros, manche 5
    $E/essai_duel hard+$P/n.ron@1,$P/y.ron@2 normal 9000 40      # Conquête éclair, places alternées
    $E/essai_camp $P/f.ron 9005                                  # ce que vaut chaque suite au pied d'une cité

`n` : Normal et l'assaut de nuit ; `y` : buts de siège ; `nj`, `yj` : sans l'assaut de nuit. `poids.py <sortie> clé=valeur…` dérive un
fichier de `normal.ron`.
