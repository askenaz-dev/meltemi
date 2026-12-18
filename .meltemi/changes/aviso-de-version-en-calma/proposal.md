# aviso-de-version-en-calma

> Vía rápida (los cuatro artefactos de una vez): quita un botón, añade un reloj y
> da un segundo lugar a un aviso que ya existe. Fuente:
> `docs/research/replanteo-sesiones-y-flota-2026-12-18.md`, sección 1.1.

## Decisiones del propietario

- **2026-12-18.** «Quita ese botón de actualizar de la esquina superior derecha; si
  hay una actualización, que se valide en segundo plano y aparezca un pop up
  diciendo que hay un update.» Lo repite en el video del mismo día.

## Why

El botón «Actualizaciones» ocupa la franja superior todos los días para servir una
vez por versión. El aviso que el propietario pide ya existe —una tarjeta flotante
con las versiones, «Novedades» y «Actualizar»—, pero la consulta solo corre al
abrir: en una aplicación que queda abierta varios días no llega nunca.

Además, descartar el aviso lo hace desaparecer del todo. Sin el botón, quien dijo
«Ahora no» tendría que recordar en qué rincón de Ajustes está.

## What Changes

- El botón sale de la franja superior. La consulta manual sigue en el menú Ayuda, en
  la paleta y en Ajustes.
- La consulta automática se repite con la aplicación abierta. Su regla no cambia: una
  petición de red al día como mucho, y ninguna si está apagada.
- «Más tarde» guarda el aviso en una píldora de la barra de estado, que existe solo
  mientras haya una versión nueva que aplicar y devuelve la tarjeta al pulsarla.

## Capabilities

### Modified Capabilities

- `gui-shell`: «El escritorio avisa de versiones nuevas y las aplica».
- `update-channel`: «El cliente sabe qué hay de nuevo en lo que tiene instalado».

## Impact

- `desktop/ui/src/lib/updates.ts`, `UpdateNotice.svelte`, `DesktopMenu.svelte`,
  `StatusBar.svelte`, `App.svelte`, los textos y `docs/actualizaciones.md`.
- El host no cambia: ya responde de memoria cuando no toca preguntar.
- Enmienda E6 de la change abierta `escritorio-compacto`, que exigía el acceso desde
  la barra superior.

## Fuera de alcance

- Descargar en segundo plano. Nada se descarga sin que el usuario lo pida, salvo la
  preparación al salir que ya autorizó.
- Un aviso del sistema operativo por versión nueva: no es algo que espere a una
  persona.
