# turno-que-se-resume

> Vía completa: el daemon compone un resumen que las tres superficies pintan
> (§4). Nace de la segunda lectura de Orca
> (`docs/research/comparativo-orca-2026-12-11.md`, brechas CV-1 y CV-2).
> Paraguas: `segunda-lectura-de-orca`. Depende de `herramientas-a-la-vista`.

## Why

Una sesión larga es una pared. `conversacion-en-calma` dejó una fila por
herramienta, pero un turno de cuarenta herramientas sigue siendo cuarenta
filas, y lo que la persona quiere saber al volver es otra cosa: qué hizo, qué
archivos tocó, en qué punto del plan va.

Orca pliega la corrida en una línea («Trabajó 1 min 12 s»), pone los archivos
cambiados en la cabecera del turno y pinta el plan del agente como lista con
progreso. Meltemi recibe ese plan por ACP y nadie lo dibuja.

Y hay algo que Orca no tiene y Meltemi sí, guardado y sin enseñar: el
registro de **quién decidió qué**. Cada permiso pedido, aprobado por una
persona, por una regla o denegado, está en el log apend-only. Es la cuña del
producto, y hoy no se ve en ninguna pantalla. Orca arranca con acceso total y
no puede dar este recibo; Meltemi puede y no lo da.

## What Changes

- **El turno terminado se pliega en una línea**: duración, número de
  herramientas y de archivos cambiados, con su glifo y palabra de estado.
  Mientras corre, el turno está abierto. Se pliega con un gesto del usuario
  —al enviar la instrucción siguiente o con su control—, nunca solo: nada se
  mueve bajo los ojos de quien lee.
- **Archivos cambiados del turno**: al pie del turno, cada archivo con sus
  líneas añadidas y quitadas; abre su diff.
- **El plan del agente, a la vista**: las actualizaciones de plan que ACP
  transporta se pintan como lista con su progreso («3 de 7»), sin inventar
  pasos que el agente no envió.
- **El recibo de la sesión**: al terminar y a demanda. Duración y turnos;
  herramientas por clase; archivos cambiados; permisos pedidos, y cuántos
  aprobó una persona, cuántos una regla y cuántos se denegaron; preguntas del
  agente; punto de restauración; y el uso, solo si el agente lo reportó. Se
  incluye al exportar la sesión.
- **Lo compone el daemon** desde el registro, por contrato, así que el
  escritorio, la TUI, el CLI (`meltemi log --summary`) y el compañero dicen lo
  mismo.

## Diseño

- El pliegue solo anima opacidad, con la salida más corta que la entrada, y se
  puede interrumpir; con movimiento reducido cambia en seco.
- El control de plegar es un botón con nombre accesible y estado
  `expandido/plegado`; se alcanza y se acciona con el teclado.
- Las cifras son tabulares; las rutas largas se parten sin romper la fila.
- Un transcript con cientos de turnos plegados se virtualiza.
- El recibo distingue por glifo y palabra, nunca solo por color, lo aprobado
  por persona, por regla y lo denegado.

## Capabilities

### New Capabilities

- Ninguna.

### Modified Capabilities

- `session-history`: + requisito «El resumen del turno y el recibo de la
  sesión se leen por contrato».
- `gui-shell` y `tui-shell`: + el pliegue, los archivos cambiados, el plan y
  el recibo.
- `cli-contract`: + `log --summary`.

## Impact

- Archivos: `core/meltemid/` (composición desde el registro),
  `proto/schemas/v1`, `tui/src/shell/`,
  `desktop/ui/src/lib/conversation.ts`, `views/SessionDetail.svelte`,
  `docs/`.
- Cero dependencias nuevas.
- Riesgo: un resumen que no coincide con el transcript. Se compone del mismo
  registro, y un test compara las cuentas.

## Fuera de alcance

- Resúmenes escritos por un modelo: el resumen cuenta, no interpreta.
- Costos estimados: solo lo que el agente reporta.
- Analítica entre sesiones: es de `local-analytics`.
- Rebobinar a un turno: es `volver-a-este-turno`.
