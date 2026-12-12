# un-solo-dueno-del-harness

> Vía rápida (los cuatro artefactos de una vez): una postura escrita, una vista
> que la muestra y tres nombres que salen del plan. Implementa el requisito de
> `agent-harness` que añade el paraguas `la-familia-como-plataforma` (F2), por
> decisión del propietario del 2026-12-11: Forge es el dueño de los cuatro
> pilares cuando viajan como perfil.

## Why

Hoy hay dos caminos para decirle algo a un agente antes de que empiece:

- **El harness del IDE** proyecta reglas en cuatro ámbitos (usuario, usuario
  por agente, proyecto, proyecto por agente) al bloque gestionado. Sus otros
  tres pilares —skills, hooks y subagentes— están nombrados en el plan como
  `harness-skills`, `harness-hooks` y `harness-subagentes`, sin abrir.
- **Un perfil de Forge** entrega los cuatro pilares como plugin por sesión,
  versionado y con huella.

Nadie escribió cuál manda. Si el IDE abriera sus tres changes, habría dos
formas de darle una skill a un agente, dos sitios donde buscar por qué no
cargó, y dos respuestas a «qué se le dijo a esta sesión».

El propietario decidió: los pilares que viajan como perfil son de Forge. El
IDE no los duplica.

## What Changes

- **La frontera, escrita**: `docs/harness.md` dice que el harness del IDE
  entrega reglas y nada más, que skills, hooks y agentes especialistas llegan
  solo por un perfil de Forge, y que las reglas de las dos fuentes se suman.
- **Qué prevalece cuando dos reglas se contradicen**: se fija aquí, con la
  dirección que ya rige —lo específico pisa lo general—, y se dice cómo lo ve
  el agente en cada caso, porque las dos fuentes llegan por caminos distintos.
- **La vista efectiva dice las dos fuentes**: «El harness efectivo» de la
  Flota, y su gemelo en la TUI y en el CLI, muestra para una sesión con perfil
  lo que el perfil aporta —nombre, versión, huella y sus piezas— junto a las
  reglas del IDE con su ámbito.
- **Tres nombres salen del plan**: `harness-skills`, `harness-hooks` y
  `harness-subagentes` se retiran de `docs/plan-de-cambios.md` con la razón y
  el enlace a esta decisión. `hooks-eventos` y `plugins-skills-sdk`, que son
  cosas del propio Meltemi y no del agente, no se tocan.

## Diseño

- En la vista efectiva, la fuente de cada pieza se dice con palabra y glifo,
  no con color; la huella del perfil va en monoespaciada y se parte sin romper
  la fila.
- Sin perfil, la sección del perfil no se oculta: dice «esta sesión corre sin
  perfil» y lleva a elegir uno.

## Capabilities

### New Capabilities

- Ninguna.

### Modified Capabilities

- `agent-harness`: implementa «Cada pilar del harness tiene un solo dueño» y
  MODIFIED «Vista efectiva con el origen de cada pieza».
- `gui-shell`, `tui-shell` y `cli-contract`: + el perfil en la vista efectiva.

## Impact

- Archivos: `docs/harness.md`, `docs/plan-de-cambios.md`,
  `core/meltemid/` (la vista efectiva), `tui/`,
  `desktop/ui/src/lib/views/Fleet.svelte`.
- Cero dependencias nuevas.
- Riesgo: que alguien esperara `harness-skills` para usar skills sin Forge.
  La guía dice el camino: un perfil de Forge, que puede ser mínimo.

## Fuera de alcance

- Alinear FDH, la fábrica en Go, con Meltemi Forge: tiene su propio dueño.
- Que el IDE componga o edite perfiles: los compone Forge.
- Mover las reglas del IDE a Forge: las reglas de usuario y de proyecto se
  quedan donde están.
