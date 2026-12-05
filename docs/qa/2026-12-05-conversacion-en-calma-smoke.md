<!-- SPDX-License-Identifier: Apache-2.0 -->
# Smoke conducido — conversacion-en-calma (2026-12-05)

Windows 11, binario de depuración y el mismo entorno aislado de
`2026-12-04-pantalla-quieta-smoke.md`. Dos muestras: el registro de una sesión real
de Claude Code (62 eventos: un prompt, cinco herramientas con permiso por regla y una
respuesta), copiado al directorio desechable con la raíz del proyecto cambiada, y un
guion ACP que pide permiso para editar un archivo.

## La misma sesión, antes y después

| | `pantalla-quieta` | esta change |
| --- | --- | --- |
| bloques en la conversación | 19 | 4 |
| caracteres en pantalla | 4366 | 1944 |
| alto del transcript | 1755 px | 768 px |

El prompt del usuario ocupa más de la mitad de lo que queda. El registro sigue
teniendo los 62 eventos, a un gesto.

## Un permiso pendiente, decidido desde la conversación

- **Pendiente**: un turno, dos filas (`✓ Read`, `◔ Edit`), una tarjeta con sus dos
  opciones después del turno y ninguna señal de trabajo en marcha.
- **Permitido**: la tarjeta desaparece y la fila dice «✓ Edit notes/release.md ·
  allowed · in Meltemi». El turno sigue siendo uno.
- **Rechazado**: «✕ Edit notes/release.md failed: the user rejected this edit ·
  denied · in Meltemi».

## Regresión

El flujo en vivo de `pantalla-quieta` se repitió: 300 fragmentos en orden, sin huecos
ni repetidos, y la cabecera con el mismo alto en todas las muestras.

## Encontrado y corregido

Un título largo no cabía en su pestaña ni en su fila de la barra lateral y se pintaba
sobre la vista. Es anterior a la tanda: ninguno de los dos contenedores podía encoger.

## Declarado

- El cierre del turno solo se ve cuando la sesión termina: el daemon escribe
  `turn_completed` al finalizarla, no al acabar cada turno.
- Los avisos de la parte superior siguen empujando la pantalla al llegar y al irse. Están
  en el flujo por decisión de diseño y esta change no la cambia.
- No se ejercitó con Codex ni en macOS, Linux o un teléfono.
