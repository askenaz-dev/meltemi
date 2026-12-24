# paneles-a-un-gesto

> Vía completa: la pantalla de sesión gana un panel lateral, el daemon gana una
> capacidad (los cambios de una sesión) y por tanto hay paridad que cumplir (§4).
> Nace del pedido del mantenedor del 19 de diciembre de 2026, con una captura del
> menú «+» de la aplicación de Claude Code. **Absorbe** `panel-dividido`. Es la
> base de `terminal-en-el-panel` y de `chat-lateral`, que traen cada uno su pestaña.

## Why

El mantenedor lo pidió con una captura: un botón «+» que abre un menú con Cambios,
Archivos, Terminal, Chat lateral y Tareas en segundo plano, «como lo tiene Codex o
Claude Code».

Hoy la pantalla de sesión de Meltemi es una sola columna
(`desktop/ui/src/lib/views/SessionDetail.svelte`). Lo que no es la conversación
obliga a irse de ella:

- **Los cambios no se ven junto a la conversación.** El diff vive en Revisión, que
  es otra pantalla y es por carril de una change (`worktree/diff`). Una sesión libre,
  que es lo que más se usa, no tiene dónde ver qué archivos ha tocado: el daemon no
  ofrece los cambios de una sesión, aunque toma un punto de restauración antes de su
  primer turno (`core/meltemid/src/free_session.rs:258-317`).
- **Los archivos, tampoco.** El árbol y el lector viven en el Editor, pantalla
  completa.
- **El registro sustituye a la conversación.** Es un conmutador de la cabecera
  (`SessionDetail.svelte:1076`): se lee una cosa o la otra, nunca las dos.
- **Los trabajadores ocupan altura.** El panel del coordinador (`LeadPanel.svelte`)
  es una franja entre la cabecera y la conversación.
- **La cabecera tiene dos filas**, y la spec viva pide una.

`panel-dividido` propuso partir el área en dos paneles que alojaran pestañas
enteras. Esto es más simple y es lo que se pidió: la conversación no se mueve, y a
su lado se abre lo que hace falta.

## What Changes

- **Un panel lateral en la pantalla de sesión**, a la derecha de la conversación,
  cerrado por defecto. Tiene su tira de pestañas, se ensancha arrastrando su borde
  y recuerda su ancho.
- **Un menú «+»** en la cabecera de la sesión y al final de la tira del panel, con
  lo que se puede abrir y su acorde: Cambios, Archivos, Terminal, Registro, Chat
  lateral, Tareas y Sesión. También desde la paleta.
- **Cambios**: los archivos que la sesión cambió desde su punto de restauración, con
  sus líneas añadidas y quitadas, y el diff de cada uno. Es una capacidad nueva del
  daemon, así que la TUI, la CLI y el teléfono la leen también.
- **Archivos**: el árbol del proyecto y un lector, sin salir de la conversación.
- **Registro**: el registro de la sesión junto a la conversación, en vez de en su
  lugar.
- **Tareas**: los trabajadores que la sesión lanzó y la cola de mensajes, con su
  estado. El panel del coordinador se muda aquí.
- **Sesión**: con qué corre esta sesión. Su contenido es de `sesion-a-medida`.
- **La cabecera vuelve a una fila.** Lo que hoy ocupa la segunda pasa al menú y a
  las pestañas.
- **En una ventana estrecha** el panel se abre encima de la conversación y se cierra
  con Esc. En el teléfono, cada pestaña es una hoja a pantalla completa.

## Capabilities

### Modified Capabilities

- `gui-shell`: el panel lateral, su menú, sus pestañas y sus medidas.
- `session-history`: los cambios de una sesión desde su punto de restauración.
- `tui-shell`, `cli-contract`: leer los cambios de una sesión.
- `mobile-companion`: Cambios y Tareas de una sesión abierta.

## Impact

- `proto/` (`session/changes`, `session/diff`), `core/meltemid/src/{server.rs,
  checkpoints.rs,git.rs}`.
- `desktop/ui/src/lib/views/SessionDetail.svelte`, componentes nuevos del panel y de
  cada pestaña, `lib/ui-state.ts`, `lib/registry.ts`, `App.svelte` (acordes),
  `LeadPanel.svelte`, `Mobile.svelte`.
- `tui/src/shell/`, `tui/src/cli.rs`.
- Sin dependencias nuevas. Las pestañas Terminal y Chat lateral llegan con sus
  propios cambios; hasta entonces el menú no las muestra.

## Fuera de alcance

- **Un navegador dentro de la aplicación.** La webview no carga contenido remoto,
  por regla del design system. Un enlace se abre en el navegador de la persona.
- **Dos conversaciones completas lado a lado, y partir el área en horizontal.**
  `panel-dividido` queda retirada; si hace falta, vuelve como propuesta nueva sobre
  este panel.
- **Preparar, revertir por fragmento y confirmar desde Cambios.** Revisión ya
  confirma por carril. Aquí se lee.
- **Los comandos que el agente deja corriendo en segundo plano.** Ningún adaptador
  los declara hoy. Queda anotada `comandos-en-segundo-plano`.
- Los mandos de lectura del diff (lado a lado, ignorar espacios, «visto»):
  `diff-que-se-deja-leer`, que se aplicará también a esta pestaña.
- Una segunda ventana: `segunda-ventana`.
