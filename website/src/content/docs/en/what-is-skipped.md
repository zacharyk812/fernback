---
title: What is skipped
description: The files Fernback leaves out, and how to change the list.
---

Some things aren't worth keeping, because your computer can make them again:

- `.DS_Store`, `.Trash`, `.Spotlight-V100`, `.fseventsd`
- `Library/Caches`
- `node_modules`

You can change this list in the settings.

## How names match

A name skips every file and folder that's called exactly that, wherever it is, along with everything inside. Join names with `/` to be more exact: `Library/Caches` skips `Caches` only inside a `Library`.

Patterns such as `*.tmp` aren't supported yet.
