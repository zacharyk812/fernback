---
title: Por qué Fernback no tiene su propio motor de copias
description: Comparamos la idea de escribir nuestro propio motor con usar restic o rustic. Una pequeña prueba lo decidió.
date: 2026-12-30
---

La parte de una app de copias de seguridad que escribe en tu disco se llama motor. Divide los archivos en trozos, los cifra y los vuelve a unir años después. Teníamos tres opciones: escribir el nuestro, o usar [restic](https://restic.net) o [rustic](https://rustic.cli.rs).

## ¿Por qué no escribir el nuestro?

Sería divertido, y sería un error. Un motor tiene que acertar con el cifrado, los discos dañados y los cortes de luz, y puede que sus fallos solo aparezcan cuando alguien necesite recuperar un archivo. Restic lleva años con gente que confía en él. Un motor nuevo no lleva ninguno.

Hay una segunda razón. El formato de restic está documentado y otras herramientas pueden leerlo. Si Fernback desaparece algún día, [tu copia se sigue abriendo](/docs/without-fernback/).

## ¿restic o rustic?

Rustic es una herramienta más nueva que usa el mismo formato. Está escrita en Rust, como nuestro agente, y fue más rápida cuando la probamos. Estábamos dispuestos a elegir el proyecto más joven si lo hacía mejor.

Entonces hicimos una copia de un archivo con una bifurcación de recursos (“resource fork”), que son datos adicionales que llevan algunos archivos de Mac. Con rustic 0.12.1 en macOS, una bifurcación de más de 4 KB volvía recortada a 4 KB. Restic la conservó entera.

La velocidad está bien, pero una copia de seguridad que cambia tus archivos no es una copia de seguridad. Elegimos restic.

## Lo que añadimos

Restic es una herramienta de línea de comandos, y es buena. Fernback añade lo que va alrededor:

- una programación que se adapta a la suspensión del equipo y a los discos desconectados
- una línea de tiempo en la que puedes explorar y buscar rápido, incluso con 500 000 archivos
- una prueba de restauración cada día
- una limpieza cuidadosa, que no elimina nada si no se ha superado una prueba reciente
- apps para quienes no usan la terminal

## No es definitivo

El agente habla con su motor a través de una interfaz pequeña, así que se puede reemplazar. Rustic está mejorando, y lo volveremos a probar. La pregunta será la misma que la última vez: ¿vuelven los archivos exactamente como estaban?
