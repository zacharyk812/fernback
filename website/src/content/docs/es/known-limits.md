---
title: Límites conocidos
description: Las carencias que conocemos hoy.
---

Fernback es un prototipo, y estas son las carencias que conocemos.

## Al hacer copias

- Los archivos que se están escribiendo durante una copia pueden guardarse a medias. Las instantáneas de todo el disco lo solucionarán
- Un archivo que permanece abierto, como una base de datos, se comprueba por su tamaño y su fecha. Si lleva una semana sin cambiar y luego cambia, puede que tenga que esperar a la copia completa diaria
- En Windows y Linux, las copias de cada hora examinan todos los archivos. Por ahora, solo en Mac se pueden guardar únicamente los cambios
- Los cambios inusualmente grandes, como los del ransomware, todavía no activan ninguna alarma

## Al restaurar

- En Mac no se recuperan las listas de control de acceso, los atributos de archivo oculto ni las fechas de creación

## Pruebas

- Se ha probado en un solo Mac con chip de Apple y en los equipos de prueba de GitHub, con archivos generados

¿Has encontrado algo más? [Cuéntanoslo en GitHub](https://github.com/zacharyk812/fernback/issues).
