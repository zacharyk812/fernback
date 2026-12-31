---
title: Ce qui est ignoré
description: Les fichiers que Fernback laisse de côté, et comment modifier la liste.
---

Certaines choses ne valent pas la peine d’être conservées, car votre ordinateur peut les recréer :

- `.DS_Store`, `.Trash`, `.Spotlight-V100`, `.fseventsd`
- `Library/Caches`
- `node_modules`

Vous pouvez modifier cette liste dans les réglages.

## Comment les noms sont comparés

Un nom exclut tous les fichiers et dossiers qui s’appellent exactement ainsi, où qu’ils soient, avec tout leur contenu. Reliez des noms avec `/` pour être plus précis : `Library/Caches` n’exclut `Caches` qu’à l’intérieur d’un dossier `Library`.

Les motifs tels que `*.tmp` ne sont pas encore pris en charge.
