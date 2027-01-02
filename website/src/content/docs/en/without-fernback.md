---
title: Restore without Fernback
description: Open your backup with restic, on any computer.
---

Your backup is an ordinary [restic](https://restic.net) repository. You need restic, the drive, and your password. This works on Mac, Windows, and Linux.

## List your backups

```sh
restic -r /Volumes/Drive/Fernback snapshots
```

Each line is a backup. A full one is tagged only `fernback`. The smaller ones in between also have a tag that starts with `fernback-base`.

## Get everything back

Restore the newest full backup first:

```sh
restic -r /Volumes/Drive/Fernback restore <id> --target ~/Restored
```

Then restore each smaller backup that came after it, oldest first, into the same folder. Files that you deleted since the last full backup will be there too.

## Get one file

```sh
restic -r /Volumes/Drive/Fernback find "Budget.numbers"
restic -r /Volumes/Drive/Fernback restore <id> --include "Budget.numbers" --target ~/Restored
```
