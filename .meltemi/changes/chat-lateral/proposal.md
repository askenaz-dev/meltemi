# chat-lateral

> Vía completa: una forma nueva de sesión por contrato, con paridad en las
> superficies (§4), una postura de permisos propia y una capacidad nueva de los
> adaptadores. Nace del pedido del mantenedor del 19 de diciembre de 2026.
> Depende de `paneles-a-un-gesto` (el panel) y se apoya en
> `conversacion-que-continua` (el id del agente guardado al abrir). **Toma lo que
> `bifurcar-y-traspasar` dejó fuera de alcance** («chat lateral sobre la misma
> sesión») y comparte con ella la bifurcación y el resumen de contexto.

## Why

El mantenedor pidió un menú que abra «un side chat», como en Codex y Claude Code.
Sirve para preguntar sin interrumpir: mientras el agente migra un módulo, la
persona quiere saber qué hace una función, por qué eligió ese enfoque o cómo se
corren las pruebas de esa carpeta.

Hoy hay dos salidas y las dos son malas. Escribir en la conversación mete la
pregunta en la cola, detrás del turno, o lo interrumpe. Abrir otra sesión empieza
de cero: hay que volver a explicar de qué va el trabajo, y la sesión nueva puede
editar los mismos archivos que la primera está tocando.

Un chat lateral resuelve las dos cosas: nace sabiendo de qué trata la conversación
principal, y no escribe en el proyecto sin preguntar.

## What Changes

- **Una pestaña «Chat lateral» en el panel**, con su propia conversación y su
  compositor, que se abre con Ctrl+; o desde el menú «+». La conversación principal
  sigue a la vista y su turno no se interrumpe.
- **Nace con contexto, y dice con cuál.** Si el agente puede bifurcar la
  conversación, el lateral arranca con su historial real. Si no, con un resumen que
  el daemon compone del registro. La pantalla dice cuál de las dos cosas pasó, con
  palabras distintas, y permite empezar sin contexto.
- **Pregunta antes de tocar nada.** El lateral lee y busca en el proyecto sin
  preguntar. Todo lo demás pregunta siempre: ni las reglas `allow` ni un modo de
  autonomía valen en él. Un `deny` sigue denegando.
- **Puede ser otro agente.** Por defecto, el mismo agente y la misma configuración
  que la principal; se puede elegir otro de la flota.
- **Cuelga de su conversación.** No aparece como una conversación más en la barra
  lateral. Se puede convertir en una, y entonces deja de ser lateral.
- **Nada pasa solo a la principal.** «Llevar al compositor» copia una respuesta o
  una selección al compositor de la principal, sin enviarla.
- **Paridad**: una tecla en la TUI y `meltemi ask` en la CLI. El teléfono lee y
  sigue un lateral que ya existe; no lo crea.

## Capabilities

### Modified Capabilities

- `acp-session`: la sesión lateral, su contexto y su vínculo con la principal.
- `permission-rules`: la postura fija del lateral.
- `own-adapters`: la bifurcación como capacidad anunciada.
- `gui-shell`, `tui-shell`, `cli-contract`, `mobile-companion`: el lateral en cada
  superficie.

## Impact

- `proto/` (arranque de sesión con `sideOf` y `context`, metadatos y listado),
  `core/meltemid/src/{server.rs,free_session.rs,governance.rs,session_index.rs}`.
- `core/meltemi-adapters/src/claude/` (bifurcar al reanudar, hoy prohibido por una
  prueba, `wire.rs:399`) y `codex/` si su CLI lo ofrece.
- `desktop/ui/` (la pestaña y su compositor), `tui/`, `Mobile.svelte`.
- Sin dependencias nuevas.

## Fuera de alcance

- **Bifurcar desde un turno concreto y traspasar a otro agente con informe**:
  `bifurcar-y-traspasar`. Aquí se bifurca desde el punto actual.
- **Que el lateral vea lo que la principal hace después de nacer.** Es una
  conversación aparte; se abre otro si hace falta.
- **Que un modelo resuma la conversación.** El resumen cuenta hechos del registro.
- **Crear un lateral desde el teléfono.** La spec `mobile-companion` limita qué
  sesiones arranca el compañero; lo decide `primera-travesia`.
- Fusionar un lateral con su principal.
