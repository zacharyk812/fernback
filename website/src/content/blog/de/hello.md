---
title: Warum wir Fernback machen
description: Dein Computer hat schon eine Backup-App. Hier steht, was uns daran fehlt und wo das Projekt steht.
date: 2026-12-30
---

Mac und Windows bringen beide schon eine Möglichkeit für Backups mit. Warum also noch eine?

Weil ein Backup nur eine Aufgabe hat und man leicht zu spät merkt, dass es sie nicht erfüllt hat. Wir wollen eine App, die deine Dateien oft sichert, dich zu jeder Version zurückgehen lässt und beweist, dass sie sich wiederherstellen lassen, bevor du sie brauchst.

## Was es können soll

**Oft sichern, ohne zu stören.** Fernback sichert jede Stunde auf ein Laufwerk, das dir gehört. Zieh das Laufwerk ab, wenn du musst. Sobald es wieder da ist, holt Fernback das Backup nach.

**Alte Versionen leicht finden.** Du bewegst dich auf einer Zeitachse und siehst deine Ordner so, wie sie damals waren. Dateien, die du gelöscht hast, sind noch da, und die Suche findet sie.

**Sich selbst testen.** Jeden Tag stellt Fernback bis zu 50 zufällig ausgewählte Dateien wieder her und vergleicht sie mit den Originalen. Fällt eine durch, sagt es dir Bescheid und löscht keine alten Backups mehr, bis der Test bestanden ist. [So funktioniert es](/docs/how-it-works/) erklärt das genauer.

**Sich zu Hause fühlen.** Die Mac-App ist für den Mac gemacht und die Windows-App für Windows. Sie teilen sich den Teil, der die Backups macht, nicht das Aussehen.

**Dich nie festhalten.** Der ganze Code ist Open Source. Dein Backup nutzt ein offenes Format, du kannst es also [ohne Fernback lesen](/docs/without-fernback/).

## Wo das Projekt steht

Es gibt noch keine fertige Version. Der Agent, also der Teil, der die Backups macht, funktioniert auf dem Mac und besteht seine Tests unter Windows und Linux. Die Apps für Mac und Windows sind in Arbeit.

Es ist ein Prototyp, also nutze ihn bitte nicht als dein einziges Backup. Wir führen eine Liste [bekannter Grenzen](/docs/known-limits/), und uns ist lieber, du erfährst sie von uns.

## Wie es weitergeht

Die erste Version ist für externe Laufwerke. Netzlaufwerke, Cloud-Speicher und eine Linux-App kommen später.

Du kannst [dem Projekt auf GitHub folgen](https://github.com/zacharyk812/fernback). Wenn etwas fehlt oder du auf eine Weise Dateien verloren hast, von der wir wissen sollten, sag uns dort Bescheid.
