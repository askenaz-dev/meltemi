# pulido-de-la-sesion

> Vía rápida (los cuatro artefactos de una vez): corrige lo que el propietario
> mostró roto o molesto en su video del 18 de diciembre y que no pide una
> decisión de producto. Fuente: `docs/research/replanteo-sesiones-y-flota-2026-12-18.md`,
> secciones 1.6 y 1.7.

## Decisiones del propietario

- **2026-12-18.** Corregir esto antes que el resto del replanteo («corrijamos
  esto primero»), y empezar por esta change («dale, empieza con el pulido»).
- **2026-12-18.** Enter envía y Mayús+Enter salta de línea. Revierte la regla de
  `sesiones-en-la-barra`, que reservaba el envío a Ctrl+Enter.

## Why

Una sesión real de Claude Code, grabada por el propietario en v0.2.57, muestra
seis defectos que se ven en el primer minuto:

- **La cola de permisos parpadea.** Cada dos segundos, durante medio segundo,
  desaparecen la píldora «1 esperando», el contador y la lista de decisión, y la
  tarjeta dice «esta petición ya no está pendiente». Pulsar una opción en ese
  instante no hace nada.
- **Los avisos se apilan.** Cada permiso deja un aviso fijo con el identificador
  de la sesión, y cada decisión otro. Con doce permisos, la conversación empieza
  a media pantalla.
- **La conversación muestra JSON del protocolo.** Un fragmento de pensamiento sin
  texto cae a la línea de sistema.
- **Las opciones dicen «Allow once» y «Reject»** en una interfaz en español, y la
  espera se explica con «search», «edit» u «other».
- **Enter no envía** en ninguno de los dos compositores.
- **La barra lateral no cambia de ancho.**

El primero incumple además un requisito vivo: «Los indicadores de la GUI se
alimentan del estado vivo» pide que entre reconciliaciones los indicadores se
muevan solo con las notificaciones.

## What Changes

- El estado de conexión se anuncia a la interfaz solo cuando cambia. La consulta
  periódica del puente deja de vaciar y repoblar la cola, el grupo de trabajo y
  el panel de coordinación.
- Pedir un permiso y decidirlo dejan de empujar avisos. El permiso ya tiene su
  lugar en la conversación, en la bandeja y en el contador.
- Un aviso igual a otro que sigue a la vista lo renueva en vez de apilarse.
- Un fragmento del agente sin contenido se anota en su turno y no pinta nada.
- Los rótulos genéricos de permiso y las clases de operación se dicen en el
  idioma de la interfaz. Un rótulo propio del agente se conserva tal cual.
- El compañero Android deja de vaciar su pantalla cada dos segundos, cuenta los
  permisos que esperan en su navegación, dice los finales y los errores con palabras y
  marca como persistente solo lo que persiste.
- El daemon avisa cuando un permiso vencido sale de la cola.
- Enter envía; con un turno en curso, encola. Mayús+Enter salta de línea. Los dos
  acordes existentes se conservan. Enter durante una composición IME no envía.
- El borde de la barra lateral ajusta su ancho, con puntero y con teclado, y lo
  recuerda.

## Capabilities

### Modified Capabilities

- `gui-shell`: dos requisitos modificados y seis nuevos.
- `mobile-companion`: cuatro requisitos nuevos.
- `permission-rules`: un requisito nuevo.

## Impact

- El escritorio y el compañero Android: `desktop/ui/src`, el campo del ancho en
  `desktop/src/uistate.rs` y las pruebas. Cero RPC y cero dependencias nuevas.
- El daemon, en un punto: `core/meltemid/src/pending.rs` notifica la salida de una
  petición vencida.
- `docs/ux/design-system.md` cambia su regla de envío.
- Enmienda dos escenarios de la change abierta `escritorio-compacto` (E4), que
  citaban la regla anterior.
- El compositor del compañero no cambia: en un teclado táctil Enter sigue saltando
  de línea.

## Fuera de alcance

- Que una llamada pregunte dos veces, «permitir siempre» y la autonomía a la
  vista: `permisos-sin-ruido`.
- Mover los avisos a una bandeja que no empuje el contenido: `barra-de-trabajo`.
