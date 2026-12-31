---
title: Fragen
description: Konten, Passwörter, Netzlaufwerke, Linux und wie sich Fernback von dem unterscheidet, was du schon hast.
---

## Kann ich es heute schon nutzen?

Nicht für Backups, auf die du dich verlassen musst. Der Hintergrund-Agent und die [Kommandozeile](/docs/command-line/) funktionieren auf dem Mac, und die Apps sind in Arbeit.

## Was ist anders als bei dem, was mein Computer schon hat?

<div class="only-mac">

Fernback läuft auch unter Windows, testet seine eigenen Backups jeden Tag und nutzt ein offenes Format, das andere Programme lesen können. Time Machine ist in macOS eingebaut und seit vielen Jahren im Einsatz. Lass Time Machine eingeschaltet, bis es eine stabile Version von Fernback gibt.

</div>
<div class="only-windows">

Windows-Sicherung speichert deine Ordner und Einstellungen in OneDrive. Fernback sichert auf ein Laufwerk, das dir gehört, ohne Konto, und behält alte Versionen, die du durchsehen kannst. Außerdem testet es seine eigenen Backups jeden Tag und nutzt ein offenes Format, das andere Programme lesen können. Nutze weiter, was du jetzt hast, bis es eine stabile Version von Fernback gibt.

</div>
<div class="only-linux">

Viele Backup-Programme für Linux machen eine Sache gut. Fernback nutzt eines davon, restic, und ergänzt den Zeitplan, eine durchsuchbare Zeitachse und jeden Tag einen Wiederherstellungstest. Wenn du restic schon so eingerichtet hast, wie du es magst, brauchst du Fernback vielleicht nicht.

</div>

## Brauche ich ein Konto?

Nein. Es gibt kein Konto, kein Abo und keinen Cloud-Dienst.

## Kann ich auf ein Netzlaufwerk oder in die Cloud sichern?

Noch nicht. Die erste Version ist für externe Laufwerke. Netzlaufwerke und Cloud-Speicher sind geplant.

## Ich habe mein Passwort vergessen

Dann kann niemand das Backup öffnen. Wenn die Originaldateien noch auf deinem Computer sind, starte ein neues Backup mit einem neuen Passwort.

## Sichert es auch Apps und das ganze System?

Es sichert Dateien. Einen ganzen Computer kann es nicht wiederherstellen. Du würdest also zuerst dein System neu installieren und dann deine Dateien zurückholen.

## Gibt es eine Linux-App?

Eine Desktop-App gibt es noch nicht. Sie ist für die Zeit nach den Apps für Mac und Windows geplant. Der Agent besteht seine Tests unter Linux schon, und die [Kommandozeile](/docs/command-line/) funktioniert dort.
