---
title: Cómo funciona
description: Qué hace Fernback cada hora y cada día, y qué hay dentro de una copia de seguridad.
---

Un pequeño programa, llamado agente, trabaja en segundo plano. La app solo te muestra lo que hace el agente, así que las copias continúan aunque la app esté cerrada.

## Cada hora

El agente guarda lo que ha cambiado desde la última copia. <span class="only-mac">Con batería espera tres horas en lugar de una, y por debajo del 20 % se detiene hasta que conectes el cargador. </span>Si tu equipo estaba en reposo, se pone al día cuando se reactiva.

<div class="only-mac">

Para las copias de cada hora, el agente se fía de lo que macOS le dice que ha cambiado. Una vez al día lo examina todo, para detectar cualquier cosa que se haya pasado por alto.

</div>
<div class="only-windows">

En Windows, el agente mira todos los archivos cada vez para ver qué ha cambiado. Está previsto preguntárselo a Windows, que es más rápido.

</div>
<div class="only-linux">

En Linux, el agente mira todos los archivos cada vez para ver qué ha cambiado.

</div>

## Cada día

El agente restaura hasta 50 archivos al azar y los compara con los originales. Así se detecta un disco que está fallando antes de que lo necesites.

- Si un archivo falla, el agente te avisa y vuelve a probar ese archivo cada vez hasta que supere la prueba
- Mientras tanto, no elimina ninguna copia antigua

## Qué hay dentro de una copia

Fernback usa [restic](https://restic.net), un conocido motor de copias de seguridad de código abierto. Lo cifra todo y guarda los datos idénticos una sola vez, así que diez versiones de un archivo no ocupan diez veces el espacio.

## Cuando algo va mal

Te enteras cuando:

- pasan tres días sin ninguna copia
- fallan tres copias seguidas
- un archivo no supera su prueba de restauración
- hay archivos o carpetas que no se pueden leer
