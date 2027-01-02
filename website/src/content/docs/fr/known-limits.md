---
title: Limites connues
description: Les lacunes que nous connaissons aujourd’hui.
---

Fernback est un prototype, et voici les lacunes que nous connaissons.

## Sauvegarde

- Les fichiers en cours d’écriture pendant une sauvegarde peuvent être enregistrés incomplets. Des instantanés du disque entier régleront ce problème
- Un fichier qui reste ouvert, comme une base de données, est vérifié d’après sa taille et sa date. S’il n’a pas changé depuis une semaine et change ensuite, il peut devoir attendre la sauvegarde complète quotidienne
- Les sauvegardes horaires analysent tous les fichiers sous Windows et Linux. Pour l’instant, seul le Mac peut n’enregistrer que les changements
- Les changements d’une ampleur inhabituelle, comme ceux d’un rançongiciel, ne déclenchent pas encore d’alerte

## Restauration

- Sur Mac, les listes de contrôle d’accès, les marqueurs « masqué » et les dates de création ne sont pas restaurés

## Tests

- Fernback a été testé sur un seul Mac avec puce Apple et sur les ordinateurs de test de GitHub, avec des fichiers générés

Vous avez trouvé autre chose ? [Dites-le-nous sur GitHub](https://github.com/zacharyk812/fernback/issues).
