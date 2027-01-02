---
title: Restaurar sin Fernback
description: Abre tu copia de seguridad con restic, en cualquier equipo.
---

Tu copia de seguridad es un repositorio normal de [restic](https://restic.net). Necesitas restic, el disco y tu contraseña. Funciona en Mac, Windows y Linux.

## Mira la lista de copias

```sh
restic -r /Volumes/Drive/Fernback snapshots
```

Cada línea es una copia. Las completas solo tienen la etiqueta `fernback`. Las más pequeñas, entre una completa y otra, tienen además una etiqueta que empieza por `fernback-base`.

## Recupéralo todo

Restaura primero la copia completa más reciente:

```sh
restic -r /Volumes/Drive/Fernback restore <id> --target ~/Restored
```

Después restaura en la misma carpeta cada copia más pequeña posterior a ella, empezando por la más antigua. También aparecerán los archivos que hayas eliminado desde la última copia completa.

## Recupera un solo archivo

```sh
restic -r /Volumes/Drive/Fernback find "Budget.numbers"
restic -r /Volumes/Drive/Fernback restore <id> --include "Budget.numbers" --target ~/Restored
```
