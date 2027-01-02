---
title: Comment ça marche
description: Ce que Fernback fait chaque heure et chaque jour, et ce que contient une sauvegarde.
---

Un petit programme, appelé l’agent, tourne en arrière-plan. L’app ne fait que vous montrer ce que fait l’agent : les sauvegardes continuent donc quand l’app est fermée.

## Chaque heure

L’agent enregistre ce qui a changé depuis la dernière sauvegarde. <span class="only-mac">Sur batterie, il attend trois heures au lieu d’une, et en dessous de 20 %, il s’arrête jusqu’à ce que vous branchiez votre Mac. </span>Si votre ordinateur était en veille, il rattrape son retard au réveil.

<div class="only-mac">

Les sauvegardes horaires s’appuient sur macOS pour savoir quels fichiers ont changé. Une fois par jour, l’agent analyse tout, pour repérer ce qui aurait été manqué.

</div>
<div class="only-windows">

Sous Windows, l’agent examine chaque fichier à chaque fois pour voir ce qui a changé. Il est prévu de demander directement à Windows ce qui a changé, ce qui est plus rapide.

</div>
<div class="only-linux">

Sous Linux, l’agent examine chaque fichier à chaque fois pour voir ce qui a changé.

</div>

## Chaque jour

L’agent restaure jusqu’à 50 fichiers au hasard et les compare aux originaux. Un disque défaillant est ainsi repéré avant que vous en ayez besoin.

- Si un fichier échoue, l’agent vous prévient et teste de nouveau ce fichier à chaque fois, jusqu’à ce qu’il réussisse
- D’ici là, il ne supprime aucune ancienne sauvegarde

## Ce que contient une sauvegarde

Fernback utilise [restic](https://restic.net), un moteur de sauvegarde open source bien connu. Il chiffre tout et ne stocke qu’une seule fois les données identiques : dix versions d’un fichier ne prennent donc pas dix fois plus de place.

## Quand quelque chose ne va pas

Fernback vous prévient quand :

- aucune sauvegarde n’a eu lieu depuis trois jours
- trois sauvegardes de suite ont échoué
- un fichier a échoué à son test de restauration
- certains fichiers ou dossiers ne peuvent pas être lus
