# How apps talk to the agent

The apps never touch the backup themselves. They ask the agent, which runs in the background.

## Connection

- **Mac and Linux:** Unix socket `agent.sock` in Fernback's folder (`~/Library/Application Support/Fernback` on Mac, or `FERNBACK_HOME`). Only the user can open it.
- **Windows:** named pipe `\\.\pipe\fernback-<user SID>`. Only the user can open it. `FERNBACK_PIPE` replaces the name after `\\.\pipe\`, for testing.
- [JSON-RPC 2.0](https://www.jsonrpc.org/specification), one JSON object per line, UTF-8. No batches.
- Requests on one connection are answered in order. Open a second connection for something slow, such as a restore.

Ignore fields you don't know. Times are whole seconds since 1970. Sizes are bytes. Missing values are `null`.

## Methods

| Method | Params | Result |
|---|---|---|
| `status` | none | `Status` |
| `subscribe` | none | `Status`, then a `status` notification with a `Status` each time it changes |
| `setup` | `{repo, sources, password, useExisting}` | `Status`. Creates the backup in the folder `repo` and starts backing up. With `useExisting: true`, carries on with the backup already there, such as on a new computer |
| `settings` | `{sources, excludes}` | `Status`. Replaces both lists. `excludes` are whole names, or names joined by `/`, not patterns |
| `backup` | none | `{}` at once. Follow progress through `status` |
| `test` | none | `{}` at once. Runs a restore test |
| `snapshots` | none | `[Snapshot]`, oldest first |
| `list` | `{path, snapshot}` | `[Entry]` in a folder. `snapshot: null` means the latest |
| `history` | `{path}` | `[Entry]`, one per version, newest first |
| `search` | `{text, limit}` | `[Entry]`, the newest version of each match, including deleted files |
| `recent` | `{path, limit}` | `[Entry]`, the files below a folder that changed last, newest first. Leaves out hidden files and what programs keep for themselves |
| `size` | `{path}` | `{files, bytes}` below a folder in the latest backup |
| `restore` | `{path, snapshot, target}` | `{path}` it was restored to. Never overwrites: picks a free name in the folder `target` |

Reading and restoring work during a backup. While the timeline is still being put together, such as right after `useExisting`, they answer `-32001`. If an app stops reading for 10 seconds, the agent closes the connection: connect and subscribe again. To preview a file, restore it into a temporary folder.

## Types

```jsonc
// Status
{
  "apiVersion": 1,
  "isSetUp": true,             // if false, only `apiVersion` and `phase` mean anything
  "phase": "idle",             // idle, backing_up, proving, cleaning_up,
                               // waiting_for_drive, waiting_for_power, waiting_to_retry
  "progress": {                // only during a full backup, such as the first one; else null
    "files": 1200,             // looked at so far, changed or not
    "bytes": 48000000,
    "totalFiles": 90000,       // null while still counting: show a bar without an amount
    "totalBytes": 61000000000,
    "secondsLeft": 1900        // a rough guess, null if there is none
  },
  "repo": "/Volumes/Backup/Fernback",
  "isConnected": true,         // the backup drive is there
  "driveFree": 812000000000,   // null if not connected
  "driveTotal": 2000000000000,
  "sources": ["/Users/ana"],
  "excludes": ["node_modules"],
  "lastBackup": 1798660000,    // start of the last good backup, null if none
  "nextBackup": 1798663600,    // null if it's due now or waiting for something
  "lastAttempt": 1798660000,
  "failures": 0,               // in a row
  "error": null,               // why the last attempt failed
  "lastProof": 1798660000,     // last restore test
  "provenFiles": 50,
  "proofFailures": [{"path": "/Users/ana/x", "error": "was not restored"}],
  "unreadable": ["/Users/ana/y: can't be read"],
  "warnings": [],
  "lastCleanup": 1798660000,
  "problems": [{"code": "no_recent_backup", "message": "No backup for 3 days"}]  // worth interrupting the user for
}

// Snapshot
{"id": "7fe60d0f…", "time": 1798660000, "isFull": true}

// Entry
{
  "path": "/Users/ana/Budget.numbers",
  "name": "Budget.numbers",
  "kind": "file",              // file, folder, link, other
  "size": 49152,
  "modified": 1798650000,
  "first": {"id": "…", "time": 1798650400},  // first and last snapshots showing this version
  "last": {"id": "…", "time": 1798660000},
  "snapshot": "…",             // pass this to `restore` to get this version
  "isCurrent": true            // still in the latest backup
}
```

Paths in the timeline always use `/`. On Windows, `C:\Users\ana` is `/C/Users/ana`. Params `repo`, `sources`, and `target` are ordinary system paths.

## Errors

`message` is written for the user. Codes: `-32000` failed, `-32001` busy (try again soon), `-32002` not set up, `-32003` the folder chosen in `setup` already has a backup (ask whether to use it, and warn that only one computer can), plus the standard JSON-RPC ones.

## What apps must do

- Choose what to advise by a problem's `code`, never by its `message`, which may change. Codes: `no_recent_backup`, `backups_failing`, `restore_test_failed`, `restore_test_overdue`, `unreadable`, `clock_wrong`. Show the message alone for a code you don't know.
- Say "protected" only if `lastBackup` is less than a day old and `problems` is empty.
- Show a notification when a new problem appears, not each time the status changes.
- Never ask for the password after setup, and never store or log it.
- If the agent isn't running, say so. Never show old status as if it were current.
