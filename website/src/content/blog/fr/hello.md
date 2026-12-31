---
title: Pourquoi nous créons Fernback
description: Votre ordinateur a déjà une app de sauvegarde. Voici ce qui manque selon nous, et où en est le projet.
date: 2026-12-30
---

Mac et Windows proposent tous deux un moyen de sauvegarder. Alors pourquoi en créer un autre ?

Parce qu’une sauvegarde n’a qu’un seul rôle, et qu’on découvre facilement trop tard qu’elle ne l’a pas rempli. Nous voulons une app qui sauvegarde souvent vos fichiers, vous permet de revenir à n’importe quelle version et prouve, avant que vous en ayez besoin, qu’ils peuvent être restaurés.

## Ce que nous voulons qu’elle fasse

**Sauvegarder souvent, sans gêner.** Fernback sauvegarde toutes les heures sur un disque qui vous appartient. Débranchez le disque quand il le faut : Fernback rattrape son retard quand le disque est de retour.

**Rendre les anciennes versions faciles à trouver.** Vous vous déplacez sur une frise chronologique et voyez vos dossiers tels qu’ils étaient. Les fichiers que vous avez supprimés sont toujours là, et la recherche les trouve.

**Se tester elle-même.** Chaque jour, Fernback restaure jusqu’à 50 fichiers au hasard et les compare aux originaux. Si l’un d’eux échoue, il vous prévient et cesse de supprimer les anciennes sauvegardes jusqu’à ce que le test réussisse. La page [Comment ça marche](/docs/how-it-works/) l’explique plus en détail.

**Être chez elle.** L’app Mac est faite pour le Mac, et l’app Windows est faite pour Windows. Elles partagent la partie qui effectue les sauvegardes, pas leur apparence.

**Ne jamais vous enfermer.** Tout le code est open source. Votre sauvegarde utilise un format ouvert : vous pouvez donc [la lire sans Fernback](/docs/without-fernback/).

## Où en est le projet

Aucune version n’est encore sortie. L’agent, c’est-à-dire la partie qui effectue les sauvegardes, fonctionne sur Mac et réussit ses tests sous Windows et Linux. Les apps Mac et Windows sont en cours de développement.

C’est un prototype : n’en faites pas votre seule sauvegarde. Nous tenons une liste des [limites connues](/docs/known-limits/), et nous préférons que vous les appreniez de nous.

## Et ensuite

La première version est destinée aux disques externes. Les disques réseau, le stockage cloud et une app Linux viendront plus tard.

Vous pouvez [suivre le projet sur GitHub](https://github.com/zacharyk812/fernback). S’il manque quelque chose, ou si vous avez perdu des fichiers d’une façon que nous devrions connaître, dites-le-nous là-bas.
