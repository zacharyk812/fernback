---
title: Línea de comandos
description: Compila el agente, haz copias, busca y restaura desde la terminal.
---

El agente incluye una herramienta de línea de comandos. Por ahora tienes que compilarla tú, con [Rust](https://rustup.rs), en un Mac o en Linux.

> Esto es un prototipo. No lo uses como tu única copia de seguridad.

## Compílala

```sh
git clone https://github.com/zacharyk812/fernback
cd fernback
export FERNBACK_RESTIC="$(scripts/fetch-restic.sh)"
cd agent && cargo build --release
alias fernback="$PWD/target/release/fernback"
```

## Haz una copia

Guarda tu contraseña en un archivo que solo tú puedas leer y luego ejecuta:

```sh
# En Linux, los discos suelen estar en /media o /run/media en lugar de /Volumes
fernback init --repo /Volumes/Drive/Fernback --password-file ~/.fernback-password ~/Documents
fernback backup
```

## Busca y restaura

```sh
fernback search budget
fernback history ~/Documents/Budget.numbers
fernback restore ~/Documents/Budget.numbers --to ~/Restored
```

## Déjalo en segundo plano

```sh
fernback agent install     # solo en Mac: empieza ahora y cada vez que inicias sesión
fernback agent run         # cualquier sistema: funciona hasta que lo detienes
fernback status            # termina con el código 1 si algo requiere atención
fernback agent uninstall
```

## Todo lo demás

| Comando | Qué hace |
|---|---|
| `fernback snapshots` | Muestra la lista de tus copias |
| `fernback ls <folder>` | Muestra una carpeta tal como estaba |
| `fernback prove` | Restaura algunos archivos para probarlos |
| `fernback cleanup --dry-run` | Muestra qué copias antiguas se eliminarían |
| `fernback rebuild` | Vuelve a crear la línea de tiempo a partir de la copia de seguridad |
