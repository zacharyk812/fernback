---
title: Restaurer sans Fernback
description: Ouvrir votre sauvegarde avec restic, sur n’importe quel ordinateur.
---

Votre sauvegarde est un dépôt [restic](https://restic.net) ordinaire. Il vous faut restic, le disque et votre mot de passe. Cela fonctionne sur Mac, Windows et Linux.

## Lister vos sauvegardes

```sh
restic -r /Volumes/Drive/Fernback snapshots
```

Chaque ligne est une sauvegarde. Une sauvegarde complète porte uniquement l’étiquette `fernback`. Les plus petites, entre deux complètes, ont aussi une étiquette qui commence par `fernback-base`.

## Tout récupérer

Restaurez d’abord la sauvegarde complète la plus récente :

```sh
restic -r /Volumes/Drive/Fernback restore <id> --target ~/Restored
```

Restaurez ensuite chaque sauvegarde plus petite qui l’a suivie, de la plus ancienne à la plus récente, dans le même dossier. Les fichiers que vous avez supprimés depuis la dernière sauvegarde complète s’y trouveront aussi.

## Récupérer un seul fichier

```sh
restic -r /Volumes/Drive/Fernback find "Budget.numbers"
restic -r /Volumes/Drive/Fernback restore <id> --include "Budget.numbers" --target ~/Restored
```
