# Fernback

Everything grows back.

Fernback is an open source backup app for Mac and Windows, with a Linux app planned later. It aims to be as easy as Time Machine, and to regularly prove that your files can be restored.

> **Status: early prototype.** There is a [command line prototype](agent/README.md) and an unfinished [Mac app](apps/mac/README.md). Don't rely on this for your backups.

## What it will do

- Hourly encrypted backups to an external drive
- A timeline to browse, search, preview, and restore old versions
- Automatic test restores, so you know your backups work
- Native apps: SwiftUI on Mac, WinUI 3 on Windows
- Backups you can always restore with [restic](https://restic.net) alone, without Fernback

See [the plan](docs/plan.md) for the design and build order.

## License

[Mozilla Public License 2.0](LICENSE)
