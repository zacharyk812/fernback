# What is kept, and for how long

| Age | What stays |
|---|---|
| The newest two days | Every backup |
| 30 days | The last full backup of each day |
| Older | The last full backup of each week, for good |

Only days that have backups count. If your computer is off for a month, that month doesn't use up your 30 days.

## What is never deleted

- The newest full backup, and everything after it
- The last copy of a file that Fernback can no longer read
- Anything, while a restore test is failing

## When space is freed

Old backups are removed once a day. The space they used is freed once a week, because that takes longer.
