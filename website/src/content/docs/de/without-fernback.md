---
title: Wiederherstellen ohne Fernback
description: Dein Backup mit restic öffnen, auf jedem Computer.
---

Dein Backup ist ein gewöhnliches [restic](https://restic.net)-Repository. Du brauchst restic, das Laufwerk und dein Passwort. Das funktioniert auf Mac, Windows und Linux.

## Deine Backups auflisten

```sh
restic -r /Volumes/Drive/Fernback snapshots
```

Jede Zeile ist ein Backup. Ein vollständiges hat nur das Tag `fernback`. Die kleineren dazwischen haben zusätzlich ein Tag, das mit `fernback-base` beginnt.

## Alles zurückholen

Stell zuerst das neueste vollständige Backup wieder her:

```sh
restic -r /Volumes/Drive/Fernback restore <id> --target ~/Restored
```

Stell dann jedes kleinere Backup, das danach kam, im selben Ordner wieder her, das älteste zuerst. Dateien, die du seit dem letzten vollständigen Backup gelöscht hast, sind dann auch dabei.

## Eine Datei zurückholen

```sh
restic -r /Volumes/Drive/Fernback find "Budget.numbers"
restic -r /Volumes/Drive/Fernback restore <id> --include "Budget.numbers" --target ~/Restored
```
