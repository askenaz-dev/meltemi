# forge-con-contrato

> Vía completa: toca el contrato del daemon y el registro de la sesión. Cierra
> lo que `perfiles-forge-por-sesion` construyó y dejó sin atar. Paraguas:
> `la-familia-como-plataforma` (F1). Va primera en la tanda de la familia:
> todo lo demás se apoya en este contrato.

## Why

La conexión del IDE con Meltemi Forge existe y funciona, pero entró por la
puerta de atrás:

- **Cuatro métodos sin contrato.** `forge/profiles`, `forge/session`,
  `forge/capture` y `forge/drawing` no tienen JSON Schema. El rumbo dice que
  los schemas de `proto/` son la fuente de verdad del protocolo; estos cuatro
  devuelven lo que Forge imprima, y los formularios generados caen a JSON
  crudo.
- **El vínculo no está en el registro.** Qué perfil corrió una sesión vive en
  la base de Forge y en un marcador junto al log. El registro apend-only del
  IDE —lo que se audita y se exporta— no lo dice.
- **Una lectura que escribe.** Consultar una sesión terminada sin marcador
  llama a `meltemi-forge observe`, que deja historia en Forge. Leer no debería
  cambiar nada.
- **Sin piso de versión.** El daemon ejecuta el `meltemi-forge` que encuentre.
  Si su salida cambió, falla con un error de parseo y sin remedio.
- **La change está en el limbo.** `perfiles-forge-por-sesion` tiene sus ocho
  tareas hechas, pero no está verificada, ni archivada, ni en el plan; su spec
  `forge-sessions` no está en la verdad viva.

## What Changes

- **JSON Schema para los cuatro métodos** en `proto/schemas/v1`, con sus tipos
  en `meltemi-proto`, el test de conformidad y los formularios generados. Lo
  que venga de Forge y no quepa en el schema se rehúsa, no se reenvía.
- **Tres eventos en el registro de la sesión**: perfil vinculado (nombre,
  versión, huella del lock y agente), dibujo de entrada congelado y dibujo de
  salida capturado (ruta, diagrama, revisión y hash). Nunca el contenido de un
  dibujo. El registro se lee igual desde las tres superficies.
- **Leer no escribe**: `forge/session` deja de registrar nada en Forge.
  Observar una sesión antigua pasa a ser un gesto explícito.
- **Piso de versión de `meltemi-forge`**: el daemon lo comprueba una vez por
  proceso y rehúsa con el remedio exacto. `meltemi doctor` gana la fila.
- **Cerrar `perfiles-forge-por-sesion`**: enlazar sus escenarios, `verify`,
  `archive` (nace `forge-sessions` en la verdad viva) y su fila en el plan.

## Capabilities

### New Capabilities

- Ninguna propia: `forge-sessions` nace al archivar
  `perfiles-forge-por-sesion`.

### Modified Capabilities

- `forge-sessions`: + el contrato tipado, la lectura sin efectos y el piso de
  versión.
- `session-history`: + los eventos de perfil y de dibujo.
- `cli-contract`: + la fila de `doctor`.

## Impact

- Archivos: `proto/schemas/v1/`, `proto/meltemi-proto/`,
  `core/meltemid/src/{forge,server,acp}.rs`, `core/meltemi-client/` (doctor),
  `desktop/ui/src/lib/generated/`, `docs/`.
- Cero dependencias nuevas.
- Riesgo: un schema más estricto que la salida real de Forge rompe lo que hoy
  anda. Se escribe contra la salida de la versión del piso y se prueba con el
  Forge simulado y con el real.
- Depende de Forge para una sola cosa: que publique la forma de su salida con
  un número de versión (bloque 11 del paraguas). Mientras no exista, el piso
  es la versión con que se midió.

## Fuera de alcance

- Perfiles para otros agentes: `forge-para-mas-agentes`.
- La TUI, el CLI legible y el compañero: `forge-en-las-tres-superficies`.
- El perfil en los verbos del método: `perfil-en-todo-el-metodo`.
