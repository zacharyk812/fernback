---
title: So funktioniert es
description: Was Fernback jede Stunde und jeden Tag macht und was in einem Backup steckt.
---

Ein kleines Programm, der Agent, läuft im Hintergrund. Die App zeigt dir nur, was der Agent macht. Backups laufen also weiter, wenn die App geschlossen ist.

## Jede Stunde

Der Agent sichert, was sich seit dem letzten Backup geändert hat. <span class="only-mac">Im Batteriebetrieb wartet er stattdessen drei Stunden, und unter 20 % pausiert er, bis du das Netzteil anschließt. </span>War dein Computer im Ruhezustand, holt der Agent das Backup nach, sobald der Computer aufwacht.

<div class="only-mac">

Bei den stündlichen Backups verlässt sich der Agent darauf, dass macOS ihm sagt, welche Dateien sich geändert haben. Einmal am Tag durchsucht er alles, um zu finden, was dabei übersehen wurde.

</div>
<div class="only-windows">

Unter Windows sieht sich der Agent jedes Mal jede Datei an, um Änderungen zu finden. Geplant ist, Windows zu fragen, was sich geändert hat. Das geht schneller.

</div>
<div class="only-linux">

Unter Linux sieht sich der Agent jedes Mal jede Datei an, um Änderungen zu finden.

</div>

## Jeden Tag

Der Agent stellt bis zu 50 zufällig ausgewählte Dateien wieder her und vergleicht sie mit den Originalen. So fällt ein defektes Laufwerk auf, bevor du es brauchst.

- Wenn eine Datei durchfällt, sagt dir der Agent Bescheid und testet sie jedes Mal wieder, bis sie besteht
- Bis dahin löscht er keine alten Backups

## Was in einem Backup steckt

Fernback nutzt [restic](https://restic.net), eine bekannte Open-Source-Engine für Backups. Sie verschlüsselt alles und speichert gleiche Daten nur einmal. Zehn Versionen einer Datei brauchen also nicht zehnmal so viel Platz.

## Wenn etwas nicht stimmt

Du erfährst davon, wenn:

- es seit drei Tagen kein Backup gab
- drei Backups in Folge fehlgeschlagen sind
- eine Datei den Wiederherstellungstest nicht bestanden hat
- sich manche Dateien oder Ordner nicht lesen lassen
