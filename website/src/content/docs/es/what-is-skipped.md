---
title: Qué se omite
description: Los archivos que Fernback deja fuera y cómo cambiar la lista.
---

Hay cosas que no vale la pena conservar, porque tu equipo puede volver a crearlas:

- `.DS_Store`, `.Trash`, `.Spotlight-V100`, `.fseventsd`
- `Library/Caches`
- `node_modules`

Puedes cambiar esta lista en los ajustes.

## Cómo coinciden los nombres

Un nombre omite todos los archivos y carpetas que se llamen exactamente así, estén donde estén, junto con todo lo que contengan. Une nombres con `/` para ser más preciso: `Library/Caches` omite `Caches` solo dentro de una carpeta `Library`.

Los patrones como `*.tmp` todavía no se admiten.
