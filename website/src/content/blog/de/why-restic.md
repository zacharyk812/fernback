---
title: Warum Fernback keine eigene Backup-Engine hat
description: Wir haben eine eigene Engine mit restic und rustic verglichen. Ein kleiner Test gab den Ausschlag.
date: 2026-12-30
---

Der Teil einer Backup-App, der auf dein Laufwerk schreibt, heißt Engine. Sie teilt Dateien in Stücke, verschlüsselt sie und setzt sie Jahre später wieder zusammen. Wir hatten drei Möglichkeiten: eine eigene schreiben oder [restic](https://restic.net) oder [rustic](https://rustic.cli.rs) nutzen.

## Warum keine eigene?

Es würde Spaß machen, und es wäre ein Fehler. Eine Engine muss mit Verschlüsselung, beschädigten Laufwerken und Stromausfällen richtig umgehen, und ihre Fehler zeigen sich vielleicht erst, wenn jemand eine Datei zurückbraucht. Auf restic verlassen sich Menschen seit Jahren. Eine neue Engine hat davon noch kein einziges Jahr.

Es gibt noch einen zweiten Grund. Das Format von restic ist dokumentiert, und andere Programme können es lesen. Falls Fernback eines Tages verschwindet, [lässt sich dein Backup trotzdem öffnen](/docs/without-fernback/).

## restic oder rustic?

Rustic ist ein neueres Programm, das dasselbe Format nutzt. Es ist in Rust geschrieben, wie unser Agent, und war schneller, als wir es ausprobiert haben. Wir waren bereit, das jüngere Projekt zu nehmen, wenn es besser abschneidet.

Dann haben wir eine Datei mit einem Resource Fork gesichert. Das sind zusätzliche Daten, die manche Mac-Dateien mit sich tragen. Mit rustic 0.12.1 unter macOS kam ein Fork, der größer als 4 KB war, auf 4 KB gekürzt zurück. Bei restic blieb er vollständig.

Tempo ist schön, aber ein Backup, das deine Dateien verändert, ist keins. Wir haben uns für restic entschieden.

## Was wir ergänzen

Restic ist ein Kommandozeilenprogramm, und ein gutes. Fernback ergänzt alles drumherum:

- einen Zeitplan, der mit Ruhezustand und abgezogenen Laufwerken zurechtkommt
- eine Zeitachse, die du schnell durchsehen und durchsuchen kannst, auch bei 500.000 Dateien
- jeden Tag einen Wiederherstellungstest
- vorsichtiges Aufräumen, das nichts löscht, solange kein aktueller Test bestanden ist
- Apps für Menschen, die kein Terminal benutzen

## Das ist nicht endgültig

Der Agent spricht mit seiner Engine über eine kleine Schnittstelle, sie lässt sich also austauschen. Rustic wird besser, und wir werden es wieder testen. Die Frage wird dieselbe sein wie beim letzten Mal: Kommen die Dateien genau so zurück, wie sie waren?
