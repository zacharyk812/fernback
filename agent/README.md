# Fernback agent

The Rust backup agent and its command line tool. **This is a prototype. Don't use it as your only backup.**

## Try it

```sh
export FERNBACK_RESTIC="$(scripts/fetch-restic.sh)"   # Mac and Linux; on Windows, install restic 0.20.0
export FERNBACK_HOME=/tmp/fernback-test FERNBACK_PASSWORD=test
cd agent && cargo build --release && cd ..
alias fernback="$PWD/agent/target/release/fernback"

fernback init --repo /tmp/fernback-repo ~/some-test-folder
fernback backup
fernback history ~/some-test-folder/notes.txt
fernback search notes
fernback restore ~/some-test-folder/notes.txt --to /tmp/restored
fernback prove
```

## Back up in the background

This needs a password file: `fernback init --password-file <file> ...`

```sh
fernback agent install     # Mac: starts now and at every login
fernback agent run         # any system: runs here until stopped
fernback status            # exits with 1 if something needs attention
fernback agent uninstall
```

- Backs up every hour, or every 3 hours on battery. Below 20% battery, it waits
- Catches up after sleep. If the backup drive is unplugged, it waits, and starts within 30 seconds of the drive coming back
- After a failure, it tries again in 5 minutes, then 15, then every hour
- Once a day, it restores up to 50 random files to test them. A file that fails is tested again each time until it passes
- Reports a problem after 3 days without a backup, 3 failures in a row, a failed restore test, or 3 days without a finished one
- If the backup drive fills up, it cleans up old backups to make room, then tries again

## Move to a new computer

`fernback init --existing --repo <folder> ...` carries on with a backup that's already there, with all its old versions. The old computer's last backups are kept, even though the new ones don't include them. Stop using it on the old computer first, since each backup folder is for one computer only.

## Cleaning up old backups

The agent does this daily, or run `fernback cleanup` (`--dry-run` only shows what would go). It keeps, for each folder you chose:

- everything from the newest 2 days that have backups
- the last full backup of each day, for 30 days that have backups
- the last full backup of each week, forever

Each folder is counted by itself. So one that isn't in newer backups, because its drive is unplugged, you stopped backing it up, or it was on your old computer, keeps its last backups for good.

It also keeps the last copy of any file that can no longer be read. The agent deletes nothing unless a restore test passed in the last day. Freeing the space happens once a week, or right away with `fernback cleanup`. Days and weeks are in UTC.

## Test it

```sh
cd agent && cargo test                          # needs FERNBACK_RESTIC, or restic on PATH
FERNBACK_SEEDS=100..140 cargo test -- --ignored   # more random changes, Mac only
cargo run --release --example timeline_bench    # 500,000 files, 300 snapshots
```

## How it fits together

| File | Job |
|---|---|
| `engine.rs` | The `Engine` trait, and restic behind it |
| `catalog.rs` | The timeline and search, in SQLite |
| `changes.rs` | Asks macOS what changed |
| `plan.rs` | Turns those changes into what a small backup must hold |
| `cleanup.rs` | Chooses which old backups to delete |
| `service.rs` | The background agent: when to work, and how it went |
| `api.rs` | Answers the apps, as described in [docs/api.md](../docs/api.md) |
| `setup.rs` | Creates a backup and changes its settings |
| `launchd.rs` | Starts the agent at login on Mac |
| `app.rs` | Backup, restore, proof, and keeping the timeline in step |

## Full and small backups

A full backup scans everything, once a day. In between, a small backup saves only what macOS says has changed. Each small one is a normal restic snapshot, tagged with its number and the snapshot it builds on, and holds a `fernback-changes-*.json` file listing its files, folders, and removals. The timeline merges them, so you always see whole folders.

If anything is uncertain, Fernback falls back to a full backup. **To restore without Fernback, use the newest full snapshot** (without a `fernback-base` tag), then restore the later small ones over it.

## Known limits

- A file that stays open, such as a database, is checked by size and date if it was modified in the last 7 days. An older one may wait for the daily full backup
- An edit made through one hard link shows up under the file's other names at the next full backup
- Changes made to an external drive by another computer may wait for the next full backup
- If a deleted or damaged file fails its restore test and never passes, cleanup stays off. There's no way to dismiss that yet
- A folder you no longer back up keeps using space, since there's no way to delete its backups yet
- A file that can't be read is missing from that snapshot, though it's reported and older versions stay available
- An empty folder restored from a small backup gets default permissions

- While a source folder is missing, such as one on an unplugged drive, the rest is still backed up. The missing one is reported, isn't in new full backups, and its last backups are kept. A folder counts as missing too if it's suddenly a different, empty one, as when a drive is unmounted
- Each backup folder is for one computer only
- `fernback status` shows only the agent's work, not backups you start yourself

- A password set in an app is kept in a file that only you can read. It isn't in the Mac's keychain yet

## Not done yet

- Apps can't connect to the agent on Windows
- No notifications. Problems only show in `fernback status`
- Cleanup runs early only once the drive is full, and even then deletes only what the rules above allow
- Unusually large changes, such as ransomware, don't pause cleanup yet
- Starting at login is Mac only
- No filesystem snapshots, so files being written during a backup may be inconsistent
- Mac ACLs, hidden flags, and creation dates are not restored
- Small backups are Mac only. Other systems always do full ones
- Tested only on an Apple silicon Mac with internal storage
