# equipo-despierto

> Vía completa: una capacidad nueva del daemon, con su paridad en las dos
> superficies y en el CLI (§4). Nace de la segunda lectura de Orca
> (`docs/research/comparativo-orca-2026-12-11.md`, brecha PW-1). Paraguas:
> `segunda-lectura-de-orca`.

## Why

Un turno de un agente dura lo que dura. Un portátil con la suspensión por
inactividad a diez minutos no lo sabe: se duerme, el proceso del agente se
congela y, según el proveedor, la conexión muere. Quien dejó a un agente
trabajando y volvió a los cuarenta minutos encuentra el turno a medias.

Es peor con el acceso remoto. Quien aprueba desde el teléfono necesita que la
máquina servida esté despierta para recibir la aprobación; si se durmió
mientras esperaba, el compañero dice «sin túnel» y no hay nada que hacer hasta
volver al escritorio.

Orca lo resuelve con un modo «mientras un agente trabaja» sobre `caffeinate` y
`systemd-inhibit`. Meltemi no tiene nada, y aquí lo natural es que lo haga el
daemon: es quien sabe si hay un turno en curso, y sigue vivo sin ventana.

## What Changes

- **El daemon mantiene despierto el equipo mientras hay trabajo**: toma una
  inhibición de suspensión por inactividad cuando una sesión entra en un turno
  y la suelta cuando ninguna trabaja. Mientras una sesión espera a una
  persona, la mantiene hasta un techo configurable, porque quien decide puede
  estar llegando por el teléfono.
- **De ámbito usuario y visible**: `[power] keep-awake` admite `auto` y `off`.
  En batería queda apagado salvo que el usuario lo pida. El valor por defecto
  y el techo se deciden en el design con el número delante.
- **Con lo del sistema**: el comando de inhibición de cada plataforma donde
  existe, y la llamada del sistema en Windows. Si el mecanismo no está, el
  daemon lo dice y no finge.
- **Se ve en las tres superficies**: `meltemi status` y `meltemi doctor` dicen
  si se está manteniendo despierto y por qué sesión; la barra de estado del
  escritorio y la cabecera de la TUI lo muestran con glifo y palabra, y solo
  mientras ocurre.
- **La frontera, con palabras**: no impide la suspensión al cerrar la tapa ni
  la que el usuario pide; no mantiene encendida la pantalla. La guía de acceso
  remoto lo dice donde habla de la máquina servida.

## Diseño

- El segmento de la barra de estado sigue la regla de símbolo más palabra y
  cede en el orden declarado de segmentos.
- Aparece y desaparece en seco: no es un segundo indicador ambiental.
- En Ajustes, el control lleva etiqueta visible y texto de ayuda persistente
  que dice lo que no hace.

## Capabilities

### New Capabilities

- Ninguna.

### Modified Capabilities

- `daemon-lifecycle`: + requisito «El daemon mantiene despierto el equipo
  mientras hay un turno en curso, y lo dice».
- `gui-shell` y `tui-shell`: + el estado visible y su ajuste.
- `cli-contract`: + el campo en `status` y la fila en `doctor`.

## Impact

- Archivos: `core/meltemid/` (módulo nuevo y registro de sesiones),
  `proto/schemas/v1` (campo aditivo en el estado), `tui/`,
  `desktop/ui/src/lib/components/StatusBar.svelte`, `Settings.svelte`,
  `docs/acceso-remoto.md`.
- Dependencias: ninguna prevista; se confirma en el design que Windows se
  cubre con los enlaces ya presentes en el árbol de dependencias.
- Riesgo: gastar batería sin que el usuario lo sepa. Apagado en batería por
  defecto, y siempre visible.
- Riesgo: una inhibición huérfana si el daemon muere. Se toma dentro de un
  ámbito de proceso, como ya se hace con el `ssh` del transporte `exec:`.

## Fuera de alcance

- Despertar una máquina dormida (wake-on-LAN): no hay red en el daemon.
- Mantener encendida la pantalla.
- Mantener despierto el equipo cuando no hay ninguna sesión.
- Instalar el daemon como servicio: es `recetas-del-sistema`.
