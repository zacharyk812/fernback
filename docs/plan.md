# Fernback plan

## Stack

| Part | Choice |
|---|---|
| Background agent and CLI | Rust, shared by every OS |
| Backup engine | Bundled restic 0.20.0+, behind an interface |
| Timeline and search | SQLite, rebuildable from the backups |
| Mac app | SwiftUI, Sparkle updates |
| Windows app | WinUI 3 + C#, signed MSI, WinSparkle updates |
| Linux app | GTK 4, after v1 |
| App-to-agent link | JSON-RPC over a Unix socket or named pipe |

## Build order

1. Prototype (Mac, command line): back up, build the timeline, restore an old version
2. Reliable agent: snapshots, scheduling, unplugged drives, restore tests, job queue, plus an early Windows VSS and service test
3. Mac app
4. Windows service, VSS, and app
5. Public beta, then v1 (external drives only)
6. After v1: NAS and cloud, Linux app, then Intune packages and a business console

## Prototype results

Measured on an M1 Pro with internal storage and generated files.

| Question | Answer |
|---|---|
| Is the timeline fast with 500,000 files and 300 snapshots? | Yes. Searches took under 90 ms, folders and file history under 1 ms, using 171 MB |
| Can file-change events avoid a full scan? | Yes. With 200,000 files, saving 735 edits across 147 folders took 5.5 s, against 18 s for a full backup |
| Can a snapshot mounted at a fixed path keep repeat backups fast? | Not tested yet |

## Design decisions

- **restic, not rustic, for now.** In local tests on macOS, rustic 0.12.1 was faster but cut resource forks over 4 KB down to 4 KB during backup. Re-test before revisiting.
- **Never overlap backup and cleanup.** restic refuses one of them when they collide.
- **Save extra Mac metadata inside the backup.** ACLs, hidden flags, and creation dates did not survive a restic restore in testing.
- **Store each file version once in the catalog,** with the date range it existed.
- **Read settings in this order:** IT policy, user settings, defaults.

- **Treat a cut-off change list as an error.** `restic diff --quiet` prints no changes and still reports success.
- **Expand folders that replace files ourselves.** `restic diff` reports the swap, but not the files inside.

- **Scan everything daily, and only save changes in between.** Real home folders rarely have an hour with no changes, so skipping quiet hours isn't enough.
- **Clean up in chains.** A small backup needs every snapshot back to its full one. Cleanup must remove the newest small ones first, or a whole chain at once.
- **Cleanup must keep the last copy of a file that has become unreadable,** since newer snapshots don't have it.
- **Count days that have backups, not age.** Otherwise a wrong clock, or months with the computer off, could make every backup look old enough to delete.
- **Delete only after a recent restore test passed.** Old backups may be the only good ones. A test that couldn't run doesn't count.
- **Clean up each folder by itself.** Otherwise a folder that left the backup, because of an unplugged drive or a new computer, looks deleted and loses its newest work.
- **Number the snapshots.** A clock that was wrong once would otherwise put them in the wrong order for good.

## Rules

- Never show "protected" unless a recent backup succeeded.
- Never delete the last good backup.
- Never charge for restore.
- No telemetry unless the user opts in.

## v1 is ready when

- Crash, full-disk, and unplugged-drive tests pass on Mac and Windows
- A backup made on one OS can be restored on the other
- Beta users have run it for several weeks with no lost data
- Every release can restore backups from all earlier versions
