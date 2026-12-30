# Fernback for Mac

The SwiftUI app. It shows how your backup is doing, and lets you browse, preview, and restore old versions. All the work is done by the [agent](../../agent/README.md), which it talks to [over a socket](../../docs/api.md).

Needs Xcode 27 to build, and macOS 26 or later to run. macOS 26 brought the current system design, so the app needs only one look, and it still runs on the last Intel Macs.

## Try it with sample data

```sh
cd apps/mac
scripts/build-app.sh debug
open build/Fernback.app --args --demo
```

Nothing is backed up in the demo. `--demo=problems`, `working`, `unplugged`, `preparing`, `new`, and `stopped` show other situations.

## Try it with a real agent

```sh
export FERNBACK_RESTIC="$(scripts/fetch-restic.sh)" FERNBACK_HOME=/tmp/fernback-dev   # from the repo's root
(cd agent && cargo build --release)
agent/target/release/fernback agent run &
apps/mac/scripts/build-app.sh debug
apps/mac/build/Fernback.app/Contents/MacOS/Fernback
```

With `FERNBACK_HOME` set, the app only connects to the agent running there. It never adds anything to Login Items.

Without it, the app starts its own agent during setup, as a background item that macOS lists in Login Items. `build-app.sh` bundles the agent and restic if you've built and fetched them as above.

## Test it

```sh
swift test
```

The real agent is tested too if `FERNBACK_AGENT` and `FERNBACK_RESTIC` are set to full paths.

To check every screen in light and dark, draw them to PNG files. This needs no screen recording permission.

```sh
build/Fernback.app/Contents/MacOS/Fernback --render /tmp/screens   # debug builds only
```

Add `-AppleAccentColor 99 -AppleAquaColorVariant 1` to see Fernback's own green if you've picked another accent color in System Settings.

## Choosing a timeline

There are two layouts for now. Start with `--developer` and pick one from the Develop menu: a strip below the files, or a list of dates beside them.

## How it fits together

| Folder | Job |
|---|---|
| `Sources/FernbackKit` | The agent's API, the socket client, the demo, and the rules for what to tell the user |
| `Sources/Fernback/App` | Launch options, menus, and the state shared by all windows |
| `Sources/Fernback/Agent` | Starting the agent, and notifications |
| `Sources/Fernback/Browse` | The timeline, files, versions, search, and restoring |
| `Resources` | Icon, colors, and property lists |

## Not done yet

- Signing with a Developer ID, notarizing, and updates
- Translations
