---
title: Ligne de commande
description: Compiler l’agent, sauvegarder, rechercher et restaurer depuis un terminal.
---

L’agent est fourni avec un outil en ligne de commande. Pour l’instant, vous devez le compiler vous-même, avec [Rust](https://rustup.rs), sur Mac ou Linux.

> C’est un prototype. N’en faites pas votre seule sauvegarde.

## Compiler

```sh
git clone https://github.com/zacharyk812/fernback
cd fernback
export FERNBACK_RESTIC="$(scripts/fetch-restic.sh)"
cd agent && cargo build --release
alias fernback="$PWD/target/release/fernback"
```

## Sauvegarder

Placez votre mot de passe dans un fichier que vous seul pouvez lire, puis :

```sh
# Sous Linux, les disques se trouvent en général dans /media ou /run/media plutôt que dans /Volumes
fernback init --repo /Volumes/Drive/Fernback --password-file ~/.fernback-password ~/Documents
fernback backup
```

## Chercher et restaurer

```sh
fernback search budget
fernback history ~/Documents/Budget.numbers
fernback restore ~/Documents/Budget.numbers --to ~/Restored
```

## Exécuter en arrière-plan

```sh
fernback agent install     # Mac uniquement : démarre maintenant et à chaque ouverture de session
fernback agent run         # tous les systèmes : tourne jusqu’à ce que vous l’arrêtiez
fernback status            # se termine avec le code 1 si quelque chose demande votre attention
fernback agent uninstall
```

## Tout le reste

| Commande | Ce qu’elle fait |
|---|---|
| `fernback snapshots` | Liste vos sauvegardes |
| `fernback ls <folder>` | Affiche un dossier tel qu’il était |
| `fernback prove` | Restaure quelques fichiers pour les tester |
| `fernback cleanup --dry-run` | Montre quelles anciennes sauvegardes seraient supprimées |
| `fernback rebuild` | Recrée la frise chronologique à partir de la sauvegarde |
