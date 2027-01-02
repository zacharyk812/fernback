---
title: Questions
description: Comptes, mots de passe, disques réseau, Linux, et ce qui distingue Fernback de ce que vous avez déjà.
---

## Puis-je l’utiliser dès aujourd’hui ?

Pas pour des sauvegardes dont vous dépendez. L’agent en arrière-plan et la [ligne de commande](/docs/command-line/) fonctionnent sur Mac, et les apps sont en cours de développement.

## Quelle différence avec ce que propose mon ordinateur ?

<div class="only-mac">

Fernback fonctionne aussi sous Windows, teste ses propres sauvegardes chaque jour et utilise un format ouvert que d’autres outils peuvent lire. Time Machine est intégré à macOS et utilisé depuis de nombreuses années. Tant que Fernback n’a pas de version stable, laissez Time Machine activé.

</div>
<div class="only-windows">

Sauvegarde Windows enregistre vos dossiers et vos paramètres sur OneDrive. Fernback les enregistre sur un disque qui vous appartient, sans compte, et conserve d’anciennes versions que vous pouvez parcourir. Il teste aussi ses propres sauvegardes chaque jour et utilise un format ouvert que d’autres outils peuvent lire. Tant que Fernback n’a pas de version stable, continuez à utiliser ce que vous avez.

</div>
<div class="only-linux">

Sous Linux, beaucoup d’outils de sauvegarde font bien une seule chose. Fernback utilise l’un d’eux, restic, et y ajoute la planification, une frise chronologique où faire des recherches et un test de restauration chaque jour. Si restic est déjà configuré comme vous l’aimez, vous n’avez peut-être pas besoin de Fernback.

</div>

## Me faut-il un compte ?

Non. Il n’y a ni compte, ni abonnement, ni service cloud.

## Puis-je sauvegarder sur un disque réseau ou dans le cloud ?

Pas encore. La première version est destinée aux disques externes. Les disques réseau et le stockage cloud sont prévus.

## J’ai oublié mon mot de passe

Dans ce cas, personne ne peut ouvrir la sauvegarde. Si les fichiers d’origine sont toujours sur votre ordinateur, commencez une nouvelle sauvegarde avec un nouveau mot de passe.

## Fernback sauvegarde-t-il les apps et tout le système ?

Il sauvegarde des fichiers. Il ne peut pas restaurer un ordinateur entier : vous devrez donc d’abord réinstaller votre système, puis récupérer vos fichiers.

## Existe-t-il une app Linux ?

Il n’y a pas encore d’app de bureau. Elle est prévue après les apps Mac et Windows. L’agent réussit déjà ses tests sous Linux, et la [ligne de commande](/docs/command-line/) y fonctionne.
