---
title: Bekannte Grenzen
description: Die Lücken, von denen wir heute wissen.
---

Fernback ist ein Prototyp, und das sind die Lücken, von denen wir wissen.

## Sichern

- Dateien, in die während eines Backups geschrieben wird, werden vielleicht nur halb fertig gesichert. Snapshots des ganzen Laufwerks werden das beheben
- Eine Datei, die geöffnet bleibt, etwa eine Datenbank, wird anhand von Größe und Datum geprüft. Wenn sie sich eine Woche lang nicht geändert hat und dann doch, wird sie vielleicht erst beim täglichen vollständigen Backup gesichert
- Stündliche Backups durchsuchen unter Windows und Linux jede Datei. Nur der Mac kann bisher allein die Änderungen sichern
- Ungewöhnlich große Änderungen, etwa durch Ransomware, lösen noch keinen Alarm aus

## Wiederherstellen

- Auf dem Mac kommen Zugriffssteuerungslisten (ACLs), Ausgeblendet-Markierungen und das Erstellungsdatum nicht zurück

## Tests

- Getestet wurde auf einem einzigen Mac mit Apple-Chip und auf den Testcomputern von GitHub, mit künstlich erzeugten Dateien

Hast du noch etwas gefunden? [Sag uns auf GitHub Bescheid](https://github.com/zacharyk812/fernback/issues).
