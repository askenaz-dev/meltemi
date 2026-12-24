# conversacion-que-continua

> Vía completa: cambia la unidad visible del producto, el contrato y las cuatro
> superficies. Nace del análisis
> `docs/research/replanteo-sesiones-y-flota-2026-12-18.md` (secciones 1.3 y 3).
> Sustituye el texto «Este agente terminó» de `sesion-con-agentes`. Trae al frente el
> informe de traspaso de `bifurcar-y-traspasar`. Enmienda requisitos vivos de
> `acp-session`, `session-history`, `permission-rules`, `gui-shell` y `tui-shell`.
> De él dependen `barra-de-trabajo` y `sesion-a-medida`, y `chat-lateral` se apoya en
> el id guardado al abrir.

## Why

El mantenedor lo dijo en su video: «la sesión que termina y no deja seguir». Y lo pidió
por escrito: las sesiones no se bloquean al terminar y se retoman con su contexto.

Hoy la unidad visible es el proceso del agente: cuando muere, la sesión «termina».
Leído el código, de ahí salen seis defectos:

**1. Solo se retoma lo que cerró bien.** El id de la sesión del agente se conoce al
abrir (`acp.rs:434`) y se guarda solo en el cierre limpio (`session_finalize.rs:126`).
Tras un error se escribe vacío (`:225`); tras una caída o un reinicio del daemon no se
escribe. El CLI conserva la conversación y Meltemi ya no sabe pedirla.

**2. Retomar parte el historial.** Cada reanudación es otra sesión, con otro id y otro
registro, enlazada por `resumed_from` (`server.rs:2812-2826`). El escritorio salta a
ella y la suma como otro participante (`SessionDetail.svelte:207-211`).

**3. Cerrar el proceso se lee como un final.** Ocurre a los 15 min sin instrucción, a
los 30 s sin cliente, o al haber más de tres en espera (`config.rs:221-237`). Cerrar un
proceso ocioso es correcto. Llamarlo «finalizada» no lo es.

**4. El compositor desaparece.** Si la sesión no vive ni es reanudable, no hay campo
donde escribir (`SessionDetail.svelte:717-722, 1380`) y se lee «Este agente terminó»
(`messages.ts:803`). El adaptador de Codex no reanuda (`adapter.rs:168-183`), así que
toda conversación de Codex acaba así.

**5. Un mensaje se pierde sin decirlo.** La instrucción que abre una sesión no entra al
registro hasta que se envía (`acp.rs:529`). Si el arranque falla, no queda escrita. Las
encoladas se descartan sin evento (`session.rs:292-295`) y la interfaz las deja en
«encolada, aún no enviada» para siempre (`conversation.ts:369-396`).

**6. La causa del fallo se adivina.** El adaptador entrega la causa con su capa, su
detalle y su remedio (`diagnostic.rs:70-79`). El daemon la aplana en un texto
(`acp.rs:751`) y la interfaz la recupera con una expresión regular
(`session-failure.ts:4-13`). La captura del mantenedor decía «rechazó la conexión»; el
agente había dicho que el CLI no contestó en 60 segundos.

Además, la cabecera y la pestaña muestran la hora sin la fecha
(`SessionDetail.svelte:1014`, `SessionTabs.svelte:88`): la sesión de la captura era de
agosto.

## What Changes

- **La conversación es lo que dura.** Reúne todos sus tramos bajo un `conversationId`.
  Cada tramo sigue siendo una sesión con su proceso y su registro. Las superficies
  listan una entrada por conversación y la leen como un solo hilo, con un separador
  en cada pausa.
- **Nada «termina»: se pausa.** Una conversación sin proceso está «en pausa», con
  glifo, palabra y el motivo. Las cotas de la espera no cambian.
- **El id del agente se guarda al abrir.** Tras un error, una caída o un reinicio, la
  conversación se puede retomar.
- **El compositor nunca se retira.** Escribir en una pausa retoma, reintenta o continúa
  con un informe del registro, según lo que el agente pueda, y lo dice antes de enviar.
- **Ningún mensaje se pierde.** Lo que se aceptó y no salió queda «no enviada», con su
  texto, y se reenvía con un gesto.
- **La causa real del fallo, en palabras**, con el texto del agente a un gesto.
- **Retomar conserva la postura**: autonomía (que se puede cambiar al retomar), reglas
  de la conversación, modelo, esfuerzo, servidores MCP y punto de restauración.
- **Fecha** en la cabecera y en la pestaña.
- **Las cuatro superficies**: escritorio, TUI, CLI (`conversations`, `continue`) y Android.

## Capabilities

### New Capabilities

- Ninguna.

### Modified Capabilities

- `acp-session`: el id al abrir, la conversación y sus tramos, la pausa y su motivo,
  dirigir una conversación en pausa, la instrucción que no salió, la causa del fallo,
  la postura del tramo nuevo y el informe de traspaso.
- `session-history`: listar, leer y seguir por conversación; la reanudación negociada
  admite continuar con el registro.
- `permission-rules`: la regla de sesión sobrevive a la pausa; la autonomía se elige
  al continuar.
- `gui-shell`, `tui-shell`, `cli-contract`, `mobile-companion`: el hilo, la pausa, el
  compositor, el fallo y la fecha en cada superficie.

## Impact

- `core/meltemid/src/{acp,server,session,session_finalize,session_index,free_session,
  governance}.rs`, `proto/` (cuatro métodos, dos eventos y campos aditivos), `tui/`,
  `desktop/ui/` (escritorio y Android), `docs/`. Los adaptadores no cambian.
- Sin dependencias nuevas y sin red. La constitución no cambia. Los registros
  anteriores siguen siendo válidos y un cliente anterior sigue viendo sesiones.
- Cambia lo que se concede sin preguntar tras una pausa: lleva revisión independiente.
- Seis entregas, cada una publicable por separado.

## Fuera de alcance

- **La barra lateral y sus cubetas.** Es de `barra-de-trabajo`; aquí solo se dice qué
  necesita de una conversación.
- **Bifurcar desde un turno y traspasar a otro agente.** Siguen en
  `bifurcar-y-traspasar`, que reutiliza el informe. Una conversación tiene un agente y
  una configuración durante toda su vida.
- **Que Codex retome con su contexto.** Es `codex-reanudar-y-mcp`. Hasta entonces, una
  conversación de Codex continúa con el informe.
- **Elegir modelo, esfuerzo, servidores MCP o skills en la pausa.** Es de
  `sesion-a-medida`; entra por el mismo punto del contrato.
- **Los flujos del método y las calles.** Se continúan como hoy, solo si el agente
  reanuda. Su primer prompt lo compone el flujo: ni se reintentan ni llevan informe.
- Propuestas futuras: la salida de error del proceso del agente en el registro, que
  necesita su regla de saneado; archivar o borrar una conversación; y retomar una
  conversación líder con sus herramientas de delegación.
