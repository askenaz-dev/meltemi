# Design — conversacion-que-continua

Maqueta: `docs/ux/mockups/meltemi-completo.html`.

## Decisiones del mantenedor

Aprobadas por el mantenedor el 2026-12-24, con las recomendaciones de la tabla: pidió
implementar «todos los features y las mejoras visuales que nos faltan», sin detenerse
en cada pregunta. Las specs asumen las seis recomendaciones.

| | Pregunta | Recomendación |
|---|---|---|
| P1 | ¿Nada «termina»? Toda conversación sin proceso queda en pausa, también la que la persona detiene y la que perdió su turno al caer el daemon. Enmienda «informar que terminó y no presentar el transcript como reanudable» de `gui-shell` y `tui-shell` | **Sí** (D3). Lo que se pierde es el turno, y eso se sigue diciendo |
| P2 | ¿Las cotas de la espera conservan sus valores: 15 min, 30 s sin cliente y tres en espera? | **Sí** (D3). Ahora pausan en vez de terminar, y cambiarlas es una línea de configuración |
| P3 | `session-history` dice que, sin carga de sesiones, la sesión es «inspeccionable pero no reanudable». ¿Se puede continuar con un informe de traspaso, trayéndolo de `bifurcar-y-traspasar`? | **Sí** (D5, D9). No se ofrece «retomar»: se ofrece otra cosa y se dice cuál. Sin esto, Codex retira el compositor |
| P4 | `permission-rules` dice que una regla de sesión «termina con su sesión» (aprobado el 19 de diciembre). ¿Sigue vigente tras una pausa? | **Sí, mientras el daemon siga vivo** (D8). Si no, cada pausa de 15 min devuelve las preguntas. No se reconstruye del registro |
| P5 | `mobile-companion` limita el teléfono a «dirigir sesiones existentes» y pide enmienda fundacional para ampliarlo. ¿Retomar una conversación en pausa desde el teléfono es dirigir? | **Sí** (D10). Es el mismo verbo sobre una conversación que existe. El teléfono sigue sin abrir conversaciones y sin editar el informe |
| P6 | ¿«En pausa» entra al vocabulario de estados con `‖`, gemelo `=` y `--text-muted`? | **Sí** (D3) |

## D1 — El id de la sesión del agente se guarda al abrir

En cuanto el agente contesta `session/new` o `session/load`, el daemon escribe el
evento `agent_session_opened` (el id, y si el agente anunció carga) y lo anota en el
índice. Hoy el id está en la mano en `acp.rs:434` y solo llega al disco por
`finalize_ok` (`session_finalize.rs:126`). `finalize_err` escribe `None` (`:225`) y una
caída no escribe nada. El índice reconstruido tampoco lo tiene
(`session_index.rs:360-363`); con el evento en el registro, sí. Por eso va al registro
y no solo al índice. El id no es una credencial: nombra una conversación que el CLI
guarda, y ya se escribe hoy.

**Supuesto**: que el CLI conserva una conversación cuyo proceso murió a mitad de turno.
Es la tarea 1.1. Si un agente rehúsa la carga, D5 da la salida.

## D2 — Una conversación es una cadena de tramos

Un tramo es lo que hoy es una sesión: un proceso, una sesión ACP, un registro que solo
crece. Eso no cambia. Lo nuevo es `conversationId`: el id del primer tramo. Viaja en
`session_started`, en el índice y en `session/list`.

Las cadenas `resumed_from` que ya existen son conversaciones sin migrar nada: el daemon
sigue el enlace hasta la raíz. Si una cadena antigua se ramificó, sus tramos se ordenan
por inicio. Desde ahora una conversación es lineal y tiene, como mucho, un tramo vivo.
Todo verbo que recibe una sesión acepta el id de cualquier tramo y actúa sobre su
conversación: una pestaña guardada con un id antiguo abre lo mismo.

El daemon lista y lee por conversación, para que cuatro superficies no unan cadenas
cada una a su modo (la razón de `permisos-sin-ruido` D5 para su fábrica de reglas):

- `conversation/list`: una entrada por conversación, con título, agente,
  configuración, estado, tramo actual, inicio, última actividad, autonomía, modelo,
  esfuerzo, la pausa con su motivo y qué hará escribir (`continuation`).
- `conversation/log`: el hilo paginado, con las líneas de cada registro tal cual y
  dónde empieza cada tramo. No inventa líneas: el separador lo dibuja la superficie
  con el `session_ended` de un tramo y el `session_started` del siguiente, que gana
  `continuity` (`resumed`, `retried`, `handed_off`).
- `conversation/watch`: los eventos del tramo vivo y de los que vengan.

`session/list`, `session/log` y `session/watch` no cambian: un cliente anterior ve lo
de hoy.

**Alternativa descartada**: un solo id y un solo registro que se reabre. Cambia qué
significa un id de sesión para el plegado del índice (`session_index.rs:197-201`), el
punto de restauración, la marca de Forge (`server.rs:2767`) y la analítica; contradice
tres requisitos vivos que dicen «una sesión nueva enlazada a la original»; y deja
partidas las cadenas que ya existen.

## D3 — Sin proceso, la conversación está en pausa

Una conversación tiene los cuatro estados vivos de hoy y uno más: `paused`. No tiene
«terminada». El tramo sí termina, con su motivo, como hoy.

Todo esto pausa: espera vencida, sin cliente, tope de esperas, el gesto de la persona,
el apagado del daemon, su caída, un turno único pedido desde el CLI, un arranque
fallido, un turno fallido y la salida del proceso. La entrada lo dice en `pause.reason`.
Los tres últimos, y una caída con un turno en vuelo, llevan `pause.failed`.

Hoy tres de esos motivos no se distinguen: el tope, el apagado y «Finalizar agente»
cancelan la espera, y el registro dice `completed` (`session.rs:781-791`,
`acp.rs:763-766`). `session_ended.reason` gana `idle_cap`, `user` y `daemon_stopped`.

Las cotas no cambian (P2): cerrar un proceso ocioso sigue siendo correcto. Abrir o
enfocar una conversación en pausa no lanza nada. Solo escribir retoma.

El vocabulario de estados gana una fila: `paused`, `‖`, gemelo `=`, `--text-muted`,
«en pausa». Una pausa con fallo usa la fila que ya existe (`▲`, `!`) con la palabra
«falló». La superficie deriva «en pausa» del estado que el daemon notifica al terminar
el tramo, y lee la entrada una vez para el motivo, como ya hace para saber si una
sesión se reanuda. «Finalizar agente» pasa a «Pausar»; `session/cancel` no cambia.

## D4 — Escribir en una pausa abre un tramo: uno solo, y sin esperar al turno

`session/direct` sobre una conversación en pausa abre un tramo con la instrucción como
prompt. Cómo continúa lo decide el daemon (D5), no el cliente.

**Un solo tramo.** Las continuaciones se serializan y la segunda instrucción se encola
en el tramo que arranca: la cola existe antes de lanzar el proceso
(`free_session.rs:213-216`). Sin esto, dos procesos cargarían la misma sesión.

**Sin esperar.** Con `detach`, el verbo contesta en cuanto el tramo existe y deja el
desenlace al flujo de eventos, como `session/start` (`free_session.rs:477-513`). Hoy la
rama de reanudación corre la sesión entera dentro de la petición
(`server.rs:2894-2934`): la llamada no vuelve hasta que el tramo termina. El escritorio
lo rodea escuchando `session_started` (`SessionDetail.svelte:791-802`); el teléfono no
(`Mobile.svelte:492-507`). Sin `detach`, espera al turno, como hoy.

El resultado gana `conversationId`, y `disposition` gana `retried` y `handed_off`.
**Alternativa descartada**: un verbo `conversation/continue`. `session/direct` ya es
«dirigir lo que existe» en las cuatro superficies y en la spec del teléfono.

## D5 — Tres casos, y cada uno dice lo que hará antes de enviar

| Lo que el daemon sabe | `continuation` | Al enviar |
|---|---|---|
| El último tramo que abrió sesión del agente guardó su id, y el agente anunció carga | `resume` | Carga esa sesión. El agente recuerda |
| Ningún tramo llegó a abrir sesión del agente | `retry` | Arranca de nuevo, igual que la primera vez |
| El agente no anunció carga, o rehusó cargarla | `handoff` | Sesión nueva del mismo agente y configuración, con el informe de D9 |

Un intento que falla al arrancar no degrada la conversación: el siguiente retoma desde
el último tramo que sí abrió sesión. Tras una carga rehusada se ofrecen las dos
salidas, «Reintentar» y «Continuar con un informe»: Meltemi no distingue un fallo
pasajero de una conversación que el CLI ya no tiene.

Si la configuración original ya no existe o ya no lanza el mismo comando, el daemon
rehúsa antes de pasar el entorno (`server.rs:2794-2801`). Eso se conserva. El
compositor lo dice y ofrece «Continuar en una conversación nueva…», que es el traspaso
a otro agente de `bifurcar-y-traspasar`; hasta que exista, abre una conversación nueva
con el informe en el campo.

Cuando llegue `codex-reanudar-y-mcp`, las conversaciones nuevas de Codex pasan a
`resume` sin tocar nada aquí: la capacidad se lee del saludo. Las anteriores siguen en
`handoff`, porque su id no es el del proveedor
(`core/meltemi-adapters/src/adapter.rs:117-122`). Una sesión que abrió un flujo del
método lleva `none`: se continúa desde su flujo.

## D6 — Una instrucción aceptada se envía o queda «no enviada»

- La instrucción que abre un tramo entra al registro al abrirlo, como se escribió,
  antes de lanzar el proceso.
- `prompt_sent` nombra la instrucción que lleva. Hoy la interfaz las empareja
  comparando textos (`conversation.ts:389-391`), y el prompt no es lo que se escribió:
  lleva referencias expandidas y notas (`free_session.rs:323-338`, `acp.rs:522-526`).
- Un tramo que termina con instrucciones aceptadas y no enviadas deja por cada una un
  `instruction_unsent`, con su texto y el motivo.
- Nada se reenvía solo. Tras un arranque fallido sería un bucle; tras detener, llevaría
  la contraria a la persona. Se ofrece «Reenviar» y «Editar» mientras nada se haya
  enviado después.

## D7 — La causa viaja entera

El evento `error` gana `phase` (`launch`, `handshake`, `open`, `turn`, `exit`) y
`cause`: el `kind`, la `layer`, el `detail` y el `remedy` que el agente puso en el error
de ACP, sin reescribir. Los adaptadores propios ya los envían (`diagnostic.rs:70-79`).
De otro agente se conserva su mensaje como `detail`.

La superficie elige la frase por `kind` y `phase`, y deja el texto del agente a un
gesto: literal, marcado como texto sin traducir, y saneado como cualquier texto del
agente. La expresión regular queda solo para los registros anteriores. La salida de
error del proceso se queda fuera: hoy va solo al log del daemon (`acp.rs:279-292`) y
puede traer cualquier cosa.

## D8 — El tramo nuevo conserva la postura

| | Al continuar |
|---|---|
| Autonomía | Se conserva; ya lo hace `permisos-sin-ruido` 1.6 (`server.rs:2830`, `session_index.rs:135`) y no se repite. Nuevo: se puede elegir otra al enviar (`mode` en `session/direct`). Rige desde la primera petición y deja `autonomy_changed`. Subirla se confirma, como en vivo. «Sin preguntas» (`full`) vuelve al modo anterior: lo fija `modo-sin-preguntas` |
| Reglas de sesión | Hoy se pierden: el tramo nace con un gobierno nuevo (`server.rs:2877-2891`). Pasan a guardarse en memoria por conversación y rigen mientras el daemon viva (P4). No se leen del registro: un archivo no concede |
| Modelo y esfuerzo | Los últimos que el agente confirmó. Hoy se relanza con los del índice y se confía en la carga (`server.rs:2802-2805`). El separador dice con cuáles se retomó |
| Servidores MCP | Los declarados, como al abrir. Hoy un tramo retomado no recibe ninguno (`server.rs:2925`) |
| Punto de restauración | Se toma uno, como al abrir. Hoy no (`server.rs:2887-2888`), y por eso «Autónomo» vuelve a preguntar por borrar y mover |
| Cola | Lo que no salió queda «no enviada» (D6) |

Elegir modelo, esfuerzo, MCP o skills en la pausa es de `sesion-a-medida`. Entra por el
mismo sitio: los parámetros del tramo nuevo en `session/direct`.

## D9 — El informe de traspaso cuenta hechos y se ve antes de enviar

Lo compone el daemon solo con el registro de Meltemi: las instrucciones de la persona,
sus decisiones de permiso, los archivos cambiados, el último mensaje del agente y dónde
está el registro. Hasta 200 líneas y 16 KB, con cuántas faltan. No lo escribe un modelo
y no lee lo que el CLI guarda (§2). El texto del agente se sanea como en el aprobador.

`conversation/handoff-report` lo devuelve. `handoff` en `session/direct` lleva el texto
como la persona lo dejó; ausente, va el del daemon; vacío, ninguno. Viaja al principio
del primer prompt del tramo, y el hilo lo muestra plegado bajo el mensaje.
`bifurcar-y-traspasar` conserva bifurcar, traspasar a otro agente y la genealogía, y
reutiliza este compositor. `chat-lateral` D2 describe el mismo texto como «resumen»:
es una sola pieza del daemon, y la escribe el cambio que llegue primero.

## D10 — Las cuatro superficies

| | Escritorio | TUI | CLI | Android |
|---|---|---|---|---|
| Lista | Una fila y una pestaña por conversación | Una fila por conversación | `conversations` | Una fila por conversación |
| Hilo | Separador en cada pausa | Línea de pausa | `log --thread`, `watch --thread` | Separador en cada pausa |
| Continuar | Compositor con la frase del caso | `Enter`, y el pie dice qué hará | `continue`, con `--last` y `--mode` | Campo con la frase del caso |
| Informe | Pestaña «Informe» del panel lateral, editable | Visor de solo lectura | `continue --report` lo imprime | Solo lectura |
| Fallo | Frase y «Ver lo que dijo el agente» | Frase y una tecla | Frase y código de salida | Frase y «Ver detalle» |

Hoy el teléfono solo muestra el campo ante una sesión viva (`Mobile.svelte:684`), y la
TUI solo dirige lo vivo o reanudable (`tui/src/shell/live.rs:131`).

**Lo que `barra-de-trabajo` necesita**: `conversation/list`. Para su fila de dos líneas
y su grupo «En pausa» (su D4), cada entrada da glifo y palabra del estado (`‖` en
pausa, `▲` falló), agente, configuración, título, desde cuándo está en pausa y cuántos
permisos esperan. La lista se llama «Conversaciones» (su D6). Hasta que redibuje la
barra, la cubeta «detenidas» recibe las conversaciones en pausa.

**`sesion-con-agentes`**: un participante es una conversación. Un tramo retomado no
suma un participante ni abre otra pestaña. El texto `conv.closed` desaparece.

## Pantallas

**Estado y fecha.** `‖ en pausa` y `▲ falló`; en la TUI, `= en pausa` y `! falló`.
Cabecera: «‖ en pausa · desde hace 16 h» y «Empezó el 16 ago, 08:36». Pestaña sin
título: «Claude Code · 16 ago, 08:36». Un instante lleva solo la hora si es de hoy, día
y mes si es de este año, y el año si es de otro; siempre por `Intl`.

**Separador de pausa.** Una línea con `role="separator"`: «‖ En pausa desde el 18 dic,
16:42 · 15 min sin actividad · retomada el 19 dic, 09:10 · Opus, esfuerzo alto».
Motivos: «15 min sin actividad», «no había ninguna ventana de Meltemi conectada»,
«había más de 3 conversaciones esperando», «la pausaste tú», «Meltemi se cerró»,
«Meltemi se cerró sin avisar: el turno en curso se perdió», «terminó el turno que se
pidió», «el agente no arrancó», «el turno falló», «el proceso del agente se cerró».
Continuación: «retomada», «se intentó de nuevo» o «continuó con un informe: el agente
empezó de nuevo». Debajo, cuando aplica: «2 reglas de esta conversación siguen
vigentes» o «Las reglas de esta conversación se perdieron al reiniciarse Meltemi».

**Compositor en pausa.** El campo siempre está. Encima, una frase:

- Retoma: «En pausa. Al enviar, {agente} retoma la conversación donde quedó.» Botón
  «Retomar».
- Reintenta: «{agente} no arrancó: {causa}. Tu mensaje no se envió.» «Reintentar» ·
  «Ver lo que dijo el agente». En el campo: «o escribe otro mensaje».
- Continúa con el registro: «{agente} no puede retomar esta conversación. Al enviar,
  empieza de nuevo con un informe de lo hecho hasta aquí.» «Ver el informe (38
  líneas)» · botón «Continuar con un informe».
- Carga rehusada: «No se pudo retomar: {causa}.» «Reintentar» · «Continuar con un
  informe».
- Configuración ausente: «La configuración «{nombre}» ya no está en la Flota.»
  «Continuar en una conversación nueva…».
- Flujo del método: «Esta sesión es de un flujo del método. Se continúa desde él.»

La ficha de autonomía sigue activa en la pausa: «Se retomará en «Pregunta todo»».

**Mensaje que no salió.** La burbuja dice «no enviada: el agente no arrancó», con
«Reenviar» y «Editar». Sustituye a «encolada, aún no enviada».

**Fallo.** «▲ {agente} no arrancó. No se pudo abrir la sesión con el CLI.» «Ver lo que
dijo el agente» despliega en el sitio «Texto del agente, sin traducir», con capa,
detalle y remedio, y «Abrir el registro», que lleva a la pestaña «Registro» del panel.
Frases por causa: «No se pudo ejecutar el CLI», «Falta iniciar sesión en el CLI», «La
versión del CLI no es compatible», «No se pudo abrir la sesión con el CLI», «El CLI
rechazó el modelo o el esfuerzo», «El proceso del agente se cerró» y «El turno falló».
Si la conversación no está a la vista, avisa: «{título}: {agente} no arrancó».

**Pausar.** Sustituye a «Finalizar agente». Confirma: «Se cierra el proceso de
{agente}. La conversación queda aquí y se retoma al escribir.» Con un turno en vuelo,
«Detener»: «Se detiene el turno y la conversación queda en pausa.»

**Informe.** Pestaña «Informe»: «Lo compuso Meltemi con hechos del registro. Puedes
editarlo antes de enviar.» «Restablecer» · «Enviar sin informe».

**TUI y Android.** Pie de la TUI en una pausa: «Enter retoma · i informe · d detalle».
En el teléfono, bajo «Instrucción para {agente}», la frase del caso y los mismos
botones, de 48 px.

## Lo que no se verificó

- Que Claude Code cargue una conversación cuyo proceso murió a mitad de turno, falló o
  quedó tras un reinicio. Es un supuesto; se mide en 1.1.
- Que la carga restaure el modelo y el esfuerzo cambiados en vivo, y cuánto tarda y
  consume frente a un turno normal.
- Qué anuncian sobre carga los agentes de la flota que no usan adaptador propio.
- Que el tope, el apagado y «Finalizar» dejen `completed`: se leyó, no se ejecutó.
- Que `‖` se dibuje igual en los tres motores web y en las fuentes de terminal.
- Retomar una sesión con perfil de Forge (`server.rs:2767-2781`): no se ejercitó.
- La maqueta no es de este cambio; las pantallas de arriba son su guion.

## Riesgos

| Riesgo | Mitigación |
|---|---|
| El CLI no carga una conversación interrumpida | Medirlo primero; ante una carga rehusada se ofrecen las dos salidas (D5) |
| Dos procesos cargan la misma sesión del agente | Un solo tramo vivo por conversación, con prueba de dos clientes (D4) |
| Una regla de la conversación rige más de lo que la persona recuerda | Vive en memoria y muere con el daemon; el separador las cuenta; se retiran en el compositor; revisión independiente |
| El informe se toma por memoria del agente | Otras palabras, otro botón y un separador que dice «empezó de nuevo» |
| El informe arrastra un secreto que el agente leyó | Solo hechos del registro, acotado y saneado; va al mismo agente y configuración |
| Un teléfono con una versión anterior | Los campos son aditivos; sigue viendo sesiones |
| Renombrar una configuración deja huérfanas sus conversaciones | Coordinar con `flota-en-arbol`: el identificador derivado no cambia al renombrar |
| Reubicar un proyecto (`barra-de-trabajo` D7) cambia la carpeta donde el CLI busca su conversación (`claude/mod.rs:794-799`) | Es una carga rehusada: se ofrecen las dos salidas; se mide en 1.1 |

## Entregas

1. Medir, el id al abrir, la instrucción que no salió, la causa entera y la fecha (D1,
D6, D7). 2. La conversación en el contrato y la pausa (D2, D3, D4). 3. La postura al
continuar (D8), con su revisión. 4. Las cuatro superficies (D5, D10). 5. El informe de
traspaso (D9), si P3 se aprueba. 6. Documentación y una sesión real.

## Lo que la implementación precisó

Entregas 1 a 3 y el informe de la 5, en el daemon y en el contrato (tareas 1.2 a 1.4,
2.1 a 2.5, 3.1 a 3.4 y 5.1). Nada de lo que sigue cambia una decisión: dice dónde el
código obligó a concretar o a apartarse.

**Lo que el design daba por cierto y el código no cumple**

- El registro no dice cuándo termina un turno si la sesión sigue: `turn_completed` se
  escribe una vez, al cerrar el tramo. Una caída «con un turno en vuelo» (D3) no se
  distingue, en el log, de una caída en espera. El daemon anota en el índice cuándo un
  tramo empieza y deja de esperar (`waiting`; solo en el índice, como el nivel). Si el
  índice se pierde, una caída tras un prompt se lee como turno perdido: avisa de más,
  nunca de menos.
- Un turno único no deja `completed`: deja `idle_disabled`, y así sigue. La pausa lo
  lee como `turn_done`, igual que `completed`.
- El tope, el gesto de la persona y el apagado sí dejaban `completed` los tres. Lo fijó
  un e2e antes del cambio (2.2).
- Un tramo retomado sin perfil ni id de catálogo (un `agent.command` literal) no pasa
  por la Flota: sus palancas solo pueden ir por la opción que el agente anuncia.

**Contrato**

- La instrucción que abre un tramo se registra con `instruction_queued`, que gana `id`;
  `prompt_sent` gana `instructionId`; `instruction_unsent.reason` repite el motivo del
  `session_ended` que sigue. No hay un tercer evento. Una superficie que empareja por
  texto deja una burbuja «encolada» cuando el prompt lleva referencias expandidas: la
  1.3 no se publica sin la 1.5.
- `continuation` y `unsent` van dentro de `pause`, con `reason`, `since`, `failed`,
  `phase` y `cause`. Los motivos son `idle_timeout`, `no_client`, `idle_cap`, `user`,
  `daemon_stopped`, `daemon_crashed`, `turn_done`, `start_failed`, `turn_failed` y
  `process_exited`. Una palanca rehusada es un arranque fallido con causa
  `lever_refused`.
- `openedBy` ausente —todo registro anterior— se lee como flujo: lo que antes se
  rehusaba se sigue rehusando.
- `session/direct.mode` tiene tres formas: ausente conserva, un modo lo nombra y `null`
  nombra la ausencia de modo. `full` se rehúsa siempre. Una sesión que abrió un flujo
  no admite modo.
- `session/direct.handoff` presente pide continuar con el registro aunque el agente
  anuncie carga: es la segunda salida tras una carga rehusada (D5). Vacío, no viaja
  informe. El de la persona admite hasta 64 KiB; el del daemon, 200 líneas y 16 KiB.
- El informe que viajó consta en el `instruction_queued` que abre el tramo (`handoff`),
  no en `prompt_sent`: se registra al aceptar, antes de lanzar el agente.
- `error.cause`: cada campo se acota a 4 KiB, y un valor del entorno de lanzamiento
  que aparezca en el texto del agente se tacha. La fase es `exit` cuando el proceso ya
  no existe y el agente no dio una causa estructurada.
- `conversation/watch` no rehúsa un id desconocido: lo sigue tal cual, como
  `session/watch`.
- `tui/tests/parity.rs` exige que todo método tenga casa en las dos superficies. Los
  cuatro métodos nuevos la tienen en la entrada `sessions` de la paleta de la TUI, en
  el registro de la GUI y en `docs/paridad-nucleo.md`. Sus vistas son del grupo 4.

**Daemon**

- La nota del id en el índice es una línea de registro completa, para que un lector
  anterior la pliegue; y el plegado completa desde el log lo que el índice no tenga.
- Un tramo al que el agente rehusó una palanca no cuenta como «abrió sesión del
  agente»: no envió ningún prompt. Se reintenta, y no se lista como reanudable.
- `resumedFrom` del tramo nuevo es siempre el último tramo, también al reintentar, y la
  sesión del agente que se carga es la del último tramo que abrió una. Los tramos se
  ordenan por inicio y por enlace: el instante tiene resolución de un segundo.
- Continuar con `detach` contesta al existir el tramo; antes no volvía hasta que el
  tramo terminaba.
- Modelo y esfuerzo (D8): se vuelven a pedir al agente al cargar —por flag o por la
  opción que anuncia— y se confirman antes del primer prompt. No se confía en la carga:
  medido el 24 de diciembre de 2026, una sesión cuyo proceso murió a mitad de turno
  carga con el modelo por defecto del CLI. Solo se piden los que alguien eligió o
  cambió; el valor que el agente anuncia al abrir no se fija. Si el agente rehúsa el
  valor, el tramo cierra con `lever_refused` y la conversación queda en pausa con
  fallo. Elegir otro en la pausa es de `sesion-a-medida`.
- El punto de restauración se toma solo en conversaciones que abrió una persona. Las de
  un flujo continúan como antes.
- Reglas de sesión (D8, P4): se guardan al terminar cada tramo, por conversación y con
  el tramo del que salen. El tramo siguiente las toma solo si continúa ese mismo tramo,
  y cualquier desajuste las descarta. El modo no se guarda con ellas.
- Configuración ausente: el rehúso la nombra y conserva el código que ya tenía.

**Lo que precisó la revisión independiente (3.4)**

Cinco hallazgos y una nota, con sus sondas en `conversacion_review.rs`. El detalle está
en `docs/qa/2026-12-24-conversacion-revision.md`.

- El modo en que un tramo abre se dice al crear su hueco y responde hasta que algo lo
  gobierne. Quien nombra otro modo en ese intervalo recibe el rehúso de D8, el mismo que
  sobre una sesión viva; sin modo o con el mismo, se encola. El tramo se une a su
  conversación cuando ya admite instrucciones. Una sesión de un flujo aún sin gobierno
  no admite modo.
- Lo que no se envió no está en el informe (D9), ni en el del daemon ni en el que
  devuelve `conversation/handoff-report`. Una instrucción con id cuenta como enviada
  cuando un prompt de su tramo la nombra; lo demás se reenvía desde la superficie (D6).
- `session/cancel` con el id de cualquier tramo alcanza al tramo vivo de su
  conversación (D2). Sin nada vivo, no detiene nada.
- Reglas de sesión (D8, P4): además de la conversación y el tramo, se guardan con
  aquello como lo que el tramo corrió —proyecto canónico del gobierno, carpeta, perfil,
  id de catálogo y comando—, dicho por el daemon al cerrarlo. El tramo siguiente las
  recibe solo si corre como eso mismo. Las guarda el finalizador común: una sesión que
  no cierra por él (una calle, `sdd/implement`) no guarda ninguna.
- Un registro cuyo id de sesión no es de los que el daemon acuña no es tramo de nada:
  no se pliega en ninguna conversación ni llega a ser una ruta. El informe comprueba el
  id antes de leer, como el hilo y las palancas.
- Una sesión que corre con la postura propia de su flujo (`explore`, `plan`,
  `constitution`) lleva `none` aunque su agente anuncie carga, y `open_stretch` la
  rehúsa por cualquier camino (D5). Una propuesta y una calle no llevan postura propia
  y se retoman como antes. La marca (`ownPosture`) vive solo en el índice, como el
  nivel: los registros anteriores no la tienen.
- El rehúso de D5 ante una configuración que ya no lanza el mismo comando vale también
  para el comando literal (`agent.command`, sin perfil ni id de catálogo): el del
  registro se compara con el que la configuración del proyecto —y la de la persona—
  lanza ahora. Si difieren, o ya no hay ninguno, se rehúsa con el mismo error y no se
  lanza nada. Un registro nunca es la única fuente de lo que corre. Una calle se
  compara con la configuración de su proyecto.
- La delta de specs recoge lo que estos arreglos ampliaron o estrecharon: el modo de
  apertura de `session/start`, las calles sin reglas de sesión entre tramos, el modo
  que un flujo no admite, la detención por cualquier tramo, el informe sin lo no
  enviado, la postura propia y el comando que solo nombra un registro.

**Lo que no se verificó**

- Nada con un CLI real: toda la evidencia es del agente simulado y del adaptador real
  de Codex sin su CLI. La medición de la 1.1 se hizo aparte.
- Las fases `turn` y `exit` no se ejercitaron contra el proveedor simulado de los
  adaptadores, solo contra el agente simulado. La fase `open` sí, con el adaptador real.
- Retomar una sesión con perfil de Forge sigue sin ejercitarse.

**Superficies** (tareas 1.5, 1.6, grupo 4, 5.2 y 5.3)

- La fila de una conversación es su tramo actual —el vivo, o el último— con la pausa que declara
  `conversation/list`; así los verbos de una sesión viva conservan el id que necesitan. La pestaña,
  el grupo y el participante guardan el id de la conversación, y cualquier id de tramo lleva a ella.
- Las pestañas nunca se guardaron entre arranques. Lo guardado que pasa a conversaciones son los
  grupos de trabajo: se leen como conversaciones al usarlos, sin reescribir el estado guardado.
- «había más de 3 conversaciones esperando» pasa a «otras conversaciones esperaban y esta era la más
  antigua»: la cota no viaja en el contrato. «15 min sin actividad» se calcula en el hilo con el
  registro (del último evento al cierre); donde no hay registro a mano se dice «sin actividad».
- El separador no cuenta las reglas que siguen vigentes ni dice que se perdieron: el registro no
  anota qué reglas pasaron de un tramo a otro y el daemon no lo informa. Las reglas de sesión en
  vigor se siguen viendo en el menú de autonomía del compositor.
- La configuración ausente se reconoce por el rehúso del daemon, que la nombra; el contrato no le da
  un código propio. «Abrir el registro» abre la pestaña «Registro» del panel lateral de
  `paneles-a-un-gesto`. El informe sigue en un diálogo: el panel llegó sin una pestaña «Informe», y
  añadirla es una tarea propia. «Enviar sin informe» elige no enviar informe y cierra el diálogo; el
  envío lo hace el control del compositor, que dice «Continuar con un informe».
- El panel lateral se recuerda por conversación: un tramo que la continúa conserva el panel
  abierto. Los participantes se listan en la pestaña «Tareas», cada uno como una conversación, con
  su pausa.
- El aviso «{título}: {agente} no arrancó» renueva el aviso que deja el final del tramo, que tiene
  la misma clave: no se apilan dos.
- La cabecera dice «Empezó el …» con el inicio del primer tramo que lista `session/list`, y «desde
  hace …» con la pausa. El rótulo de una pestaña sin título usa el inicio del tramo actual.
- La TUI dice los instantes en UTC, y lo dice: no hay zona horaria que leer sin una dependencia.
  `Enter` sobre una conversación en pausa abre su hilo y el campo que la continúa. Sigue sin
  desacoplar (`detach` ausente), como antes: el tramo que abre termina con su turno y la
  conversación vuelve a la pausa. El drill-in de una conversación viva muestra el flujo del tramo
  vivo; los tramos anteriores se leen en el hilo cuando está en pausa, o con `log --thread`.
- El CLI habla inglés, con las mismas palabras que el catálogo de la TUI en inglés
  (`shell/thread.rs`). `continue --last` toma la conversación más reciente del proyecto del
  directorio actual.
- Pruebas de navegador: `npm run test:conversation-ui`; capturas con
  `node scripts/conversation-shots.mjs <carpeta>`, en claro y oscuro.
