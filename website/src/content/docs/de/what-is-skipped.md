---
title: Was ausgelassen wird
description: Welche Dateien Fernback auslässt und wie du die Liste änderst.
---

Manches aufzuheben lohnt sich nicht, weil dein Computer es neu erstellen kann:

- `.DS_Store`, `.Trash`, `.Spotlight-V100`, `.fseventsd`
- `Library/Caches`
- `node_modules`

Du kannst diese Liste in den Einstellungen ändern.

## Wie Namen verglichen werden

Ein Name lässt jede Datei und jeden Ordner aus, die genau so heißen, egal wo sie liegen, samt allem, was darin ist. Verbinde Namen mit `/`, um genauer zu sein: `Library/Caches` lässt `Caches` nur innerhalb von `Library` aus.

Muster wie `*.tmp` werden noch nicht unterstützt.
