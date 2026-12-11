# recetas-del-sistema

> Vía rápida: documentación probada y, si hace falta, una frase más en la
> salida del CLI. Nace de la segunda lectura de Orca
> (`docs/research/comparativo-orca-2026-12-11.md`, brecha OP-1) y de la
> decisión del propietario del 2026-12-11: las sesiones con agenda se
> resuelven con el planificador del usuario, no con uno en el daemon.
> Paraguas: `segunda-lectura-de-orca`.

## Why

Orca trae «automatizaciones» —un prompt con agenda— y `orca serve` instalable
como servicio. Meltemi no va a construir ninguna de las dos cosas dentro del
daemon: el rumbo dice «ni CI/CD», y un planificador propio sería otra pieza
que gobernar, probar y explicar.

Pero el resultado que el usuario quiere sí cabe, y casi gratis, porque las dos
mitades ya existen:

- El CLI abre una sesión sin terminal, y sin nadie conectado **deciden las
  reglas guardadas y todo lo demás se deniega** (§3). Una corrida nocturna es
  exactamente eso.
- Cada sistema tiene su planificador y su gestor de servicios, que el usuario
  ya conoce y ya gobierna.

Lo que falta es escribirlo, probarlo y decir la frontera con palabras. Sin
receta, alguien lo intentará con `--yolo` en la cabeza y se encontrará una
sesión que denegó todo sin entender por qué.

## What Changes

- **Receta «una sesión con agenda»** en `docs/`: `cron` y un temporizador de
  `systemd --user` en Linux, `launchd` en macOS y el Programador de tareas en
  Windows, llamando a `meltemi session` sobre un proyecto registrado. Dice qué
  reglas conviene tener guardadas antes, cómo leer lo que quedó a la espera de
  revisión y cómo se ve en el escritorio al día siguiente.
- **Receta «el daemon al iniciar sesión»**: la unidad de usuario, el agente de
  `launchd` y la tarea de inicio de sesión, cada una con su archivo de ejemplo
  y con cómo quitarla. `meltemi doctor` gana una fila que dice si el daemon
  está bajo un gestor de servicios o arrancó bajo demanda.
- **Probadas**: un smoke con el agente simulado corre la receta en las tres
  plataformas hasta donde el CI lo permite, y lo que no se pueda medir se
  declara pendiente, con lo que falta.
- **La frontera en la salida**: si la receta muestra que una corrida sin nadie
  conectado no dice con claridad qué se denegó por falta de regla y qué quedó
  esperando, el CLI lo dice en su resumen y con su código de salida.

## Capabilities

### New Capabilities

- Ninguna.

### Modified Capabilities

- `initial-docs`: + requisito «Las recetas del sistema están probadas o
  declaradas pendientes».
- `cli-contract`: solo si la salida de una corrida sin aprobador necesita la
  frase nueva; se decide al escribir la receta.

## Impact

- Archivos: `docs/` (página nueva y enlaces desde `docs/acceso-remoto.md` y la
  FAQ), `scripts/` (smoke), `tui/src/run.rs` si la salida cambia,
  `core/meltemi-client/` (fila de `doctor`).
- Cero dependencias nuevas; cero RPC.
- Riesgo: una receta que envejece con el sistema operativo. Lleva la fecha y
  la versión con que se midió, como las de modelos locales.

## Fuera de alcance

- Un planificador en el daemon, una vista de «automatizaciones» o un historial
  de corridas con agenda: decisión del propietario.
- Disparadores externos (webhooks, eventos de un forge o de un chat): exigen
  un servicio alcanzable desde fuera, y el rumbo dice «ni un servicio en la
  nube».
- `meltemi service install`: las recetas usan las herramientas del sistema; si
  resultan demasiado largas, un verbo propio es otra change.
