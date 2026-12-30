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
| `app.rs` | Backup, restore, proof, and keeping the timeline in step |

## Full and small backups

A full backup scans everything, once a day. In between, a small backup saves only what macOS says has changed. Each small one is a normal restic snapshot, tagged with the snapshot it builds on, and holds a `fernback-changes-*.json` file listing its files, folders, and removals. The timeline merges them, so you always see whole folders.

If anything is uncertain, Fernback falls back to a full backup. **To restore without Fernback, use the newest full snapshot** (tagged only `fernback`), then restore the later small ones over it.

## Known limits

- A file that stays open, such as a database, is checked by size and date if it was modified in the last 7 days. An older one may wait for the daily full backup
- An edit made through one hard link shows up under the file's other names at the next full backup
- Changes made to an external drive by another computer may wait for the next full backup
- A file that can't be read is missing from that snapshot, though it's reported and older versions stay available
- An empty folder restored from a small backup gets default permissions

## Not done yet

- No scheduling, cleanup of old backups, or background service
- No filesystem snapshots, so files being written during a backup may be inconsistent
- Mac ACLs, hidden flags, and creation dates are not restored
- Small backups are Mac only. Other systems always do full ones
- Tested only on an Apple silicon Mac with internal storage
