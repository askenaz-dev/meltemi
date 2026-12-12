# perfil-en-todo-el-metodo

> Vía completa: el perfil de Forge y el dibujo de entrada dejan de ser cosa de
> la sesión libre y entran en todos los verbos. Paraguas:
> `la-familia-como-plataforma` (F7). Depende de `forge-con-contrato` y de
> `forge-en-las-tres-superficies`.

## Why

Hoy el perfil de un equipo se aplica solo a una sesión libre: el chip del
compositor aparece únicamente ahí. El trabajo que más lo necesita no lo
recibe:

- **Proponer, explorar y planificar** corren sin el perfil. El agente que
  redacta la spec del equipo no lleva las reglas ni las skills del equipo.
- **Implementar** abre una conversación por tarea, y ninguna lleva perfil.
- **Despachar y competir**: cada calle es un worktree. No está escrito si la
  instalación de Forge del proyecto vale ahí, y hoy no se intenta.
- **El dibujo de entrada** tampoco viaja: una propuesta no puede partir de un
  diagrama, que es justo el orden natural —primero el diseño, luego la spec.

El resultado es que el método spec-first, que es el corazón del IDE, es la
parte que menos se beneficia de la familia.

## What Changes

- **El perfil en los verbos del método**: proponer, explorar, planificar e
  implementar aceptan perfil o instalación de Forge, igual que la sesión
  libre, y lo aplican antes de sus efectos. Sin elección explícita rige el
  perfil por defecto del proyecto, si lo hay.
- **El dibujo de entrada en proponer y planificar**: la sesión parte de un
  `.meltemi` congelado, y queda dicho en el registro de dónde partió.
- **El perfil por calle**: un despacho y cada competidor de una carrera corren
  con su perfil; la calle recibe lo que necesita de la instalación del
  proyecto. Dos competidores pueden correr con perfiles distintos, y el
  tablero lo dice: comparar perfiles es una carrera legítima.
- **El perfil por defecto del proyecto, a la vista**: cuál es, de dónde sale,
  y cómo cambiarlo, en las tres superficies. Cambiarlo es de Forge; el IDE lo
  pide y lo muestra.
- **Reanudar conserva el perfil**: una sesión del método reanudada vuelve con
  el perfil con que empezó, aunque el del proyecto haya cambiado, y lo dice.
- **Lo que no se puede, se rehúsa antes**: si el agente del verbo no admite
  perfil, se rehúsa sin efectos y con remedio, como ya se hace con el modelo.

## Diseño

- El selector de perfil es el mismo componente en todo compositor; no hay una
  variante por verbo.
- En el tablero de carrera, el perfil de cada calle va en su cabecera con
  nombre y versión; dos calles con perfiles distintos lo marcan con palabra.
- El perfil por defecto se distingue del elegido a mano («del proyecto»
  frente a «elegido»), sin depender del color.
- Un rehúso por agente sin perfil se muestra junto al control que lo causó.

## Capabilities

### New Capabilities

- Ninguna.

### Modified Capabilities

- `forge-sessions`: + el perfil y el dibujo de entrada en todos los verbos, el
  perfil por defecto y la reanudación.
- `propose-flow`, `sdd-authoring` e `implement-command`: + la palanca de
  perfil.
- `worktree-orchestration`: + el perfil por calle.
- `gui-shell`, `tui-shell` y `cli-contract`: + el selector y las banderas.

## Impact

- Archivos: `core/meltemid/src/{forge,propose,sdd_flow,free_session}.rs` y el
  despacho, `proto/schemas/v1`, `tui/src/cli.rs`,
  `desktop/ui/src/lib/views/{Home,Review}.svelte`, `docs/`.
- Cero dependencias nuevas.
- Depende de Forge para preparar un perfil en un worktree (bloque 11 del
  paraguas), y de `calle-lista-para-trabajar` para llevar a la calle lo que el
  perfil necesite.
- Riesgo: que implementar, que abre una conversación por tarea, pague el
  costo de preparar el perfil cada vez. El design mide y decide si se prepara
  una vez por corrida.

## Fuera de alcance

- Perfiles para agentes que no sean Claude Code: `forge-para-mas-agentes`.
- Una política que elija el perfil según la tarea: sigue nombrada como
  `ruteo-declarativo-de-perfiles`, que además habla de perfiles de lanzamiento
  y no de Forge.
- Capturar el dibujo de salida: `del-diseno-al-resultado`.
