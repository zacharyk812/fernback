---
title: Pourquoi Fernback n’a pas son propre moteur de sauvegarde
description: Nous avons comparé l’écriture de notre propre moteur avec restic et rustic. Un petit test a tranché.
date: 2026-12-30
---

La partie d’une app de sauvegarde qui écrit sur votre disque s’appelle le moteur. Il découpe les fichiers en morceaux, les chiffre et les réassemble des années plus tard. Nous avions trois choix : écrire le nôtre, ou utiliser [restic](https://restic.net) ou [rustic](https://rustic.cli.rs).

## Pourquoi ne pas écrire le nôtre ?

Ce serait amusant, et ce serait une erreur. Un moteur doit être irréprochable face au chiffrement, aux disques endommagés et aux coupures de courant, et ses bugs peuvent n’apparaître que le jour où quelqu’un a besoin de récupérer un fichier. Depuis des années, des gens comptent sur restic. Un nouveau moteur n’a pas ce passé.

Il y a une seconde raison. Le format de restic est documenté, et d’autres outils peuvent le lire. Si Fernback disparaît un jour, [votre sauvegarde s’ouvrira toujours](/docs/without-fernback/).

## restic ou rustic ?

Rustic est un outil plus récent qui utilise le même format. Il est écrit en Rust, comme notre agent, et il était plus rapide quand nous l’avons essayé. Nous étions prêts à choisir le projet le plus jeune s’il faisait mieux.

Puis nous avons sauvegardé un fichier doté d’un « resource fork », des données supplémentaires que portent certains fichiers Mac. Avec rustic 0.12.1 sous macOS, un resource fork de plus de 4 Ko revenait tronqué à 4 Ko. Restic l’a conservé en entier.

La vitesse, c’est bien, mais une sauvegarde qui modifie vos fichiers n’en est pas une. Nous avons choisi restic.

## Ce que nous ajoutons

Restic est un outil en ligne de commande, et un bon. Fernback ajoute ce qu’il y a autour :

- une planification qui s’accommode de la veille et des disques débranchés
- une frise chronologique que vous pouvez parcourir et où la recherche est rapide, même avec 500 000 fichiers
- un test de restauration chaque jour
- un nettoyage prudent, qui ne supprime rien si aucun test récent n’a réussi
- des apps pour les personnes qui n’utilisent pas de terminal

## Rien n’est définitif

L’agent communique avec son moteur par une petite interface : le moteur peut donc être remplacé. Rustic s’améliore, et nous le testerons de nouveau. La question sera la même que la dernière fois : les fichiers reviennent-ils exactement tels qu’ils étaient ?
