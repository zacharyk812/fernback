# Known limits

Fernback is a prototype, and these are the gaps we know about.

## Backing up

- Files that are being written during a backup may be saved half-finished. Snapshots of the whole disk will fix this
- A file that stays open, such as a database, is checked by its size and date. If it hasn't changed in a week and then does, it may wait for the daily full backup
- Hourly backups scan every file on Windows and Linux. Only the Mac can save just the changes so far
- Unusually large changes, such as ransomware, don't raise an alarm yet

## Restoring

- On Mac, access control lists, hidden flags, and creation dates don't come back
- An existing backup can't be added to a new computer yet. Until then, [use restic](/docs/without-fernback/)

## Testing

- It has been tested on one Apple silicon Mac and on GitHub's test computers, with generated files

Found something else? [Tell us on GitHub](https://github.com/zacharyk812/fernback/issues).
