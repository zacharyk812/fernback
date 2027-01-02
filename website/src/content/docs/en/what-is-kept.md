---
title: What is kept, and for how long
description: Which backups stay, for how long, and what is never deleted.
---

| Age | What stays |
|---|---|
| The newest two days | Every backup |
| 30 days | The last full backup of each day |
| Older | The last full backup of each week, for good |

Each folder is counted by itself, and only days that have backups count. If your computer is off for a month, that month doesn't use up your 30 days.

## What is never deleted

- The newest full backup, and everything after it
- The last copy of a file that Fernback can no longer read
- The last backups of a folder that's no longer included, because its drive is unplugged, you stopped backing it up, or it was on your old computer
- Anything, unless a restore test passed in the last day

## When space is freed

Old backups are removed once a day. The space they used is freed once a week, because that takes longer. If the drive fills up, both happen sooner.
