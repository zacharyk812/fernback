---
title: Command line
description: Build the agent, back up, search, and restore from a terminal.
---

The agent comes with a command line tool. For now, you build it yourself, with [Rust](https://rustup.rs) on a Mac or Linux.

> This is a prototype. Don't use it as your only backup.

## Build it

```sh
git clone https://github.com/zacharyk812/fernback
cd fernback
export FERNBACK_RESTIC="$(scripts/fetch-restic.sh)"
cd agent && cargo build --release
alias fernback="$PWD/target/release/fernback"
```

## Back up

Put your password in a file that only you can read, then:

```sh
# On Linux, drives are usually in /media or /run/media instead of /Volumes
fernback init --repo /Volumes/Drive/Fernback --password-file ~/.fernback-password ~/Documents
fernback backup
```

## Look and restore

```sh
fernback search budget
fernback history ~/Documents/Budget.numbers
fernback restore ~/Documents/Budget.numbers --to ~/Restored
```

## Run in the background

```sh
fernback agent install     # Mac only: starts now and at every login
fernback agent run         # any system: runs until you stop it
fernback status            # exits with 1 if something needs attention
fernback agent uninstall
```

## Everything else

| Command | What it does |
|---|---|
| `fernback snapshots` | Lists your backups |
| `fernback ls <folder>` | Shows a folder as it was |
| `fernback prove` | Restores some files to test them |
| `fernback cleanup --dry-run` | Shows which old backups would go |
| `fernback rebuild` | Makes the timeline again from the backup |
