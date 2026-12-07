# Design — conversacion-en-calma

## Context

La conversación es una lectura del registro (`lanzador-conversacional` D4): cada
evento recibido sale en algún sitio, exactamente una vez. Esa propiedad está
probada y se conserva; lo que cambia es dónde sale cada uno.

El orden real de una herramienta de Claude Code es: llamada, petición de permiso,
decisión, resultado. Las cuatro llevan el mismo `toolCallId`.

## Decisions

### D1 — Las herramientas se buscan por id en toda la conversación

Una actualización encuentra su fila aunque el turno se haya partido. Una llamada
nueva que reusa un id de un turno anterior abre fila nueva: los agentes los
repiten. El orden de llegada se conserva entre elementos; los eventos tardíos se
anotan en el elemento al que pertenecen.

### D2 — El permiso se adjunta a su herramienta y no corta el turno

Solo si la herramienta está en el turno abierto. Una petición sin herramienta a la
vista sigue siendo una tarjeta suelta en su posición.

Pendiente, la tarjeta completa se dibuja después del turno y no dentro: los turnos
llegan con un fundido y una tarjeta de permiso no se anima.

Resuelta, es una tarjeta de una línea junto a la herramienta. Se nombra con el
título de la petición cuando no es el de la herramienta: una petición puede
conceder algo distinto de la llamada que la provocó (red, entrada a una terminal,
una raíz de escritura para toda la sesión).

### D3 — Lo que describe la sesión se acumula en un solo lugar

Binario, proceso, servidores MCP, opciones anunciadas y los avisos del agente sobre
sí mismo son hechos de la sesión, no pasos de la conversación. Se reúnen en un
desplegable al comienzo y no parten el turno. Nunca se pliegan errores, cierres,
servidores no entregados, puntos de restauración, tareas ni tipos desconocidos.

### D4 — Las palabras son del catálogo y los datos, del registro

`event-words.ts` decide qué dato de cada evento vale la pena decir y no traduce.
La vista pone la palabra. Un tipo sin palabra se muestra con su nombre crudo y su
contenido, como hasta ahora.

### D5 — El fallo de una herramienta dice por qué

`own-adapters` pide que una negación se vea con su motivo, y la conversación lo
descartaba. Una herramienta fallida muestra la palabra y el motivo que trajo.

### D6 — El cierre alcanza al turno que se partió

Un turno interrumpido por una tarjeta suelta quedaba abierto para siempre. El
cierre marca todos los turnos del agente desde la última instrucción y se anota en
el último. Es el hallazgo que `docs/plan-de-cambios.md` dejó escrito.

## Risks / Trade-offs

- Un permiso que una regla concede deja de llamar la atención. Es el objetivo, y
  la bandeja y el registro lo siguen diciendo completo.
- Los títulos de herramienta son texto del agente. Solo se acortan los que tienen
  una forma reconocible; el resto se muestra como llega.

## Migration / Rollout

Solo presentación. Sin migración.
