# Design — chat-lateral

Maqueta: `docs/ux/mockups/meltemi-completo.html`, pantalla «Panel lateral», pestaña
«Chat lateral».

## Decisiones del mantenedor

Aprobadas por el mantenedor el 2026-12-24, con las recomendaciones de la tabla: pidió
implementar «todos los features y las mejoras visuales que nos faltan», sin detenerse
en cada pregunta.

| | Pregunta | Recomendación |
|---|---|---|
| P1 | ¿El lateral nace sabiendo de qué va la conversación principal? | **Sí**: con su historial real si el agente puede bifurcar, y si no con un resumen del registro. Siempre dice cuál (D2) |
| P2 | ¿Puede escribir archivos o ejecutar comandos? | **Solo preguntando cada vez**. Leer y buscar pasan; las reglas y los modos no valen en él (D3) |
| P3 | ¿Puede ser con otro agente? | **Sí**. Preguntarle a Codex por lo que hace Claude es el lema del producto (D4) |
| P4 | ¿Aparece en la barra lateral como una conversación más? | **No**. Cuelga de la suya; «Convertir en conversación» lo saca (D5) |
| P5 | ¿Se puede crear desde el teléfono? | **No por ahora**. El teléfono lo lee y lo sigue (D8) |

## D1 — Es una sesión, con un vínculo

Un chat lateral es una sesión de Meltemi como las demás: un proceso de agente, su
registro apend-only y el proxy de permisos. Lo que la distingue es un vínculo y una
postura.

El arranque de sesión gana dos campos: `sideOf`, con la sesión principal, y
`context`, con cómo se quiere el contexto (`fork`, `summary` o `none`). El resultado
dice qué contexto se aplicó de verdad. `sideOf` queda en los metadatos y en el
listado, para que toda superficie la anide bajo su principal.

No hereda la autonomía de la principal, ni sus reglas de sesión, ni «Sin preguntas».

## D2 — Tres formas de contexto, y se dice cuál

**Bifurcada.** El CLI del agente abre una conversación nueva que empieza con el
historial de la principal. Es una capacidad del adaptador, anunciada como tal. El
adaptador de Claude sabe reanudar y hoy tiene prohibido bifurcar al hacerlo, con una
prueba que lo fija (`core/meltemi-adapters/src/claude/wire.rs:247, 399`): quien pide
continuar una sesión quiere esa sesión. El lateral es el caso contrario, y por eso
es una petición distinta y no un cambio de aquella.

Necesita el id de la sesión del agente, que hoy solo se guarda al cierre limpio.
`conversacion-que-continua` lo guarda al abrir. Sin ese cambio, el lateral usa el
resumen.

**Con resumen.** El daemon compone un texto con hechos del registro de la principal:
las instrucciones de la persona, tal cual y acotadas; los archivos cambiados; las
decisiones de permiso; y lo que espera respuesta. Va como primer mensaje del
lateral, visible y plegado. No lo escribe un modelo. Es la misma pieza que el
informe de traspaso de `conversacion-que-continua` (su D9): un solo compositor en
el daemon, con los mismos topes y el mismo saneado. Lo escribe el cambio que llegue
primero, y `bifurcar-y-traspasar` lo reutiliza.

**Sin contexto.** La persona lo elige, o es lo que queda si la principal no tiene
nada todavía.

La cabecera del lateral dice cuál: «Con el historial de esta conversación», «Con un
resumen de esta conversación» o «Sin contexto». Con otro agente, la primera no
existe.

**Alternativa descartada**: mandar la pregunta a la misma sesión por un canal
aparte. Ningún CLI lo ofrece, y mezclaría las dos conversaciones en un historial.

## D3 — Pregunta antes de tocar

El lateral corre con una postura fija, como los flujos de explorar y de autoría
(`Governance::fixed`, `governance.rs:131`), que no admiten reglas vivas ni modo:

| Petición | Lateral |
|---|---|
| Leer o buscar dentro del proyecto | pasa |
| Archivos que suelen guardar secretos | pregunta |
| Editar, borrar, mover, comando, red, MCP | **pregunta siempre** |
| Lo que una regla `deny` nombra | se deniega |

Las reglas `allow` del usuario y del proyecto no se cargan en él. Así, un `npm test`
permitido en el proyecto no se ejecuta en el lateral, a la vez que la principal
edita, sin que nadie lo vea.

La razón es que dos agentes escribiendo en el mismo árbol se pisan, y que el
lateral existe para preguntar. Si la persona le pide un cambio pequeño, puede
aprobarlo: la pregunta aparece en el compositor del lateral con el cambio a la
vista. Si necesita trabajar de verdad, «Convertir en conversación» le da los modos.

## D4 — Qué agente

Por defecto, el agente y la configuración de la principal. Un selector ofrece los
demás de la flota. El lateral dice con qué configuración corre, porque gasta de
ella.

## D5 — Cuelga de su conversación

- En el panel, cada lateral es una pestaña con su título: su primera pregunta.
- En la barra lateral no es una fila propia. La fila de la principal lleva una marca
  con su cuenta («1 lateral»).
- Cerrar la pestaña no lo borra: se pausa como cualquier sesión ociosa. El menú «+»
  ofrece «Laterales anteriores».
- Cuenta para el límite de sesiones en espera (`max_idle_sessions`). Al llegar al
  límite, un lateral ocioso se pausa antes que una conversación.
- «Convertir en conversación» quita el vínculo de postura: pasa a la barra lateral,
  con los modos de siempre, y conserva escrito de dónde nació.

## D6 — Nada cruza solo

La principal no ve el lateral. «Llevar al compositor» copia la última respuesta, o
la selección, al compositor de la principal como una cita, sin enviarla.

## D7 — El compositor del lateral

Compacto: una línea que crece hasta seis. Enter envía y Mayús+Enter salta de línea,
como en el principal. No lleva ficha de autonomía; en su lugar, el texto «Pregunta
antes de tocar». Modelo y esfuerzo, si el agente los anuncia. Una petición de
permiso del lateral se contesta en su propio compositor, con el mismo componente
(`PermissionAsk.svelte`), y cuenta en la bandeja de permisos como «lateral de
<título>».

## D8 — Las otras superficies

- **TUI.** Una tecla en la vista de la sesión abre un lateral como vista propia, con
  «volver». Se muestra una conversación a la vez, como siempre.
- **CLI.** `meltemi ask <sesión> "<pregunta>" [--agent <id>] [--context
  fork|summary|none]`. Abre un lateral, envía la pregunta, imprime la respuesta y lo
  deja en pausa. Sin terminal, una petición de permiso se rehúsa.
- **Android.** La sesión abierta lista sus laterales y permite leerlos y seguir
  escribiendo en ellos. No ofrece crear uno.

## Pantallas

**Pestaña vacía**: «Pregunta sin interrumpir a <agente>» · selector «Con: Claude
Code · personal» · selector de contexto: «Con el historial de esta conversación» /
«Con un resumen» / «Sin contexto» · compositor.

**Cabecera del lateral**: título · «Con un resumen de esta conversación» · «Convertir
en conversación» · menú con «Llevar la última respuesta al compositor».

**Resumen plegado**: «Contexto enviado: 3 instrucciones, 7 archivos cambiados, 1
pregunta abierta» · «Ver».

**Cuando no puede bifurcar**: «Codex no puede partir del historial de esta
conversación. Se envió un resumen.»

**Pie del compositor**: «Pregunta antes de tocar».

## Lo que no se verificó

- Que el CLI de Claude bifurque una conversación cuyo proceso sigue vivo y en pleno
  turno, y qué parte del historial ve. Es la primera tarea, con el CLI real.
- Que el CLI de Codex pineado ofrezca bifurcar. `docs/plan-de-cambios.md` anotó que la
  versión 0.77.0 no lo tenía.
- El coste en memoria de un segundo proceso por conversación.

## Riesgos

| Riesgo | Mitigación |
|---|---|
| Se promete una bifurcación y es un resumen | La cabecera dice cuál, con palabras distintas; prueba de cada caso |
| El lateral edita lo que la principal está tocando | Postura fija: toda escritura pregunta |
| El resumen lleva texto del agente sin sanear | Solo hechos del registro, con el saneado que ya usa el aprobador |
| Bifurcar corrompe la conversación principal | Medición con el CLI real antes de ofrecerlo; si no es seguro, solo resumen |
| Los laterales agotan el límite de sesiones | Se pausan antes que una conversación |

## Entregas

1. Medición y contrato: la sesión lateral con resumen y postura fija. 2. Escritorio.
3. Bifurcación en el adaptador de Claude, si la medición lo permite. 4. TUI, CLI y
teléfono. 5. Documentación.
