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
cargo run --release --example timeline_bench    # 500,000 files, 300 snapshots
```

## How it fits together

| File | Job |
|---|---|
| `engine.rs` | The `Engine` trait, and restic behind it |
| `catalog.rs` | The timeline and search, in SQLite |
| `changes.rs` | Asks macOS whether anything changed |
| `app.rs` | Backup, restore, proof, and keeping the timeline in step |

## Not done yet

- No scheduling, cleanup of old backups, or background service
- No filesystem snapshots, so files being written during a backup may be inconsistent
- Mac ACLs, hidden flags, and creation dates are not restored
- Change detection is Mac only. Other systems always scan
- Tested only on an Apple silicon Mac with internal storage
