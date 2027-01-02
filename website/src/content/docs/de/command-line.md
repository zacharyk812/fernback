---
title: Kommandozeile
description: Den Agenten bauen und im Terminal sichern, suchen und wiederherstellen.
---

Zum Agenten gehört ein Kommandozeilenprogramm. Im Moment baust du es selbst, mit [Rust](https://rustup.rs) auf einem Mac oder unter Linux.

> Das ist ein Prototyp. Nutze ihn nicht als dein einziges Backup.

## Bauen

```sh
git clone https://github.com/zacharyk812/fernback
cd fernback
export FERNBACK_RESTIC="$(scripts/fetch-restic.sh)"
cd agent && cargo build --release
alias fernback="$PWD/target/release/fernback"
```

## Sichern

Speichere dein Passwort in einer Datei, die nur du lesen kannst. Dann:

```sh
# Unter Linux liegen Laufwerke meist in /media oder /run/media statt in /Volumes
fernback init --repo /Volumes/Drive/Fernback --password-file ~/.fernback-password ~/Documents
fernback backup
```

## Ansehen und wiederherstellen

```sh
fernback search budget
fernback history ~/Documents/Budget.numbers
fernback restore ~/Documents/Budget.numbers --to ~/Restored
```

## Im Hintergrund laufen lassen

```sh
fernback agent install     # nur Mac: startet jetzt und bei jeder Anmeldung
fernback agent run         # jedes System: läuft, bis du ihn stoppst
fernback status            # endet mit 1, wenn du dich um etwas kümmern musst
fernback agent uninstall
```

## Alles andere

| Befehl | Was er macht |
|---|---|
| `fernback snapshots` | Listet deine Backups auf |
| `fernback ls <folder>` | Zeigt einen Ordner, wie er war |
| `fernback prove` | Stellt einige Dateien wieder her, um sie zu testen |
| `fernback cleanup --dry-run` | Zeigt, welche alten Backups gelöscht würden |
| `fernback rebuild` | Erstellt die Zeitachse aus dem Backup neu |
